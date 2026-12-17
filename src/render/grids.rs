use super::*;

// AO entries need only eight bits (four two-bit corner levels). The remaining
// 56 bits of an AtomicU64 hold a generation (8) + face (3) + cell (up to 29)
// key, so the cache remains correct when the world grows to 2048x128x2048.
pub(super) const CACHE_GENERATIONS: u32 = 255;
pub(super) const CACHE_GENERATION_SHIFT: u32 = CELL_BITS + 3;
const _: () = assert!(CACHE_GENERATION_SHIFT + 8 <= 56);

pub(super) struct CacheTable {
    entries: Vec<AtomicU64>,
    bits: u32,
}

impl CacheTable {
    pub(super) fn new(bits: u32) -> Self {
        let entries = (0..1usize << bits).map(|_| AtomicU64::new(0)).collect();
        Self { entries, bits }
    }

    pub(super) fn clear(&self) {
        for entry in &self.entries {
            entry.store(0, Ordering::Relaxed);
        }
    }

    #[inline]
    pub(super) fn get(&self, key: u64) -> Option<u8> {
        let hash = hash_u32((key ^ (key >> 32)) as u32);
        let slot = (hash >> (32 - self.bits)) as usize;
        let packed = self.entries[slot].load(Ordering::Relaxed);
        if packed >> 8 == key {
            Some(packed as u8)
        } else {
            None
        }
    }

    #[inline]
    pub(super) fn set(&self, key: u64, value: u8) {
        let hash = hash_u32((key ^ (key >> 32)) as u32);
        let slot = (hash >> (32 - self.bits)) as usize;
        self.entries[slot].store((key << 8) | value as u64, Ordering::Relaxed);
    }
}

pub(super) struct RayCaches {
    pub(super) generation: u32,
    ao: CacheTable,
}

pub(super) struct WorldGrids {
    key: (u64, usize, u64),
    pub(super) solid_bits: Vec<u64>,
    pub(super) light_classes: Vec<u8>,
    pub(super) column_tops: Vec<u8>,
    pub(super) tile_tops: Vec<u8>,
}

pub(super) const TILE_SHIFT: i32 = 2;
pub(super) const TILE_GRID: usize = crate::world::WORLD_X >> TILE_SHIFT;

// SAFETY: `blocks` must be exactly `WORLD_X * WORLD_Y * WORLD_Z` bytes; `solid`
// must point to a writable buffer of `(cells + 63) / 64` u64 words; `lights` to
// `cells / 4` writable bytes; `columns` to `WORLD_X * WORLD_Z` writable bytes.
// Callers must pass `z < WORLD_Z` and serialize writers touching the same z row.
unsafe fn fill_grid_row(
    blocks: &[u8],
    z: usize,
    solid: *mut u64,
    lights: *mut u8,
    columns: *mut u8,
) {
    let column_base = z << Z_STRIDE_SHIFT;
    for y in 0..crate::world::WORLD_Y {
        let row = column_base + (y << Y_STRIDE_SHIFT);
        for x in 0..crate::world::WORLD_X {
            let index = row + x;
            let block = *blocks.get_unchecked(index);
            if block != AIR {
                *solid.add(index >> 6) |= 1u64 << (index & 63);
            }
            let class = *LIGHT_CLASSES.get_unchecked(block as usize);
            if class != LIGHT_TRANSPARENT {
                *lights.add(index >> 2) |= class << ((index & 3) << 1);
                *columns.add(column_base + x) = y as u8 + 1;
            }
        }
    }
}

// SAFETY: `columns` must point to `WORLD_X * WORLD_Z` initialized bytes and
// `tiles` to `TILE_GRID * TILE_GRID` writable bytes. Callers must pass
// `tz < TILE_GRID` and ensure no other worker writes the same `tz` row.
unsafe fn fill_grid_tile_row(columns: *const u8, tiles: *mut u8, tz: usize) {
    let tile_span = 1usize << TILE_SHIFT;
    let z0 = tz << TILE_SHIFT;
    for tx in 0..TILE_GRID {
        let x0 = tx << TILE_SHIFT;
        let mut top = 0u8;
        for dz in 0..tile_span {
            let row = x0 | ((z0 + dz) << Z_STRIDE_SHIFT);
            for dx in 0..tile_span {
                top = top.max(*columns.add(row + dx));
            }
        }
        *tiles.add(tx + tz * TILE_GRID) = top;
    }
}

impl WorldGrids {
    pub(super) fn new() -> Self {
        Self {
            key: (0, 0, u64::MAX),
            solid_bits: Vec::new(),
            light_classes: Vec::new(),
            column_tops: Vec::new(),
            tile_tops: Vec::new(),
        }
    }

    pub(super) fn sync_parallel(&mut self, world: &World, pool: &WorkerPool) {
        let key = world.render_key();
        if self.key == key && !self.solid_bits.is_empty() {
            return;
        }
        if !self.solid_bits.is_empty()
            && self.key.0 == key.0
            && self.key.1 == key.1
            && key.2 > self.key.2
        {
            if let Some(edits) = world.edits_since(self.key.2) {
                self.apply_edits(edits);
                self.key = key;
                return;
            }
        }
        self.rebuild(world, key, pool);
    }

    fn rebuild(&mut self, world: &World, key: (u64, usize, u64), pool: &WorkerPool) {
        let blocks = world.blocks_raw();
        let cells = blocks.len();
        self.solid_bits.clear();
        self.solid_bits.resize(cells.div_ceil(64), 0);
        self.light_classes.clear();
        self.light_classes.resize(cells.div_ceil(4), 0);
        self.column_tops.clear();
        self.column_tops
            .resize(crate::world::WORLD_X * crate::world::WORLD_Z, 0);
        self.tile_tops.clear();
        self.tile_tops.resize(TILE_GRID * TILE_GRID, 0);
        let solid_addr = self.solid_bits.as_mut_ptr() as usize;
        let lights_addr = self.light_classes.as_mut_ptr() as usize;
        let columns_addr = self.column_tops.as_mut_ptr() as usize;
        let tiles_addr = self.tile_tops.as_mut_ptr() as usize;
        let next_row = AtomicUsize::new(0);
        pool.execute(|_| {
            let solid = solid_addr as *mut u64;
            let lights = lights_addr as *mut u8;
            let columns = columns_addr as *mut u8;
            loop {
                let z = next_row.fetch_add(1, Ordering::Relaxed);
                if z >= crate::world::WORLD_Z {
                    break;
                }
                // SAFETY: `WorkerPool::execute` runs synchronously and grid
                // buffers are not resized until it returns. Each worker claims
                // distinct z rows via `next_row`, so writes to `solid`/`lights`
                // bit-packed rows and `columns` are disjoint and in bounds.
                unsafe {
                    fill_grid_row(blocks, z, solid, lights, columns);
                }
            }
        });
        let next_tile_row = AtomicUsize::new(0);
        pool.execute(|_| {
            let columns = columns_addr as *const u8;
            let tiles = tiles_addr as *mut u8;
            loop {
                let tz = next_tile_row.fetch_add(1, Ordering::Relaxed);
                if tz >= TILE_GRID {
                    break;
                }
                // SAFETY: The prior `execute` call has completed, so
                // `column_tops` is fully initialized and still allocated. Each
                // worker claims distinct tz rows, and `tile_tops` indexing is
                // bounded by `TILE_GRID * TILE_GRID`.
                unsafe {
                    fill_grid_tile_row(columns, tiles, tz);
                }
            }
        });
        self.key = key;
    }

    fn apply_edits(&mut self, edits: &[(u32, u8)]) {
        for &(cell, id) in edits {
            let at = cell as usize;
            let x = at & X_MASK;
            let z = (at >> Z_STRIDE_SHIFT) & Z_MASK;
            let y = at >> Y_STRIDE_SHIFT;
            let solid_mask = 1u64 << (at & 63);
            if id != AIR {
                self.solid_bits[at >> 6] |= solid_mask;
            } else {
                self.solid_bits[at >> 6] &= !solid_mask;
            }
            let shift = (at & 3) << 1;
            let old_class = (self.light_classes[at >> 2] >> shift) & 3;
            let new_class = LIGHT_CLASSES[id as usize];
            if old_class == new_class {
                continue;
            }
            self.light_classes[at >> 2] =
                (self.light_classes[at >> 2] & !(3 << shift)) | (new_class << shift);
            let column = x | (z << Z_STRIDE_SHIFT);
            let old_top = self.column_tops[column];
            if new_class != LIGHT_TRANSPARENT {
                let top = y as u8 + 1;
                if top > old_top {
                    self.column_tops[column] = top;
                    self.refresh_tile(x, z);
                }
            } else if old_top == y as u8 + 1 {
                let mut top = 0u8;
                for yy in (0..y).rev() {
                    let index = column | (yy << Y_STRIDE_SHIFT);
                    let class = (self.light_classes[index >> 2] >> ((index & 3) << 1)) & 3;
                    if class != LIGHT_TRANSPARENT {
                        top = yy as u8 + 1;
                        break;
                    }
                }
                self.column_tops[column] = top;
                self.refresh_tile(x, z);
            }
        }
    }

    fn refresh_tile(&mut self, x: usize, z: usize) {
        let tx = x >> TILE_SHIFT;
        let tz = z >> TILE_SHIFT;
        let mut top = 0u8;
        let x0 = tx << TILE_SHIFT;
        let z0 = tz << TILE_SHIFT;
        for dz in 0..(1usize << TILE_SHIFT) {
            for dx in 0..(1usize << TILE_SHIFT) {
                let column = (x0 + dx) | ((z0 + dz) << Z_STRIDE_SHIFT);
                top = top.max(self.column_tops[column]);
            }
        }
        self.tile_tops[tx + tz * TILE_GRID] = top;
    }
}

impl RayCaches {
    pub(super) fn new() -> Self {
        Self {
            generation: 0,
            ao: CacheTable::new(15),
        }
    }

    pub(super) fn begin_frame(&mut self) {
        self.generation += 1;
        if self.generation > CACHE_GENERATIONS {
            self.generation = 1;
            self.ao.clear();
        }
    }

    #[inline]
    pub(super) fn face_key(&self, cell: u32, face: u32) -> u64 {
        ((self.generation as u64) << CACHE_GENERATION_SHIFT)
            | ((face as u64) << CELL_BITS)
            | cell as u64
    }
}

#[inline]
pub(super) fn cell_id(x: i32, y: i32, z: i32) -> Option<u32> {
    if (x as u32) < crate::world::WORLD_X as u32
        && (z as u32) < crate::world::WORLD_Z as u32
        && (y as u32) < crate::world::WORLD_Y as u32
    {
        Some((x as u32) | ((z as u32) << Z_STRIDE_SHIFT) | ((y as u32) << Y_STRIDE_SHIFT))
    } else {
        None
    }
}

#[inline]
pub(super) fn ao_tangents(axis: u8) -> (Vec3, Vec3) {
    match axis {
        0 => (Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 0.0)),
        1 => (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        _ => (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
    }
}

#[inline]
pub(super) fn hit_face(
    entry_axis: u8,
    entry_sign: i32,
    hit_pos: Vec3,
    bx: i32,
    by: i32,
    bz: i32,
) -> (FaceInfo, f32, f32) {
    let fx = (hit_pos.x - bx as f32).clamp(0.0, 1.0);
    let fy = (hit_pos.y - by as f32).clamp(0.0, 1.0);
    let fz = (hit_pos.z - bz as f32).clamp(0.0, 1.0);
    match entry_axis {
        0 => (
            FaceInfo {
                axis: 0,
                neg: entry_sign > 0,
            },
            fz,
            fy,
        ),
        1 => (
            FaceInfo {
                axis: 1,
                neg: entry_sign > 0,
            },
            fx,
            fz,
        ),
        2 => (
            FaceInfo {
                axis: 2,
                neg: entry_sign > 0,
            },
            fx,
            fy,
        ),
        _ => (
            FaceInfo {
                axis: 1,
                neg: false,
            },
            0.5,
            0.5,
        ),
    }
}

#[inline]
pub(super) fn world_solid_at(world: &World, x: i32, y: i32, z: i32) -> bool {
    blocks_light(world.voxel_ray(x, y, z))
}

#[inline]
pub(super) fn ao_levels(
    world: &World,
    bx: i32,
    by: i32,
    bz: i32,
    normal: Vec3,
    face_axis: u8,
) -> [u8; 4] {
    let base = Vec3::new(bx as f32, by as f32, bz as f32) + normal;
    let (tu, tv) = ao_tangents(face_axis);
    let solid = |p: Vec3| -> bool {
        world_solid_at(
            world,
            p.x.floor() as i32,
            p.y.floor() as i32,
            p.z.floor() as i32,
        )
    };
    let corner = |su: i32, sv: i32| -> u8 {
        let side1 = solid(base + tu * su as f32);
        let side2 = solid(base + tv * sv as f32);
        let both = solid(base + tu * su as f32 + tv * sv as f32);
        let level = if side1 && side2 {
            0
        } else {
            3 - (side1 as i32 + side2 as i32 + both as i32)
        };
        level.clamp(0, 3) as u8
    };
    [corner(-1, -1), corner(1, -1), corner(-1, 1), corner(1, 1)]
}

#[inline]
pub(super) fn ao_value(levels: [u8; 4], u: f32, v: f32) -> f32 {
    const LEVEL_VALUES: [f32; 4] = [0.46, 0.64, 0.83, 1.0];
    let u = u.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let a00 = LEVEL_VALUES[levels[0] as usize];
    let a10 = LEVEL_VALUES[levels[1] as usize];
    let a01 = LEVEL_VALUES[levels[2] as usize];
    let a11 = LEVEL_VALUES[levels[3] as usize];
    let bottom = mix(a00, a10, u);
    let top = mix(a01, a11, u);
    mix(bottom, top, v)
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn ambient_occlusion(
    env: &TraceEnv,
    bx: i32,
    by: i32,
    bz: i32,
    normal: Vec3,
    face_axis: u8,
    u: f32,
    v: f32,
) -> f32 {
    if let Some(cell) = cell_id(bx, by, bz) {
        let component = match face_axis {
            0 => normal.x,
            1 => normal.y,
            _ => normal.z,
        };
        let face = face_axis as u32 * 2 + u32::from(component < 0.0);
        let key = env.caches.face_key(cell, face);
        if let Some(packed) = env.caches.ao.get(key) {
            let packed = packed as u32;
            let levels = [
                (packed & 3) as u8,
                ((packed >> 2) & 3) as u8,
                ((packed >> 4) & 3) as u8,
                ((packed >> 6) & 3) as u8,
            ];
            return ao_value(levels, u, v);
        }
        let levels = ao_levels(env.world, bx, by, bz, normal, face_axis);
        let packed = (levels[0] as u32
            | (levels[1] as u32) << 2
            | (levels[2] as u32) << 4
            | (levels[3] as u32) << 6) as u8;
        env.caches.ao.set(key, packed);
        return ao_value(levels, u, v);
    }
    let levels = ao_levels(env.world, bx, by, bz, normal, face_axis);
    ao_value(levels, u, v)
}

pub(super) fn foliage(block: u8) -> bool {
    matches!(
        block,
        LEAVES | PINE_LEAVES | BIRCH_LEAVES | JUNGLE_LEAVES | ACACIA_LEAVES | DARK_OAK_LEAVES
    ) || is_environment_plant(block)
}
