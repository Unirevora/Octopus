//! Galleries are chains of overlapping ellipsoids. Start underground and
//! occasionally climb towards a dry slope. No operation cuts through water.
use super::{byte, index, Site, AREA};
use crate::block::*;
use crate::math::{Perlin, Rng, TAU};
use crate::world::{SEA_LEVEL, WORLD_X, WORLD_Z};

pub(super) fn dig(blocks: &mut [u8], sites: &[Site], seed: u64) {
    let mut rng = Rng::new(seed ^ 0x318d_948d);
    deposits(blocks, sites, &mut rng);
    let currents = Perlin::new(rng.next_u64());
    for _ in 0..1550 {
        let mut x = 14.0 + rng.next_f32() * (WORLD_X - 28) as f32;
        let mut z = 14.0 + rng.next_f32() * (WORLD_Z - 28) as f32;
        let here = sites[z as usize * WORLD_X + x as usize];
        if here.y < 28 || here.water > 0 {
            continue;
        }
        let mut y = 8.0 + (here.y - 18) as f32 * rng.next_f32();
        let mut yaw = TAU * rng.next_f32();
        let length = 22 + rng.next_u32() % 50;
        let crystal = rng.next_u32().is_multiple_of(6);
        let exit = rng.next_u32().is_multiple_of(4);
        for step in 0..length {
            if x < 11.0 || z < 11.0 || x >= (WORLD_X - 11) as f32 || z >= (WORLD_Z - 11) as f32 {
                break;
            }
            let cx = x as usize;
            let cz = z as usize;
            let cy = y.floor() as usize;
            let p = sites[cz * WORLD_X + cx];
            if p.water > 0 || y > p.y as f32 + 3.0 {
                break;
            }
            let opening = exit && step + 18 >= length && p.y > SEA_LEVEL as u8 + 7;
            let vault = step == 0 && cy >= 9;
            let radius = if vault {
                7
            } else {
                2 + (rng.next_u32() % 2) as i32
            };
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    let xx = (cx as i32 + dx) as usize;
                    let zz = (cz as i32 + dz) as usize;
                    let col = sites[zz * WORLD_X + xx];
                    let edge = dx * dx + dz * dz;
                    if edge > radius * radius || col.water > 0 {
                        continue;
                    }
                    let roof = if opening && col.y > 29 && col.slope >= 2 {
                        col.y as usize
                    } else {
                        (col.y as usize).saturating_sub(5)
                    };
                    let r = ((radius * radius - edge) as f32).sqrt() as usize;
                    let low = cy.saturating_sub(r).max(3);
                    let high = roof.min(cy + r);
                    if low > high {
                        continue;
                    }
                    if vault && crystal && high == cy + r && high + 1 < roof {
                        blocks[index(xx, high + 1, zz)] = byte(CALCITE);
                        blocks[index(xx, low - 1, zz)] = byte(AMETHYST_BLOCK);
                    }
                    for yy in low..=high {
                        let block = if vault && crystal && yy == high && high + 1 < roof {
                            if rng.next_u32().is_multiple_of(15) {
                                GLOWSTONE
                            } else {
                                AMETHYST_BLOCK
                            }
                        } else if vault
                            && !crystal
                            && r >= 5
                            && yy + 3 >= high
                            && dx % 3 == 0
                            && dz % 3 == 0
                        {
                            CALCITE
                        } else {
                            AIR
                        };
                        blocks[index(xx, yy, zz)] = byte(block);
                    }
                }
            }
            let n = currents.noise3(x * 0.026, y * 0.03, z * 0.026);
            yaw += n * 0.53 + (rng.next_f32() - 0.5) * 0.40;
            let (dx, dz) = yaw.sin_cos();
            x += dx * 2.3;
            z += dz * 2.3;
            y = (y + if opening {
                1.45
            } else {
                n * 1.4 + (rng.next_f32() - 0.5) * 1.3
            })
            .max(6.0);
        }
    }
}

// Veins grow by a short biased walk. Ore selection depends on depth and
// mountain overburden; each step checks the host rock before replacement.
fn deposits(map: &mut [u8], sites: &[Site], rng: &mut Rng) {
    for _ in 0..194_000 {
        let x = rng.next_u32() as usize % (WORLD_X - 24) + 12;
        let z = rng.next_u32() as usize % (WORLD_Z - 24) + 12;
        let h = sites[z * WORLD_X + x].y as usize;
        if h < 11 {
            continue;
        }
        let y = 3 + rng.next_u32() as usize % (h - 8);
        let kind = match rng.next_u32() % 17 {
            0..=1 if y < 13 => DIAMOND_ORE,
            2..=3 if h >= 46 => EMERALD_ORE,
            4..=5 if y < 26 => GOLD_ORE,
            6..=7 if (8..26).contains(&y) => LAPIS_ORE,
            8..=11 => IRON_ORE,
            _ if y < 7 => IRON_ORE,
            _ => COAL_ORE,
        };
        let mut i = index(x, y, z);
        for _ in 0..4 + rng.next_u32() % 7 {
            for at in [i, i + 1] {
                if at / AREA + 3 < sites[at % AREA].y as usize
                    && matches!(
                        map[at] as BlockId,
                        STONE | DEEPSLATE | GRANITE | ANDESITE | TUFF | DIORITE
                    )
                {
                    map[at] = byte(kind);
                }
            }
            i = match rng.next_u32() % 6 {
                0 => i + WORLD_X,
                1 => i - WORLD_X,
                2 => i + AREA,
                3 if i >= 4 * AREA => i - AREA,
                4 => i - 1,
                _ => i + 1,
            };
        }
    }
}
