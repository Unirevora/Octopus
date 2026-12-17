use crate::math::{hash_u32, smoothstep};

use super::{SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z};

pub(super) const RIVER_MIN_ACC: u32 = (1900 * (WORLD_X * WORLD_Z) / (512 * 512)) as u32;
pub(super) const RIVER_CHANNEL: f32 = 0.75;
pub(super) const RIVER_BANK_DECAY: f32 = 0.52;

pub(super) struct RiverNetwork {
    pub(super) strength: Vec<f32>,
    pub(super) water_levels: Vec<u8>,
}

struct RiverBands {
    strength: Vec<f32>,
    water_levels: Vec<u8>,
    floor: Vec<u8>,
    channel: Vec<u32>,
}

pub(super) fn build_river_network(heights: &mut [i32]) -> RiverNetwork {
    let cells = heights.len();
    let mut filled = heights.to_vec();
    let mut state = vec![0u8; cells];
    let mut downstream = vec![u32::MAX; cells];
    let mut buckets: Vec<Vec<u32>> = (0..WORLD_Y).map(|_| Vec::new()).collect();
    prepare_river_outlets(heights, &mut state, &mut downstream, &mut buckets);
    let order = flood_priority_order(
        heights,
        &mut state,
        &mut filled,
        &mut downstream,
        &mut buckets,
    );
    route_steepest_descents(&filled, &order, &mut downstream);
    let accumulation = accumulate_river_flow(&state, &order, &downstream);
    let mut bands = RiverBands {
        strength: vec![0.0f32; cells],
        water_levels: vec![0u8; cells],
        floor: vec![u8::MAX; cells],
        channel: Vec::new(),
    };
    select_primary_channels(heights, &filled, &accumulation, &order, &mut bands);
    widen_primary_channels(heights, &filled, &state, &accumulation, &mut bands);
    flood_depression_lakes(heights, &filled, &state, &mut bands);
    trace_riverbanks(heights, &state, &mut bands);
    grade_riverbeds(heights, &bands);
    RiverNetwork {
        strength: bands.strength,
        water_levels: bands.water_levels,
    }
}

fn prepare_river_outlets(
    heights: &[i32],
    state: &mut [u8],
    downstream: &mut [u32],
    buckets: &mut [Vec<u32>],
) {
    for (index, &height) in heights.iter().enumerate() {
        if height <= SEA_LEVEL {
            state[index] = 2;
        }
    }

    for z in 0..WORLD_Z {
        for x in 0..WORLD_X {
            let index = z * WORLD_X + x;
            if state[index] != 0 {
                continue;
            }
            let mut outlet = u32::MAX;
            let mut outlet_height = i32::MAX;
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let nz = z as i32 + dz;
                    if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                        continue;
                    }
                    let neighbor = nz as usize * WORLD_X + nx as usize;
                    if state[neighbor] == 2 && heights[neighbor] < outlet_height {
                        outlet = neighbor as u32;
                        outlet_height = heights[neighbor];
                    }
                }
            }
            let edge = x == 0 || z == 0 || x + 1 == WORLD_X || z + 1 == WORLD_Z;
            if outlet != u32::MAX || edge {
                state[index] = 1;
                downstream[index] = outlet;
                let level = heights[index].clamp(0, WORLD_Y as i32 - 1) as usize;
                buckets[level].push(index as u32);
            }
        }
    }
}

fn flood_priority_order(
    heights: &[i32],
    state: &mut [u8],
    filled: &mut [i32],
    downstream: &mut [u32],
    buckets: &mut [Vec<u32>],
) -> Vec<u32> {
    let mut order = Vec::with_capacity(heights.len());
    for level in 0..WORLD_Y {
        while let Some(raw) = buckets[level].pop() {
            let index = raw as usize;
            order.push(raw);
            let x = index % WORLD_X;
            let z = index / WORLD_X;
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let nz = z as i32 + dz;
                    if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                        continue;
                    }
                    let neighbor = nz as usize * WORLD_X + nx as usize;
                    if state[neighbor] != 0 {
                        continue;
                    }
                    state[neighbor] = 1;
                    let filled_height = heights[neighbor].max(level as i32);
                    filled[neighbor] = filled_height;
                    downstream[neighbor] = raw;
                    let bucket = filled_height.clamp(0, WORLD_Y as i32 - 1) as usize;
                    buckets[bucket].push(neighbor as u32);
                }
            }
        }
    }

    order
}

fn route_steepest_descents(filled: &[i32], order: &[u32], downstream: &mut [u32]) {
    // Prefer the steepest filled descent and retain the flood parent on flats.
    for &raw in order {
        let index = raw as usize;
        let x = index % WORLD_X;
        let z = index / WORLD_X;
        let level = filled[index];
        let mut best = u32::MAX;
        let mut best_height = level;
        let mut best_tie = u32::MAX;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                    continue;
                }
                let neighbor = nz as usize * WORLD_X + nx as usize;
                let neighbor_height = filled[neighbor];
                if neighbor_height < best_height {
                    best = neighbor as u32;
                    best_height = neighbor_height;
                    best_tie = hash_u32((index as u32) ^ (neighbor as u32).rotate_left(13));
                } else if neighbor_height == best_height && neighbor_height < level {
                    let tie = hash_u32((index as u32) ^ (neighbor as u32).rotate_left(13));
                    if tie < best_tie {
                        best = neighbor as u32;
                        best_tie = tie;
                    }
                }
            }
        }
        if best != u32::MAX {
            downstream[index] = best;
        }
    }
}

fn accumulate_river_flow(state: &[u8], order: &[u32], downstream: &[u32]) -> Vec<u32> {
    let mut accumulation = vec![0u32; downstream.len()];
    for &raw in order {
        accumulation[raw as usize] = 1;
    }
    for &raw in order.iter().rev() {
        let index = raw as usize;
        let down = downstream[index];
        if down != u32::MAX && state[down as usize] == 1 {
            let total = accumulation[down as usize].saturating_add(accumulation[index]);
            accumulation[down as usize] = total;
        }
    }
    accumulation
}

fn select_primary_channels(
    heights: &mut [i32],
    filled: &[i32],
    accumulation: &[u32],
    order: &[u32],
    bands: &mut RiverBands,
) {
    let RiverBands {
        strength,
        water_levels,
        floor,
        channel,
    } = bands;
    for &raw in order {
        let index = raw as usize;
        let flow = accumulation[index];
        if flow < RIVER_MIN_ACC {
            continue;
        }
        let width = smoothstep(
            RIVER_MIN_ACC as f32,
            (RIVER_MIN_ACC * 10) as f32,
            flow as f32,
        );
        strength[index] = 0.80 + 0.20 * width;
        let surface = filled[index].clamp(SEA_LEVEL, WORLD_Y as i32 - 1) as u8;
        let depth = if flow >= RIVER_MIN_ACC * 5 { 2 } else { 1 };
        let bed = heights[index].min(surface as i32 - depth).max(1);
        heights[index] = bed;
        water_levels[index] = surface;
        floor[index] = (surface as u16 + 1).min(WORLD_Y as u16 - 1) as u8;
        channel.push(index as u32);
    }
}

fn widen_primary_channels(
    heights: &mut [i32],
    filled: &[i32],
    state: &[u8],
    accumulation: &[u32],
    bands: &mut RiverBands,
) {
    let RiverBands {
        strength,
        water_levels,
        floor,
        channel,
    } = bands;
    // Let medium channels gain a low bank and major rivers broaden further.
    // Water is placed only at or below the surrounding filled terrain so a
    // widened channel can never turn into a floating ribbon.
    let core_count = channel.len();
    for core in 0..core_count {
        let raw = channel[core];
        let index = raw as usize;
        let flow = accumulation[index];
        let surface = water_levels[index];
        let x = index % WORLD_X;
        let z = index / WORLD_X;
        let widen_radius = if flow >= RIVER_MIN_ACC * 18 {
            2i32
        } else if flow >= RIVER_MIN_ACC * 7 {
            1i32
        } else {
            0i32
        };
        for dz in -widen_radius..=widen_radius {
            for dx in -widen_radius..=widen_radius {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                    continue;
                }
                let neighbor = nz as usize * WORLD_X + nx as usize;
                if state[neighbor] != 1
                    || water_levels[neighbor] != 0
                    || filled[neighbor] > surface as i32
                {
                    continue;
                }
                strength[neighbor] = (strength[index] * 0.94).max(0.78);
                heights[neighbor] = heights[neighbor].min(surface as i32 - 1).max(1);
                water_levels[neighbor] = surface;
                floor[neighbor] = (surface as u16 + 1).min(WORLD_Y as u16 - 1) as u8;
                channel.push(neighbor as u32);
            }
        }
        if flow < RIVER_MIN_ACC * 3 {
            continue;
        }
        for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = x as i32 + dx;
            let nz = z as i32 + dz;
            if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                continue;
            }
            let neighbor = nz as usize * WORLD_X + nx as usize;
            if state[neighbor] != 1
                || water_levels[neighbor] != 0
                || filled[neighbor] > surface as i32
            {
                continue;
            }
            strength[neighbor] = (strength[index] * 0.90).max(0.78);
            heights[neighbor] = heights[neighbor].min(surface as i32 - 1).max(1);
            water_levels[neighbor] = surface;
            floor[neighbor] = (surface as u16 + 1).min(WORLD_Y as u16 - 1) as u8;
            channel.push(neighbor as u32);
        }
    }
}

fn flood_depression_lakes(heights: &[i32], filled: &[i32], state: &[u8], bands: &mut RiverBands) {
    let RiverBands {
        strength,
        water_levels,
        floor,
        channel,
    } = bands;
    // Flood the rest of a closed depression up to the river's spill elevation.
    // Narrow water columns beside low terrain would otherwise render as tall
    // aquariums; spreading exactly across cells with the same filled height
    // produces a proper lake while leaving downhill channels untouched.
    let mut flood_cursor = 0usize;
    while flood_cursor < channel.len() {
        let index = channel[flood_cursor] as usize;
        flood_cursor += 1;
        let surface = water_levels[index];
        if surface == 0 {
            continue;
        }
        let x = index % WORLD_X;
        let z = index / WORLD_X;
        for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = x as i32 + dx;
            let nz = z as i32 + dz;
            if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                continue;
            }
            let neighbor = nz as usize * WORLD_X + nx as usize;
            if state[neighbor] != 1
                || water_levels[neighbor] != 0
                || filled[neighbor] != surface as i32
                || heights[neighbor] >= surface as i32
            {
                continue;
            }
            strength[neighbor] = strength[index].max(0.80);
            water_levels[neighbor] = surface;
            floor[neighbor] = (surface as u16 + 1).min(WORLD_Y as u16 - 1) as u8;
            channel.push(neighbor as u32);
        }
    }
}

fn trace_riverbanks(heights: &[i32], state: &[u8], bands: &mut RiverBands) {
    let RiverBands {
        strength,
        floor,
        channel,
        ..
    } = bands;
    let mut frontier = std::mem::take(channel);
    for _ in 0..2 {
        let mut next_frontier = Vec::new();
        for raw in frontier {
            let index = raw as usize;
            let x = index % WORLD_X;
            let z = index / WORLD_X;
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let nz = z as i32 + dz;
                    if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                        continue;
                    }
                    let neighbor = nz as usize * WORLD_X + nx as usize;
                    if state[neighbor] != 1 || strength[neighbor] != 0.0 {
                        continue;
                    }
                    let bank_strength = strength[index] * RIVER_BANK_DECAY;
                    if bank_strength < 0.025 {
                        continue;
                    }
                    strength[neighbor] = bank_strength;
                    floor[neighbor] = floor[index]
                        .saturating_add(1)
                        .min(heights[neighbor].clamp(0, WORLD_Y as i32 - 1) as u8);
                    next_frontier.push(neighbor as u32);
                }
            }
        }
        frontier = next_frontier;
    }
}

fn grade_riverbeds(heights: &mut [i32], bands: &RiverBands) {
    let RiverBands {
        strength,
        water_levels,
        floor,
        ..
    } = bands;
    for index in 0..heights.len() {
        if water_levels[index] != 0 || strength[index] <= 0.0 {
            continue;
        }
        let original = heights[index];
        let target = floor[index] as i32;
        if target < original {
            let carve = (strength[index] / RIVER_CHANNEL).clamp(0.0, 1.0).powf(1.25);
            heights[index] = (original as f32 + (target - original) as f32 * carve).floor() as i32;
        }
    }
}
