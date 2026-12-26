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
    world_key: Option<(u64, usize, u64)>,
}

#[derive(Clone, Copy, PartialEq)]
struct SkylineKey {
    world: (u64, usize, u64),
    pos: Vec3,
    distance: f32,
}

pub(super) struct WorldGrids {
    key: (u64, usize, u64),
    pub(super) solid_bits: Vec<u64>,
    pub(super) light_classes: Vec<u8>,
    pub(super) column_tops: Vec<u8>,
    pub(super) tile_tops: Vec<u8>,
    pub(super) shadow_tops: Vec<u8>,
    pub(super) shadow_rise: u16,
    // ±1 restricts a bound to the forward half-plane of the light on an axis.
    // Zero admits both signs when the source disc straddles an axis.
    pub(super) shadow_direction: [i32; 2],
    shadow_scratch: Vec<u16>,
    skyline_key: Option<SkylineKey>,
    pub(super) occupied_tops: Vec<u8>,
    pub(super) visible_top: i32,
    pub(super) sky_slopes: [[f32; crate::world::WORLD_Y + 1]; 4],
}

// The fourth two-bit class asks shadow rays to intersect actual geometry.
pub(super) const LIGHT_SHAPED: u8 = 3;
pub(super) const TILE_SHIFT: i32 = 2;
pub(super) const TILE_GRID: usize = crate::world::WORLD_X >> TILE_SHIFT;

// Each call fully overwrites its packed word/16 light bytes, even for air.
// Column/group heights instead accumulate as the builder visits ascending Y.
#[inline]
fn pack_grid_word(
    cells: &[u8; 64],
    solid: &mut u64,
    lights: &mut [u8; 16],
    columns: &mut [u8; 64],
    occupied: &mut [u8; 8],
    top: u8,
) {
    let id = cells[0];
    if cells == &[id; 64] {
        *solid = if id == AIR as u8 { 0 } else { u64::MAX };
        let class = LIGHT_CLASSES[id as usize];
        lights.fill(class * 0x55);
        if id != AIR as u8 {
            occupied.fill(top);
        }
        if class != LIGHT_TRANSPARENT {
            columns.fill(top);
        }
        return;
    }

    let mut solid_word = 0u64;
    let light_pairs = lights.as_chunks_mut::<2>().0;
    let column_groups = columns.as_chunks_mut::<8>().0;
    for (g, ids) in cells.as_chunks::<8>().0.iter().enumerate() {
        let id = ids[0];
        if u64::from_ne_bytes(*ids) == u64::from_ne_bytes([id; 8]) {
            let class = LIGHT_CLASSES[id as usize];
            light_pairs[g] = [class * 0x55; 2];
            if id != AIR as u8 {
                solid_word |= 0xff << (8 * g);
                occupied[g] = top;
            }
            if class != LIGHT_TRANSPARENT {
                column_groups[g].fill(top);
            }
        } else {
            let mut mask = 0u64;
            let mut classes = 0u16;
            for (i, &block) in ids.iter().enumerate() {
                let class = LIGHT_CLASSES[block as usize];
                mask |= u64::from(block != AIR as u8) << i;
                classes |= u16::from(class) << (2 * i);
                if class != LIGHT_TRANSPARENT {
                    column_groups[g][i] = top;
                }
            }
            solid_word |= mask << (8 * g);
            if mask != 0 {
                occupied[g] = top;
            }
            light_pairs[g] = classes.to_le_bytes();
        }
    }
    *solid = solid_word;
}

// SAFETY: `blocks` must be exactly `WORLD_X * WORLD_Y * WORLD_Z` bytes; `solid`
// must point to a writable buffer of `(cells + 63) / 64` u64 words; `lights` to
// `cells / 4` writable bytes; `columns` to `WORLD_X * WORLD_Z` writable bytes.
// `occupied` stores one height per group of 8 columns in each row.
// Callers must pass `z < WORLD_Z` and serialize writers touching the same z row.
unsafe fn fill_grid_row(
    blocks: &[u8],
    z: usize,
    solid: *mut u64,
    lights: *mut u8,
    columns: *mut u8,
    occupied: *mut u8,
) {
    use crate::world::{WORLD_X, WORLD_Y};
    const _: () = assert!(WORLD_X.is_multiple_of(64) && WORLD_Y <= u8::MAX as usize);
    let column_base = z << Z_STRIDE_SHIFT;
    // Each worker owns its z slice for every y. Turning only those exact
    // ranges into slices keeps all packing code safe and independent of SIMD.
    let columns = std::slice::from_raw_parts_mut(columns.add(column_base), WORLD_X);
    let occupied = std::slice::from_raw_parts_mut(occupied.add(column_base / 8), WORLD_X / 8);
    let col_groups = columns.as_chunks_mut::<64>().0;
    let occ_groups = occupied.as_chunks_mut::<8>().0;
    for y in 0..WORLD_Y {
        let row = column_base + (y << Y_STRIDE_SHIFT);
        let blocks = &blocks[row..row + WORLD_X];
        let solid = std::slice::from_raw_parts_mut(solid.add(row / 64), WORLD_X / 64);
        let lights = std::slice::from_raw_parts_mut(lights.add(row / 4), WORLD_X / 4);
        let ls = lights.as_chunks_mut::<16>().0;
        for (i, ids) in blocks.as_chunks::<64>().0.iter().enumerate() {
            pack_grid_word(
                ids,
                &mut solid[i],
                &mut ls[i],
                &mut col_groups[i],
                &mut occ_groups[i],
                y as u8 + 1,
            );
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
            shadow_tops: Vec::new(),
            shadow_rise: 0,
            shadow_direction: [0; 2],
            shadow_scratch: Vec::new(),
            skyline_key: None,
            occupied_tops: Vec::new(),
            visible_top: crate::world::WORLD_Y as i32,
            sky_slopes: [[f32::INFINITY; crate::world::WORLD_Y + 1]; 4],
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
                self.apply_edits(edits.iter().copied());
                self.key = key;
                return;
            }
        }
        self.shadow_rise = 0;
        self.rebuild(world, key, pool);
    }

    // Reflection and refraction spend only the primary ray's remaining range.
    // Include their surface offsets, floating-point drift and the outside sea.
    pub(super) fn prepare_visible_top(&mut self, pos: Vec3, distance: f32) -> bool {
        // Rotation, lighting, animation and TAA jitter do not move this bound.
        // Position must match exactly: the fractional origin affects every slope.
        let key = SkylineKey {
            world: self.key,
            pos,
            distance,
        };
        if self.skyline_key == Some(key) {
            return false;
        }
        self.skyline_key = Some(key);
        let radius = distance.ceil() as i32 + 2;
        let bounds = |coord: f32, limit: usize| {
            let c = coord.floor() as i32;
            let last = limit as i32 - 1;
            (
                c.saturating_sub(radius).clamp(0, last) as usize,
                c.saturating_add(radius).clamp(0, last) as usize,
            )
        };
        let (x0, x1) = bounds(pos.x, crate::world::WORLD_X);
        let (z0, z1) = bounds(pos.z, crate::world::WORLD_Z);
        let mut top = crate::world::SEA_LEVEL + 1;
        // Bound the skyline in each X/Z quadrant. For every possible ray
        // height, keep the steepest slope to a higher occupied group.
        // Expand group edges to cover DDA roundoff at voxel boundaries.
        self.sky_slopes.fill([0.0; crate::world::WORLD_Y + 1]);
        for z in z0..=z1 {
            let row = z << (Z_STRIDE_SHIFT - 3);
            let dz = z as f32 - pos.z;
            let near_z = dz.max(-dz - 1.0);
            for group in (x0 >> 3)..=(x1 >> 3) {
                let h = self.occupied_tops[row + group] as usize;
                top = top.max(h as i32);
                let rise = h as f32 - pos.y + 0.01;
                if rise <= 0.0 || h == 0 {
                    continue;
                }
                let dx = (group * 8) as f32 - pos.x;
                let near = near_z.max(dx.max(-dx - 8.0)) - 0.01;
                let slope = if near > 0.0 {
                    rise / near
                } else {
                    f32::INFINITY
                };
                for (q, slopes) in self.sky_slopes.iter_mut().enumerate() {
                    let ahead_x = if q & 1 == 0 { dx + 8.0 } else { -dx };
                    let ahead_z = if q & 2 == 0 { dz + 1.0 } else { -dz };
                    if ahead_x >= -0.01 && ahead_z >= -0.01 {
                        slopes[h - 1] = slopes[h - 1].max(slope);
                    }
                }
            }
        }
        for slopes in &mut self.sky_slopes {
            for y in (0..crate::world::WORLD_Y).rev() {
                slopes[y] = slopes[y].max(slopes[y + 1]);
                if y <= crate::world::SEA_LEVEL as usize {
                    slopes[y] = f32::INFINITY;
                }
            }
        }
        self.visible_top = top;
        true
    }

    // A horizontal tile crossing costs at least "rise" sixteenths of a
    // block in height, measured along the ray's combined X/Z travel.
    // Cache the highest possible blocker after discounting this rise.
    #[cfg(test)]
    pub(super) fn prepare_shadows(&mut self, rise: u16) {
        self.prepare_directional_shadows(rise, [0; 2]);
    }

    pub(super) fn prepare_directional_shadows(&mut self, rise: u16, direction: [i32; 2]) {
        if self.shadow_rise == rise && self.shadow_direction == direction {
            return;
        }
        self.shadow_direction = direction;
        self.shadow_rise = rise;
        if rise == 0 {
            return;
        }
        let [dx, dz] = direction;
        self.shadow_scratch.resize(self.tile_tops.len(), 0);
        self.shadow_tops.resize(self.tile_tops.len(), 0);
        // Leave one sixteenth per crossed tile for finite-precision DDA ties.
        let discount = rise - 1;
        let heights = &mut self.shadow_scratch;
        // Two separable max passes compute max(top - rise * Manhattan distance).
        for (row, tops) in heights
            .as_chunks_mut::<TILE_GRID>()
            .0
            .iter_mut()
            .zip(self.tile_tops.as_chunks::<TILE_GRID>().0)
        {
            if dx > 0 {
                let mut h = 0u16;
                for (dst, &top) in row.iter_mut().zip(tops).rev() {
                    h = h.saturating_sub(discount).max(u16::from(top) * 16);
                    *dst = h;
                }
            } else {
                let mut h = 0u16;
                for (dst, &top) in row.iter_mut().zip(tops) {
                    h = h.saturating_sub(discount).max(u16::from(top) * 16);
                    *dst = h;
                }
                if dx == 0 {
                    h = 0;
                    for dst in row.iter_mut().rev() {
                        h = h.saturating_sub(discount).max(*dst);
                        *dst = h;
                    }
                }
            }
        }
        if dz <= 0 {
            for i in TILE_GRID..heights.len() {
                heights[i] = heights[i].max(heights[i - TILE_GRID].saturating_sub(discount));
            }
        }
        if dz >= 0 {
            for i in (0..heights.len() - TILE_GRID).rev() {
                heights[i] = heights[i].max(heights[i + TILE_GRID].saturating_sub(discount));
            }
        }
        // The first boundary of EACH axis may be arbitrarily close. Get the
        // envelope of the 3x3 neighbourhood: its distance to a blocker is
        // max(|dx|-1,0) + max(|dz|-1,0). Adding two refunds to every height
        // would inflate even the current tile: sky over flat ground would
        // unnecessarily march up to ~17 vertical cells for each sun sample.
        for row in heights.as_chunks_mut::<TILE_GRID>().0 {
            if dx > 0 {
                for x in 0..TILE_GRID - 1 {
                    row[x] = row[x].max(row[x + 1]);
                }
                continue;
            }
            if dx < 0 {
                for x in (1..TILE_GRID).rev() {
                    row[x] = row[x].max(row[x - 1]);
                }
                continue;
            }
            let mut left = row[0];
            for x in 0..TILE_GRID - 1 {
                let current = row[x];
                row[x] = left.max(current).max(row[x + 1]);
                left = current;
            }
            row[TILE_GRID - 1] = left.max(row[TILE_GRID - 1]);
        }
        let rows = heights.as_chunks::<TILE_GRID>().0;
        for (z, dst) in self
            .shadow_tops
            .as_chunks_mut::<TILE_GRID>()
            .0
            .iter_mut()
            .enumerate()
        {
            let up = &rows[if dz > 0 { z } else { z.saturating_sub(1) }];
            let down = &rows[if dz < 0 {
                z
            } else {
                (z + 1).min(TILE_GRID - 1)
            }];
            for x in 0..TILE_GRID {
                dst[x] = up[x].max(rows[z][x]).max(down[x]).div_ceil(16) as u8;
            }
        }
    }

    fn rebuild(&mut self, world: &World, key: (u64, usize, u64), pool: &WorkerPool) {
        let blocks = world.blocks_raw();
        let cells = blocks.len();
        // Every packed word is replaced; a full rebuild of an existing grid
        // need not first zero 192 MiB of occupancy and light classes.
        self.solid_bits.resize(cells.div_ceil(64), 0);
        self.light_classes.resize(cells.div_ceil(4), 0);
        self.column_tops.clear();
        self.column_tops
            .resize(crate::world::WORLD_X * crate::world::WORLD_Z, 0);
        self.tile_tops.clear();
        self.tile_tops.resize(TILE_GRID * TILE_GRID, 0);
        self.occupied_tops.clear();
        self.occupied_tops.resize(self.column_tops.len() / 8, 0);
        let occupied_addr = self.occupied_tops.as_mut_ptr() as usize;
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
                    fill_grid_row(blocks, z, solid, lights, columns, occupied_addr as *mut u8);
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
        // Byte 255 represents all extended IDs in the dense scan. Resolve
        // sparse models after packing, using the same path as live edits.
        self.apply_edits(world.shaped_cells());
        self.key = key;
    }

    fn apply_edits(&mut self, edits: impl Iterator<Item = (u32, BlockId)>) {
        for (cell, id) in edits {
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
            let group = (at & crate::world::COLUMN_MASK) >> 3;
            let mask = 0xffu64 << (at & 56);
            let top = &mut self.occupied_tops[group];
            if id != AIR {
                *top = (*top).max(y as u8 + 1);
            } else if *top == y as u8 + 1 && self.solid_bits[at >> 6] & mask == 0 {
                *top = (0..y)
                    .rev()
                    .find(|&yy| {
                        self.solid_bits[(group >> 3) | (yy << (Y_STRIDE_SHIFT - 6))] & mask != 0
                    })
                    .map_or(0, |yy| yy as u8 + 1);
            }
            let shift = (at & 3) << 1;
            let old_class = (self.light_classes[at >> 2] >> shift) & 3;
            let new_class = if id >= SHAPE_START && !is_glass(id) {
                LIGHT_SHAPED
            } else {
                LIGHT_CLASSES[canonical(id) as usize]
            };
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
        let previous = &mut self.tile_tops[tx + tz * TILE_GRID];
        if *previous != top {
            *previous = top;
            self.shadow_rise = 0;
        }
    }
}

impl RayCaches {
    pub(super) fn new() -> Self {
        Self {
            generation: 0,
            ao: CacheTable::new(15),
            world_key: None,
        }
    }

    pub(super) fn sync_world(&mut self, key: (u64, usize, u64)) {
        // Occlusion depends only on the eight neighbouring voxels, never on
        // camera, sun, jitter or time. An edit/reload invalidates all faces.
        if self.world_key != Some(key) {
            self.begin_frame();
            self.world_key = Some(key);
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
        // A ray starting inside a block has no entry normal. Its AO stencil
        // differs from the top face even though hit_face uses the same UVs.
        let face = if component == 0.0 {
            6
        } else {
            face_axis as u32 * 2 + u32::from(component < 0.0)
        };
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

pub(super) fn foliage(block: BlockId) -> bool {
    matches!(
        block,
        LEAVES | PINE_LEAVES | BIRCH_LEAVES | JUNGLE_LEAVES | ACACIA_LEAVES | DARK_OAK_LEAVES
    )
}

// A crossed pair of metal panels can have a hole in the nearest arm with
// a visible bar behind it. Reject cutout texels before choosing the nearest
// hit, for both primary rays and light rays.
pub(super) fn model_surface(
    world: &World,
    cell: (i32, i32, i32),
    id: BlockId,
    local: Vec3,
    dir: Vec3,
    limit: f32,
) -> Option<crate::geometry::Surface> {
    let (x, y, z) = cell;
    let parts = crate::geometry::visual_boxes(world, x, y, z, id);
    if shape(id) == Shape::Pane && !is_glass(id) {
        parts.intersect_where(local, dir, limit, |hit| {
            let (face, u, v) = hit_face(hit.axis, hit.sign, local + dir * hit.dist, 0, 0, 0);
            texture::sample(id, face, u, v, x, y, z).alpha >= 0.5
        })
    } else {
        parts.intersect(local, dir, limit)
    }
}

#[cfg(test)]
mod performance_grid_tests {
    use super::*;

    #[test]
    fn packet_packing_matches_scalar_classification_and_replaces_old_rows() {
        let mut columns = [3u8; 64];
        let mut occupied = [3u8; 8];
        let mut expected_columns = columns;
        let mut expected_occupied = occupied;
        for layer in 0..18 {
            let cells: [u8; 64] = std::array::from_fn(|i| match layer {
                0 => STONE,
                1 => AIR,
                2 => WATER,
                3 => LEAVES,
                4 => [LEAVES, GLASS, AIR, SHORT_GRASS, STONE, WATER, AIR, GRASS][i / 8],
                5..=8 => ((layer - 5) * 64 + i) as BlockId,
                _ => [AIR, WATER, STONE, GLASS, LEAVES, SHORT_GRASS, AIR]
                    [(7 * layer + 5 * i + i / 8) % 7],
            } as u8);
            // Buffers may have a previous world's bits when capacities are reused.
            let mut solid = u64::MAX;
            let mut lights = [255u8; 16];
            let (mut expected_solid, mut expected_lights) = (0u64, [0u8; 16]);
            let top = layer as u8 + 4;
            for (i, &block) in cells.iter().enumerate() {
                if block != AIR as u8 {
                    expected_solid |= 1 << i;
                    expected_occupied[i / 8] = top;
                }
                let class = LIGHT_CLASSES[block as usize];
                expected_lights[i / 4] |= class << (2 * (i % 4));
                if class != LIGHT_TRANSPARENT {
                    expected_columns[i] = top;
                }
            }
            pack_grid_word(
                &cells,
                &mut solid,
                &mut lights,
                &mut columns,
                &mut occupied,
                top,
            );
            assert_eq!(solid, expected_solid, "solid, layer {layer}");
            assert_eq!(lights, expected_lights, "lights, layer {layer}");
            assert_eq!(columns, expected_columns, "column heights, layer {layer}");
            assert_eq!(
                occupied, expected_occupied,
                "occupied heights, layer {layer}"
            );
        }
    }

    #[test]
    fn ao_generations_follow_world_changes_not_camera_frames() {
        let mut cache = RayCaches::new();
        cache.sync_world((1, 1, 0));
        let top = cache.face_key(234, 2);
        cache.ao.set(top, 0x6e);
        cache.sync_world((1, 1, 0));
        assert_eq!(cache.ao.get(cache.face_key(234, 2)), Some(0x6e));
        assert_ne!(
            cache.face_key(234, 6),
            top,
            "inside face cannot alias the upper face"
        );
        for world in [(1, 1, 1), (1, 2, 1), (2, 2, 1)] {
            cache.sync_world(world);
            let key = cache.face_key(234, 2);
            assert_eq!(cache.ao.get(key), None);
            cache.ao.set(key, 0x6e);
        }
    }

    #[test]
    fn shadow_envelope_above_a_flat_plateau_is_exact() {
        let mut grid = WorldGrids::new();
        grid.tile_tops = vec![30; TILE_GRID * TILE_GRID];
        grid.prepare_shadows(32);
        assert!(
            grid.shadow_tops.iter().all(|&h| h == 30),
            "rising rays at or above the plateau must not traverse empty tiles"
        );
        grid.tile_tops[TILE_GRID * 120 + 80] = 64;
        grid.shadow_rise = 0;
        grid.prepare_shadows(32);
        for (x, z) in [(80usize, 120usize), (79, 119), (81, 121), (85, 124), (0, 0)] {
            let dx = x.abs_diff(80).saturating_sub(1);
            let dz = z.abs_diff(120).saturating_sub(1);
            let min_h = (64usize * 16)
                .saturating_sub(32 * (dx + dz))
                .div_ceil(16)
                .max(30);
            let h = usize::from(grid.shadow_tops[x + z * TILE_GRID]);
            assert!(
                h >= min_h && h <= min_h + 1,
                "tile ({x},{z}): {h} vs {min_h}"
            );
        }
    }

    #[test]
    fn primary_bounds_can_be_reused_only_for_an_unchanged_origin_and_world() {
        let mut grids = WorldGrids::new();
        grids.occupied_tops = vec![0; crate::world::WORLD_X * crate::world::WORLD_Z / 8];
        let pos = Vec3::new(128.0, 25.0, 128.0);
        grids.occupied_tops[(128 << (Z_STRIDE_SHIFT - 3)) + 16] = 74;
        assert!(grids.prepare_visible_top(pos, 80.0));
        assert_eq!(grids.visible_top, 74);
        assert!(!grids.prepare_visible_top(pos, 80.0));
        assert!(grids.prepare_visible_top(pos, 96.0));
        assert!(grids.prepare_visible_top(pos + Vec3::new(0.01, 0.0, 0.0), 96.0));
        grids.key.2 = grids.key.2.wrapping_add(1);
        assert!(grids.prepare_visible_top(pos + Vec3::new(0.01, 0.0, 0.0), 96.0));
    }
}

#[cfg(test)]
mod perf_probe {
    use super::*;

    // Run with --release --ignored --nocapture. No user settings or saves.
    #[test]
    #[ignore = "manual timing of full-size world grid construction"]
    fn benchmark_grid_build() {
        let world = World::generate(100);
        let pool = WorkerPool::new(12);
        for _ in 0..6 {
            let mut grid = WorldGrids::new();
            let start = Instant::now();
            grid.sync_parallel(&world, &pool);
            println!(
                "grid_build_ms {:.3}",
                start.elapsed().as_secs_f64() * 1000.0
            );
            std::hint::black_box(&grid);
        }
    }
}
