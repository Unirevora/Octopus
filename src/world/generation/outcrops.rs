//! Exposed features follow an existing terrain contour. A site must be
//! supported from below and may never stand in for a channel or a beach.
use super::{byte, Site, AREA};
use crate::block::*;
use crate::math::{hash2_i, Rng};
use crate::world::biome::*;
use crate::world::{SEA_LEVEL, WORLD_X, WORLD_Z};

pub(super) fn build(map: &mut [u8], sites: &mut [Site], seed: u64) {
    let mut rng = Rng::new(seed ^ 0x55b6_e598);
    for _ in 0..3400 {
        let x = 18 + rng.next_u32() as usize % (WORLD_X - 36);
        let z = 18 + rng.next_u32() as usize % (WORLD_Z - 36);
        let at = z * WORLD_X + x;
        let s = sites[at];
        if s.water > 0 || s.slope > 4 || map[s.y as usize * AREA + at] != s.soil {
            continue;
        }
        let hash = rng.next_u32();
        match s.region {
            BIOME_BEACH
                if [at + WORLD_X * 8, at - WORLD_X * 8, at + 8, at - 8]
                    .iter()
                    .any(|&q| {
                        sites[q].water == SEA_LEVEL as u8 && sites[q].region == BIOME_OCEAN
                    }) =>
            {
                // A low ledge of jointed lava, chipping away at the ends.
                let axis = if hash & 1 == 0 { 1 } else { WORLD_X as i32 };
                for i in -5i32..=5 {
                    let center = (at as i32 + i * axis * 2) as usize;
                    let h = 2 + (5 - i.abs()) / 2 + (hash2_i(i, 0, hash) % 3) as i32;
                    for j in [
                        center,
                        center + 1,
                        center - 1,
                        center + WORLD_X,
                        center - WORLD_X,
                    ] {
                        let c = &mut sites[j];
                        if c.water > 0 || c.region != BIOME_BEACH || c.soil == byte(SMOOTH_BASALT) {
                            continue;
                        }
                        let top = SEA_LEVEL + h;
                        for y in c.y as i32..=top {
                            map[j + y as usize * AREA] = byte(if y == top {
                                SMOOTH_BASALT
                            } else if y == c.y as i32 {
                                BLACKSTONE
                            } else {
                                BASALT
                            });
                        }
                        c.y = top as u8;
                        c.soil = byte(SMOOTH_BASALT);
                    }
                }
            }
            BIOME_SNOWLANDS | BIOME_HIGHLANDS if s.soil == byte(SNOW) && hash % 5 == 1 => {
                // Small lobate ice fields run down sheltered mountain slopes.
                for dz in -5i32..=5 {
                    for dx in -10i32..=10 {
                        let d = dx * dx + dz * dz * 4;
                        let j = (at as i32 + dx + dz * WORLD_X as i32) as usize;
                        let c = &mut sites[j];
                        if d > 97 || c.water != 0 || c.soil != byte(SNOW) || c.y.abs_diff(s.y) > 4 {
                            continue;
                        }
                        let top = c.y as usize + 1 + ((98 - d) / 28) as usize;
                        for y in c.y as usize..top {
                            map[j + y * AREA] = byte(ICE);
                        }
                        map[j + top * AREA] = byte(SNOW);
                        c.y = top as u8;
                    }
                }
            }
            BIOME_BADLANDS | BIOME_DESERT if hash % 4 == 1 && s.y > 27 => {
                // Carve windows out of a stratified sandstone ridge. Its
                // ledges taper back into the pre-existing valley floor.
                let axis = if hash & 1 == 0 { 1 } else { WORLD_X as i32 };
                let normal = if axis == 1 { WORLD_X as i32 } else { 1 };
                let cell = |u: i32, v: i32| (at as i32 + axis * u + normal * v) as usize;
                if (-13..=13).any(|u| {
                    (-3..=3).any(|v| {
                        let t = sites[cell(u, v)];
                        t.water > 0
                            || t.y.abs_diff(s.y) > 2
                            || !matches!(t.region, BIOME_DESERT | BIOME_BADLANDS)
                    })
                }) {
                    continue;
                }
                for u in -13i32..=13 {
                    for v in -3i32..=3 {
                        let j = cell(u, v);
                        let c = &mut sites[j];
                        let crown = s.y as i32 + 9 - u * u / 19 - v * v / 4;
                        if crown <= c.y as i32 {
                            continue;
                        }
                        let radius = 5 - v.abs() / 2;
                        let lower = if u.abs() <= radius {
                            s.y as i32 + 1 + ((radius * radius - u * u) as f32).sqrt() as i32
                        } else {
                            c.y as i32 + 1
                        };
                        for y in lower..=crown {
                            map[j + y as usize * AREA] = byte(match y.rem_euclid(6) {
                                0 | 1 => TERRACOTTA,
                                2 => SANDSTONE,
                                _ => RED_SANDSTONE,
                            });
                        }
                        c.y = crown as u8;
                        c.soil = map[j + crown as usize * AREA];
                    }
                }
            }
            _ => {}
        }
    }
}
