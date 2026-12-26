//! First build the relief and drain it, then decide climate, soils and
//! underground rock. A final, ordered pass grows canopy over rooted plants.
use super::{region, NoiseSet, World, SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z};
use crate::block::*;
use crate::math::{hash2_i, Perlin};
use crate::parallel::WorkerPool;
use std::sync::Mutex;
mod karst;
mod land;
mod outcrops;
mod sediment;
mod watershed;
mod woodland;

#[derive(Clone, Copy, Default)]
struct Site {
    y: u8,
    water: u8,
    region: u8,
    soil: u8,
    slope: u8,
}
const AREA: usize = WORLD_X * WORLD_Z;

pub(super) fn index(x: usize, y: usize, z: usize) -> usize {
    y * AREA + z * WORLD_X + x
}

fn byte(block: BlockId) -> u8 {
    assert!(block < u8::MAX as BlockId);
    block as u8
}

// Rows of voxels live in separate horizontal slices. Dispatch disjoint
// slices instead of sharing a writable pointer between worker threads.
fn rows<T: Send>(
    pool: &WorkerPool,
    items: impl Iterator<Item = T> + Send,
    f: impl Fn(usize, T) + Sync,
) {
    let iter = Mutex::new(items.enumerate());
    pool.execute(|_| loop {
        let Some((z, item)) = iter.lock().unwrap().next() else {
            break;
        };
        f(z, item);
    });
}
fn cross_sections(blocks: &mut [u8]) -> impl Iterator<Item = [&mut [u8; WORLD_X]; WORLD_Y]> {
    let mut planes = blocks
        .as_chunks_mut::<AREA>()
        .0
        .iter_mut()
        .map(|p| p.as_chunks_mut::<WORLD_X>().0.iter_mut())
        .collect::<Vec<_>>();
    (0..WORLD_Z).map(move |_| std::array::from_fn(|y| planes[y].next().unwrap()))
}

fn relief(seed: u64, pool: &WorkerPool) -> (Vec<f32>, Vec<u8>) {
    let divide = land::Divide::new(seed);
    let mut bed = vec![0.0; AREA];
    rows(
        pool,
        bed.as_chunks_mut::<WORLD_X>().0.iter_mut(),
        |z, row| {
            for (x, h) in row.iter_mut().enumerate() {
                *h = divide.elevation(x, z);
            }
        },
    );
    let water = watershed::carve(seed, &mut bed, divide.swapped);
    (bed, water)
}

impl World {
    pub fn generate(seed: u64) -> Self {
        let threads = std::thread::available_parallelism()
            .map_or(4, usize::from)
            .min(if cfg!(test) { 8 } else { 32 });
        #[cfg(test)]
        {
            static LOCK: Mutex<()> = Mutex::new(());
            static CACHE: std::sync::OnceLock<World> = std::sync::OnceLock::new();
            let generate = || {
                let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
                Self::generate_uncached(seed, threads)
            };
            if seed == super::DEFAULT_SEED {
                return CACHE.get_or_init(generate).clone();
            }
            generate()
        }
        #[cfg(not(test))]
        Self::generate_uncached(seed, threads)
    }

    pub(super) fn generate_uncached(seed: u64, threads: usize) -> Self {
        let pool = WorkerPool::new(threads);
        let (bed, water) = relief(seed, &pool);
        let noises = NoiseSet::new(seed);
        let rain_shadow = noises.rain_shadow(&bed);
        let province = Perlin::new(seed ^ 0xce55_1184);
        let mut blocks = vec![0u8; AREA * WORLD_Y];
        let mut sites = vec![Site::default(); AREA];
        let mut rivers = vec![0.0; AREA];
        let jobs = sites
            .as_chunks_mut::<WORLD_X>()
            .0
            .iter_mut()
            .zip(rivers.as_chunks_mut::<WORLD_X>().0)
            .zip(cross_sections(&mut blocks));
        let salt = (seed ^ (seed >> 32)) as u32;
        rows(&pool, jobs, |z, ((sites, flows), layers)| {
            for x in 0..WORLD_X {
                let i = z * WORLD_X + x;
                let ground = (bed[i] as i32).clamp(4, 101);
                let level = if ground < SEA_LEVEL {
                    water[i].max(SEA_LEVEL as u8)
                } else {
                    water[i]
                };
                let weather = noises.climate(x, z, ground, &rain_shadow);
                let inland = water[i] > 0;
                let biome = region(ground, weather, inland);
                let dx = bed[z * WORLD_X + (x + 3).min(WORLD_X - 1)]
                    - bed[z * WORLD_X + x.saturating_sub(3)];
                let dz = bed[(z + 3).min(WORLD_Z - 1) * WORLD_X + x]
                    - bed[z.saturating_sub(3) * WORLD_X + x];
                let mut site = Site {
                    y: ground as u8,
                    water: level,
                    region: biome,
                    soil: 0,
                    slope: (dx * dx + dz * dz).sqrt() as u8,
                };
                let face = province.noise2(x as f32 * 0.019, z as f32 * 0.019);
                site.soil = byte(sediment::soil(site, face));
                sites[x] = site;
                flows[x] = if inland { 1.0 } else { 0.0 };
                let random = hash2_i(x as i32, z as i32, salt);
                sediment::fill(site, face, random, weather.temp, |y, id| {
                    layers[y][x] = byte(id)
                });
            }
        });
        drop(bed);
        drop(water);
        karst::dig(&mut blocks, &sites, seed);
        outcrops::build(&mut blocks, &mut sites, seed);
        woodland::grow(&mut blocks, &sites, seed, &pool);
        Self {
            seed,
            blocks: blocks.into(),
            extended: Default::default(),
            revision: 0,
            noises,
            rivers,
            rain_shadow,
            edits: Vec::new(),
            edit_floor: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn seeded_basins_keep_their_coast_and_grade_every_branch_to_the_sea() {
        let pool = WorkerPool::new(4);
        for seed in [100, 42, 2026, 777, 12345] {
            let (bed, water) = relief(seed, &pool);
            let mut land = 0;
            let mut hills = 0;
            let mut seen = vec![false; AREA];
            let mut q = VecDeque::new();
            let mut wet = 0;
            for (i, &level) in water.iter().enumerate() {
                let h = bed[i];
                let x = i % WORLD_X;
                let z = i / WORLD_X;
                assert!(
                    (3.0..100.0).contains(&h),
                    "seed {seed}, {x},{z}: height {h}"
                );
                if x == 0 || x == WORLD_X - 1 || z == 0 || z == WORLD_Z - 1 {
                    assert!(h < SEA_LEVEL as f32);
                }
                land += usize::from(level == 0 && h >= SEA_LEVEL as f32);
                hills += usize::from(h > 64.0);
                if level != 0 {
                    wet += 1;
                    assert!(h < level as f32);
                    if level == SEA_LEVEL as u8 {
                        seen[i] = true;
                        q.push_back(i);
                    }
                }
            }
            assert!(
                (AREA / 4..AREA * 3 / 4).contains(&land),
                "seed {seed}: land {land}"
            );
            assert!(
                hills > 5000 && wet > 18000,
                "seed {seed}: hills {hills}, wet {wet}"
            );
            let mut reached = 0;
            while let Some(i) = q.pop_front() {
                reached += 1;
                for j in [i - 1, i + 1, i - WORLD_X, i + WORLD_X] {
                    if water[j] == 0 {
                        continue;
                    }
                    assert!(water[i].abs_diff(water[j]) <= 1);
                    if !seen[j] && water[j] >= water[i] {
                        seen[j] = true;
                        q.push_back(j);
                    }
                }
            }
            assert_eq!(reached, wet, "seed {seed}: closed river segments");
        }
    }
}
