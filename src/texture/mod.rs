use std::sync::OnceLock;

use crate::math::{hash2_i, hash3_i, hash_u32, hash_unit, smoothstep, Vec3, TAU};
use crate::texture_pack::TexturePack;

pub use crate::block::BLOCK_COUNT as COUNT;
pub use crate::block::*;

mod base;
mod decor;
mod materials;
mod plants;
mod variants;

use base::*;
use decor::*;
use plants::*;
use variants::*;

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

const fn hex(v: u32) -> Vec3 {
    Vec3::new(
        ((v >> 16) & 0xff) as f32 / 255.0,
        ((v >> 8) & 0xff) as f32 / 255.0,
        (v & 0xff) as f32 / 255.0,
    )
}

const GRASS_PAL: [Vec3; 6] = [
    hex(0x4f852f),
    hex(0x5a9235),
    hex(0x6aa63f),
    hex(0x79b84a),
    hex(0x8ac95b),
    hex(0x9dd46e),
];
const DIRT_PAL: [Vec3; 6] = [
    hex(0x60432e),
    hex(0x6a4932),
    hex(0x79553a),
    hex(0x866043),
    hex(0x92704a),
    hex(0x9d7850),
];
const PEBBLE_PAL: [Vec3; 4] = [hex(0x7a6852), hex(0x948064), hex(0xad9878), hex(0xbfab88)];
const STONE_PAL: [Vec3; 6] = [
    hex(0x6b6b6b),
    hex(0x747474),
    hex(0x7b7b7b),
    hex(0x808080),
    hex(0x8b8b8b),
    hex(0x999999),
];
const COBBLE_PAL: [Vec3; 6] = [
    hex(0x606060),
    hex(0x686868),
    hex(0x707070),
    hex(0x7e7e7e),
    hex(0x8c8c8c),
    hex(0xa0a0a0),
];
const COBBLE_MORTAR_PAL: [Vec3; 6] = [
    hex(0x3f3f3f),
    hex(0x454545),
    hex(0x4c4c4c),
    hex(0x515151),
    hex(0x565656),
    hex(0x5c5c5c),
];
const MOSS_PAL: [Vec3; 6] = [
    hex(0x3f5a2c),
    hex(0x4d6a33),
    hex(0x587639),
    hex(0x5f7e3b),
    hex(0x759647),
    hex(0x86a855),
];
const SAND_PAL: [Vec3; 6] = [
    hex(0xb9ab74),
    hex(0xc8b980),
    hex(0xd4c68c),
    hex(0xdbcf9a),
    hex(0xe3d7a5),
    hex(0xede2b5),
];
const SNOW_PAL: [Vec3; 6] = [
    hex(0xcbdbe8),
    hex(0xd7e5ef),
    hex(0xdfebf3),
    hex(0xe5eff5),
    hex(0xedf4f9),
    hex(0xf3f8fb),
];
const BARK_PAL: [Vec3; 6] = [
    hex(0x4b3824),
    hex(0x5a4329),
    hex(0x624b2e),
    hex(0x6b5234),
    hex(0x755b39),
    hex(0x7f6340),
];
const WOOD_PAL: [Vec3; 6] = [
    hex(0x8a673d),
    hex(0x987245),
    hex(0xa37c48),
    hex(0xb58e58),
    hex(0xc9a56e),
    hex(0xd2ad76),
];
const PLANKS_PAL: [Vec3; 6] = [
    hex(0x8f6b3f),
    hex(0x9e7546),
    hex(0xa47a48),
    hex(0xb28a55),
    hex(0xbb935d),
    hex(0xc09862),
];
const PLANK_SEAM_PAL: [Vec3; 6] = [
    hex(0x5d432a),
    hex(0x65482c),
    hex(0x6b4d2f),
    hex(0x745331),
    hex(0x7e5c38),
    hex(0x87633d),
];
const BRICK_PAL: [Vec3; 6] = [
    hex(0x7b382f),
    hex(0x873d32),
    hex(0x8d4235),
    hex(0x9a4b3c),
    hex(0xa85846),
    hex(0xb35f4b),
];
const BRICK_MORTAR_PAL: [Vec3; 6] = [
    hex(0x9c9282),
    hex(0xa59b8b),
    hex(0xada292),
    hex(0xb5aa9a),
    hex(0xbbb09f),
    hex(0xc1b7a6),
];
const GLASS_BODY_PAL: [Vec3; 4] = [hex(0xa7d3dc), hex(0xb6dde4), hex(0xc5e5ea), hex(0xd2edef)];
const GLASS_FRAME_PAL: [Vec3; 6] = [
    hex(0xb9dfe5),
    hex(0xc7e7eb),
    hex(0xd4eff1),
    hex(0xdff4f5),
    hex(0xebf9f9),
    hex(0xf3fcfc),
];
const GLASS_GLINT_PAL: [Vec3; 4] = [hex(0xd9f1f3), hex(0xe5f7f8), hex(0xeffbfb), hex(0xf8fdfd)];
const ICE_PAL: [Vec3; 6] = [
    hex(0x4e86aa),
    hex(0x5d9bbd),
    hex(0x6eabcf),
    hex(0x7eb9dc),
    hex(0x8fc8ea),
    hex(0xa9d9f3),
];
const ICE_CRACK: Vec3 = hex(0xf4fdff);
const ICE_CRACK_SOFT: Vec3 = hex(0xc9e9f9);
const WATER_PAL: [Vec3; 6] = [
    hex(0x2a6daf),
    hex(0x2f77b8),
    hex(0x3f8fd0),
    hex(0x4fa5df),
    hex(0x5eb0e6),
    hex(0x69b8e9),
];
const GLOWSTONE_PAL: [Vec3; 6] = [
    hex(0x8f5a29),
    hex(0xa56c2d),
    hex(0xcf9739),
    hex(0xe9b84b),
    hex(0xf7d36e),
    hex(0xfff0a6),
];
const STONE_BRICK_PAL: [Vec3; 6] = [
    hex(0x646969),
    hex(0x6e7373),
    hex(0x757a7a),
    hex(0x7f8484),
    hex(0x8a8e8e),
    hex(0x979b9b),
];
const STONE_BRICK_MORTAR_PAL: [Vec3; 6] = [
    hex(0x4c5152),
    hex(0x525758),
    hex(0x565b5c),
    hex(0x5b6061),
    hex(0x606566),
    hex(0x676c6c),
];
const SEA_FRAME_PAL: [Vec3; 6] = [
    hex(0x3f8794),
    hex(0x4a95a0),
    hex(0x509ba4),
    hex(0x62b2b8),
    hex(0x78c6c8),
    hex(0x8dd5d4),
];
const SEA_GLOW_PAL: [Vec3; 6] = [
    hex(0x78c6c8),
    hex(0x8fd5d4),
    hex(0x9fe1dd),
    hex(0xb3ebe6),
    hex(0xc4f2ec),
    hex(0xd9f7f2),
];
const OBSIDIAN_PAL: [Vec3; 6] = [
    hex(0x120f1b),
    hex(0x16131f),
    hex(0x1c1728),
    hex(0x211a30),
    hex(0x2f2444),
    hex(0x49386a),
];
const BEDROCK_PAL: [Vec3; 6] = [
    hex(0x212121),
    hex(0x2b2b2b),
    hex(0x3d3d3d),
    hex(0x4a4a4a),
    hex(0x555555),
    hex(0x6b6b6b),
];
const CACTUS_PAL: [Vec3; 6] = [
    hex(0x2b5d26),
    hex(0x2f6628),
    hex(0x3f7e33),
    hex(0x508f3d),
    hex(0x5b9946),
    hex(0x66a14b),
];
const BROADLEAF_PAL: [Vec3; 6] = [
    hex(0x3a7425),
    hex(0x3e7b27),
    hex(0x4d902f),
    hex(0x5da33a),
    hex(0x70b447),
    hex(0x82c456),
];
const PINE_PAL: [Vec3; 6] = [
    hex(0x245740),
    hex(0x2f6d4e),
    hex(0x3a7958),
    hex(0x3e7e5c),
    hex(0x4d8c68),
    hex(0x5b9a76),
];
const BROADLEAF_HOLE_PAL: [Vec3; 4] = [hex(0x1f3718), hex(0x26441c), hex(0x2e501f), hex(0x365b24)];
const PINE_HOLE_PAL: [Vec3; 4] = [hex(0x16332a), hex(0x1b3e32), hex(0x20493a), hex(0x255342)];

const SNOW_WHITE: Vec3 = hex(0xfbfdff);
const SNOW_SHADOW_DOT: Vec3 = hex(0xc5d7e5);
const SEA_HIGHLIGHT: Vec3 = hex(0xf0fffb);
const CACTUS_SPINE: Vec3 = hex(0xe8e1a9);
const CACTUS_SPINE_BRIGHT: Vec3 = hex(0xf4edbf);
const CACTUS_SPINE_BASE: Vec3 = hex(0x234f22);
const CACTUS_CENTER: Vec3 = hex(0x7ab35a);

#[inline]
fn clamp_unit(x: f32) -> f32 {
    if x.is_nan() {
        0.0
    } else {
        x.clamp(0.0, 1.0)
    }
}

#[inline]
fn mix_color(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, clamp_unit(t))
}

#[inline]
fn ramp6(palette: &[Vec3; 6], t: f32) -> Vec3 {
    let t = clamp_unit(t);
    let pos = t * 5.0;
    let idx = (pos as usize).min(4);
    let f = pos - idx as f32;
    palette[idx].lerp(palette[idx + 1], f)
}

#[inline]
fn ramp6_quantized(palette: &[Vec3; 6], t: f32, levels: f32) -> Vec3 {
    let t = clamp_unit(t);
    let q = (t * levels).round() / levels;
    ramp6(palette, q)
}

#[inline]
fn ramp4(palette: &[Vec3; 4], t: f32) -> Vec3 {
    let t = clamp_unit(t);
    let pos = t * 3.0;
    let idx = (pos as usize).min(2);
    let f = pos - idx as f32;
    palette[idx].lerp(palette[idx + 1], f)
}

#[inline]
fn ramp4_quantized(palette: &[Vec3; 4], t: f32, levels: f32) -> Vec3 {
    let t = clamp_unit(t);
    let q = (t * levels).round() / levels;
    ramp4(palette, q)
}

#[inline]
fn opaque(color: Vec3) -> Texel {
    Texel { color, alpha: 1.0 }
}

#[inline]
fn block_seed(block: u8, face: FaceInfo, bx: i32, by: i32, bz: i32) -> u32 {
    let base = 0x72b4_d109u32 ^ (block as u32).wrapping_mul(0x9e37_79b1);
    let h = hash3_i(bx, by, bz, base);
    let face_bits = ((face.axis as u32) & 3) | ((face.neg as u32) << 2);
    hash_u32(h ^ face_bits.wrapping_mul(0x85eb_ca6b))
}

#[inline]
fn tile_unit(seed: u32, tx: usize, ty: usize, salt: u32) -> f32 {
    hash_unit(hash2_i(tx as i32, ty as i32, seed ^ salt))
}

#[inline]
fn patch_unit(seed: u32, tx: usize, ty: usize, cell: usize, salt: u32) -> f32 {
    hash_unit(hash2_i((tx / cell) as i32, (ty / cell) as i32, seed ^ salt))
}

#[inline]
fn seed_unit(seed: u32, salt: u32) -> f32 {
    hash_unit(hash_u32(seed ^ salt))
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

/// Samples a deterministic 16x16 procedural texel. `u` and `v` are clamped to
/// `[0, 1]`; on side faces `v = 1` is the top edge of the block.
pub fn sample(block: u8, face: FaceInfo, u: f32, v: f32, bx: i32, by: i32, bz: i32) -> Texel {
    let (tx, ty) = quantize_uv(face, u, v);
    if let Some(texel) = TEXTURE_PACK
        .get()
        .and_then(|pack| pack.sample(block, face, tx, ty))
    {
        return texel;
    }
    let seed = block_seed(block, face, bx, by, bz);

    match block {
        AIR => Texel {
            color: Vec3::ZERO,
            alpha: 0.0,
        },
        GRASS => {
            if face.axis == 1 {
                if face.neg {
                    let dirt_seed = block_seed(DIRT, face, bx, by, bz);
                    return opaque(dirt_pixel(tx, ty, dirt_seed));
                }
                return opaque(grass_top_pixel(tx, ty, seed));
            }
            let height = grass_fringe_height(tx, seed);
            if ty < height {
                opaque(grass_side_pixel(tx, ty, height, seed))
            } else {
                let dirt_seed = block_seed(DIRT, face, bx, by, bz);
                opaque(dirt_pixel(tx, ty, dirt_seed))
            }
        }
        DIRT => opaque(dirt_pixel(tx, ty, seed)),
        STONE => opaque(stone_pixel(tx, ty, seed)),
        COBBLE => opaque(cobble_pixel(tx, ty, seed).0),
        SAND => opaque(sand_pixel(tx, ty, seed)),
        LOG => {
            if face.axis == 1 {
                opaque(log_cross_pixel(tx, ty, seed))
            } else {
                opaque(log_side_pixel(tx, ty, seed))
            }
        }
        LEAVES => leaf_pixel(false, tx, ty, seed),
        PINE_LEAVES => leaf_pixel(true, tx, ty, seed),
        PLANKS => opaque(planks_pixel(tx, ty, seed)),
        BRICK => opaque(brick_pixel(tx, ty, seed)),
        GLASS => glass_pixel(tx, ty, seed),
        WHITE_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &WHITE_STAINED_GLASS_PAL),
        ORANGE_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &ORANGE_STAINED_GLASS_PAL),
        MAGENTA_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &MAGENTA_STAINED_GLASS_PAL),
        LIGHT_BLUE_STAINED_GLASS => {
            stained_glass_pixel(tx, ty, seed, &LIGHT_BLUE_STAINED_GLASS_PAL)
        }
        YELLOW_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &YELLOW_STAINED_GLASS_PAL),
        LIME_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &LIME_STAINED_GLASS_PAL),
        PINK_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &PINK_STAINED_GLASS_PAL),
        GRAY_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &GRAY_STAINED_GLASS_PAL),
        LIGHT_GRAY_STAINED_GLASS => {
            stained_glass_pixel(tx, ty, seed, &LIGHT_GRAY_STAINED_GLASS_PAL)
        }
        CYAN_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &CYAN_STAINED_GLASS_PAL),
        PURPLE_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &PURPLE_STAINED_GLASS_PAL),
        BLUE_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &BLUE_STAINED_GLASS_PAL),
        BROWN_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &BROWN_STAINED_GLASS_PAL),
        GREEN_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &GREEN_STAINED_GLASS_PAL),
        RED_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &RED_STAINED_GLASS_PAL),
        BLACK_STAINED_GLASS => stained_glass_pixel(tx, ty, seed, &BLACK_STAINED_GLASS_PAL),
        SNOW => opaque(snow_pixel(tx, ty, seed)),
        GLOWSTONE => opaque(glowstone_pixel(tx, ty, seed)),
        WATER => water_pixel(tx, ty, seed),
        STONE_BRICKS => opaque(stone_bricks_pixel(tx, ty, seed)),
        MOSSY_COBBLE => opaque(mossy_cobble_pixel(tx, ty, seed)),
        OBSIDIAN => opaque(obsidian_pixel(tx, ty, seed)),
        ICE => ice_pixel(tx, ty, seed),
        SEA_LANTERN => opaque(sea_lantern_pixel(tx, ty, seed)),
        BEDROCK => opaque(bedrock_pixel(tx, ty, seed)),
        CACTUS => {
            if face.axis == 1 {
                opaque(cactus_top_pixel(tx, ty, seed))
            } else {
                opaque(cactus_side_pixel(tx, ty, seed))
            }
        }
        PODZOL => podzol_pixel(face, tx, ty, seed, bx, by, bz),
        RED_SAND => opaque(speckled_pixel(tx, ty, seed, &RED_SAND_PAL, 2, 0x2311)),
        GRAVEL => opaque(remap4(cobble_pixel(tx, ty, seed).0, &GRAVEL_PAL)),
        CLAY => opaque(speckled_pixel(tx, ty, seed, &CLAY_PAL, 4, 0x2511)),
        SPRUCE_LOG => remap_log(face, tx, ty, seed, &SPRUCE_BARK_PAL, &SPRUCE_WOOD_PAL),
        BIRCH_LOG => remap_log(face, tx, ty, seed, &BIRCH_BARK_PAL, &BIRCH_WOOD_PAL),
        BIRCH_LEAVES => birch_leaves_pixel(tx, ty, seed),
        MOSS_BLOCK => opaque(speckled_pixel(tx, ty, seed, &MOSS_BLOCK_PAL, 2, 0x2911)),
        PUMPKIN => opaque(pumpkin_pixel(face, tx, ty, seed)),
        COAL_ORE => opaque(ore_pixel(tx, ty, seed, &COAL_ORE_PAL, 0x3101)),
        IRON_ORE => opaque(ore_pixel(tx, ty, seed, &IRON_ORE_PAL, 0x3201)),
        GOLD_ORE => opaque(ore_pixel(tx, ty, seed, &GOLD_ORE_PAL, 0x3301)),
        DIAMOND_ORE => opaque(ore_pixel(tx, ty, seed, &DIAMOND_ORE_PAL, 0x3401)),
        EMERALD_ORE => opaque(ore_pixel(tx, ty, seed, &EMERALD_ORE_PAL, 0x3501)),
        LAPIS_ORE => opaque(ore_pixel(tx, ty, seed, &LAPIS_ORE_PAL, 0x3601)),
        COAL_BLOCK => opaque(mineral_block_pixel(tx, ty, seed, &COAL_BLOCK_PAL)),
        IRON_BLOCK => opaque(mineral_block_pixel(tx, ty, seed, &IRON_BLOCK_PAL)),
        GOLD_BLOCK => opaque(mineral_block_pixel(tx, ty, seed, &GOLD_BLOCK_PAL)),
        DIAMOND_BLOCK => opaque(mineral_block_pixel(tx, ty, seed, &DIAMOND_BLOCK_PAL)),
        EMERALD_BLOCK => opaque(mineral_block_pixel(tx, ty, seed, &EMERALD_BLOCK_PAL)),
        LAPIS_BLOCK => opaque(mineral_block_pixel(tx, ty, seed, &LAPIS_BLOCK_PAL)),
        SPRUCE_PLANKS => opaque(planks_variant_pixel(tx, ty, seed, &SPRUCE_PLANKS_PAL)),
        BIRCH_PLANKS => opaque(planks_variant_pixel(tx, ty, seed, &BIRCH_PLANKS_PAL)),
        MOSSY_STONE_BRICKS => opaque(stone_bricks_variant(tx, ty, seed, true, false)),
        CRACKED_STONE_BRICKS => opaque(stone_bricks_variant(tx, ty, seed, false, true)),
        CHISELED_STONE_BRICKS => opaque(stone_bricks_variant(tx, ty, seed, false, false)),
        SANDSTONE => opaque(sandstone_pixel(tx, ty, seed, &SANDSTONE_PAL)),
        RED_SANDSTONE => opaque(sandstone_pixel(tx, ty, seed, &RED_SANDSTONE_PAL)),
        TERRACOTTA => opaque(speckled_pixel(tx, ty, seed, &TERRACOTTA_PAL, 4, 0x5011)),
        BOOKSHELF => opaque(bookshelf_pixel(face, tx, ty, seed)),
        CRAFTING_TABLE => opaque(crafting_table_pixel(face, tx, ty, seed)),
        FURNACE => opaque(furnace_pixel(face, tx, ty, seed)),
        WHITE_WOOL => opaque(wool_pixel(tx, ty, seed, &WHITE_WOOL_PAL)),
        ORANGE_WOOL => opaque(wool_pixel(tx, ty, seed, &ORANGE_WOOL_PAL)),
        MAGENTA_WOOL => opaque(wool_pixel(tx, ty, seed, &MAGENTA_WOOL_PAL)),
        LIGHT_BLUE_WOOL => opaque(wool_pixel(tx, ty, seed, &LIGHT_BLUE_WOOL_PAL)),
        YELLOW_WOOL => opaque(wool_pixel(tx, ty, seed, &YELLOW_WOOL_PAL)),
        LIME_WOOL => opaque(wool_pixel(tx, ty, seed, &LIME_WOOL_PAL)),
        PINK_WOOL => opaque(wool_pixel(tx, ty, seed, &PINK_WOOL_PAL)),
        GRAY_WOOL => opaque(wool_pixel(tx, ty, seed, &GRAY_WOOL_PAL)),
        LIGHT_GRAY_WOOL => opaque(wool_pixel(tx, ty, seed, &LIGHT_GRAY_WOOL_PAL)),
        CYAN_WOOL => opaque(wool_pixel(tx, ty, seed, &CYAN_WOOL_PAL)),
        PURPLE_WOOL => opaque(wool_pixel(tx, ty, seed, &PURPLE_WOOL_PAL)),
        RED_WOOL => opaque(wool_pixel(tx, ty, seed, &RED_WOOL_PAL)),
        BROWN_WOOL => opaque(wool_pixel(tx, ty, seed, &BROWN_WOOL_PAL)),
        GREEN_WOOL => opaque(wool_pixel(tx, ty, seed, &GREEN_WOOL_PAL)),
        BLUE_WOOL => opaque(wool_pixel(tx, ty, seed, &BLUE_WOOL_PAL)),
        BLACK_WOOL => opaque(wool_pixel(tx, ty, seed, &BLACK_WOOL_PAL)),
        JUNGLE_LOG => accented_log(face, tx, ty, seed, &JUNGLE_BARK_PAL, &JUNGLE_WOOD_PAL),
        JUNGLE_LEAVES => jungle_leaves_pixel(tx, ty, seed),
        ACACIA_LOG => accented_log(face, tx, ty, seed, &ACACIA_BARK_PAL, &ACACIA_WOOD_PAL),
        ACACIA_LEAVES => acacia_leaves_pixel(tx, ty, seed),
        DARK_OAK_LOG => accented_log(face, tx, ty, seed, &DARK_OAK_BARK_PAL, &DARK_OAK_WOOD_PAL),
        DARK_OAK_LEAVES => dark_oak_leaves_pixel(tx, ty, seed),
        SHORT_GRASS => short_grass_pixel(tx, ty, seed),
        FERN => fern_pixel(tx, ty, seed),
        POPPY => flower_pixel(FlowerKind::Poppy, tx, ty, seed),
        DANDELION => flower_pixel(FlowerKind::Dandelion, tx, ty, seed),
        CORNFLOWER => flower_pixel(FlowerKind::Cornflower, tx, ty, seed),
        OXEYE_DAISY => flower_pixel(FlowerKind::Daisy, tx, ty, seed),
        RED_MUSHROOM => mushroom_pixel(true, tx, ty, seed),
        BROWN_MUSHROOM => mushroom_pixel(false, tx, ty, seed),
        DEAD_BUSH => dead_bush_pixel(tx, ty, seed),
        EXPANSION_START..=LAST_BLOCK_ID => materials::sample_material(block, face, tx, ty, seed),
        _ => opaque(Vec3::new(1.0, 0.0, 1.0)),
    }
}

/// Representative sRGB color for inventory use, particles and UI accents.
#[allow(dead_code)]
pub fn average_color(block: u8) -> Vec3 {
    if block != AIR && block < COUNT && pack_has_block(block) {
        return preview_mean(block);
    }
    match block {
        AIR => Vec3::ZERO,
        GRASS => hex(0x7f7142),
        DIRT => hex(0x835f42),
        STONE => hex(0x828282),
        COBBLE => hex(0x6d6d6d),
        SAND => hex(0xdcd09b),
        LOG => hex(0x644c30),
        LEAVES => hex(0x589c37),
        PINE_LEAVES => hex(0x3d7d5b),
        PLANKS => hex(0x977144),
        BRICK => hex(0x9a6658),
        GLASS => hex(0xc4e5ea),
        SNOW => hex(0xeaf2f8),
        GLOWSTONE => hex(0xdeb55f),
        WATER => hex(0x408cc9),
        STONE_BRICKS => hex(0x6d7272),
        MOSSY_COBBLE => hex(0x636f57),
        OBSIDIAN => hex(0x1c1728),
        ICE => hex(0x7ab3d4),
        SEA_LANTERN => hex(0x92d3d2),
        BEDROCK => hex(0x3a3a3a),
        CACTUS => hex(0x4f853e),
        _ if block < COUNT => preview_mean(block),
        _ => Vec3::new(1.0, 0.0, 1.0),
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
    match block {
        GRASS => [hex(0x79b84a), hex(0x6aa63f), hex(0x866043), hex(0x6a4932)],
        DIRT => [hex(0x92704a), hex(0x9d7850), hex(0x79553a), hex(0x6a4932)],
        STONE => [hex(0x999999), hex(0x8b8b8b), hex(0x7f7f7f), hex(0x747474)],
        COBBLE => [hex(0xa0a0a0), hex(0x8c8c8c), hex(0x707070), hex(0x4c4c4c)],
        SAND => [hex(0xe3d7a5), hex(0xede2b5), hex(0xdbcf9a), hex(0xd4c68c)],
        LOG => [hex(0x6b5234), hex(0x7f6340), hex(0xb58e58), hex(0x8a673d)],
        LEAVES => [hex(0x70b447), hex(0x5da33a), hex(0x4d902f), hex(0x3e7b27)],
        PINE_LEAVES => [hex(0x4d8c68), hex(0x3e7e5c), hex(0x2f6d4e), hex(0x245740)],
        PLANKS => [hex(0xc09862), hex(0xb28a55), hex(0xa47a48), hex(0x6b4d2f)],
        BRICK => [hex(0xa85846), hex(0x9a4b3c), hex(0xc1b7a6), hex(0x8d4235)],
        GLASS => [hex(0xebf9f9), hex(0xf3fcfc), hex(0xb6dde4), hex(0x88c2cf)],
        SNOW => [hex(0xf3f8fb), hex(0xffffff), hex(0xe5eff5), hex(0xd7e5ef)],
        GLOWSTONE => [hex(0xfff0a6), hex(0xf7d36e), hex(0xcf9739), hex(0xa56c2d)],
        WATER => [hex(0x69b8e9), hex(0x4fa5df), hex(0x3f8fd0), hex(0x2f77b8)],
        STONE_BRICKS => [hex(0x979b9b), hex(0x8a8e8e), hex(0x565b5c), hex(0x757a7a)],
        MOSSY_COBBLE => [hex(0x759647), hex(0x8c8c8c), hex(0x5f7e3b), hex(0x4c4c4c)],
        OBSIDIAN => [hex(0x49386a), hex(0x2f2444), hex(0x211a30), hex(0x16131f)],
        ICE => [hex(0xf4fdff), hex(0xa9d9f3), hex(0x8fc8ea), hex(0x6eabcf)],
        SEA_LANTERN => [hex(0xf0fffb), hex(0xc4f2ec), hex(0x9fe1dd), hex(0x509ba4)],
        BEDROCK => [hex(0x6b6b6b), hex(0x555555), hex(0x3d3d3d), hex(0x212121)],
        CACTUS => [hex(0x66a14b), hex(0x508f3d), hex(0x2f6628), hex(0xe8e1a9)],
        AIR => [Vec3::ZERO; 4],
        _ if block < COUNT => sampled_icon_pixels(block),
        _ => [Vec3::new(1.0, 0.0, 1.0); 4],
    }
}

// Distant surfaces share a representative texture per material and face.
// Each 4x4 cell stores the mean of 16 source texels, weighted by coverage.
struct MipTile {
    cells: [Texel; 16],
    mean: Texel,
}

impl MipTile {
    fn build(block: u8, face: FaceInfo) -> Self {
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
                    0,
                    0,
                    0,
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
    static CACHE: [OnceLock<MipTile>; COUNT as usize * 6] =
        [const { OnceLock::new() }; COUNT as usize * 6];
    let (u, v) = uv;
    let fine = || sample(block, face, u, v, pos.0, pos.1, pos.2);
    if footprint <= 1.0 {
        return fine();
    }
    let idx = block as usize * 6 + face.axis as usize * 2 + face.neg as usize;
    let tile = CACHE[idx].get_or_init(|| MipTile::build(block, face));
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
