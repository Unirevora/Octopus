//! Ground cover is a stand of plants, not a fixed grid of individual dots.
//! Cover grows in broad drifts with small breaks, then soil, drainage and
//! the actual blocks below/above the plant take precedence over density.
use crate::block::*;
use crate::math::{hash2_i, hash_u32, hash_unit, smoothstep};

use super::super::biome::*;
use super::super::column::{index, Column, KIND_SAND, KIND_SNOW, KIND_STONE};
use super::super::terrain::NoiseSet;
use super::super::{SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z};
use super::{column_biome, is_tree_block};

const FIELD_STEP: usize = 8;
const FIELD_COLS: usize = WORLD_X.div_ceil(FIELD_STEP) + 1;

struct MeadowField {
    weights: Vec<f32>,
}

impl MeadowField {
    fn new(noises: &NoiseSet) -> Self {
        let mut weights = Vec::with_capacity(FIELD_COLS * (WORLD_Z.div_ceil(FIELD_STEP) + 1));
        for z in (0..=WORLD_Z.next_multiple_of(FIELD_STEP)).step_by(FIELD_STEP) {
            for x in (0..=WORLD_X.next_multiple_of(FIELD_STEP)).step_by(FIELD_STEP) {
                let (x, z) = (x as f32, z as f32);
                let drift = noises.forest.noise2(x * 0.021 + 31.1, z * 0.021 - 17.7);
                let breaks = noises.forest.noise2(x * 0.057 - 5.4, z * 0.057 + 24.8);
                weights.push(0.50 + 0.46 * drift + 0.15 * breaks);
            }
        }
        Self { weights }
    }

    #[inline]
    fn at(&self, x: usize, z: usize) -> f32 {
        let left = x / FIELD_STEP;
        let near = z / FIELD_STEP;
        let fx = (x % FIELD_STEP) as f32 / FIELD_STEP as f32;
        let fz = (z % FIELD_STEP) as f32 / FIELD_STEP as f32;
        let at = left + near * FIELD_COLS;
        let lerp = |a: f32, b: f32, t| a + (b - a) * t;
        lerp(
            lerp(self.weights[at], self.weights[at + 1], fx),
            lerp(
                self.weights[at + FIELD_COLS],
                self.weights[at + FIELD_COLS + 1],
                fx,
            ),
            fz,
        )
    }
}

pub(in crate::world) fn plant_ground_cover(
    blocks: &mut [u8],
    cols: &[Column],
    noises: &NoiseSet,
    seed32: u32,
) {
    let field = MeadowField::new(noises);
    // Leave a small border so slope, bank and canopy checks use in-bounds neighbours.
    for z in 2..WORLD_Z - 2 {
        for x in 2..WORLD_X - 2 {
            let at = z * WORLD_X + x;
            let col = &cols[at];
            let y = col.height;
            if y <= SEA_LEVEL
                || y >= WORLD_Y as i32 - 2
                || col.water_level > y
                || matches!(col.kind, KIND_SNOW | KIND_STONE)
            {
                continue;
            }
            let biome = column_biome(col);
            if matches!(
                biome,
                BIOME_BEACH | BIOME_OCEAN | BIOME_FROZEN_OCEAN | BIOME_SNOWLANDS
            ) {
                continue;
            }

            // Later features may have occupied the surface, or cave carving
            // may have removed it. Metadata alone doesn't prove a root exists.
            let base = index(x, y as usize, z);
            let above = base + WORLD_X * WORLD_Z;
            let soil = blocks[base];
            if blocks[above] != AIR {
                continue;
            }
            let hash = hash2_i(x as i32, z as i32, seed32 ^ 0xd48a_7e55);
            let roll = hash_unit(hash);
            if col.kind == KIND_SAND {
                if matches!(biome, BIOME_DESERT | BIOME_SAVANNA)
                    && matches!(soil, SAND | RED_SAND)
                    && roll < 0.009
                {
                    blocks[above] = DEAD_BUSH;
                }
                continue;
            }

            let adj = [at - 1, at + 1, at - WORLD_X, at + WORLD_X].map(|i| &cols[i]);
            let step = adj.iter().map(|n| (y - n.height).abs()).max().unwrap_or(0);
            let footing = match step {
                0 | 1 => 1.0,
                2 => 0.66,
                3 => 0.28,
                _ => continue,
            };
            let damp_bank = if y < 66 && col.river > 0.20 {
                let runs_beside_water = adj.iter().any(|n| n.water_level > n.height);
                (smoothstep(0.19, 0.44, col.river) * 0.7
                    + if runs_beside_water { 0.30 } else { 0.0 })
                    * footing
            } else {
                0.0
            };
            let rooting = match soil {
                GRASS | DIRT | MOSS_BLOCK => 1.0,
                PODZOL => 0.84,
                MUD | PACKED_MUD | CLAY if damp_bank > 0.25 => 0.83,
                _ => continue,
            };

            let peak_density = match biome {
                BIOME_MEADOWS => 0.87,
                BIOME_FOREST => 0.71,
                BIOME_JUNGLE | BIOME_SWAMP => 0.79,
                BIOME_TAIGA => 0.48,
                BIOME_SAVANNA => 0.29,
                BIOME_HIGHLANDS => 0.15,
                BIOME_RIVER if damp_bank > 0.0 => 0.62,
                _ => continue,
            };
            // The low side of this smooth transition has genuine clearings.
            // A local river boost draws runs of ferns and grass on land, not in water.
            let patch = smoothstep(0.40, 0.69, field.at(x, z) + 0.080 * damp_bank);
            let humidity = smoothstep(-0.30, 0.37, col.humid);
            let density = peak_density * patch * (0.78 + 0.22 * humidity) * rooting * footing;
            if roll >= density {
                continue;
            }
            let y = y as usize;
            let shaded = canopy_above(blocks, x, y, z);
            if shaded && roll >= density * 0.41 {
                continue;
            }
            blocks[above] = choose_plant(
                biome,
                shaded,
                damp_bank,
                hash_unit(hash_u32(hash ^ 0xe953_0ab7)),
                hash2_i((x / 13) as i32, (z / 13) as i32, seed32 ^ 0xfa40_00fe),
            );
        }
    }
}

fn canopy_above(blocks: &[u8], x: usize, y: usize, z: usize) -> bool {
    (y + 3..=(y + 14).min(WORLD_Y - 1)).any(|height| is_tree_block(blocks[index(x, height, z)]))
}

fn choose_plant(biome: u8, shaded: bool, damp_bank: f32, roll: f32, bloom: u32) -> u8 {
    if shaded && roll > 0.91 {
        return if roll > 0.967 {
            RED_MUSHROOM
        } else {
            BROWN_MUSHROOM
        };
    }
    let fern_chance = if shaded {
        0.57 + damp_bank * 0.12
    } else {
        match biome {
            BIOME_JUNGLE | BIOME_SWAMP => 0.36 + damp_bank * 0.22,
            BIOME_TAIGA => 0.44,
            BIOME_FOREST => 0.19 + damp_bank * 0.22,
            _ => 0.065 + damp_bank * 0.22,
        }
    };
    if roll < fern_chance {
        return FERN;
    }
    // Nearby flowers agree on a species instead of speckling the whole field
    // red, yellow, white and blue at once.
    if !shaded && roll > if biome == BIOME_MEADOWS { 0.90 } else { 0.96 } {
        return [POPPY, DANDELION, CORNFLOWER, OXEYE_DAISY][(bloom & 3) as usize];
    }
    SHORT_GRASS
}
