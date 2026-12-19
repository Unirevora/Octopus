use std::collections::VecDeque;

use crate::math::{hash_u32, smoothstep};

use super::{SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z};

pub(super) const RIVER_MIN_ACC: u32 = (800 * (WORLD_X * WORLD_Z) / (512 * 512)) as u32;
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

#[inline]
fn cardinal_neighbors(i: usize) -> impl Iterator<Item = usize> {
    let x = i % WORLD_X;
    let z = i / WORLD_X;
    [
        (x > 0).then(|| i - 1),
        (x + 1 < WORLD_X).then(|| i + 1),
        (z > 0).then(|| i - WORLD_X),
        (z + 1 < WORLD_Z).then(|| i + WORLD_X),
    ]
    .into_iter()
    .flatten()
}

impl RiverBands {
    fn add_shallow(&mut self, heights: &mut [i32], index: usize, surface: u8, strength: f32) {
        heights[index] = heights[index].min(i32::from(surface) - 1).max(1);
        self.strength[index] = strength.max(0.78);
        self.water_levels[index] = surface;
        self.floor[index] = (surface as u16 + 1).min(WORLD_Y as u16 - 1) as u8;
        self.channel.push(index as u32);
    }
}

pub(super) fn build_river_network(heights: &mut [i32]) -> RiverNetwork {
    let cells = heights.len();
    let mut filled = heights.to_vec();
    let mut state = vec![0u8; cells];
    let mut downstream = vec![u32::MAX; cells];
    let mut buckets: Vec<VecDeque<u32>> = (0..WORLD_Y).map(|_| VecDeque::new()).collect();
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
    let core_count = bands.channel.len();
    connect_diagonal_reaches(
        heights,
        &filled,
        &state,
        &downstream,
        core_count,
        &mut bands,
    );
    widen_primary_channels(
        heights,
        &filled,
        &state,
        &accumulation,
        core_count,
        &mut bands,
    );
    flood_depression_lakes(heights, &filled, &state, &mut bands);
    smooth_channel_corners(heights, &filled, &state, &mut bands);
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
    buckets: &mut [VecDeque<u32>],
) {
    let edge = (0..WORLD_X)
        .flat_map(|x| [x, (WORLD_Z - 1) * WORLD_X + x])
        .chain((1..WORLD_Z - 1).flat_map(|z| [z * WORLD_X, (z + 1) * WORLD_X - 1]));
    let mut ocean = VecDeque::new();
    for index in edge.clone() {
        if heights[index] < SEA_LEVEL {
            state[index] = 2;
            ocean.push_back(index as u32);
        }
    }
    while let Some(raw) = ocean.pop_front() {
        for neighbor in cardinal_neighbors(raw as usize) {
            if state[neighbor] != 0 {
                continue;
            }
            if heights[neighbor] < SEA_LEVEL {
                state[neighbor] = 2;
                ocean.push_back(neighbor as u32);
            } else {
                // Ground exactly at sea level is a dry shore. It must
                // actually be cut through by a river before it holds water.
                state[neighbor] = 1;
                downstream[neighbor] = raw;
                let level = heights[neighbor].clamp(0, WORLD_Y as i32 - 1) as usize;
                buckets[level].push_back(neighbor as u32);
            }
        }
    }
    // If a map reaches the boundary above sea level it can still drain
    // outside; below-sea inland bowls need their real spill saddles instead.
    for index in edge {
        if state[index] == 0 {
            state[index] = 1;
            let level = heights[index].clamp(0, WORLD_Y as i32 - 1) as usize;
            buckets[level].push_back(index as u32);
        }
    }
}

fn flood_priority_order(
    heights: &[i32],
    state: &mut [u8],
    filled: &mut [i32],
    downstream: &mut [u32],
    buckets: &mut [VecDeque<u32>],
) -> Vec<u32> {
    let mut order = Vec::with_capacity(heights.len());
    // Process equal-height cells breadth first. The first discoverer of a
    // flat cell is therefore its nearest spill edge, not the end of a LIFO
    // snake that can make a level coastal terrace act like a vast catchment.
    for level in 0..WORLD_Y {
        while let Some(raw) = buckets[level].pop_front() {
            let index = raw as usize;
            order.push(raw);
            // A lower depression can spill only across a shared edge;
            // a corner between two high columns is not an outlet.
            for neighbor in cardinal_neighbors(index) {
                if state[neighbor] != 0 {
                    continue;
                }
                state[neighbor] = 1;
                let filled_height = heights[neighbor].max(level as i32);
                filled[neighbor] = filled_height;
                let bucket = filled_height.clamp(0, WORLD_Y as i32 - 1) as usize;
                downstream[neighbor] = raw;
                buckets[bucket].push_back(neighbor as u32);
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
        let mut best_slope = 0;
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
                let drop = level - filled[neighbor];
                if drop <= 0 {
                    continue;
                }
                if dx != 0
                    && dz != 0
                    && filled[z * WORLD_X + nx as usize] > level
                    && filled[nz as usize * WORLD_X + x] > level
                {
                    continue;
                }
                // Compare squared vertical change / horizontal length²,
                // scaled by two. Corner steps are sqrt(2) blocks long.
                let slope = drop * drop * if dx == 0 || dz == 0 { 2 } else { 1 };
                let tie = |candidate: u32| hash_u32(raw ^ candidate.rotate_left(13));
                if slope > best_slope || (slope == best_slope && tie(neighbor as u32) < tie(best)) {
                    best = neighbor as u32;
                    best_slope = slope;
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

fn connect_diagonal_reaches(
    heights: &mut [i32],
    filled: &[i32],
    state: &[u8],
    downstream: &[u32],
    core_count: usize,
    bands: &mut RiverBands,
) {
    // Core columns are ordered by rising spill elevation. Preserve already
    // connected lower channels, and never raise water to enter an upper one.
    for core in 0..core_count {
        let index = bands.channel[core] as usize;
        let down = downstream[index] as usize;
        if down == u32::MAX as usize {
            continue;
        }
        let (x, z) = (index % WORLD_X, index / WORLD_X);
        let (nx, nz) = (down % WORLD_X, down / WORLD_X);
        if x == nx || z == nz {
            continue;
        }
        let sides = [z * WORLD_X + nx, nz * WORLD_X + x];
        let source = bands.water_levels[index];
        if sides.iter().any(|&i| {
            state[i] == 2 || (bands.water_levels[i] != 0 && bands.water_levels[i] <= source)
        }) {
            continue;
        }
        let Some(corner) = sides
            .into_iter()
            .filter(|&i| bands.water_levels[i] == 0 && filled[i] <= i32::from(source))
            .min_by_key(|&i| (filled[i], heights[i]))
        else {
            continue;
        };
        // The accepted diagonal always has a side at or below its source
        // surface. Match that side's natural level without cutting a ridge
        // or breaking the downhill grade to the receiving channel.
        let receiving = if state[down] == 2 {
            SEA_LEVEL as u8
        } else {
            bands.water_levels[down]
        };
        let surface = (filled[corner] as u8).max(receiving);
        bands.add_shallow(heights, corner, surface, bands.strength[index] * 0.94);
    }
}

// Ordered by Manhattan distance so a broad reach sprouts a continuous
// shoulder, rather than painting a square stencil across dry divides.
const SHALLOWS: [(i32, i32); 20] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (-1, 1),
    (1, -1),
    (1, 1),
    (-2, 0),
    (2, 0),
    (0, -2),
    (0, 2),
    (-2, -1),
    (-2, 1),
    (2, -1),
    (2, 1),
    (-1, -2),
    (-1, 2),
    (1, -2),
    (1, 2),
];

fn widen_primary_channels(
    heights: &mut [i32],
    filled: &[i32],
    state: &[u8],
    accumulation: &[u32],
    core_count: usize,
    bands: &mut RiverBands,
) {
    for core in 0..core_count {
        let index = bands.channel[core] as usize;
        let flow = accumulation[index];
        let width_sq = if flow >= RIVER_MIN_ACC * 12 {
            5
        } else if flow >= RIVER_MIN_ACC * 4 {
            2
        } else if flow >= RIVER_MIN_ACC * 2 {
            1
        } else {
            continue;
        };
        let surface = bands.water_levels[index];
        let x = (index % WORLD_X) as i32;
        let z = (index / WORLD_X) as i32;
        for (dx, dz) in SHALLOWS {
            if dx * dx + dz * dz > width_sq {
                continue;
            }
            let nx = (x + dx) as usize;
            let nz = (z + dz) as usize;
            if nx >= WORLD_X || nz >= WORLD_Z {
                continue;
            }
            let neighbor = nz * WORLD_X + nx;
            if state[neighbor] != 1
                || bands.water_levels[neighbor] != 0
                || filled[neighbor] > i32::from(surface)
                || !cardinal_neighbors(neighbor).any(|i| {
                    state[i] == 2
                        || (bands.water_levels[i] != 0 && bands.water_levels[i] <= surface)
                })
            {
                continue;
            }
            bands.add_shallow(heights, neighbor, surface, bands.strength[index] * 0.94);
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

fn smooth_channel_corners(
    heights: &mut [i32],
    filled: &[i32],
    state: &[u8],
    bands: &mut RiverBands,
) {
    // A shortest grid route can leave a one-cell L-corner. Fill the inside of
    // that bend when the diagonal is at or below both water surfaces. This
    // rounds the visible bank without jumping a dry ridge or changing flow
    // outside the already selected channel network.
    let mut additions = Vec::new();
    for &raw in &bands.channel {
        let index = raw as usize;
        let x = index % WORLD_X;
        let z = index / WORLD_X;
        let west = x > 0 && bands.water_levels[index - 1] != 0;
        let east = x + 1 < WORLD_X && bands.water_levels[index + 1] != 0;
        let north = z > 0 && bands.water_levels[index - WORLD_X] != 0;
        let south = z + 1 < WORLD_Z && bands.water_levels[index + WORLD_X] != 0;
        let (diagonal, surface) = if north && east && !south && !west {
            (
                Some(index - WORLD_X + 1),
                bands.water_levels[index].max(bands.water_levels[index + 1]),
            )
        } else if north && west && !south && !east {
            (
                Some(index - WORLD_X - 1),
                bands.water_levels[index].max(bands.water_levels[index - 1]),
            )
        } else if south && east && !north && !west {
            (
                Some(index + WORLD_X + 1),
                bands.water_levels[index].max(bands.water_levels[index + 1]),
            )
        } else if south && west && !north && !east {
            (
                Some(index + WORLD_X - 1),
                bands.water_levels[index].max(bands.water_levels[index - 1]),
            )
        } else {
            (None, 0)
        };
        let Some(diagonal) = diagonal else { continue };
        if state[diagonal] == 1
            && bands.water_levels[diagonal] == 0
            && filled[diagonal] < i32::from(surface)
        {
            additions.push((diagonal, surface));
        }
    }
    additions.sort_unstable_by_key(|&(index, _)| index);
    additions.dedup_by_key(|entry| entry.0);
    for (index, surface) in additions {
        bands.add_shallow(heights, index, surface, 0.82);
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

#[cfg(test)]
mod hydrology_tests {
    use super::*;

    #[test]
    fn flat_terraces_take_a_short_path_to_their_coast() {
        let mut heights = vec![SEA_LEVEL - 4; WORLD_X * WORLD_Z];
        let (x0, z0, size) = (700, 800, 31);
        for z in z0..z0 + size {
            for x in x0..x0 + size {
                heights[z * WORLD_X + x] = SEA_LEVEL + 12;
            }
        }
        let mut state = vec![0; heights.len()];
        let mut downstream = vec![u32::MAX; heights.len()];
        let mut filled = heights.clone();
        let mut buckets = (0..WORLD_Y).map(|_| VecDeque::new()).collect::<Vec<_>>();
        prepare_river_outlets(&heights, &mut state, &mut downstream, &mut buckets);
        let order = flood_priority_order(
            &heights,
            &mut state,
            &mut filled,
            &mut downstream,
            &mut buckets,
        );
        route_steepest_descents(&filled, &order, &mut downstream);
        for z in z0..z0 + size {
            for x in x0..x0 + size {
                let distance = (x - x0 + 1)
                    .min(x0 + size - x)
                    .min(z - z0 + 1)
                    .min(z0 + size - z);
                let mut i = z * WORLD_X + x;
                let mut steps = 0;
                while state[i] == 1 {
                    steps += 1;
                    assert!(steps <= size * size, "outlet not reached");
                    i = downstream[i] as usize;
                }
                assert_eq!(
                    steps, distance,
                    "flat ({x},{z}) should drain to the closest coast"
                );
            }
        }
    }

    #[test]
    fn sea_level_dry_shore_and_enclosed_low_bowl_are_not_open_sea() {
        let mut heights = vec![SEA_LEVEL - 4; WORLD_X * WORLD_Z];
        for z in 16..32 {
            for x in 16..32 {
                heights[z * WORLD_X + x] = SEA_LEVEL + 12;
            }
        }
        let row = 24 * WORLD_X;
        for x in 16..=24 {
            heights[row + x] = SEA_LEVEL + 4;
        }
        let bowl = row + 24;
        let dry_shore = row + 16;
        heights[bowl] = SEA_LEVEL - 3;
        heights[dry_shore] = SEA_LEVEL;
        let mut state = vec![0; heights.len()];
        let mut downstream = vec![u32::MAX; heights.len()];
        let mut filled = heights.clone();
        let mut buckets = (0..WORLD_Y).map(|_| VecDeque::new()).collect::<Vec<_>>();
        prepare_river_outlets(&heights, &mut state, &mut downstream, &mut buckets);
        flood_priority_order(
            &heights,
            &mut state,
            &mut filled,
            &mut downstream,
            &mut buckets,
        );
        assert_eq!(
            state[row + 15],
            2,
            "true ocean is connected to the map edge"
        );
        assert_eq!(
            state[dry_shore], 1,
            "solid sea-level tiles are not ocean outlets"
        );
        assert_eq!(
            state[bowl], 1,
            "a below-sea bowl behind a sill is still inland"
        );
        assert_eq!(
            filled[bowl],
            SEA_LEVEL + 4,
            "the enclosed bowl must spill at its actual sill"
        );
    }

    #[test]
    fn visible_channels_have_a_nonincreasing_four_neighbor_route_to_the_sea() {
        use super::super::{hydrology::erode_heights, terrain::NoiseSet};

        // This seed's narrow estuaries often leave the centreline touching the
        // sea only at corners. Diagnose the actual emitted water, not just
        // the internal eight-neighbour flow parent tree.
        let seed = 42;
        let noise = NoiseSet::new(seed);
        let mut heights: Vec<i32> = (0..WORLD_X * WORLD_Z)
            .map(|i| {
                let x = (i % WORLD_X) as f32 + 0.5;
                let z = (i / WORLD_X) as f32 + 0.5;
                noise.terrain(x, z).height.floor() as i32
            })
            .collect();
        erode_heights(&mut heights, seed);
        let network = build_river_network(&mut heights);
        let water = &network.water_levels;
        let adjacent = |i: usize| {
            let x = i % WORLD_X;
            let z = i / WORLD_X;
            [
                (x > 0).then(|| i - 1),
                (x + 1 < WORLD_X).then(|| i + 1),
                (z > 0).then(|| i - WORLD_X),
                (z + 1 < WORLD_Z).then(|| i + WORLD_X),
            ]
            .into_iter()
            .flatten()
        };

        // Mirror actual column filling: below sea level gets baseline
        // ocean water, exactly at sea level does not. Only the real map
        // boundary is an outlet, not a supposedly ocean-like inland bowl.
        let surface = |i: usize| {
            water[i].max(if heights[i] < SEA_LEVEL {
                SEA_LEVEL as u8
            } else {
                0
            })
        };
        let mut seen = vec![false; water.len()];
        let mut queue = VecDeque::new();
        let mut channel_count = 0;
        for (i, &channel_surface) in water.iter().enumerate() {
            if channel_surface > 0 {
                channel_count += 1;
                assert!(
                    heights[i] < i32::from(channel_surface),
                    "water has no channel bed"
                );
            }
            let x = i % WORLD_X;
            let z = i / WORLD_X;
            if surface(i) > 0 && (x == 0 || x + 1 == WORLD_X || z == 0 || z + 1 == WORLD_Z) {
                seen[i] = true;
                queue.push_back(i);
            }
        }
        let mut visited = 0;
        while let Some(i) = queue.pop_front() {
            if water[i] > 0 {
                visited += 1;
            }
            for j in adjacent(i) {
                if surface(j) > 0 && surface(j) >= surface(i) && !seen[j] {
                    seen[j] = true;
                    queue.push_back(j);
                }
            }
        }
        assert!(channel_count > 0);
        assert_eq!(
            visited, channel_count,
            "a river cannot jump across a dry corner"
        );
    }

    #[test]
    fn steepest_descent_accounts_for_diagonal_distance() {
        let mut filled = vec![40; WORLD_X * WORLD_Z];
        let i = 64 * WORLD_X + 64;
        let cardinal = i + 1;
        let diagonal = cardinal + WORLD_X;
        filled[cardinal] = 37;
        filled[diagonal] = 36;
        let mut downstream = vec![u32::MAX; filled.len()];
        route_steepest_descents(&filled, &[i as u32], &mut downstream);
        assert_eq!(
            downstream[i], cardinal as u32,
            "3 blocks of vertical drop in 1 block is steeper than 4 over sqrt(2)"
        );
        filled[diagonal] = 35;
        route_steepest_descents(&filled, &[i as u32], &mut downstream);
        assert_eq!(downstream[i], diagonal as u32);
        // A steep diagonal behind two dry banks is not an open wedge.
        filled[cardinal] = 41;
        filled[i + WORLD_X] = 41;
        filled[i - 1] = 38;
        route_steepest_descents(&filled, &[i as u32], &mut downstream);
        assert_eq!(downstream[i], i as u32 - 1);
    }

    #[test]
    fn fixed_worlds_keep_a_visible_minimum_of_continuous_river_cells() {
        use super::super::{hydrology::erode_heights, terrain::NoiseSet};

        // A river should be a visible network rather than a few isolated
        // blue pixels. This deliberately measures the generated channel
        // strength, not all ocean water or depression fill.
        for seed in [100u64, 42, 2026, 777, 12345] {
            let noise = NoiseSet::new(seed);
            let mut heights: Vec<i32> = (0..WORLD_X * WORLD_Z)
                .map(|i| {
                    let x = (i % WORLD_X) as f32 + 0.5;
                    let z = (i / WORLD_X) as f32 + 0.5;
                    noise.terrain(x, z).height.floor() as i32
                })
                .collect();
            erode_heights(&mut heights, seed);
            let network = build_river_network(&mut heights);
            let cells = network
                .strength
                .iter()
                .filter(|&&strength| strength >= RIVER_CHANNEL)
                .count();
            assert!(
                cells >= 18_000,
                "seed {seed} has only {cells} visible river cells"
            );
        }
    }

    #[test]
    fn moderate_reaches_get_a_natural_one_block_channel_width() {
        let cells = WORLD_X * WORLD_Z;
        let center = 200 * WORLD_X + 200;
        let mut heights = vec![30; cells];
        let filled = vec![35; cells];
        let state = vec![1; cells];
        let accumulation = vec![0; cells];
        let mut bands = RiverBands {
            strength: vec![0.0; cells],
            water_levels: vec![0; cells],
            floor: vec![u8::MAX; cells],
            channel: vec![center as u32],
        };
        bands.strength[center] = 0.9;
        bands.water_levels[center] = 40;
        bands.floor[center] = 41;
        // A reach carrying twice the minimum flow should not remain a single
        // voxel thread; its immediate banks need a one-block water shoulder.
        let mut flow = accumulation;
        flow[center] = RIVER_MIN_ACC * 2;
        widen_primary_channels(&mut heights, &filled, &state, &flow, 1, &mut bands);
        assert!(
            bands.water_levels[center + 1] != 0 || bands.water_levels[center + WORLD_X] != 0,
            "moderate reaches stayed one voxel wide"
        );
    }

    #[test]
    fn fixed_worlds_avoid_excessive_grid_corner_turns() {
        use super::super::{hydrology::erode_heights, terrain::NoiseSet};

        let seed = 100u64;
        let noise = NoiseSet::new(seed);
        let mut heights: Vec<i32> = (0..WORLD_X * WORLD_Z)
            .map(|i| {
                noise
                    .terrain((i % WORLD_X) as f32 + 0.5, (i / WORLD_X) as f32 + 0.5)
                    .height
                    .floor() as i32
            })
            .collect();
        erode_heights(&mut heights, seed);
        let network = build_river_network(&mut heights);
        let wet: Vec<bool> = network
            .water_levels
            .iter()
            .map(|&level| level != 0)
            .collect();
        let mut wet_cells = 0usize;
        let mut unrounded = 0usize;
        for index in 0..wet.len() {
            if !wet[index] {
                continue;
            }
            wet_cells += 1;
            let x = index % WORLD_X;
            let z = index / WORLD_X;
            let neighbors = [
                x > 0 && wet[index - 1],
                x + 1 < WORLD_X && wet[index + 1],
                z > 0 && wet[index - WORLD_X],
                z + 1 < WORLD_Z && wet[index + WORLD_X],
            ];
            let degree = neighbors.iter().filter(|&&present| present).count();
            let diagonal = if neighbors[0] && neighbors[2] {
                x > 0 && z > 0 && wet[index - WORLD_X - 1]
            } else if neighbors[0] && neighbors[3] {
                x > 0 && z + 1 < WORLD_Z && wet[index + WORLD_X - 1]
            } else if neighbors[1] && neighbors[2] {
                x + 1 < WORLD_X && z > 0 && wet[index - WORLD_X + 1]
            } else if neighbors[1] && neighbors[3] {
                x + 1 < WORLD_X && z + 1 < WORLD_Z && wet[index + WORLD_X + 1]
            } else {
                false
            };
            unrounded += usize::from(degree == 2 && !diagonal);
        }
        assert!(wet_cells > 10_000);
        assert!(
            unrounded * 100 <= wet_cells * 7,
            "seed {seed} has too many unrounded river corners: {unrounded}/{wet_cells}"
        );
    }
}
