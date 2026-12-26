use std::sync::OnceLock;

use crate::math::Vec3;
use crate::texture_pack::TexturePack;

pub use crate::block::BLOCK_COUNT as COUNT;
pub use crate::block::*;

#[cfg(any(test, not(octopus_private_minecraft)))]
mod procedural;

mod mip;
pub use mip::filtered;

static TEXTURE_PACK: OnceLock<TexturePack> = OnceLock::new();

pub fn install_pack(pack: TexturePack) -> Result<(), String> {
    TEXTURE_PACK
        .set(pack)
        .map_err(|_| "材质包已在本进程中加载".to_string())
}

#[inline]
fn pack_has_block(block: BlockId) -> bool {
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

// World UVs use +X on Z faces and +Z on X faces. Keep the handle opposite
// the hinge when rotating a panel, for both pack and procedural textures.
fn panel_uv(id: BlockId, face: FaceInfo, x: usize, y: usize) -> (usize, usize) {
    let bits = state(id);
    let dir = bits & 3;
    match shape(id) {
        Shape::Door => {
            let reverse = if bits & 4 != 0 {
                matches!(dir, 1 | 2)
            } else {
                (dir >= 2) ^ (bits & 16 != 0)
            };
            (if reverse { 15 - x } else { x }, y)
        }
        Shape::Trapdoor if bits & 4 != 0 => (
            if dir >= 2 { 15 - x } else { x },
            if bits & 8 == 0 { 15 - y } else { y },
        ),
        Shape::Trapdoor if face.axis == 1 => match dir {
            1 => (y, 15 - x),
            2 => (15 - x, 15 - y),
            3 => (15 - y, x),
            _ => (x, y),
        },
        _ => (x, y),
    }
}

/// Samples a 16x16 texel from the active material source. `u` and `v` are clamped to
/// `[0, 1]`; on side faces `v = 1` is the top edge of the block.
pub fn sample(block: BlockId, face: FaceInfo, u: f32, v: f32, bx: i32, by: i32, bz: i32) -> Texel {
    let (tx, ty) = quantize_uv(face, u, v);
    let (tx, ty) = if state(block) != 0 {
        panel_uv(block, face, tx, ty)
    } else {
        (tx, ty)
    };
    if let Some(texel) = TEXTURE_PACK
        .get()
        .and_then(|pack| pack.sample(block, face, tx, ty))
    {
        return texel;
    }
    miss(block, face, tx, ty, (bx, by, bz))
}

#[cfg(any(test, not(octopus_private_minecraft)))]
fn miss(block: BlockId, face: FaceInfo, x: usize, y: usize, pos: (i32, i32, i32)) -> Texel {
    procedural::texel(block, face, x, y, pos)
}

#[cfg(all(not(test), octopus_private_minecraft))]
fn miss(block: BlockId, _: FaceInfo, _: usize, _: usize, _: (i32, i32, i32)) -> Texel {
    // All visual IDs have bound faces before private startup proceeds.
    Texel {
        color: missing_color(block),
        alpha: if block == AIR { 0.0 } else { 1.0 },
    }
}

#[cfg(all(not(test), octopus_private_minecraft))]
fn missing_color(block: BlockId) -> Vec3 {
    if block == AIR {
        Vec3::ZERO
    } else {
        Vec3::new(1.0, 0.0, 1.0)
    }
}

#[cfg(test)]
use procedural::swatch as average_color;

#[cfg(test)]
fn preview_mean(block: BlockId) -> Vec3 {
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
fn sampled_icon_pixels(block: BlockId) -> [Vec3; 4] {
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

fn cutout_icon_pixels(block: BlockId) -> [Vec3; 4] {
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

pub fn icon_pixels(block: BlockId) -> [Vec3; 4] {
    let block = canonical(block);
    if matches!(shape(block), Shape::Door | Shape::Trapdoor)
        || (shape(block) == Shape::Pane && !is_glass(block))
    {
        return cutout_icon_pixels(block);
    }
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

#[cfg(test)]
fn preview_tile(block: BlockId) -> [[Vec3; 16]; 16] {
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
