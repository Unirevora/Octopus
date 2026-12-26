//! Coverage-weighted texture reduction for distant terrain.
use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};

use super::{
    canonical, miss, sample, shape, BlockId, FaceInfo, Shape, Texel, Vec3, COUNT, SHAPE_START,
    TEXTURE_PACK,
};
use crate::math::{hash3_i, smoothstep};
use crate::texture_pack::face_slot;

// Each 4x4 cell stores the mean of 16 source texels, weighted by coverage.
#[derive(Clone, Copy)]
struct MipTile {
    cells: [Texel; 16],
    mean: Texel,
}

impl MipTile {
    fn build(face: FaceInfo, texel: impl Fn(usize, usize) -> Texel) -> Self {
        let empty = Texel {
            color: Vec3::ZERO,
            alpha: 0.0,
        };
        let mut cells = [empty; 16];
        let mut mean = empty;
        for y in 0..16 {
            // The side-face V coordinate runs upwards. Keep reduction order
            // identical to sampling at the 16×16 texel centers.
            let ty = if face.axis == 1 { y } else { 15 - y };
            for x in 0..16 {
                let t = texel(x, ty);
                let cell = &mut cells[y / 4 * 4 + x / 4];
                cell.color += t.color * t.alpha;
                cell.alpha += t.alpha;
                mean.color += t.color * t.alpha;
                mean.alpha += t.alpha;
            }
        }
        for cell in &mut cells {
            cell.color = cell.color / cell.alpha.max(0.0001);
            cell.alpha /= 16.0;
        }
        mean.color = mean.color / mean.alpha.max(0.0001);
        mean.alpha /= 256.0;
        Self { cells, mean }
    }
}

#[derive(Clone, Copy)]
struct PositionalMipEntry {
    key: (BlockId, FaceInfo, i32, i32, i32),
    tile: MipTile,
}

// Adjacent render tiles are dispatched to different workers. Share the costly
// 256-texel reduction across workers and frames, while keeping recently used
// faces private to each worker. Full keys prevent seams on hash collisions.
const MIP_SETS: usize = 8192;
const MIP_WAYS: usize = 4;
const LOCAL_SLOTS: usize = 32;

#[derive(Default)]
struct MipSet {
    slots: [Option<PositionalMipEntry>; MIP_WAYS],
    next: usize,
}

static SHARED_MIPS: OnceLock<Box<[Mutex<MipSet>]>> = OnceLock::new();

thread_local! {
    static LOCAL_MIPS: RefCell<[Option<PositionalMipEntry>; LOCAL_SLOTS]> =
        const { RefCell::new([None; LOCAL_SLOTS]) };
}

fn mip_hash(block: BlockId, face: FaceInfo, pos: (i32, i32, i32)) -> usize {
    let salt = (block as u32) << 9 | (face.axis as u32) << 1 | face.neg as u32;
    hash3_i(pos.0, pos.1, pos.2, salt) as usize
}

fn positional_mip(block: BlockId, face: FaceInfo, pos: (i32, i32, i32)) -> MipTile {
    let key = (block, face, pos.0, pos.1, pos.2);
    let hash = mip_hash(block, face, pos);
    LOCAL_MIPS.with(|local| {
        let slot = &mut local.borrow_mut()[hash % LOCAL_SLOTS];
        if let Some(entry) = slot {
            if entry.key == key {
                return entry.tile;
            }
        }
        let sets = SHARED_MIPS.get_or_init(|| (0..MIP_SETS).map(|_| Mutex::default()).collect());
        let mut set = sets[hash % MIP_SETS]
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = set.slots.iter().flatten().find(|entry| entry.key == key) {
            *slot = Some(*entry);
            return entry.tile;
        }
        // Build under just this set's lock, so concurrent requests for one
        // face compute its reduction once. The texel sampler never calls filtered.
        let tile = MipTile::build(face, |x, y| miss(block, face, x, y, pos));
        let next = set.next;
        set.slots[next] = Some(PositionalMipEntry { key, tile });
        set.next = (next + 1) % MIP_WAYS;
        *slot = set.slots[next];
        tile
    })
}

impl Texel {
    fn blend(self, other: Self, weight: f32) -> Self {
        let alpha = self.alpha + (other.alpha - self.alpha) * weight;
        Self {
            color: self
                .color
                .lerp(other.color, other.alpha * weight / alpha.max(0.0001)),
            alpha,
        }
    }
}

pub fn filtered(
    block: BlockId,
    face: FaceInfo,
    uv: (f32, f32),
    pos: (i32, i32, i32),
    footprint: f32,
) -> Texel {
    static PACK_CACHE: [OnceLock<MipTile>; COUNT as usize * 6] =
        [const { OnceLock::new() }; COUNT as usize * 6];
    let (u, v) = uv;
    let fine = || sample(block, face, u, v, pos.0, pos.1, pos.2);
    // Thin panels carry punched openings or a second (upper-door) texture.
    // Keep their individual texels and never blur a cutout into an opaque slab.
    if footprint <= 1.0
        || (block >= SHAPE_START
            && matches!(shape(block), Shape::Pane | Shape::Door | Shape::Trapdoor))
    {
        return fine();
    }
    // Resource-pack texels are position-independent. Procedural fallback
    // textures seed each block by world position, so a global MIP would make
    // a moving camera use the texture of (0,0,0). Partial packs can bind
    // only a block's top or sides, so check the exact face.
    let tile = if let Some(source) = TEXTURE_PACK.get().and_then(|pack| pack.tile(block, face)) {
        let idx = canonical(block) as usize * 6 + face_slot(face);
        *PACK_CACHE[idx].get_or_init(|| MipTile::build(face, |x, y| source.sample(x, y)))
    } else {
        positional_mip(block, face, pos)
    };
    if footprint >= 10.0 {
        return tile.mean;
    }
    let x = (u * 4.0 - 0.5).clamp(0.0, 3.0);
    let y = (v * 4.0 - 0.5).clamp(0.0, 3.0);
    let i = x as usize;
    let row =
        |j: usize| tile.cells[4 * j + i].blend(tile.cells[4 * j + (i + 1).min(3)], x - i as f32);
    let j = y as usize;
    let coarse = row(j).blend(row((j + 1).min(3)), y - j as f32);
    if footprint < 3.5 {
        fine().blend(coarse, smoothstep(1.0, 3.5, footprint))
    } else {
        coarse.blend(tile.mean, smoothstep(3.5, 10.0, footprint))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{COBBLE, COPPER_ORE, OXIDIZED_COPPER_BULB, PINE_LEAVES};

    #[test]
    fn colliding_faces_survive_eviction_and_parallel_reads() {
        let mut cases = Vec::new();
        // Route all keys through the same shared set and thread-local slot.
        for (i, block) in [
            COBBLE,
            PINE_LEAVES,
            COPPER_ORE,
            OXIDIZED_COPPER_BULB,
            COBBLE,
            COPPER_ORE,
        ]
        .into_iter()
        .enumerate()
        {
            let face = FaceInfo {
                axis: (i / 2) as u8,
                neg: i % 2 == 1,
            };
            let pos = (0..500_000)
                .map(|x| (x % 2048, 52, x / 2048))
                .find(|&pos| mip_hash(block, face, pos).is_multiple_of(MIP_SETS))
                .unwrap();
            let reference = MipTile::build(face, |x, y| miss(block, face, x, y, pos));
            cases.push((block, face, pos, reference));
        }
        assert!(cases.len() > MIP_WAYS);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for &(block, face, pos, expected) in cases.iter().chain(cases.iter().rev()) {
                        let actual = positional_mip(block, face, pos);
                        for (a, b) in actual.cells.iter().zip(&expected.cells) {
                            assert_eq!(a.color, b.color);
                            assert_eq!(a.alpha.to_bits(), b.alpha.to_bits());
                        }
                        assert_eq!(actual.mean.color, expected.mean.color);
                        assert_eq!(actual.mean.alpha.to_bits(), expected.mean.alpha.to_bits());
                    }
                });
            }
        });
    }
}
