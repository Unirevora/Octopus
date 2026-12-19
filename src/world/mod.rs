use crate::block::*;
use crate::math::{fnv1a64, smoothstep, Vec3, TAU};

pub const WORLD_X: usize = 2048;
pub const WORLD_Y: usize = 128;
pub const WORLD_Z: usize = 2048;
pub const SEA_LEVEL: i32 = 22;
pub const SEA_SURFACE: f32 = 23.0;
pub const DEFAULT_SEED: u64 = 100;
pub const SAVE_VERSION: u16 = 4;
const SAVE_MAGIC: &[u8; 4] = b"OCTO";
pub const Z_STRIDE_SHIFT: u32 = WORLD_X.trailing_zeros();
pub const Y_STRIDE_SHIFT: u32 = (WORLD_X * WORLD_Z).trailing_zeros();
pub const CELL_BITS: u32 = Y_STRIDE_SHIFT + WORLD_Y.trailing_zeros();
pub const X_MASK: usize = WORLD_X - 1;
pub const Z_MASK: usize = WORLD_Z - 1;
pub const COLUMN_MASK: usize = (1usize << Y_STRIDE_SHIFT) - 1;
const MAX_EDIT_LOG: usize = 65_536;

const _: () = assert!(WORLD_X.is_power_of_two());
const _: () = assert!(WORLD_Y.is_power_of_two());
const _: () = assert!(WORLD_Z.is_power_of_two());
const _: () = assert!(CELL_BITS <= 29);

mod biome;
pub use biome::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub block: u8,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub normal: Vec3,
    pub dist: f32,
}

#[derive(Clone, Debug)]
pub struct SaveMeta {
    pub player_pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    pub hour: f32,
    pub time_frozen: bool,
    pub page: usize,
    pub slot: usize,
    pub mined: u64,
    pub placed: u64,
    pub play_seconds: f64,
}

impl Default for SaveMeta {
    fn default() -> Self {
        Self {
            player_pos: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            flying: false,
            hour: 16.8,
            time_frozen: false,
            page: 0,
            slot: 0,
            mined: 0,
            placed: 0,
            play_seconds: 0.0,
        }
    }
}

mod terrain;
use terrain::*;

mod hydrology;
use hydrology::*;

mod rivers;
#[cfg(test)]
use rivers::*;

mod column;
use column::*;

#[derive(Clone, Debug)]
pub struct SpawnPoint {
    pub pos: Vec3,
    pub yaw: f32,
}

#[derive(Clone)]
pub struct World {
    pub seed: u64,
    blocks: Vec<u8>,
    revision: u64,
    noises: NoiseSet,
    rivers: Vec<f32>,
    rain_shadow: Vec<f32>,
    edits: Vec<(u32, u8)>,
    edit_floor: u64,
}

mod generation;

impl World {
    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 0
            || z < 0
            || y < 0
            || x >= WORLD_X as i32
            || y >= WORLD_Y as i32
            || z >= WORLD_Z as i32
        {
            return AIR;
        }
        self.blocks[index(x as usize, y as usize, z as usize)]
    }

    #[inline]
    pub(crate) fn blocks_raw(&self) -> &[u8] {
        &self.blocks
    }

    /// World lookup for rays: beyond the island, the sea continues forever.
    #[inline]
    pub fn voxel_ray(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            return BEDROCK;
        }
        if y >= WORLD_Y as i32 {
            return AIR;
        }
        if x < 0 || z < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 {
            return if y <= SEA_LEVEL { WATER } else { AIR };
        }
        self.blocks[index(x as usize, y as usize, z as usize)]
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0 && z >= 0 && y >= 0 && x < WORLD_X as i32 && y < WORLD_Y as i32 && z < WORLD_Z as i32
    }

    // Runtime only. Each loaded/generated world owns a distinct block buffer.
    pub fn render_key(&self) -> (u64, usize, u64) {
        (self.seed, self.blocks.as_ptr() as usize, self.revision)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        if !self.in_bounds(x, y, z) {
            return false;
        }
        let cell_index = index(x as usize, y as usize, z as usize);
        let cell = &mut self.blocks[cell_index];
        if *cell != id {
            *cell = id;
            let next_revision = self.revision.wrapping_add(1);
            if self.edits.len() >= MAX_EDIT_LOG {
                self.edits.clear();
                self.edit_floor = next_revision;
            } else {
                self.edits.push((cell_index as u32, id));
            }
            self.revision = next_revision;
        }
        true
    }

    pub fn edits_since(&self, revision: u64) -> Option<&[(u32, u8)]> {
        if revision < self.edit_floor || revision > self.revision {
            return None;
        }
        let start = (revision - self.edit_floor) as usize;
        self.edits.get(start..)
    }

    pub fn from_parts(seed: u64, blocks: Vec<u8>) -> Option<Self> {
        if blocks.len() != WORLD_X * WORLD_Y * WORLD_Z {
            return None;
        }
        let mut rivers = vec![0.0f32; WORLD_X * WORLD_Z];
        for (cell, &block) in blocks.iter().enumerate() {
            if (block == WATER || block == ICE) && (cell >> Y_STRIDE_SHIFT) > SEA_LEVEL as usize {
                rivers[cell & COLUMN_MASK] = 1.0;
            }
        }
        Some(Self {
            seed,
            blocks,
            revision: 0,
            noises: NoiseSet::new(seed),
            rivers,
            rain_shadow: Vec::new(),
            edits: Vec::new(),
            edit_floor: 0,
        })
    }

    pub fn column_top_y(&self, x: i32, z: i32) -> i32 {
        if x < 0 || z < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 {
            return SEA_LEVEL;
        }
        for y in (0..WORLD_Y as i32).rev() {
            let id = self.get(x, y, z);
            if id != AIR && id != WATER {
                return y;
            }
        }
        0
    }

    /// Highest blocking surface at a column (including trees), used to keep cameras above ground.
    pub fn top_surface_y(&self, x: i32, z: i32) -> f32 {
        if x < 0 || z < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 {
            return SEA_SURFACE;
        }
        for y in (0..WORLD_Y as i32).rev() {
            let id = self.get(x, y, z);
            if id != AIR && id != WATER {
                return (y + 1) as f32;
            }
        }
        SEA_SURFACE
    }

    #[inline]
    pub fn solid_for_collision(&self, x: i32, y: i32, z: i32) -> bool {
        if y < 0 {
            return true;
        }
        is_solid(self.get(x, y, z))
    }

    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
        if dir.length_squared() < 1e-10 || max_dist <= 0.0 {
            return None;
        }
        let mut x = origin.x.floor() as i32;
        let mut y = origin.y.floor() as i32;
        let mut z = origin.z.floor() as i32;

        let step_x = if dir.x > 0.0 {
            1
        } else if dir.x < 0.0 {
            -1
        } else {
            0
        };
        let step_y = if dir.y > 0.0 {
            1
        } else if dir.y < 0.0 {
            -1
        } else {
            0
        };
        let step_z = if dir.z > 0.0 {
            1
        } else if dir.z < 0.0 {
            -1
        } else {
            0
        };

        let inv_x = if step_x != 0 {
            1.0 / dir.x.abs()
        } else {
            f32::INFINITY
        };
        let inv_y = if step_y != 0 {
            1.0 / dir.y.abs()
        } else {
            f32::INFINITY
        };
        let inv_z = if step_z != 0 {
            1.0 / dir.z.abs()
        } else {
            f32::INFINITY
        };

        let mut t_max_x = if step_x > 0 {
            ((x + 1) as f32 - origin.x) * inv_x
        } else if step_x < 0 {
            (origin.x - x as f32) * inv_x
        } else {
            f32::INFINITY
        };
        let mut t_max_y = if step_y > 0 {
            ((y + 1) as f32 - origin.y) * inv_y
        } else if step_y < 0 {
            (origin.y - y as f32) * inv_y
        } else {
            f32::INFINITY
        };
        let mut t_max_z = if step_z > 0 {
            ((z + 1) as f32 - origin.z) * inv_z
        } else if step_z < 0 {
            (origin.z - z as f32) * inv_z
        } else {
            f32::INFINITY
        };

        let mut t = 0.0f32;
        let mut axis = 3u8;
        let mut sign = 0i32;

        loop {
            let block = self.voxel_ray(x, y, z);
            if is_targetable(block) && self.in_bounds(x, y, z) {
                let normal = match axis {
                    0 => Vec3::new(-sign as f32, 0.0, 0.0),
                    1 => Vec3::new(0.0, -sign as f32, 0.0),
                    2 => Vec3::new(0.0, 0.0, -sign as f32),
                    _ => -dir.normalized(),
                };
                return Some(RayHit {
                    block,
                    x,
                    y,
                    z,
                    normal,
                    dist: t,
                });
            }

            if t_max_x <= t_max_y && t_max_x <= t_max_z {
                t = t_max_x;
                t_max_x += inv_x;
                x += step_x;
                axis = 0;
                sign = step_x;
            } else if t_max_y <= t_max_z {
                t = t_max_y;
                t_max_y += inv_y;
                y += step_y;
                axis = 1;
                sign = step_y;
            } else {
                t = t_max_z;
                t_max_z += inv_z;
                z += step_z;
                axis = 2;
                sign = step_z;
            }

            if t > max_dist {
                return None;
            }
        }
    }

    fn climate_at_column(&self, x: i32, z: i32, height: i32) -> TerrainSample {
        let sample = self.noises.terrain(x as f32 + 0.5, z as f32 + 0.5);
        let shadow = rain_shadow_at(&self.rain_shadow, x as usize, z as usize);
        sample.with_terrain_context(height as f32, shadow)
    }

    // Saves contain the voxel map, not the exact version of the generator
    // that made it. Reuse actual ground, not an imagined new mountain or
    // ocean at these coordinates, and ignore the built or planted cover.
    fn climate_ground_y(&self, x: i32, z: i32) -> i32 {
        (0..WORLD_Y as i32)
            .rev()
            .find(|&y| {
                matches!(
                    self.get(x, y, z),
                    GRASS
                        | DIRT
                        | STONE
                        | PODZOL
                        | SNOW
                        | SAND
                        | RED_SAND
                        | GRAVEL
                        | CLAY
                        | MUD
                        | MOSS_BLOCK
                        | TERRACOTTA
                        | SANDSTONE
                        | RED_SANDSTONE
                        | BEDROCK
                        | COAL_ORE
                        | IRON_ORE
                        | GOLD_ORE
                        | DIAMOND_ORE
                        | EMERALD_ORE
                        | LAPIS_ORE
                )
            })
            .unwrap_or(SEA_LEVEL - 1)
    }

    pub fn biome_at(&self, fx: f32, fz: f32) -> BiomeInfo {
        let x = fx.floor() as i32;
        let z = fz.floor() as i32;
        if x < 0 || z < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 {
            return biome_info(BIOME_OCEAN);
        }
        let sample = self.climate_at_column(x, z, self.climate_ground_y(x, z));
        let river = self
            .rivers
            .get(z as usize * WORLD_X + x as usize)
            .copied()
            .unwrap_or(0.0);
        biome_info(self.classify_biome(x, z, sample.height, sample.temp, sample.humid, river))
    }

    fn classify_biome(&self, x: i32, z: i32, height: f32, temp: f32, humid: f32, river: f32) -> u8 {
        if height < SEA_LEVEL as f32 && river <= 0.55 {
            match self.get(x, SEA_LEVEL, z) {
                ICE => return BIOME_FROZEN_OCEAN,
                WATER => return BIOME_OCEAN,
                _ => {}
            }
        }
        climate_biome(height, temp, humid, river)
    }

    fn spawn_cover(block: u8) -> bool {
        matches!(
            block,
            SHORT_GRASS | FERN | POPPY | DANDELION | CORNFLOWER | OXEYE_DAISY
        ) && !is_solid(block)
    }

    fn spawn_surface_y(&self, x: i32, z: i32) -> i32 {
        (0..WORLD_Y as i32)
            .rev()
            .find(|&y| {
                let block = self.get(x, y, z);
                !matches!(block, AIR | WATER) && !Self::spawn_cover(block)
            })
            .unwrap_or(0)
    }

    fn spawn_candidate(&self, x: i32, z: i32) -> Option<(f32, f32)> {
        let top_y = self.spawn_surface_y(x, z);
        let top = self.get(x, top_y, z);
        if !matches!(top, GRASS | PODZOL | SNOW | SAND | RED_SAND | DIRT | STONE) {
            return None;
        }
        let feet = (top_y + 1) as f32;
        if feet < (SEA_LEVEL + 2) as f32 || feet > 64.0 {
            return None;
        }
        for dy in 1..=4 {
            let block = self.get(x, top_y + dy, z);
            if block != AIR && !Self::spawn_cover(block) {
                return None;
            }
        }
        let sample = self.climate_at_column(x, z, top_y);
        let river = self
            .rivers
            .get(z as usize * WORLD_X + x as usize)
            .copied()
            .unwrap_or(0.0);
        let biome = self.classify_biome(x, z, sample.height, sample.temp, sample.humid, river);
        let mut score = 0.0;
        score += match biome {
            BIOME_MEADOWS => 8.0,
            BIOME_SAVANNA => 6.2,
            BIOME_TAIGA => 4.2,
            BIOME_FOREST => 3.2,
            BIOME_JUNGLE => 2.6,
            BIOME_SWAMP => 2.1,
            BIOME_SNOWLANDS => 3.4,
            BIOME_HIGHLANDS => 2.2,
            BIOME_BEACH => 1.7,
            BIOME_DESERT => 0.7,
            _ => 0.0,
        };
        let extent = (WORLD_X as f32 - 1.0) * 0.5;
        let dx = (x as f32 - extent) / extent;
        let dz = (z as f32 - extent) / extent;
        let dist = (dx * dx + dz * dz).sqrt();
        score -= dist * 1.2;
        // Favour a reasonably level standing pad instead of a cliff lip or treetop shoulder.
        let mut uneven = 0.0;
        for oz in -1..=1 {
            for ox in -1..=1 {
                if ox == 0 && oz == 0 {
                    continue;
                }
                let nx = (x + ox).clamp(0, WORLD_X as i32 - 1);
                let nz = (z + oz).clamp(0, WORLD_Z as i32 - 1);
                let neighbor_top = self.spawn_surface_y(nx, nz);
                let drop = (neighbor_top - top_y).abs();
                if drop > 1 {
                    uneven += (drop - 1) as f32 * 0.42;
                }
            }
        }
        score -= uneven.min(3.5);
        let mut nearby_canopy = 0.0;
        for (ox, oz) in [
            (-3, 0),
            (3, 0),
            (0, -3),
            (0, 3),
            (-2, -2),
            (2, -2),
            (-2, 2),
            (2, 2),
            (-4, 0),
            (4, 0),
            (0, -4),
            (0, 4),
        ] {
            let nx = (x + ox).clamp(0, WORLD_X as i32 - 1);
            let nz = (z + oz).clamp(0, WORLD_Z as i32 - 1);
            let canopy_top = self.column_top_y(nx, nz);
            if is_tree_block(self.get(nx, canopy_top, nz)) {
                nearby_canopy += 0.65;
            }
        }
        score -= nearby_canopy;
        let water_at = |ox: i32, oz: i32| -> bool {
            let nx = (x + ox).clamp(0, WORLD_X as i32 - 1);
            let nz = (z + oz).clamp(0, WORLD_Z as i32 - 1);
            let neighbor_top = self.spawn_surface_y(nx, nz);
            self.get(nx, neighbor_top, nz) == ICE
                || self.get(nx, neighbor_top + 1, nz) == WATER
                || neighbor_top <= SEA_LEVEL
        };
        for (ox, oz) in [
            (-6, 0),
            (6, 0),
            (0, -6),
            (0, 6),
            (-4, -4),
            (4, -4),
            (-4, 4),
            (4, 4),
        ] {
            if water_at(ox, oz) {
                return None;
            }
        }
        let mut nearby_water = 0.0f32;
        for (ox, oz) in [
            (-10, 0),
            (10, 0),
            (0, -10),
            (0, 10),
            (-7, -7),
            (7, -7),
            (-7, 7),
            (7, 7),
        ] {
            if water_at(ox, oz) {
                nearby_water += 0.34;
            }
        }
        score -= nearby_water.min(2.6);
        if matches!(top, GRASS | PODZOL) {
            score += 0.8;
        }
        Some((score, feet))
    }

    fn view_score(&self, feet_x: f32, feet_y: f32, feet_z: f32, yaw: f32) -> f32 {
        let forward_x = yaw.sin();
        let forward_z = -yaw.cos();
        let mut near_open = 0.0;
        let mut far_land = 0.0;
        let mut far_water = 0.0;
        let mut far_total = 0.0;
        let mut high = 0.0;
        let mut low = 0.0;
        for (dist, weight, near) in [
            (3.0f32, 1.15f32, true),
            (5.0, 1.25, true),
            (8.0, 1.10, true),
            (12.0, 0.90, false),
            (16.0, 0.95, false),
            (21.0, 0.85, false),
            (27.0, 0.72, false),
            (34.0, 0.58, false),
            (42.0, 0.36, false),
        ] {
            let sx = (feet_x + forward_x * dist).floor() as i32;
            let sz = (feet_z + forward_z * dist).floor() as i32;
            if sx < 0 || sz < 0 || sx >= WORLD_X as i32 || sz >= WORLD_Z as i32 {
                if !near {
                    far_water += weight * 0.72;
                    far_total += weight;
                }
                continue;
            }
            let top_y = self.column_top_y(sx, sz);
            let top = self.get(sx, top_y, sz);
            let water = top == WATER || top == ICE || top_y <= SEA_LEVEL;
            let surface_y = (top_y + 1) as f32;
            let delta = surface_y - feet_y;
            let canopy = is_tree_block(top);
            if near {
                if water {
                    near_open -= weight * if dist <= 5.0 { 1.75 } else { 1.15 };
                } else if canopy && delta > 0.4 {
                    near_open -= weight * (1.25 + delta.min(5.0) * 0.32);
                } else if delta > 1.2 {
                    near_open -= weight * (delta - 1.2).min(9.0) * 0.72;
                } else if delta < 0.0 {
                    near_open += weight * (-delta).min(3.0) * 0.24;
                } else {
                    near_open += weight * 0.28;
                }
            } else {
                far_total += weight;
                if water {
                    far_water += weight;
                } else {
                    far_land += weight;
                    if canopy {
                        high += weight * 0.22;
                    }
                    if delta > 0.8 {
                        high += weight * (delta - 0.8).min(15.0) / 15.0;
                    } else if delta < -1.0 {
                        low += weight * (-delta - 1.0).min(10.0) / 10.0;
                    }
                }
            }
        }
        let land_ratio = if far_total > 0.0 {
            far_land / far_total
        } else {
            0.0
        };
        // A lake or inlet is at its best when framed by land and skyline, not as an empty ocean.
        let framed_water = smoothstep(0.38, 0.66, land_ratio);
        let mixed_water = far_water.min(11.0) * framed_water * 0.72;
        let relief = high * 0.82 + low * 0.26;
        let open_ocean_penalty = if land_ratio < 0.28 {
            -8.0
        } else if land_ratio < 0.46 {
            -4.0
        } else {
            0.0
        };
        near_open * 1.12 + mixed_water * 1.40 + relief + open_ocean_penalty
    }

    pub fn find_spawn(&self) -> SpawnPoint {
        let mut candidates: Vec<(f32, i32, i32, f32)> = Vec::new();
        let margin_x = (WORLD_X / 5) as i32;
        let margin_z = (WORLD_Z / 5) as i32;
        let step = ((WORLD_X / 128).max(4)) as i32;
        let mut z = margin_z;
        while z < WORLD_Z as i32 - margin_z {
            let mut x = margin_x;
            while x < WORLD_X as i32 - margin_x {
                if let Some((score, feet)) = self.spawn_candidate(x, z) {
                    candidates.push((score, x, z, feet));
                }
                x += step;
            }
            z += step;
        }
        candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        candidates.truncate(96);

        let mut best: Option<(f32, SpawnPoint)> = None;
        for (base_score, x, z, feet) in candidates {
            let feet_x = x as f32 + 0.5;
            let feet_z = z as f32 + 0.5;
            for step in 0..32 {
                let yaw = step as f32 / 32.0 * TAU;
                let score = base_score + self.view_score(feet_x, feet, feet_z, yaw);
                if best.as_ref().is_none_or(|(s, _)| score > *s) {
                    best = Some((
                        score,
                        SpawnPoint {
                            pos: Vec3::new(feet_x, feet, feet_z),
                            yaw,
                        },
                    ));
                }
            }
        }
        if let Some((_, spawn)) = best {
            return spawn;
        }

        let coarse = ((WORLD_X / 256).max(2)) as i32;
        for z in (2..WORLD_Z as i32 - 2).step_by(coarse as usize) {
            for x in (2..WORLD_X as i32 - 2).step_by(coarse as usize) {
                let top_y = self.column_top_y(x, z);
                if top_y > SEA_LEVEL + 1 && self.get(x, top_y, z) != LEAVES {
                    return SpawnPoint {
                        pos: Vec3::new(x as f32 + 0.5, (top_y + 1) as f32, z as f32 + 0.5),
                        yaw: 0.0,
                    };
                }
            }
        }
        for z in 2..WORLD_Z as i32 - 2 {
            for x in 2..WORLD_X as i32 - 2 {
                let top_y = self.column_top_y(x, z);
                if top_y > SEA_LEVEL + 1 && self.get(x, top_y, z) != LEAVES {
                    return SpawnPoint {
                        pos: Vec3::new(x as f32 + 0.5, (top_y + 1) as f32, z as f32 + 0.5),
                        yaw: 0.0,
                    };
                }
            }
        }
        let center = (WORLD_X as f32 - 1.0) * 0.5 + 0.5;
        SpawnPoint {
            pos: Vec3::new(center, SEA_SURFACE + 2.0, center),
            yaw: 0.0,
        }
    }
}

mod flora;
use flora::*;

mod save;
pub(crate) use save::replace_file;
#[allow(unused_imports)]
pub use save::save_world;
pub use save::{
    backup_world, build_save_file, decode_save_blocks, encode_save_blocks, load_world,
    write_save_file_atomic,
};

pub fn seed_from_text(text: &str) -> u64 {
    if let Ok(value) = text.trim().parse::<u64>() {
        return value;
    }
    let trimmed = text.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if let Ok(value) = u64::from_str_radix(hex, 16) {
            return value;
        }
    }
    fnv1a64(trimmed.as_bytes())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod climate_queries;
