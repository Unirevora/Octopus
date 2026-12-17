use std::sync::atomic::{AtomicUsize, Ordering};

use crate::block::*;
use crate::math::{hash2_i, hash3_i, hash_u32, hash_unit, smoothstep};
use crate::parallel::WorkerPool;

use super::biome::*;
use super::column::{
    classify_column, fill_column, is_dry, Column, KIND_GRASS, KIND_SAND, KIND_SNOW,
};
use super::flora::*;
use super::hydrology::{build_rain_shadow, erode_heights, rain_shadow_at};
use super::rivers::{build_river_network, RIVER_CHANNEL};
use super::terrain::{NoiseSet, TerrainSample};
use super::{World, SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z};

fn generation_threads() -> usize {
    let auto = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    if cfg!(test) {
        auto.clamp(1, 8)
    } else {
        auto.clamp(1, 32)
    }
}

fn tree_density(biome: u8) -> f32 {
    match biome {
        BIOME_JUNGLE => 0.58,
        BIOME_FOREST => 0.44,
        BIOME_SWAMP => 0.36,
        BIOME_TAIGA => 0.38,
        BIOME_SNOWLANDS => 0.09,
        BIOME_SAVANNA => 0.14,
        BIOME_MEADOWS => 0.058,
        BIOME_HIGHLANDS => 0.055,
        _ => 0.0,
    }
}

fn plant_density(biome: u8) -> f32 {
    match biome {
        BIOME_MEADOWS => 0.58,
        BIOME_FOREST => 0.42,
        BIOME_JUNGLE => 0.54,
        BIOME_SWAMP => 0.46,
        BIOME_TAIGA => 0.28,
        BIOME_SAVANNA => 0.25,
        BIOME_HIGHLANDS => 0.07,
        BIOME_DESERT => 0.07,
        _ => 0.0,
    }
}

impl World {
    pub fn generate(seed: u64) -> Self {
        #[cfg(test)]
        {
            use std::sync::{Mutex, OnceLock};
            static GENERATION_LOCK: Mutex<()> = Mutex::new(());
            static SEED_100: OnceLock<World> = OnceLock::new();
            if seed == super::DEFAULT_SEED {
                if let Some(world) = SEED_100.get() {
                    return world.clone();
                }
                let _guard = GENERATION_LOCK
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                if let Some(world) = SEED_100.get() {
                    return world.clone();
                }
                let world = Self::generate_uncached(seed);
                let _ = SEED_100.set(world.clone());
                return world;
            }
            let _guard = GENERATION_LOCK
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            Self::generate_uncached(seed)
        }
        #[cfg(not(test))]
        {
            Self::generate_uncached(seed)
        }
    }

    fn generate_uncached(seed: u64) -> Self {
        let noises = NoiseSet::new(seed);
        let seed32 = (seed ^ (seed >> 32)) as u32;
        let mut blocks = vec![AIR; WORLD_X * WORLD_Y * WORLD_Z];
        let mut heights = vec![0i32; WORLD_X * WORLD_Z];
        let mut columns = vec![
            Column {
                height: 0,
                kind: KIND_GRASS,
                temp: 0.0,
                humid: 0.0,
                river: 0.0,
                water_level: 0,
                surface: GRASS,
            };
            WORLD_X * WORLD_Z
        ];
        let threads = generation_threads();
        let pool = WorkerPool::new(threads);
        let noises_ref = &noises;
        let heights_addr = heights.as_mut_ptr() as usize;
        let columns_addr = columns.as_mut_ptr() as usize;

        let next_row = AtomicUsize::new(0);
        pool.execute(|_| {
            let heights = heights_addr as *mut i32;
            let columns = columns_addr as *mut Column;
            loop {
                let z = next_row.fetch_add(1, Ordering::Relaxed);
                if z >= WORLD_Z {
                    break;
                }
                for x in 0..WORLD_X {
                    let sample = noises_ref.terrain(x as f32 + 0.5, z as f32 + 0.5);
                    let height = sample.height.floor() as i32;
                    let at = z * WORLD_X + x;
                    unsafe {
                        heights.add(at).write(height);
                        columns.add(at).write(Column {
                            height,
                            kind: KIND_GRASS,
                            temp: sample.temp,
                            humid: sample.humid,
                            river: 0.0,
                            water_level: 0,
                            surface: GRASS,
                        });
                    }
                }
            }
        });
        erode_heights(&mut heights, seed);
        let rain_shadow = build_rain_shadow(&heights);
        let rain_shadow_ref = &rain_shadow;
        let network = build_river_network(&mut heights);
        let rivers = network.strength;
        let rivers_ref = &rivers;
        let water_levels_ref = &network.water_levels;
        let next_row = AtomicUsize::new(0);
        pool.execute(|_| {
            let heights = heights_addr as *const i32;
            let columns = columns_addr as *mut Column;
            let heights_ref = unsafe { std::slice::from_raw_parts(heights, WORLD_X * WORLD_Z) };
            loop {
                let z = next_row.fetch_add(1, Ordering::Relaxed);
                if z >= WORLD_Z {
                    break;
                }
                for x in 0..WORLD_X {
                    let at = z * WORLD_X + x;
                    let raw = unsafe { &*columns.add(at) };
                    let carved_height = heights_ref[at];
                    let shadow = rain_shadow_at(rain_shadow_ref, x, z);
                    let sample = TerrainSample {
                        height: carved_height as f32,
                        temp: (raw.temp + shadow * 0.045).clamp(-1.0, 0.9),
                        humid: (raw.humid - shadow * 0.14).clamp(-1.0, 1.0),
                    };
                    let column = classify_column(
                        noises_ref,
                        x,
                        z,
                        carved_height,
                        sample,
                        rivers_ref[at],
                        water_levels_ref[at] as i32,
                        heights_ref,
                    );
                    unsafe {
                        columns.add(at).write(column);
                    }
                }
            }
        });
        let blocks_addr = blocks.as_mut_ptr() as usize;
        let columns_addr = columns.as_ptr() as usize;
        let next_row = AtomicUsize::new(0);
        pool.execute(|_| {
            let blocks = blocks_addr as *mut u8;
            let columns = columns_addr as *const Column;
            loop {
                let z = next_row.fetch_add(1, Ordering::Relaxed);
                if z >= WORLD_Z {
                    break;
                }
                for x in 0..WORLD_X {
                    let column = unsafe { &*columns.add(z * WORLD_X + x) };
                    fill_column(blocks, noises_ref, seed32, x, z, column);
                }
            }
        });
        drop(pool);

        let mut world = Self {
            seed,
            blocks,
            revision: 0,
            noises,
            rivers,
            rain_shadow,
            edits: Vec::new(),
            edit_floor: 0,
        };
        world.place_features(&columns);
        world.revision = 0;
        world.edits.clear();
        world.edit_floor = 0;
        world
    }

    fn place_features(&mut self, cols: &[Column]) {
        let noises = self.noises.clone();
        let seed = self.seed;
        let seed32 = (seed ^ (seed >> 32)) as u32;
        self.place_trees(cols, &noises, seed32);
        self.place_fallen_trunks(cols, seed32);
        self.place_cacti(cols, seed32);
        self.place_ground_cover(cols, &noises, seed32);
        self.place_boulders(cols, seed32);
    }

    fn place_trees(&mut self, cols: &[Column], noises: &NoiseSet, seed32: u32) {
        // Biome-specific trees on a jittered grid. Densities are per candidate
        // (one per 64 columns), producing closed forests and open savannas.
        const TREE_STEP: i32 = 8;
        let tree_grid_z = (WORLD_Z as i32) / TREE_STEP;
        let tree_grid_x = (WORLD_X as i32) / TREE_STEP;
        for gz in 0..tree_grid_z {
            for gx in 0..tree_grid_x {
                let h = hash2_i(gx, gz, seed32 ^ 0x7ee5);
                let x = 5 + gx * TREE_STEP + (h % 5) as i32;
                let z = 5 + gz * TREE_STEP + ((h >> 8) % 5) as i32;
                if x >= WORLD_X as i32 - 6 || z >= WORLD_Z as i32 - 6 {
                    continue;
                }
                let col = cols[z as usize * WORLD_X + x as usize];
                if col.height <= SEA_LEVEL + 1
                    || col.height >= WORLD_Y as i32 - 12
                    || (col.kind != KIND_GRASS && col.kind != KIND_SNOW)
                    || col.river >= RIVER_CHANNEL
                {
                    continue;
                }
                let biome = column_biome(&col);
                let base_density = tree_density(biome);
                if base_density <= 0.0 {
                    continue;
                }
                if col.kind == KIND_SNOW && (col.height > 80 || col.river > 0.35) {
                    continue;
                }
                let forest_noise =
                    noises
                        .forest
                        .fbm2(x as f32 * 0.011, z as f32 * 0.011, 3, 2.0, 0.5);
                let patch = smoothstep(-0.30, 0.34, forest_noise);
                let grove = (noises
                    .forest
                    .noise2(x as f32 * 0.037 + 17.3, z as f32 * 0.037 - 9.1)
                    * 0.5
                    + 0.5)
                    .clamp(0.0, 1.0);
                let density = base_density * (0.60 + 0.45 * patch) * (0.32 + 0.88 * grove);
                let roll = hash_unit(hash_u32(h ^ 0x51f1_5eed));
                if roll > density {
                    continue;
                }
                let tree_seed = hash3_i(x, col.height, z, seed32 ^ 0x0a4b_1eaf);
                let species_roll = hash_unit(hash_u32(tree_seed ^ 0x51ec_1e55));
                let base_y = col.height;
                match biome {
                    BIOME_JUNGLE => {
                        place_jungle(&mut self.blocks, x, base_y, z, tree_seed);
                    }
                    BIOME_SAVANNA => {
                        if species_roll < 0.82 {
                            place_acacia(&mut self.blocks, x, base_y, z, tree_seed);
                        } else {
                            place_oak(&mut self.blocks, x, base_y, z, 4 + (tree_seed & 3) as i32);
                        }
                    }
                    BIOME_SWAMP => {
                        if species_roll < 0.78 {
                            place_dark_oak(&mut self.blocks, x, base_y, z, tree_seed);
                        } else {
                            place_oak(&mut self.blocks, x, base_y, z, 5 + (tree_seed & 1) as i32);
                        }
                    }
                    BIOME_TAIGA | BIOME_SNOWLANDS => {
                        place_pine(
                            &mut self.blocks,
                            x,
                            base_y,
                            z,
                            7 + ((tree_seed >> 6) % 4) as i32,
                        );
                    }
                    BIOME_HIGHLANDS => {
                        if species_roll < 0.62 {
                            place_pine(
                                &mut self.blocks,
                                x,
                                base_y,
                                z,
                                6 + ((tree_seed >> 6) % 3) as i32,
                            );
                        } else {
                            place_oak(&mut self.blocks, x, base_y, z, 4 + (tree_seed & 3) as i32);
                        }
                    }
                    BIOME_FOREST if col.kind == KIND_SNOW || col.temp < -0.16 => {
                        place_pine(
                            &mut self.blocks,
                            x,
                            base_y,
                            z,
                            7 + ((tree_seed >> 6) % 4) as i32,
                        );
                    }
                    BIOME_FOREST => {
                        if col.humid > 0.20 && species_roll < 0.32 {
                            place_dark_oak(&mut self.blocks, x, base_y, z, tree_seed);
                        } else if species_roll < 0.58 {
                            place_birch(
                                &mut self.blocks,
                                x,
                                base_y,
                                z,
                                5 + ((tree_seed >> 4) % 3) as i32,
                            );
                        } else if col.temp > 0.20 && col.humid > 0.26 && species_roll > 0.90 {
                            place_jungle(&mut self.blocks, x, base_y, z, tree_seed);
                        } else {
                            place_oak(
                                &mut self.blocks,
                                x,
                                base_y,
                                z,
                                4 + ((tree_seed >> 4) % 4) as i32,
                            );
                        }
                    }
                    _ => {
                        if species_roll < 0.46 {
                            place_birch(
                                &mut self.blocks,
                                x,
                                base_y,
                                z,
                                5 + ((tree_seed >> 4) % 2) as i32,
                            );
                        } else {
                            place_oak(
                                &mut self.blocks,
                                x,
                                base_y,
                                z,
                                4 + ((tree_seed >> 4) % 3) as i32,
                            );
                        }
                    }
                }
            }
        }
    }

    fn place_fallen_trunks(&mut self, cols: &[Column], seed32: u32) {
        // Rare fallen trunks break up the tree grid and add forest floor detail.
        const FALLEN_STEP: i32 = 23;
        for gz in 0..(WORLD_Z as i32 / FALLEN_STEP) {
            for gx in 0..(WORLD_X as i32 / FALLEN_STEP) {
                let h = hash2_i(gx, gz, seed32 ^ 0xf411e4);
                let x = 3 + gx * FALLEN_STEP + (h % 15) as i32;
                let z = 3 + gz * FALLEN_STEP + ((h >> 8) % 15) as i32;
                if x >= WORLD_X as i32 - 6 || z >= WORLD_Z as i32 - 6 {
                    continue;
                }
                let col = cols[z as usize * WORLD_X + x as usize];
                let biome = column_biome(&col);
                if !matches!(
                    biome,
                    BIOME_FOREST | BIOME_JUNGLE | BIOME_TAIGA | BIOME_SWAMP
                ) || col.height <= SEA_LEVEL + 1
                    || col.river >= RIVER_CHANNEL
                    || col.kind != KIND_GRASS
                {
                    continue;
                }
                if hash_unit(hash_u32(h ^ 0xfa11_e401)) > 0.17 {
                    continue;
                }
                let (dx, dz) = match h & 3 {
                    0 => (1, 0),
                    1 => (-1, 0),
                    2 => (0, 1),
                    _ => (0, -1),
                };
                let log = match biome {
                    BIOME_JUNGLE => JUNGLE_LOG,
                    BIOME_SWAMP => DARK_OAK_LOG,
                    BIOME_TAIGA => SPRUCE_LOG,
                    _ => LOG,
                };
                let length = 2 + ((h >> 12) % 3) as i32;
                let base_y = col.height;
                let mut placed = 0;
                for step in 0..length {
                    let tx = x + dx * step;
                    let tz = z + dz * step;
                    if tx < 2 || tz < 2 || tx >= WORLD_X as i32 - 2 || tz >= WORLD_Z as i32 - 2 {
                        break;
                    }
                    let ground = cols[tz as usize * WORLD_X + tx as usize].height;
                    if (ground - base_y).abs() > 1 {
                        break;
                    }
                    let y = ground + 1;
                    if blocks_get(&self.blocks, tx, y, tz) != AIR
                        || blocks_get(&self.blocks, tx, y + 1, tz) != AIR
                    {
                        break;
                    }
                    blocks_set(&mut self.blocks, tx, y, tz, log);
                    placed += 1;
                }
                if placed >= 2 && h & 0x8000 != 0 {
                    let moss = base_y + 2;
                    if blocks_get(&self.blocks, x, moss, z) == AIR {
                        blocks_set(&mut self.blocks, x, moss, z, MOSS_BLOCK);
                    }
                }
            }
        }
    }

    fn place_cacti(&mut self, cols: &[Column], seed32: u32) {
        // Cacti in hot sandy badlands.
        const CACTUS_STEP: i32 = 11;
        let cactus_grid_z = (WORLD_Z as i32) / CACTUS_STEP;
        let cactus_grid_x = (WORLD_X as i32) / CACTUS_STEP;
        for gz in 0..cactus_grid_z {
            for gx in 0..cactus_grid_x {
                let h = hash2_i(gx, gz, seed32 ^ 0xca27);
                let x = 4 + gx * CACTUS_STEP + (h % 7) as i32;
                let z = 4 + gz * CACTUS_STEP + ((h >> 8) % 7) as i32;
                if x >= WORLD_X as i32 - 2 || z >= WORLD_Z as i32 - 2 {
                    continue;
                }
                let col = cols[z as usize * WORLD_X + x as usize];
                if col.kind != KIND_SAND
                    || col.height <= SEA_LEVEL + 2
                    || col.river >= RIVER_CHANNEL
                    || !is_dry(col.temp, col.humid, col.height as f32)
                {
                    continue;
                }
                if hash_unit(hash_u32(h ^ 0xc0c7_0505)) > 0.34 {
                    continue;
                }
                let base_y = col.height;
                let height = 3 + ((h >> 16) % 3) as i32;
                let mut placed = false;
                for y in 1..=height {
                    if blocks_get(&self.blocks, x, base_y + y, z) == AIR {
                        blocks_set(&mut self.blocks, x, base_y + y, z, CACTUS);
                        placed = true;
                    }
                }
                if placed && height >= 4 && h & 0x300 == 0 {
                    let arm_y = base_y + 2;
                    let dir = if h & 0x400 == 0 { 1 } else { -1 };
                    if blocks_get(&self.blocks, x + dir, arm_y, z) == AIR
                        && blocks_get(&self.blocks, x + dir, arm_y + 1, z) == AIR
                    {
                        blocks_set(&mut self.blocks, x + dir, arm_y, z, CACTUS);
                        blocks_set(&mut self.blocks, x + dir, arm_y + 1, z, CACTUS);
                    }
                }
            }
        }
    }

    fn place_ground_cover(&mut self, cols: &[Column], noises: &NoiseSet, seed32: u32) {
        // Dense ground cover: flowers, ferns, grasses and woodland mushrooms.
        const PLANT_STEP: i32 = 4;
        let plant_grid_z = (WORLD_Z as i32) / PLANT_STEP;
        let plant_grid_x = (WORLD_X as i32) / PLANT_STEP;
        for gz in 0..plant_grid_z {
            for gx in 0..plant_grid_x {
                let h = hash2_i(gx, gz, seed32 ^ 0x91a7);
                let x = 2 + gx * PLANT_STEP + (h & 3) as i32;
                let z = 2 + gz * PLANT_STEP + ((h >> 8) & 3) as i32;
                if x >= WORLD_X as i32 - 2 || z >= WORLD_Z as i32 - 2 {
                    continue;
                }
                let col = cols[z as usize * WORLD_X + x as usize];
                if col.height <= SEA_LEVEL + 1
                    || col.height >= WORLD_Y as i32 - 2
                    || col.river >= 0.52
                {
                    continue;
                }
                let biome = column_biome(&col);
                let on_dry_ground =
                    col.kind == KIND_SAND && matches!(biome, BIOME_DESERT | BIOME_SAVANNA);
                if col.kind != KIND_GRASS && !on_dry_ground {
                    continue;
                }
                let density = plant_density(biome);
                let plant_cluster = (noises
                    .forest
                    .noise2(x as f32 * 0.045 + 31.0, z as f32 * 0.045 - 17.0)
                    * 0.5
                    + 0.5)
                    .clamp(0.0, 1.0);
                let gate = smoothstep(0.18, 0.72, plant_cluster);
                if density <= 0.0
                    || hash_unit(hash_u32(h ^ 0x7a27_5eed)) > density * (0.42 + 0.68 * gate)
                {
                    continue;
                }
                let base_y = col.height + 1;
                if blocks_get(&self.blocks, x, base_y, z) != AIR {
                    continue;
                }
                let roll =
                    (plant_cluster * 0.72 + hash_unit(hash_u32(h ^ 0x48e0_6e55)) * 0.28).min(0.999);
                let plant = select_plant(biome, roll);
                if plant != AIR {
                    blocks_set(&mut self.blocks, x, base_y, z, plant);
                }
            }
        }
    }

    fn place_boulders(&mut self, cols: &[Column], seed32: u32) {
        // Scattered mossy boulders for foreground detail.
        const BOULDER_STEP: i32 = 12;
        let boulder_grid_z = (WORLD_Z as i32) / BOULDER_STEP;
        let boulder_grid_x = (WORLD_X as i32) / BOULDER_STEP;
        for gz in 0..boulder_grid_z {
            for gx in 0..boulder_grid_x {
                let h = hash2_i(gx, gz, seed32 ^ 0xb01d);
                let x = 5 + gx * BOULDER_STEP + (h % 8) as i32;
                let z = 5 + gz * BOULDER_STEP + ((h >> 8) % 8) as i32;
                if x >= WORLD_X as i32 - 4 || z >= WORLD_Z as i32 - 4 {
                    continue;
                }
                let col = cols[z as usize * WORLD_X + x as usize];
                if col.kind != KIND_GRASS
                    || col.height <= SEA_LEVEL + 3
                    || col.river >= RIVER_CHANNEL
                {
                    continue;
                }
                if hash_unit(hash_u32(h ^ 0xb0d1)) > 0.34 {
                    continue;
                }
                let base_y = col.height + 1;
                let offsets = [
                    (0, 0, 0),
                    (1, 0, 0),
                    (-1, 0, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                    (1, 0, 1),
                    (-1, 0, -1),
                    (0, 1, 0),
                    (1, 1, 0),
                    (0, 1, 1),
                ];
                for (i, &(dx, dy, dz)) in offsets.iter().enumerate() {
                    if i >= 6 + (h as usize % 3) {
                        break;
                    }
                    if blocks_get(&self.blocks, x + dx, base_y + dy, z + dz) == AIR {
                        let moss = hash_unit(hash3_i(x + dx, dy, z + dz, seed32 ^ 0x3055)) < 0.42;
                        blocks_set(
                            &mut self.blocks,
                            x + dx,
                            base_y + dy,
                            z + dz,
                            if moss { MOSSY_COBBLE } else { COBBLE },
                        );
                    }
                }
                let top = base_y + 1;
                if h & 0x3000 == 0 && blocks_get(&self.blocks, x, top, z) == AIR {
                    blocks_set(&mut self.blocks, x, top, z, MOSSY_COBBLE);
                }
            }
        }
    }
}
