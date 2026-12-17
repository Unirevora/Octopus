use crate::block::*;
use crate::math::{hash3_i, hash_unit};

use super::biome::*;
use super::rivers::RIVER_CHANNEL;
use super::terrain::{NoiseSet, TerrainSample};
use super::{SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z, Y_STRIDE_SHIFT, Z_STRIDE_SHIFT};

pub(super) const KIND_GRASS: u8 = 0;
pub(super) const KIND_SNOW: u8 = 1;
pub(super) const KIND_SAND: u8 = 2;
pub(super) const KIND_STONE: u8 = 3;

#[derive(Clone, Copy)]
pub(super) struct Column {
    pub(super) height: i32,
    pub(super) kind: u8,
    pub(super) temp: f32,
    pub(super) humid: f32,
    pub(super) river: f32,
    pub(super) water_level: i32,
    pub(super) surface: u8,
}

#[inline]
pub(super) fn is_cold(temp: f32, height: f32) -> bool {
    temp < -0.38 || height >= 72.0 + temp * 18.0
}

#[inline]
pub(super) fn is_freezing(temp: f32, height: f32) -> bool {
    temp < -0.28 || height >= 76.0 + temp * 16.0
}

#[inline]
pub(super) fn is_dry(temp: f32, humid: f32, height: f32) -> bool {
    temp > 0.12 && humid < -0.08 && height < 68.0
}

pub(super) fn climate_biome(
    height: f32,
    temp: f32,
    humid: f32,
    river: f32,
    cold: bool,
    dry: bool,
) -> u8 {
    if river > 0.55 {
        return BIOME_RIVER;
    }
    if height < SEA_LEVEL as f32 {
        return BIOME_OCEAN;
    }
    if height <= (SEA_LEVEL + 2) as f32 {
        if dry {
            return BIOME_DESERT;
        }
        if !cold && temp > -0.05 && temp < 0.22 && humid > 0.16 {
            return BIOME_SWAMP;
        }
        return if cold { BIOME_SNOWLANDS } else { BIOME_BEACH };
    }
    if height >= 72.0 {
        return BIOME_HIGHLANDS;
    }
    if cold {
        return BIOME_SNOWLANDS;
    }
    if temp < -0.17 {
        return BIOME_TAIGA;
    }
    if temp > 0.18 && humid < -0.04 {
        return BIOME_DESERT;
    }
    if temp > 0.08 && humid < 0.05 {
        return BIOME_SAVANNA;
    }
    if temp > 0.14 && humid >= 0.09 && height < 56.0 {
        return BIOME_JUNGLE;
    }
    if temp > -0.02 && temp < 0.26 && humid > 0.12 && height < 44.0 {
        return BIOME_SWAMP;
    }
    if humid > 0.06 {
        BIOME_FOREST
    } else {
        BIOME_MEADOWS
    }
}

pub(super) fn ore_veins(seed32: u32, x: usize, y: i32, z: usize) -> [f32; 6] {
    let cube_x = (x / 2) as i32;
    let cube_y = y / 2;
    let cube_z = (z / 2) as i32;
    let mut veins = [1.0f32; 6];
    for (slot, salt) in [
        0x00d1_a4d0u32,
        0x00e3_e3a1,
        0x001a_9152,
        0x0090_1d60,
        0x0012_04fe,
        0x00c0_a100,
    ]
    .into_iter()
    .enumerate()
    {
        veins[slot] = hash_unit(hash3_i(cube_x, cube_y, cube_z, seed32 ^ salt));
    }
    veins
}

pub(super) fn ore_at(veins: &[f32; 6], y: i32, depth: i32) -> Option<u8> {
    if y < 2 || depth <= 4 {
        return None;
    }
    if y < 12 && depth > 10 && veins[0] < 0.012 {
        Some(DIAMOND_ORE)
    } else if y < 20 && depth > 8 && veins[1] < 0.008 {
        Some(EMERALD_ORE)
    } else if (7..30).contains(&y) && depth > 7 && veins[2] < 0.014 {
        Some(LAPIS_ORE)
    } else if y < 28 && depth > 8 && veins[3] < 0.018 {
        Some(GOLD_ORE)
    } else if y < 46 && depth > 6 && veins[4] < 0.026 {
        Some(IRON_ORE)
    } else if depth > 5 && veins[5] < 0.035 {
        Some(COAL_ORE)
    } else {
        None
    }
}

#[inline]
pub(super) fn index(x: usize, y: usize, z: usize) -> usize {
    x + WORLD_X * (z + WORLD_Z * y)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn classify_column(
    noises: &NoiseSet,
    x: usize,
    z: usize,
    raw_height: i32,
    sample: TerrainSample,
    river: f32,
    water_level: i32,
    heights: &[i32],
) -> Column {
    let height = raw_height.clamp(4, WORLD_Y as i32 - 26);
    let mut max_drop = 0;
    for (ox, oz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
        let nx = x as i32 + ox;
        let nz = z as i32 + oz;
        if nx >= 0 && nx < WORLD_X as i32 && nz >= 0 && nz < WORLD_Z as i32 {
            max_drop = max_drop.max((height - heights[nz as usize * WORLD_X + nx as usize]).abs());
        }
    }
    let steep = max_drop >= 4;
    let cold = is_cold(sample.temp, height as f32);
    let dry = is_dry(sample.temp, sample.humid, height as f32);
    let biome = climate_biome(height as f32, sample.temp, sample.humid, river, cold, dry);
    let patch = noises
        .strata
        .noise2(x as f32 * 0.031 + 4.2, z as f32 * 0.031 - 7.7);
    let river_channel = river >= RIVER_CHANNEL && water_level > height;
    let alluvial = river > 0.24 && river < RIVER_CHANNEL && height <= SEA_LEVEL + 7;
    let (kind, surface) = if river_channel {
        if cold || height >= 58 {
            (KIND_STONE, STONE)
        } else if patch > 0.12 {
            (KIND_SAND, GRAVEL)
        } else {
            (KIND_SAND, SAND)
        }
    } else if height <= SEA_LEVEL + 2 {
        if cold {
            (KIND_SNOW, SNOW)
        } else {
            let red = dry && sample.temp > 0.20 && patch > 0.08;
            (KIND_SAND, if red { RED_SAND } else { SAND })
        }
    } else if cold {
        if height < 64 && steep {
            (KIND_STONE, STONE)
        } else {
            (KIND_SNOW, SNOW)
        }
    } else if biome == BIOME_DESERT || dry {
        if steep && height >= 36 {
            (KIND_STONE, STONE)
        } else {
            let red = sample.temp > 0.14 && patch > -0.12;
            let caprock = height >= 34 && sample.humid < -0.30 && patch < -0.16;
            (
                KIND_SAND,
                if caprock {
                    TERRACOTTA
                } else if red {
                    RED_SAND
                } else {
                    SAND
                },
            )
        }
    } else if steep && height >= 31 {
        (KIND_STONE, STONE)
    } else {
        let surface = if alluvial {
            if patch > 0.04 {
                CLAY
            } else {
                GRAVEL
            }
        } else if matches!(biome, BIOME_SWAMP | BIOME_JUNGLE) && patch > -0.04 {
            MOSS_BLOCK
        } else if biome == BIOME_TAIGA || (sample.temp < -0.08 && sample.humid > -0.04) {
            PODZOL
        } else {
            GRASS
        };
        (KIND_GRASS, surface)
    };
    Column {
        height,
        kind,
        temp: sample.temp,
        humid: sample.humid,
        river,
        water_level,
        surface,
    }
}

#[inline]
pub(super) fn layered_block(y: i32, red: bool, seed32: u32) -> u8 {
    match ((y / 2) as u32).wrapping_add(seed32) % 4 {
        0 | 2 => TERRACOTTA,
        _ => {
            if red {
                RED_SANDSTONE
            } else {
                SANDSTONE
            }
        }
    }
}

pub(super) fn fill_column(
    blocks: *mut u8,
    noises: &NoiseSet,
    seed32: u32,
    x: usize,
    z: usize,
    col: &Column,
) {
    let height = col.height;
    let dry = is_dry(col.temp, col.humid, height as f32);
    let red = col.surface == RED_SAND;
    let layered = dry && height > SEA_LEVEL + 2;
    let shore_patch = shore_patch(noises, x, z, height);
    let base = x | (z << Z_STRIDE_SHIFT);
    let put = |y: usize, id: u8| unsafe {
        *blocks.add(base | (y << Y_STRIDE_SHIFT)) = id;
    };
    let mut vein_y = i32::MIN;
    let mut veins = [1.0f32; 6];
    let spec = ColumnLayerSpec {
        seed32,
        x,
        z,
        layered,
        red,
        shore_patch,
    };
    for y in 0..=height {
        let depth = height - y;
        let mut id = column_material(col, y, height, depth, &spec);
        if id == STONE && depth > 4 {
            if y / 2 != vein_y {
                vein_y = y / 2;
                veins = ore_veins(seed32, x, y, z);
            }
            if let Some(ore) = ore_at(&veins, y, depth) {
                id = ore;
            }
        }
        put(y as usize, id);
    }

    let water_level = if height < SEA_LEVEL {
        SEA_LEVEL
    } else {
        col.water_level
    };
    if water_level > height {
        for y in (height + 1)..=water_level {
            put(y as usize, WATER);
        }
        if is_freezing(col.temp, height as f32) {
            put(water_level as usize, ICE);
        }
    }

    if height > SEA_LEVEL + 2 {
        carve_column_caves(noises, x, z, height, &put);
    }
}

fn shore_patch(noises: &NoiseSet, x: usize, z: usize, height: i32) -> u8 {
    if height <= SEA_LEVEL + 2 {
        let sediment = noises
            .strata
            .noise2(x as f32 * 0.075 + 1.3, z as f32 * 0.075 - 9.2)
            + noises
                .warp
                .noise2(x as f32 * 0.030 - 4.1, z as f32 * 0.030 + 2.7)
                * 0.4;
        if sediment > 0.20 {
            CLAY
        } else if sediment < -0.12 {
            GRAVEL
        } else {
            SAND
        }
    } else {
        SAND
    }
}

#[derive(Clone, Copy)]
struct ColumnLayerSpec {
    seed32: u32,
    x: usize,
    z: usize,
    layered: bool,
    red: bool,
    shore_patch: u8,
}

fn column_material(col: &Column, y: i32, height: i32, depth: i32, spec: &ColumnLayerSpec) -> u8 {
    let ColumnLayerSpec {
        seed32,
        x,
        z,
        layered,
        red,
        shore_patch,
    } = *spec;
    let mut id = if y == 0
        || (y == 1 && hash_unit(hash3_i(x as i32, y, z as i32, seed32 ^ 0x51a7)) < 0.45)
    {
        BEDROCK
    } else {
        let strata = if layered && depth > 2 && depth <= 12 {
            Some(layered_block(y, red, seed32))
        } else {
            None
        };
        match col.kind {
            KIND_GRASS => {
                if depth == 0 {
                    col.surface
                } else if depth <= 3 {
                    DIRT
                } else {
                    STONE
                }
            }
            KIND_SNOW => {
                if depth <= 2 {
                    SNOW
                } else if depth <= 4 && height < 56 {
                    DIRT
                } else {
                    STONE
                }
            }
            KIND_SAND => {
                if depth <= 2 {
                    col.surface
                } else if let Some(block) = strata {
                    block
                } else if !layered && depth <= 4 {
                    SAND
                } else {
                    STONE
                }
            }
            _ => {
                if depth == 0 {
                    col.surface
                } else if let Some(block) = strata {
                    block
                } else {
                    STONE
                }
            }
        }
    };
    if depth <= 3 && height <= SEA_LEVEL + 2 && id == SAND {
        id = shore_patch;
    }
    id
}

fn carve_column_caves(
    noises: &NoiseSet,
    x: usize,
    z: usize,
    height: i32,
    put: &impl Fn(usize, u8),
) {
    let wx = x as f32 + 0.5;
    let wz = z as f32 + 0.5;
    let cave_pair = |wy: f32| -> (f32, f32) {
        (
            noises.cave.noise3(wx * 0.034, wy * 0.052, wz * 0.034),
            noises
                .cave2
                .noise3(wx * 0.034 + 31.7, wy * 0.052 - 17.3, wz * 0.034 + 11.2),
        )
    };
    // Cave noise varies slowly vertically (period ~19 blocks); four-layer
    // samples with smooth interpolation keep the same cave systems at a
    // quarter of the 3D noise cost. Chambers reuse the same two fields.
    let mut base_y = 2i32;
    let mut low = cave_pair(base_y as f32 + 0.5);
    let mut high = cave_pair((base_y + 4) as f32 + 0.5);
    for y in 2..=(height - 6) {
        if y > base_y + 3 {
            base_y += 4;
            low = high;
            high = cave_pair((base_y + 4) as f32 + 0.5);
        }
        let t = (y - base_y) as f32 * 0.25;
        let t = t * t * (3.0 - 2.0 * t);
        let n1 = low.0 + (high.0 - low.0) * t;
        let n2 = low.1 + (high.1 - low.1) * t;
        let worm = n1.abs() < 0.095 && n2.abs() < 0.095;
        let chamber = !worm && y < height / 2 && n1 > 0.35 && n2 < -0.02;
        if worm || chamber {
            put(y as usize, AIR);
        }
    }
}
