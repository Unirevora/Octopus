use std::cell::RefCell;
use std::sync::OnceLock;

use crate::math::{smoothstep, Vec3};
use crate::texture_pack::TexturePack;

pub use crate::block::BLOCK_COUNT as COUNT;
pub use crate::block::*;

#[cfg(any(test, not(octopus_private_minecraft)))]
mod procedural;

static TEXTURE_PACK: OnceLock<TexturePack> = OnceLock::new();

pub fn install_pack(pack: TexturePack) -> Result<(), String> {
    TEXTURE_PACK
        .set(pack)
        .map_err(|_| "材质包已在本进程中加载".to_string())
}

#[inline]
fn pack_has_block(block: u8) -> bool {
    TEXTURE_PACK.get().is_some_and(|pack| pack.has_block(block))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceInfo {
    pub axis: u8,
    pub neg: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Texel {
    pub color: Vec3,
    pub alpha: f32,
}

#[inline]
fn quantize_uv(face: FaceInfo, u: f32, v: f32) -> (usize, usize) {
    let uc = if u.is_nan() { 0.0 } else { u.clamp(0.0, 1.0) };
    let vc = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
    let tx = ((uc * 16.0) as usize).min(15);
    let ty = if face.axis == 1 {
        ((vc * 16.0) as usize).min(15)
    } else {
        (((1.0 - vc) * 16.0) as usize).min(15)
    };
    (tx, ty)
}

/// Samples a 16x16 texel from the active material source. `u` and `v` are clamped to
/// `[0, 1]`; on side faces `v = 1` is the top edge of the block.
pub fn sample(block: u8, face: FaceInfo, u: f32, v: f32, bx: i32, by: i32, bz: i32) -> Texel {
    let (tx, ty) = quantize_uv(face, u, v);
    if let Some(texel) = TEXTURE_PACK
        .get()
        .and_then(|pack| pack.sample(block, face, tx, ty))
    {
        return texel;
    }
    miss(block, face, tx, ty, (bx, by, bz))
}

#[cfg(any(test, not(octopus_private_minecraft)))]
fn miss(block: u8, face: FaceInfo, x: usize, y: usize, pos: (i32, i32, i32)) -> Texel {
    procedural::texel(block, face, x, y, pos)
}

#[cfg(all(not(test), octopus_private_minecraft))]
fn miss(block: u8, _: FaceInfo, _: usize, _: usize, _: (i32, i32, i32)) -> Texel {
    // All visual IDs have bound faces before private startup proceeds.
    Texel {
        color: missing_color(block),
        alpha: if block == AIR { 0.0 } else { 1.0 },
    }
}

#[cfg(all(not(test), octopus_private_minecraft))]
fn missing_color(block: u8) -> Vec3 {
    if block == AIR {
        Vec3::ZERO
    } else {
        Vec3::new(1.0, 0.0, 1.0)
    }
}

/// Representative sRGB color for inventory use, particles and UI accents.
#[allow(dead_code)]
pub fn average_color(block: u8) -> Vec3 {
    if block != AIR && block < COUNT && pack_has_block(block) {
        return preview_mean(block);
    }
    #[cfg(any(test, not(octopus_private_minecraft)))]
    {
        procedural::swatch(block)
    }
    #[cfg(all(not(test), octopus_private_minecraft))]
    {
        missing_color(block)
    }
}

fn preview_mean(block: u8) -> Vec3 {
    let tile = preview_tile(block);
    let mut sum = Vec3::ZERO;
    for row in tile {
        for color in row {
            sum += color;
        }
    }
    sum / 256.0
}

/// Four-pixel (TL, TR, BL, BR) sRGB inventory icon.
fn sampled_icon_pixels(block: u8) -> [Vec3; 4] {
    let face = FaceInfo {
        axis: 2,
        neg: false,
    };
    let candidates = [
        (1usize, 1usize),
        (12, 2),
        (2, 12),
        (13, 13),
        (5, 5),
        (10, 10),
        (7, 3),
        (3, 7),
        (14, 9),
        (9, 14),
        (0, 0),
        (15, 15),
    ];
    let mut out = [Vec3::ZERO; 4];
    let mut found = 0usize;
    for (tx, ty) in candidates {
        let color = sample(
            block,
            face,
            (tx as f32 + 0.5) / 16.0,
            1.0 - (ty as f32 + 0.5) / 16.0,
            0,
            0,
            0,
        )
        .color;
        if !out[..found].contains(&color) {
            out[found] = color;
            found += 1;
            if found == 4 {
                break;
            }
        }
    }
    while found < 4 {
        let lift = 0.03 * found as f32;
        out[found] = Vec3::new(
            (out[0].x + lift).min(1.0),
            (out[0].y + lift * 0.5).min(1.0),
            (out[0].z - lift * 0.5).max(0.0),
        );
        found += 1;
    }
    out
}

fn cutout_icon_pixels(block: u8) -> [Vec3; 4] {
    let face = FaceInfo {
        axis: 2,
        neg: false,
    };
    let mut out = [Vec3::ZERO; 4];
    let mut found = 0usize;
    for ty in 0..16 {
        for tx in 0..16 {
            let texel = sample(
                block,
                face,
                (tx as f32 + 0.5) / 16.0,
                1.0 - (ty as f32 + 0.5) / 16.0,
                0,
                0,
                0,
            );
            if texel.alpha < 0.5 {
                continue;
            }
            if !out[..found].contains(&texel.color) {
                out[found] = texel.color;
                found += 1;
                if found == 4 {
                    return out;
                }
            }
        }
    }
    if found == 0 {
        out[0] = sample(block, face, 0.5, 0.5, 0, 0, 0).color;
        found = 1;
    }
    while found < 4 {
        let lift = 0.03 * found as f32;
        out[found] = Vec3::new(
            (out[0].x + lift).min(1.0),
            (out[0].y + lift * 0.5).min(1.0),
            (out[0].z - lift * 0.5).max(0.0),
        );
        found += 1;
    }
    out
}

pub fn icon_pixels(block: u8) -> [Vec3; 4] {
    if matches!(block, JUNGLE_LEAVES | ACACIA_LEAVES | DARK_OAK_LEAVES)
        || is_environment_plant(block)
    {
        return cutout_icon_pixels(block);
    }
    if block != AIR && block < COUNT && pack_has_block(block) {
        return sampled_icon_pixels(block);
    }
    #[cfg(any(test, not(octopus_private_minecraft)))]
    {
        procedural::icon(block)
    }
    #[cfg(all(not(test), octopus_private_minecraft))]
    {
        [missing_color(block); 4]
    }
}

// Distant surfaces share a representative texture per material and face.
// Each 4x4 cell stores the mean of 16 source texels, weighted by coverage.
#[derive(Clone, Copy)]
struct MipTile {
    cells: [Texel; 16],
    mean: Texel,
}

impl MipTile {
    fn build(block: u8, face: FaceInfo, pos: (i32, i32, i32)) -> Self {
        let empty = Texel {
            color: Vec3::ZERO,
            alpha: 0.0,
        };
        let mut cells = [empty; 16];
        let mut mean = empty;
        for y in 0..16 {
            for x in 0..16 {
                let t = sample(
                    block,
                    face,
                    (x as f32 + 0.5) / 16.0,
                    (y as f32 + 0.5) / 16.0,
                    pos.0,
                    pos.1,
                    pos.2,
                );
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
    key: (u8, FaceInfo, i32, i32, i32),
    tile: MipTile,
}

struct PositionalMipCache {
    slots: [Option<PositionalMipEntry>; 8],
    cursor: usize,
}

impl PositionalMipCache {
    const fn new() -> Self {
        Self {
            slots: [None; 8],
            cursor: 0,
        }
    }

    fn get_or_build(&mut self, block: u8, face: FaceInfo, pos: (i32, i32, i32)) -> MipTile {
        let key = (block, face, pos.0, pos.1, pos.2);
        if let Some(entry) = self.slots.iter().flatten().find(|entry| entry.key == key) {
            return entry.tile;
        }
        let tile = MipTile::build(block, face, pos);
        self.slots[self.cursor] = Some(PositionalMipEntry { key, tile });
        self.cursor = (self.cursor + 1) % self.slots.len();
        tile
    }
}

thread_local! {
    static POSITIONAL_MIPS: RefCell<PositionalMipCache> =
        const { RefCell::new(PositionalMipCache::new()) };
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
    block: u8,
    face: FaceInfo,
    uv: (f32, f32),
    pos: (i32, i32, i32),
    footprint: f32,
) -> Texel {
    use std::sync::OnceLock;
    static PACK_CACHE: [OnceLock<MipTile>; COUNT as usize * 6] =
        [const { OnceLock::new() }; COUNT as usize * 6];
    let (u, v) = uv;
    let fine = || sample(block, face, u, v, pos.0, pos.1, pos.2);
    if footprint <= 1.0 {
        return fine();
    }
    // Resource-pack texels are position-independent. Procedural fallback
    // textures seed each block by world position, so a global MIP would make
    // a moving camera use the texture of (0,0,0). Keep a tiny bounded,
    // thread-local cache for positional fallback MIPs.
    let tile = if pack_has_block(block) {
        let idx = block as usize * 6 + face.axis as usize * 2 + face.neg as usize;
        *PACK_CACHE[idx].get_or_init(|| MipTile::build(block, face, (0, 0, 0)))
    } else {
        POSITIONAL_MIPS.with(|cache| cache.borrow_mut().get_or_build(block, face, pos))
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

/// A real 16x16 front-face sample of the block, suitable for UI decoration.
pub fn preview_tile(block: u8) -> [[Vec3; 16]; 16] {
    let face = FaceInfo {
        axis: 2,
        neg: false,
    };
    let mut tile = [[Vec3::ZERO; 16]; 16];
    for (ty, row) in tile.iter_mut().enumerate() {
        for (tx, cell) in row.iter_mut().enumerate() {
            let u = (tx as f32 + 0.5) / 16.0;
            let v = 1.0 - (ty as f32 + 0.5) / 16.0;
            *cell = sample(block, face, u, v, 0, 0, 0).color;
        }
    }
    tile
}

#[cfg(test)]
mod tests;
