//! Scatter tree seeds stochastically into fertile districts. Young trees
//! compete for canopy space, leaving broad glades and irregular forest edges.
use super::{byte, cross_sections, rows, Site, AREA};
use crate::block::*;
use crate::math::{hash2_i, hash_u32, hash_unit, smoothstep, Perlin, Rng};
use crate::parallel::WorkerPool;
use crate::world::biome::*;
use crate::world::{WORLD_X, WORLD_Y, WORLD_Z};

pub(super) fn grow(map: &mut [u8], sites: &[Site], seed: u64, pool: &WorkerPool) {
    let mut rng = Rng::new(seed ^ 0x91cf_e458);
    let glades = Perlin::new(rng.next_u64());
    for _ in 0..213_000 {
        let x = 6 + rng.next_u32() as usize % (WORLD_X - 12);
        let z = 6 + rng.next_u32() as usize % (WORLD_Z - 12);
        let at = z * WORLD_X + x;
        let s = sites[at];
        if s.water > 0 || s.slope > 3 || s.y > 83 || map[at + s.y as usize * AREA] != s.soil {
            continue;
        }
        let lush = match s.region {
            BIOME_JUNGLE => 1.00,
            BIOME_FOREST | BIOME_TAIGA => 0.87,
            BIOME_BIRCH_FOREST => 0.75,
            BIOME_SWAMP | BIOME_MANGROVE => 0.62,
            BIOME_SAVANNA => 0.12,
            BIOME_SNOWLANDS => 0.085,
            BIOME_MEADOWS => 0.052,
            _ => continue,
        };
        if !matches!(s.soil as BlockId, GRASS | MUD | PODZOL | MOSS_BLOCK | SNOW) {
            continue;
        }
        let field = glades.fbm2(x as f32 * 0.016, z as f32 * 0.016, 3, 2.1, 0.56);
        if rng.next_f32() > lush * smoothstep(-0.28, 0.10, field) {
            continue;
        }
        let (wood, leaves, h, r) = match s.region {
            BIOME_JUNGLE => (JUNGLE_LOG, JUNGLE_LEAVES, 10, 4),
            BIOME_MANGROVE => (MANGROVE_LOG, JUNGLE_LEAVES, 5, 3),
            BIOME_SWAMP => (DARK_OAK_LOG, DARK_OAK_LEAVES, 5, 3),
            BIOME_BIRCH_FOREST => (BIRCH_LOG, BIRCH_LEAVES, 7, 2),
            BIOME_SAVANNA => (ACACIA_LOG, ACACIA_LEAVES, 4, 3),
            BIOME_TAIGA | BIOME_SNOWLANDS => (SPRUCE_LOG, PINE_LEAVES, 8, 3),
            _ if rng.next_u32().is_multiple_of(5) => (BIRCH_LOG, BIRCH_LEAVES, 6, 2),
            _ => (LOG, LEAVES, 5, 3),
        };
        let ground = s.y as usize;
        let height = h + rng.next_u32() as usize % 6 - 1;
        let crown = ground + height;
        if !(ground + 1..=crown + 1).all(|y| map[y * AREA + at] == 0) {
            continue;
        }
        if [at - 2, at + 2, at + 2 * WORLD_X, at - 2 * WORLD_X]
            .iter()
            .any(|&i| map[(ground + 2) * AREA + i] != 0)
        {
            continue;
        }
        for y in ground + 1..=crown {
            map[y * AREA + at] = byte(wood);
        }
        // Older broadleaves fork into small lateral boughs, breaking up
        // the silhouette of the lower canopy along a woodland margin.
        if height >= 7 && !matches!(wood, SPRUCE_LOG | ACACIA_LOG) {
            let arm = match rng.next_u32() % 4 {
                0 => 1,
                1 => -1,
                2 => WORLD_X as i32,
                _ => -(WORLD_X as i32),
            };
            let shoulder = (at as i32 + arm * 2) as usize;
            let base = crown - 4;
            for layer in base..=base + 1 {
                let a = (at as i32 + arm) as usize + layer * AREA;
                if map[a] == 0 {
                    map[a] = byte(wood);
                }
            }
            for layer in base..=base + 2 {
                for dz in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let i =
                            (shoulder as i32 + dx + dz * WORLD_X as i32) as usize + layer * AREA;
                        if map[i] == 0 {
                            map[i] = byte(leaves);
                        }
                    }
                }
            }
        }
        if wood == MANGROVE_LOG {
            for i in [at + 1, at - 1, at + WORLD_X, at - WORLD_X] {
                if sites[i].water == 0 && sites[i].y.abs_diff(s.y) <= 1 {
                    for y in sites[i].y as usize + 1..=ground + 2 {
                        map[i + y * AREA] = byte(wood);
                    }
                }
            }
        }
        let layers = if wood == SPRUCE_LOG {
            height - 1
        } else if wood == ACACIA_LOG {
            3
        } else {
            5
        };
        for layer in 0..layers {
            let y = crown + 1 - layer;
            let radius = if wood == SPRUCE_LOG {
                (0.55 + 3.0 * (layer as f32 / layers as f32))
                    * (if layer % 2 == 0 { 1.0 } else { 0.76 })
            } else if wood == ACACIA_LOG {
                [2.4, 3.6, 2.6][layer]
            } else {
                [0.46, 0.89, 1.0, 0.91, 0.59][layer] * r as f32
            };
            let range = radius.ceil() as i32;
            for dz in -range..=range {
                for dx in -range..=range {
                    if (dx * dx + dz * dz) as f32 > radius * radius + 1.2 * (rng.next_f32() - 0.5) {
                        continue;
                    }
                    let cell = (at as i32 + dx + dz * WORLD_X as i32) as usize + y * AREA;
                    if map[cell] == 0 {
                        map[cell] = byte(leaves);
                    }
                }
            }
        }
    }
    let salt = rng.next_u32();
    rows(pool, cross_sections(map), |z, mut planes| {
        for x in 0..WORLD_X {
            let site = sites[z * WORLD_X + x];
            let y = site.y as usize;
            if site.water > 0
                || site.slope > 3
                || planes[y][x] != site.soil
                || planes[y + 1][x] != 0
            {
                continue;
            }
            let random = hash2_i(x as i32, z as i32, salt);
            let chance = hash_unit(random);
            if matches!(site.region, BIOME_DESERT | BIOME_BADLANDS)
                && matches!(site.soil as BlockId, SAND | RED_SAND)
            {
                if chance < 0.0034 {
                    if (y + 1..=y + 3).all(|h| planes[h][x] == 0) {
                        for layer in &mut planes[y + 1..=y + 2 + (random & 1) as usize] {
                            layer[x] = byte(CACTUS);
                        }
                    }
                } else if chance < 0.016 {
                    planes[y + 1][x] = byte(DEAD_BUSH);
                }
                continue;
            }
            if !matches!(site.soil as BlockId, GRASS | MOSS_BLOCK | PODZOL | MUD) {
                continue;
            }
            let meadow = glades.noise2(x as f32 * 0.041 + 7.0, z as f32 * 0.041 + 3.8);
            let fertility = smoothstep(-0.22, 0.35, meadow);
            let density = match site.region {
                BIOME_MEADOWS => 0.51,
                BIOME_SAVANNA => 0.18,
                BIOME_TAIGA => 0.26,
                _ => 0.38,
            };
            if chance > density * fertility {
                continue;
            }
            let shade = (y + 3..=(y + 14).min(WORLD_Y - 1)).any(|h| {
                matches!(
                    planes[h][x] as BlockId,
                    PINE_LEAVES
                        | JUNGLE_LEAVES
                        | DARK_OAK_LEAVES
                        | LEAVES
                        | BIRCH_LEAVES
                        | ACACIA_LEAVES
                )
            });
            let roll = hash_u32(random) % 100;
            let plant = match roll {
                0..=4 if shade => RED_MUSHROOM,
                5..=12 if shade => BROWN_MUSHROOM,
                _ if shade
                    || matches!(
                        site.region,
                        BIOME_TAIGA | BIOME_JUNGLE | BIOME_SWAMP | BIOME_MANGROVE
                    ) =>
                {
                    FERN
                }
                0..=12 if meadow > 0.14 => {
                    let flush = glades.noise2(x as f32 * 0.024, z as f32 * 0.024);
                    if flush < -0.19 {
                        POPPY
                    } else if flush < 0.0 {
                        OXEYE_DAISY
                    } else if flush < 0.22 {
                        DANDELION
                    } else {
                        CORNFLOWER
                    }
                }
                _ => SHORT_GRASS,
            };
            planes[y + 1][x] = byte(plant);
        }
    });
}
