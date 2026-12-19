use crate::block::{CLAY, GRAVEL, MUD, RED_SAND, RED_SANDSTONE, SAND, SANDSTONE, STONE};
use crate::math::smoothstep;

use super::{NoiseSet, RIVER_CHANNEL};

pub(super) struct BedSite {
    pub(super) x: usize,
    pub(super) z: usize,
    pub(super) depth: i32,
    pub(super) downstep: i32,
    pub(super) river: f32,
    pub(super) marine: bool,
    pub(super) arid: bool,
}

pub(super) fn bed_surface(noises: &NoiseSet, site: &BedSite) -> u8 {
    let x = site.x as f32;
    let z = site.z as f32;
    // Regional sediment supply changes over tens of blocks, not independent
    // rolls for each column. A second, weaker field bends the deposit edges.
    let province = noises.strata.noise2(x * 0.026 + 1.3, z * 0.026 - 9.2)
        + noises.warp.noise2(x * 0.040 - 4.1, z * 0.040 + 2.7) * 0.30;
    let d = site.depth as f32;
    // Use the downward step on the bottom as a proxy for scouring;
    // a high opposite bank alone does not make the current faster.
    let grade = smoothstep(0.0, 3.0, site.downstep as f32);
    let mut nearshore_sand = false;
    let energy = if site.marine {
        let grade = smoothstep(0.65, 3.0, site.downstep as f32);
        let wave_exposure = 1.0 - smoothstep(2.0, 10.0, d);
        nearshore_sand = wave_exposure > 0.65;
        let estuary = if site.river >= RIVER_CHANNEL {
            (1.0 - grade) * 0.15
        } else {
            0.0
        };
        let energy = 0.50 * wave_exposure + 0.32 * grade + 0.26 * province - estuary;
        if energy > 0.58 {
            return GRAVEL;
        }
        energy - 0.23
    } else {
        // Depth softens scour. A deep lake can keep mud even when the
        // inland current used to select its spillway was strong.
        let pooled = smoothstep(1.0, 5.0, d);
        let flow = smoothstep(0.79, 0.99, site.river);
        let energy =
            0.52 * grade + (1.0 - pooled) * (0.21 + 0.24 * flow) - 0.28 * pooled + 0.34 * province;
        if site.depth <= 2 && site.downstep >= 3 && energy > 0.72 {
            return STONE;
        }
        if energy > 0.41 {
            return GRAVEL;
        }
        energy - 0.12
    };
    let clay_threshold = if site.marine { -0.07 } else { 0.08 };
    if energy > 0.0 {
        if nearshore_sand && site.arid && province > 0.12 {
            RED_SAND
        } else {
            SAND
        }
    } else if province > clay_threshold {
        CLAY
    } else {
        MUD
    }
}

// Keep deposits as a veneer above the bedrock and underground stone.
// Fine mud can overlie consolidated clay, coastal sands can grade to sandstone.
pub(super) fn bed_layer(surface: u8, depth: i32) -> u8 {
    match surface {
        SAND | RED_SAND if depth <= 2 => surface,
        SAND if depth <= 4 => SANDSTONE,
        RED_SAND if depth <= 4 => RED_SANDSTONE,
        GRAVEL | MUD if depth <= 1 => surface,
        MUD | CLAY if depth <= 3 => CLAY,
        _ => STONE,
    }
}
