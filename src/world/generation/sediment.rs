//! Bases of horizontal strata undulate together under the surface.
use super::Site;
use crate::block::*;
use crate::world::biome::*;

pub(super) fn soil(s: Site, face: f32) -> BlockId {
    let depth = s.water.saturating_sub(s.y);
    if depth > 0 {
        return match (s.slope, depth) {
            (6.., _) => STONE,
            (3.., 1..=3) => GRAVEL,
            (_, 1..=4) if face > 0.25 => GRAVEL,
            (_, 1..=4) => SAND,
            _ if face > 0.02 => CLAY,
            _ => MUD,
        };
    }
    match s.region {
        BIOME_HIGHLANDS | BIOME_SNOWLANDS if s.slope < 6 => SNOW,
        BIOME_BADLANDS if s.slope >= 3 => TERRACOTTA,
        BIOME_BADLANDS => RED_SAND,
        BIOME_DESERT => {
            if face > 0.17 {
                RED_SAND
            } else {
                SAND
            }
        }
        BIOME_BEACH if face < -0.28 => GRAVEL,
        BIOME_BEACH => SAND,
        _ if s.slope >= 6 => {
            if face > 0.25 {
                ANDESITE
            } else {
                STONE
            }
        }
        BIOME_MANGROVE | BIOME_SWAMP => {
            if face > 0.0 {
                MOSS_BLOCK
            } else {
                MUD
            }
        }
        BIOME_TAIGA if face < 0.20 => PODZOL,
        BIOME_JUNGLE if face > 0.18 => MOSS_BLOCK,
        _ => GRASS,
    }
}

pub(super) fn fill(
    site: Site,
    face: f32,
    hash: u32,
    temp: f32,
    mut place: impl FnMut(usize, BlockId),
) {
    let ground = site.y as usize;
    let crust = (9.5 + face * 10.0) as usize;
    let contact = (17.0 + face * 17.0) as usize;
    let intrusion = match (face * 13.0) as i32 {
        ..=-4 => TUFF,
        -3..=-1 => GRANITE,
        0..=2 => DIORITE,
        _ => ANDESITE,
    };
    let top = site.soil as BlockId;
    for y in 0..=ground {
        let depth = ground - y;
        let rock = if y == 0 || (y == 1 && hash & 3 == 0) {
            BEDROCK
        } else if depth == 0 {
            top
        } else if site.region == BIOME_BADLANDS && depth < 13 {
            match (y + crust) % 11 {
                0 | 1 | 6 => TERRACOTTA,
                3 => SANDSTONE,
                _ => RED_SANDSTONE,
            }
        } else if depth < 4 {
            match top {
                SAND | RED_SAND if depth == 1 => top,
                SAND => SANDSTONE,
                RED_SAND => RED_SANDSTONE,
                SNOW if depth <= 2 => SNOW,
                GRASS | PODZOL | MOSS_BLOCK | SNOW => DIRT,
                GRAVEL if depth == 1 => GRAVEL,
                MUD if depth == 1 => PACKED_MUD,
                MUD | CLAY => CLAY,
                _ => STONE,
            }
        } else if y < crust {
            DEEPSLATE
        } else if y.abs_diff(contact) <= 2 {
            intrusion
        } else {
            STONE
        };
        place(y, rock);
    }
    for y in ground + 1..=site.water as usize {
        place(
            y,
            if y == site.water as usize && temp < -0.34 {
                ICE
            } else {
                WATER
            },
        );
    }
}
