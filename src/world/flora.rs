use crate::block::*;
use crate::math::{hash3_i, hash_unit};

use super::biome::*;
use super::column::{climate_biome, index, is_cold, is_dry, Column};
use super::{WORLD_X, WORLD_Y, WORLD_Z};

pub(super) fn is_tree_block(id: u8) -> bool {
    matches!(
        id,
        LEAVES
            | PINE_LEAVES
            | BIRCH_LEAVES
            | JUNGLE_LEAVES
            | ACACIA_LEAVES
            | DARK_OAK_LEAVES
            | LOG
            | SPRUCE_LOG
            | BIRCH_LOG
            | JUNGLE_LOG
            | ACACIA_LOG
            | DARK_OAK_LOG
    )
}

pub(super) fn column_biome(col: &Column) -> u8 {
    let height = col.height as f32;
    let cold = is_cold(col.temp, height);
    let dry = is_dry(col.temp, col.humid, height);
    climate_biome(height, col.temp, col.humid, col.river, cold, dry)
}

pub(super) fn select_plant(biome: u8, roll: f32) -> u8 {
    match biome {
        BIOME_MEADOWS => {
            if roll < 0.28 {
                SHORT_GRASS
            } else if roll < 0.44 {
                POPPY
            } else if roll < 0.59 {
                DANDELION
            } else if roll < 0.73 {
                CORNFLOWER
            } else if roll < 0.87 {
                OXEYE_DAISY
            } else if roll < 0.95 {
                SHORT_GRASS
            } else {
                FERN
            }
        }
        BIOME_FOREST => {
            if roll < 0.34 {
                SHORT_GRASS
            } else if roll < 0.52 {
                FERN
            } else if roll < 0.66 {
                POPPY
            } else if roll < 0.80 {
                OXEYE_DAISY
            } else if roll < 0.89 {
                BROWN_MUSHROOM
            } else if roll < 0.95 {
                RED_MUSHROOM
            } else {
                FERN
            }
        }
        BIOME_JUNGLE => {
            if roll < 0.46 {
                FERN
            } else if roll < 0.78 {
                SHORT_GRASS
            } else if roll < 0.90 {
                OXEYE_DAISY
            } else {
                RED_MUSHROOM
            }
        }
        BIOME_SWAMP => {
            if roll < 0.34 {
                FERN
            } else if roll < 0.52 {
                RED_MUSHROOM
            } else if roll < 0.68 {
                BROWN_MUSHROOM
            } else if roll < 0.94 {
                SHORT_GRASS
            } else {
                CORNFLOWER
            }
        }
        BIOME_TAIGA => {
            if roll < 0.46 {
                FERN
            } else if roll < 0.85 {
                SHORT_GRASS
            } else {
                BROWN_MUSHROOM
            }
        }
        BIOME_SAVANNA => {
            if roll < 0.60 {
                SHORT_GRASS
            } else if roll < 0.84 {
                DEAD_BUSH
            } else if roll < 0.93 {
                DANDELION
            } else {
                POPPY
            }
        }
        BIOME_DESERT => DEAD_BUSH,
        BIOME_HIGHLANDS => SHORT_GRASS,
        _ => AIR,
    }
}

pub(super) fn blocks_get(blocks: &[u8], x: i32, y: i32, z: i32) -> u8 {
    if x < 0 || z < 0 || y < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 || y >= WORLD_Y as i32
    {
        return AIR;
    }
    blocks[index(x as usize, y as usize, z as usize)]
}

pub(super) fn blocks_set_if_air(blocks: &mut [u8], x: i32, y: i32, z: i32, id: u8) {
    if x < 0 || z < 0 || y < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 || y >= WORLD_Y as i32
    {
        return;
    }
    let slot = &mut blocks[index(x as usize, y as usize, z as usize)];
    if *slot == AIR {
        *slot = id;
    }
}

pub(super) fn blocks_set(blocks: &mut [u8], x: i32, y: i32, z: i32, id: u8) {
    if x < 0 || z < 0 || y < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 || y >= WORLD_Y as i32
    {
        return;
    }
    blocks[index(x as usize, y as usize, z as usize)] = id;
}

pub(super) fn place_oak(blocks: &mut [u8], x: i32, base_y: i32, z: i32, height: i32) {
    place_broadleaf(blocks, x, base_y, z, height, LOG, LEAVES);
}

pub(super) fn place_birch(blocks: &mut [u8], x: i32, base_y: i32, z: i32, height: i32) {
    place_broadleaf(blocks, x, base_y, z, height, BIRCH_LOG, BIRCH_LEAVES);
}

pub(super) fn place_broadleaf(
    blocks: &mut [u8],
    x: i32,
    base_y: i32,
    z: i32,
    height: i32,
    log: u8,
    leaf: u8,
) {
    for y in 1..=height {
        if blocks_get(blocks, x, base_y + y, z) != AIR {
            return;
        }
    }
    for y in 1..=height {
        blocks_set(blocks, x, base_y + y, z, log);
    }
    let top = base_y + height;
    for dy in -2i32..=1 {
        let ly = top + dy;
        if ly < 1 || ly >= WORLD_Y as i32 - 1 {
            continue;
        }
        let radius: i32 = if dy <= -1 { 2 } else { 1 };
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let adx = dx.abs();
                let adz = dz.abs();
                if radius == 2 && adx == 2 && adz == 2 {
                    continue;
                }
                if dy == 1 && adx == 1 && adz == 1 {
                    continue;
                }
                if adx == 1 && adz == 1 {
                    let roll = hash_unit(hash3_i(x + dx, ly, z + dz, 0x1ea1)) % 1.0;
                    if roll < if radius == 2 { 0.22 } else { 0.34 } {
                        continue;
                    }
                }
                if dx == 0 && dz == 0 && ly <= top {
                    continue;
                }
                blocks_set_if_air(blocks, x + dx, ly, z + dz, leaf);
            }
        }
    }
}

pub(super) fn place_pine(blocks: &mut [u8], x: i32, base_y: i32, z: i32, height: i32) {
    for y in 1..=height {
        if blocks_get(blocks, x, base_y + y, z) != AIR {
            return;
        }
    }
    for y in 1..=height {
        blocks_set(blocks, x, base_y + y, z, SPRUCE_LOG);
    }
    let top = base_y + height;
    for k in 0..6 {
        let ly = top + 1 - k;
        if ly < 1 || ly >= WORLD_Y as i32 - 1 {
            continue;
        }
        let radius: i32 = match k {
            0 => 0,
            1 | 2 => 1,
            _ => 2,
        };
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let adx = dx.abs();
                let adz = dz.abs();
                if adx == 0 && adz == 0 && ly <= top {
                    continue;
                }
                if radius == 0 && (adx != 0 || adz != 0) {
                    continue;
                }
                if radius == 1 && adx == 1 && adz == 1 && (k == 1 || k % 2 == 0) {
                    continue;
                }
                if radius == 2 {
                    if adx == 2 && adz == 2 {
                        continue;
                    }
                    if ((adx == 2 && adz == 1) || (adx == 1 && adz == 2))
                        && hash_unit(hash3_i(x + dx, ly, z + dz, 0x91ae)) < 0.35
                    {
                        continue;
                    }
                }
                blocks_set_if_air(blocks, x + dx, ly, z + dz, PINE_LEAVES);
            }
        }
    }
}

pub(super) fn place_jungle(blocks: &mut [u8], x: i32, base_y: i32, z: i32, seed: u32) {
    let giant = seed & 1 == 0;
    let height = 8 + ((seed >> 4) % 5) as i32;
    if base_y + height + 3 >= WORLD_Y as i32 {
        return;
    }
    let trunk_offsets: &[(i32, i32)] = if giant {
        &[(0, 0), (1, 0), (0, 1), (1, 1)]
    } else {
        &[(0, 0)]
    };
    for &(ox, oz) in trunk_offsets {
        for y in 1..=height {
            if blocks_get(blocks, x + ox, base_y + y, z + oz) != AIR {
                return;
            }
        }
    }
    for &(ox, oz) in trunk_offsets {
        for y in 1..=height {
            blocks_set(blocks, x + ox, base_y + y, z + oz, JUNGLE_LOG);
        }
    }
    let top = base_y + height;
    if giant {
        for k in 0..6 {
            let ly = top + 1 - k;
            let radius = match k {
                0 => 1,
                1 => 2,
                2 | 3 => 3,
                _ => 2,
            };
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    let d2 = dx * dx + dz * dz;
                    if d2 > radius * radius + 1 {
                        continue;
                    }
                    if d2 > 3 && hash_unit(hash3_i(x + dx, ly, z + dz, seed ^ 0x4a91)) < 0.24 {
                        continue;
                    }
                    blocks_set_if_air(blocks, x + dx, ly, z + dz, JUNGLE_LEAVES);
                }
            }
        }
        // Two short sideways branches make the giant canopy less symmetric.
        let dir_x = if seed & 2 == 0 { 1 } else { -1 };
        let dir_z = if seed & 4 == 0 { 1 } else { -1 };
        for step in 2..=3 {
            blocks_set_if_air(
                blocks,
                x + dir_x * step,
                top - 3,
                z + dir_z * step,
                JUNGLE_LEAVES,
            );
        }
    } else {
        for k in 0..5 {
            let ly = top + 1 - k;
            let radius = match k {
                0 => 1,
                1 | 2 => 2,
                _ => 3,
            };
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    let d2 = dx * dx + dz * dz;
                    if d2 > radius * radius + 1 {
                        continue;
                    }
                    if d2 > 3 && hash_unit(hash3_i(x + dx, ly, z + dz, seed ^ 0x4a92)) < 0.28 {
                        continue;
                    }
                    blocks_set_if_air(blocks, x + dx, ly, z + dz, JUNGLE_LEAVES);
                }
            }
        }
    }
}

pub(super) fn place_acacia(blocks: &mut [u8], x: i32, base_y: i32, z: i32, seed: u32) {
    let height = 4 + ((seed >> 3) % 3) as i32;
    let lean_x = if seed & 0x10 == 0 { 1 } else { -1 };
    let lean_z = if seed & 0x20 == 0 { 1 } else { -1 };
    let diagonal = seed & 0x40 != 0;
    let trunk_pos = |y: i32| -> (i32, i32) {
        if y < height / 2 + 1 {
            (x, z)
        } else if diagonal {
            (x + lean_x, z + lean_z)
        } else if seed & 0x80 == 0 {
            (x + lean_x, z)
        } else {
            (x, z + lean_z)
        }
    };
    for y in 1..=height {
        let (tx, tz) = trunk_pos(y);
        if blocks_get(blocks, tx, base_y + y, tz) != AIR {
            return;
        }
    }
    for y in 1..=height {
        let (tx, tz) = trunk_pos(y);
        blocks_set(blocks, tx, base_y + y, tz, ACACIA_LOG);
    }
    let (cx, cz) = trunk_pos(height);
    let canopy_y = base_y + height;
    for dy in -1i32..=1 {
        let ly = canopy_y + dy;
        if ly < 1 || ly >= WORLD_Y as i32 - 1 {
            continue;
        }
        let radius: i32 = if dy == 0 { 3 } else { 2 };
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let adx = dx.abs();
                let adz = dz.abs();
                if adx + adz > radius + 1 {
                    continue;
                }
                if adx == radius && adz == radius {
                    continue;
                }
                if adx + adz > 2 && hash_unit(hash3_i(cx + dx, ly, cz + dz, seed ^ 0xacac)) < 0.26 {
                    continue;
                }
                blocks_set_if_air(blocks, cx + dx, ly, cz + dz, ACACIA_LEAVES);
            }
        }
    }
}

pub(super) fn place_dark_oak(blocks: &mut [u8], x: i32, base_y: i32, z: i32, seed: u32) {
    let height = 5 + ((seed >> 3) % 3) as i32;
    if base_y + height + 3 >= WORLD_Y as i32 {
        return;
    }
    for &(ox, oz) in &[(0, 0), (1, 0), (0, 1), (1, 1)] {
        for y in 1..=height {
            if blocks_get(blocks, x + ox, base_y + y, z + oz) != AIR {
                return;
            }
        }
    }
    for &(ox, oz) in &[(0, 0), (1, 0), (0, 1), (1, 1)] {
        for y in 1..=height {
            blocks_set(blocks, x + ox, base_y + y, z + oz, DARK_OAK_LOG);
        }
    }
    let top = base_y + height;
    for dy in -2i32..=1 {
        let ly = top + dy;
        let radius = if dy <= -1 { 3 } else { 2 };
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let d2 = dx * dx + dz * dz;
                if d2 > radius * radius + 1 {
                    continue;
                }
                if d2 > 3 && hash_unit(hash3_i(x + dx, ly, z + dz, seed ^ 0xda2c)) < 0.20 {
                    continue;
                }
                blocks_set_if_air(blocks, x + dx, ly, z + dz, DARK_OAK_LEAVES);
            }
        }
    }
}
