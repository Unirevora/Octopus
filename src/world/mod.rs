use crate::block::*;
use crate::math::{fnv1a64, Vec3};

pub const WORLD_X: usize = 2048;
pub const WORLD_Y: usize = 128;
pub const WORLD_Z: usize = 2048;
pub const SEA_LEVEL: i32 = 22;
pub const SEA_SURFACE: f32 = 23.0;
pub const DEFAULT_SEED: u64 = 100;
pub const SAVE_VERSION: u16 = 5;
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
    pub block: BlockId,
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
    pub hotbar: [Option<BlockId>; 9],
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
            hotbar: [None; 9],
            slot: 0,
            mined: 0,
            placed: 0,
            play_seconds: 0.0,
        }
    }
}

mod weather;
use generation::index;
use weather::{NoiseSet, SHADOW_CELLS};

#[derive(Clone, Debug)]
pub struct SpawnPoint {
    pub pos: Vec3,
    pub yaw: f32,
}

#[derive(Clone)]
pub struct World {
    pub seed: u64,
    blocks: storage::BlockBuffer,
    extended: ExtendedBlocks,
    revision: u64,
    noises: NoiseSet,
    rivers: Vec<f32>,
    rain_shadow: Vec<f32>,
    edits: Vec<(u32, BlockId)>,
    edit_floor: u64,
}

mod generation;
mod storage;
use storage::ExtendedBlocks;
use storage::EXTENDED;

impl World {
    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> BlockId {
        if x < 0
            || z < 0
            || y < 0
            || x >= WORLD_X as i32
            || y >= WORLD_Y as i32
            || z >= WORLD_Z as i32
        {
            return AIR;
        }
        let index = index(x as usize, y as usize, z as usize);
        self.resolve_block(index, self.blocks[index])
    }

    #[inline]
    pub(crate) fn blocks_raw(&self) -> &[u8] {
        &self.blocks
    }

    /// World lookup for rays: beyond the island, the sea continues forever.
    #[inline]
    pub fn voxel_ray(&self, x: i32, y: i32, z: i32) -> BlockId {
        if y < 0 {
            return BEDROCK;
        }
        if y >= WORLD_Y as i32 {
            return AIR;
        }
        if x < 0 || z < 0 || x >= WORLD_X as i32 || z >= WORLD_Z as i32 {
            return if y <= SEA_LEVEL { WATER } else { AIR };
        }
        let index = index(x as usize, y as usize, z as usize);
        self.resolve_block(index, self.blocks[index])
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0 && z >= 0 && y >= 0 && x < WORLD_X as i32 && y < WORLD_Y as i32 && z < WORLD_Z as i32
    }

    // Runtime only. Identity is independent of the backing allocation.
    pub fn render_key(&self) -> (u64, usize, u64) {
        (self.seed, self.blocks.id(), self.revision)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[inline]
    pub(crate) fn resolve_block(&self, index: usize, raw: u8) -> BlockId {
        if raw == EXTENDED {
            self.extended.get(index)
        } else {
            BlockId::from(raw)
        }
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, id: BlockId) -> bool {
        if !is_valid_id(id) || !self.in_bounds(x, y, z) {
            return false;
        }
        let cell_index = index(x as usize, y as usize, z as usize);
        let old = self.blocks[cell_index];
        if self.resolve_block(cell_index, old) != id {
            self.blocks[cell_index] = if id >= BlockId::from(EXTENDED) {
                self.extended.insert(cell_index, id);
                EXTENDED
            } else {
                if old == EXTENDED {
                    self.extended.remove(cell_index);
                }
                id as u8
            };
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

    pub fn edits_since(&self, revision: u64) -> Option<&[(u32, BlockId)]> {
        if revision < self.edit_floor || revision > self.revision {
            return None;
        }
        let start = (revision - self.edit_floor) as usize;
        self.edits.get(start..)
    }

    #[cfg(test)]
    pub fn from_parts(seed: u64, blocks: Vec<u8>) -> Option<Self> {
        Self::from_legacy(seed, blocks)
    }

    fn from_legacy(seed: u64, blocks: Vec<u8>) -> Option<Self> {
        if blocks.len() != WORLD_X * WORLD_Y * WORLD_Z {
            return None;
        }
        let mut rivers = vec![0.0f32; WORLD_X * WORLD_Z];
        for (y, layer) in blocks
            .as_chunks::<{ WORLD_X * WORLD_Z }>()
            .0
            .iter()
            .enumerate()
            .skip(SEA_LEVEL as usize + 1)
        {
            for (row, cells) in layer.as_chunks::<WORLD_X>().0.iter().enumerate() {
                if cells.contains(&(WATER as u8)) || cells.contains(&(ICE as u8)) {
                    for (x, &block) in cells.iter().enumerate() {
                        let column = row * WORLD_X + x;
                        // A solid, snow-capped ice spire is not an elevated river.
                        let frozen_surface = block == ICE as u8
                            && !matches!(
                                blocks
                                    .get(((y + 1) << Y_STRIDE_SHIFT) + column)
                                    .copied()
                                    .map(BlockId::from),
                                Some(ICE | SNOW)
                            );
                        if block == WATER as u8 || frozen_surface {
                            rivers[column] = 1.0;
                        }
                    }
                }
            }
        }
        Some(Self::loaded(
            seed,
            blocks,
            ExtendedBlocks::default(),
            rivers,
            Vec::new(),
        ))
    }

    fn loaded(
        seed: u64,
        blocks: Vec<u8>,
        extended: ExtendedBlocks,
        rivers: Vec<f32>,
        rain_shadow: Vec<f32>,
    ) -> Self {
        Self {
            seed,
            blocks: blocks.into(),
            extended,
            revision: 0,
            noises: NoiseSet::new(seed),
            rivers,
            rain_shadow,
            edits: Vec::new(),
            edit_floor: 0,
        }
    }

    fn column_surface(&self, x: i32, z: i32) -> Option<i32> {
        let column = index(x as usize, 0, z as usize);
        (0..WORLD_Y)
            .rev()
            .find(|&y| {
                let raw = self.blocks[(y << Y_STRIDE_SHIFT) + column];
                raw != AIR as u8 && raw != WATER as u8
            })
            .map(|y| y as i32)
    }

    pub fn column_top_y(&self, x: i32, z: i32) -> i32 {
        if !self.in_bounds(x, 0, z) {
            return SEA_LEVEL;
        }
        self.column_surface(x, z).unwrap_or(0)
    }

    /// Highest blocking surface at a column (including trees), used to keep cameras above ground.
    pub fn top_surface_y(&self, x: i32, z: i32) -> f32 {
        if !self.in_bounds(x, 0, z) {
            return SEA_SURFACE;
        }
        self.column_surface(x, z)
            .map_or(SEA_SURFACE, |y| (y + 1) as f32)
    }

    #[inline]
    pub fn occludes_particle(&self, point: Vec3) -> bool {
        let (x, y, z) = (
            point.x.floor() as i32,
            point.y.floor() as i32,
            point.z.floor() as i32,
        );
        if y < 0 {
            return true;
        }
        let id = self.get(x, y, z);
        if id < SHAPE_START {
            return is_solid(id);
        }
        let p = point - Vec3::new(x as f32, y as f32, z as f32);
        crate::geometry::visual_boxes(self, x, y, z, id)
            .iter()
            .any(|b| {
                p.x >= b.min.x
                    && p.x < b.max.x
                    && p.y >= b.min.y
                    && p.y < b.max.y
                    && p.z >= b.min.z
                    && p.z < b.max.z
            })
    }

    pub(crate) fn shaped_cells(&self) -> impl Iterator<Item = (u32, BlockId)> + '_ {
        self.extended.shaped_cells()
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
                if shape(block) == Shape::Cube {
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
                let local = origin - Vec3::new(x as f32, y as f32, z as f32);
                if let Some(hit) = crate::geometry::visual_boxes(self, x, y, z, block)
                    .intersect(local, dir, max_dist)
                {
                    return Some(RayHit {
                        block,
                        x,
                        y,
                        z,
                        normal: hit.normal(),
                        dist: hit.dist,
                    });
                }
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
                        | DEEPSLATE
                        | GRANITE
                        | DIORITE
                        | ANDESITE
                        | CALCITE
                        | TUFF
                        | BASALT
                        | SMOOTH_BASALT
                        | PACKED_MUD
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
        let altitude = self.climate_ground_y(x, z);
        let river = self.rivers[z as usize * WORLD_X + x as usize] > RIVER_BIOME_THRESHOLD;
        if !river && altitude < SEA_LEVEL {
            match self.get(x, SEA_LEVEL, z) {
                ICE => return biome_info(BIOME_FROZEN_OCEAN),
                WATER => return biome_info(BIOME_OCEAN),
                _ => {}
            }
        }
        let climate = self
            .noises
            .climate(x as usize, z as usize, altitude, &self.rain_shadow);
        biome_info(region(altitude, climate, river))
    }
}

mod spawn;

mod save;
mod save_sections;
pub(crate) use save::replace_file;
#[allow(unused_imports)]
pub use save::save_world;
pub use save::{
    backup_world, build_save_file, load_world, load_world_versioned, write_save_file_atomic,
};
pub(crate) use save_sections::{SaveSections, WorldSnapshot};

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
