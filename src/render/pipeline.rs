use super::*;

// Resolve staircase corners before drawing UI. Axis-aligned edges and flat texels stay sharp.
pub(super) fn antialias(pixels: &mut [[u8; 3]], width: usize, scratch: &mut Vec<[u8; 3]>) {
    if width < 3 || pixels.len() / width < 3 {
        return;
    }
    scratch.clear();
    scratch.extend_from_slice(pixels);
    let luma = |[r, g, b]: [u8; 3]| (r as i32 * 3 + g as i32 * 6 + b as i32) / 10;
    for y in 1..pixels.len() / width - 1 {
        for x in 1..width - 1 {
            let i = y * width + x;
            let center = scratch[i];
            let c = luma(center);
            let threshold = 18 + c / 12;
            let pair = |offset: usize| {
                let a = scratch[i - offset];
                let b = scratch[i + offset];
                let da = luma(a) - c;
                let db = luma(b) - c;
                if da.abs() > db.abs() {
                    (a, da, db)
                } else {
                    (b, db, da)
                }
            };
            let (h, dh, other_h) = pair(1);
            if dh.abs() < threshold || other_h.abs() * 2 > dh.abs() {
                continue;
            }
            let (v, dv, other_v) = pair(width);
            if dv.abs() < threshold || other_v.abs() * 2 > dv.abs() || dh * dv <= 0 {
                continue;
            }
            let contrast = dh.abs().min(dv.abs());
            if (dh - dv).abs() > contrast {
                continue;
            }
            let weight = ((contrast - threshold) * 2).min(72) as u32;
            pixels[i] = std::array::from_fn(|k| {
                let across = (h[k] as u32 + v[k] as u32) / 2;
                ((center[k] as u32 * (256 - weight) + across * weight + 128) >> 8) as u8
            });
        }
    }
}

fn antialias_parallel(
    pixels: &mut [[u8; 3]],
    width: usize,
    scratch: &mut Vec<[u8; 3]>,
    pool: &WorkerPool,
) {
    let height = pixels.len() / width.max(1);
    if width < 3 || height < 3 {
        return;
    }
    if pixels.len() < 4096 {
        antialias(pixels, width, scratch);
        return;
    }
    scratch.clear();
    scratch.extend_from_slice(pixels);
    let source = scratch.as_ptr() as usize;
    let target = pixels.as_mut_ptr() as usize;
    let next_row = AtomicUsize::new(1);
    pool.execute(|_| loop {
        let y = next_row.fetch_add(1, Ordering::Relaxed);
        if y + 1 >= height {
            break;
        }
        let source = source as *const [u8; 3];
        let target = target as *mut [u8; 3];
        let row = y * width;
        // SAFETY: `y` is in `1..height-1` and `x` is in `1..width-1`, so every
        // read below (and its `±1` / `±width` neighbours) stays inside the
        // `width * height` scratch buffer. The buffer is not mutated during the
        // synchronous `pool.execute` call, and each worker owns distinct rows.
        let read = |index: usize| unsafe { *source.add(index) };
        for x in 1..width - 1 {
            let i = row + x;
            let center = read(i);
            let c = (center[0] as i32 * 3 + center[1] as i32 * 6 + center[2] as i32) / 10;
            let threshold = 18 + c / 12;
            let left = read(i - 1);
            let right = read(i + 1);
            let dl = (left[0] as i32 * 3 + left[1] as i32 * 6 + left[2] as i32) / 10 - c;
            let dr = (right[0] as i32 * 3 + right[1] as i32 * 6 + right[2] as i32) / 10 - c;
            let (h, dh, other_h) = if dl.abs() > dr.abs() {
                (left, dl, dr)
            } else {
                (right, dr, dl)
            };
            if dh.abs() < threshold || other_h.abs() * 2 > dh.abs() {
                continue;
            }
            let up = read(i - width);
            let down = read(i + width);
            let du = (up[0] as i32 * 3 + up[1] as i32 * 6 + up[2] as i32) / 10 - c;
            let dd = (down[0] as i32 * 3 + down[1] as i32 * 6 + down[2] as i32) / 10 - c;
            let (v, dv, other_v) = if du.abs() > dd.abs() {
                (up, du, dd)
            } else {
                (down, dd, du)
            };
            if dv.abs() < threshold || other_v.abs() * 2 > dv.abs() || dh * dv <= 0 {
                continue;
            }
            let contrast = dh.abs().min(dv.abs());
            if (dh - dv).abs() > contrast {
                continue;
            }
            let weight = ((contrast - threshold) * 2).min(72) as u32;
            // SAFETY: `i` is inside `0..width*height` as established above, and
            // workers claim distinct rows via `next_row`, so no two threads
            // write the same output pixel.
            unsafe {
                *target.add(i) = std::array::from_fn(|k| {
                    let across = (h[k] as u32 + v[k] as u32) / 2;
                    ((center[k] as u32 * (256 - weight) + across * weight + 128) >> 8) as u8
                });
            }
        }
    });
}

// A zero-mean subpixel sequence. Keep the moving camera centred and vary only still frames.
const JITTER: [(f32, f32); 8] = [
    (-0.375, 0.125),
    (0.375, -0.125),
    (0.125, 0.375),
    (-0.125, -0.375),
    (0.375, 0.125),
    (-0.375, -0.125),
    (-0.125, 0.375),
    (0.125, -0.375),
];

pub(super) struct FrameKey {
    basis: CameraBasis,
    world: (u64, usize, u64),
    hour: f32,
    time: f32,
    view_distance: u32,
    quality: RenderQuality,
}

impl FrameKey {
    fn follows(&self, last: &Self) -> bool {
        let delta = (self.hour - last.hour).abs();
        self.basis == last.basis
            && self.world == last.world
            && delta.min((24.0 - delta).abs()) < 0.01
            && (0.0..=0.15).contains(&(self.time - last.time))
            && self.view_distance == last.view_distance
            && self.quality == last.quality
    }
}

fn edge_strength(a: Vec3, b: Vec3) -> f32 {
    let diff = a - b;
    diff.length_squared() / (0.001 + a.length_squared() + b.length_squared())
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderProfile {
    pub primary_ms: f64,
    pub resolve_ms: f64,
    pub antialias_ms: f64,
}

pub struct Renderer {
    pub pixels: Vec<[u8; 3]>,
    aa_scratch: Vec<[u8; 3]>,
    primary: Vec<Vec3>,
    pub(super) history: Vec<Vec3>,
    pub(super) previous: Option<FrameKey>,
    pub(super) still_frames: usize,
    pub width: usize,
    pub height: usize,
    cloud_noise: Perlin,
    caches: RayCaches,
    grids: WorldGrids,
    pool: WorkerPool,
    pub(super) view_distance: f32,
    pub(super) quality: RenderQuality,
    pub profile: RenderProfile,
}

impl Renderer {
    pub fn new(threads: Option<usize>) -> Self {
        let auto = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let threads = threads.unwrap_or(auto).clamp(1, 32);
        Self {
            pixels: Vec::new(),
            aa_scratch: Vec::new(),
            primary: Vec::new(),
            history: Vec::new(),
            previous: None,
            still_frames: 0,
            width: 0,
            height: 0,
            cloud_noise: Perlin::new(0x0c10_0d5e_ed42),
            caches: RayCaches::new(),
            grids: WorldGrids::new(),
            pool: WorkerPool::new(threads),
            view_distance: DEFAULT_RAY_MAX_DIST,
            quality: RenderQuality::High,
            profile: RenderProfile::default(),
        }
    }

    pub fn pool(&self) -> &WorkerPool {
        &self.pool
    }

    pub fn set_render_settings(&mut self, settings: &RenderSettings) {
        let view_distance = if settings.view_distance.is_finite() {
            settings
                .view_distance
                .clamp(MIN_VIEW_DISTANCE, MAX_VIEW_DISTANCE)
        } else {
            DEFAULT_VIEW_DISTANCE
        };
        if self.view_distance != view_distance || self.quality != settings.quality {
            self.view_distance = view_distance;
            self.quality = settings.quality;
            self.previous = None;
            self.still_frames = 0;
        }
    }

    #[allow(dead_code)]
    pub fn render_settings(&self) -> RenderSettings {
        RenderSettings {
            view_distance: self.view_distance,
            quality: self.quality,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        world: &World,
        camera: &Camera,
        width_px: usize,
        height_px: usize,
        pixel_aspect: f32,
        hour: f32,
        time: f32,
    ) {
        let width_px = width_px.max(1);
        let height_px = height_px.max(1);
        let view_distance = if self.view_distance.is_finite() {
            self.view_distance
                .clamp(MIN_VIEW_DISTANCE, MAX_VIEW_DISTANCE)
        } else {
            DEFAULT_VIEW_DISTANCE
        };
        let reflection_distance = if view_distance == DEFAULT_VIEW_DISTANCE {
            DEFAULT_REFLECT_MAX_DIST
        } else {
            view_distance * REFLECT_DISTANCE_RATIO
        };
        let quality = self.quality;
        let accumulate_history = quality == RenderQuality::High;
        self.width = width_px;
        self.height = height_px;
        self.pixels.resize(width_px * height_px, [0; 3]);

        let sky = SkyState::new(hour);
        let basis = camera.basis(width_px, height_px, pixel_aspect);
        self.caches.sync_world(world.render_key());
        self.grids.sync_parallel(world, &self.pool);
        self.grids.prepare_visible_top(camera.pos, view_distance);
        let camera_underwater = world.voxel_ray(
            camera.pos.x.floor() as i32,
            camera.pos.y.floor() as i32,
            camera.pos.z.floor() as i32,
        ) == WATER;
        let key = FrameKey {
            basis,
            world: world.render_key(),
            hour,
            time,
            view_distance: view_distance.to_bits(),
            quality,
        };
        self.still_frames = if self.previous.as_ref().is_some_and(|old| key.follows(old)) {
            self.still_frames.saturating_add(1)
        } else {
            0
        };
        self.previous = Some(key);
        self.history.resize(self.pixels.len(), Vec3::ZERO);
        self.primary.resize(self.pixels.len(), Vec3::ZERO);
        let age = if accumulate_history {
            self.still_frames
        } else {
            0
        };
        let phase = if accumulate_history {
            (self.still_frames % 8) as f32 * TAU / 32.0
        } else {
            0.0
        };
        let light_samples = light_disc(sky.key_dir, phase).map(LightRay::new);
        let key_ray = LightRay::new(sky.key_dir);
        // Use a lower bound for the entire light disc, independent of its
        // rotating sample pattern. Each ray still checks its actual slope.
        let light = sky.key_dir;
        let rise = ((light.y - 0.023) * (1 << TILE_SHIFT) as f32 * 15.9
            / (light.x.abs() + light.z.abs() + 0.046))
            .clamp(0.0, 128.0) as u16;
        self.grids.prepare_shadows(rise / 4 * 4);
        let env = TraceEnv {
            world,
            grids: &self.grids,
            sky: &sky,
            clouds: &self.cloud_noise,
            caches: &self.caches,
            time,
            camera_underwater,
            reflection_distance,
            light_samples,
            sun_ray: LightRay::new(sky.sun_dir),
            key_ray,
            texels_per_unit: 32.0 * basis.tan_half_y / height_px as f32,
        };

        let jitter = JITTER[age.wrapping_sub(1) % 8];
        const PIXEL_TILE: usize = 64;
        let tiles_per_row = width_px.div_ceil(PIXEL_TILE);
        let tile_count = height_px * tiles_per_row;
        let primary_started = Instant::now();
        let primary_ptr = self.primary.as_mut_ptr() as usize;
        let next_tile = AtomicUsize::new(0);
        self.pool.execute(|_| {
            let env = &env;
            let ray_offset = if age == 0 { (0.0f32, 0.0f32) } else { jitter };
            let inv_width = basis.width.max(1) as f32;
            let inv_height = basis.height.max(1) as f32;
            loop {
                let task = next_tile.fetch_add(1, Ordering::Relaxed);
                if task >= tile_count {
                    break;
                }
                let y = task / tiles_per_row;
                let start_x = (task - y * tiles_per_row) * PIXEL_TILE;
                let end_x = (start_x + PIXEL_TILE).min(width_px);
                let sy =
                    (1.0 - 2.0 * (y as f32 + 0.5 + ray_offset.1) / inv_height) * basis.tan_half_y;
                let row = y * width_px;
                for x in start_x..end_x {
                    let sx = (2.0 * (x as f32 + 0.5 + ray_offset.0) / inv_width - 1.0)
                        * basis.tan_half_x;
                    let dir = (basis.forward + basis.right * sx + basis.up * sy).normalized();
                    let value = trace_ray(env, basis.origin, dir, view_distance, 0);
                    // SAFETY: `primary` has `width_px * height_px` elements and
                    // is not resized while `pool.execute` is running. `task`
                    // tiles partition the image, so each `(row + x)` slot is
                    // written by exactly one worker and stays in bounds.
                    unsafe {
                        *(primary_ptr as *mut Vec3).add(row + x) = value;
                    }
                }
            }
        });
        let resolve_started = Instant::now();
        let pixels_ptr = self.pixels.as_mut_ptr() as usize;
        let history_ptr = self.history.as_mut_ptr() as usize;
        let primary_base = self.primary.as_ptr() as usize;
        let next_resolve_tile = AtomicUsize::new(0);
        self.pool.execute(|_| {
            let env = &env;
            let primary = primary_base as *const Vec3;
            let edge_threshold = match quality {
                RenderQuality::High if age == 0 => 0.32,
                RenderQuality::High => 0.10,
                RenderQuality::Medium => 0.26,
                RenderQuality::Low => f32::INFINITY,
            };
            loop {
                let task = next_resolve_tile.fetch_add(1, Ordering::Relaxed);
                if task >= tile_count {
                    break;
                }
                let y = task / tiles_per_row;
                let start_x = (task - y * tiles_per_row) * PIXEL_TILE;
                let end_x = (start_x + PIXEL_TILE).min(width_px);
                let row_offset = y * width_px;
                // SAFETY: `y < height_px`, so `row_offset` is inside the
                // `width_px * height_px` buffers; neither buffer is resized
                // during the synchronous `pool.execute` call.
                let pixel_row = unsafe { (pixels_ptr as *mut [u8; 3]).add(row_offset) };
                // SAFETY: `history` has the same length and layout as `pixels`.
                let history_row = unsafe { (history_ptr as *mut Vec3).add(row_offset) };
                for x in start_x..end_x {
                    let i = row_offset + x;
                    // SAFETY: `row_offset + x < width_px * height_px`; the
                    // primary pass completed before this pass began and no
                    // worker mutates `primary` here.
                    let mut color = unsafe { *primary.add(i) };
                    let mut contrast = 0.0_f32;
                    if quality != RenderQuality::Low {
                        if x > 0 {
                            // SAFETY: `x > 0`, so `i - 1` stays in `primary`.
                            let left = unsafe { *primary.add(i - 1) };
                            contrast = contrast.max(edge_strength(color, left));
                        }
                        if x + 1 < width_px {
                            // SAFETY: `x + 1 < width_px`, so `i + 1` stays in `primary`.
                            let right = unsafe { *primary.add(i + 1) };
                            contrast = contrast.max(edge_strength(color, right));
                        }
                        if y > 0 {
                            // SAFETY: `y > 0`, so `i - width_px` stays in `primary`.
                            let up = unsafe { *primary.add(i - width_px) };
                            contrast = contrast.max(edge_strength(color, up));
                        }
                        if y + 1 < height_px {
                            // SAFETY: `y + 1 < height_px`, so `i + width_px` stays in `primary`.
                            let down = unsafe { *primary.add(i + width_px) };
                            contrast = contrast.max(edge_strength(color, down));
                        }
                    }

                    // Moving: spend extra rays only on strong edges. Still: pair opposite
                    // subpixels to suppress shimmer as the pattern changes.
                    if contrast > edge_threshold {
                        let sample = |offset| {
                            trace_ray(
                                env,
                                basis.origin,
                                basis.sample_ray(x, y, offset),
                                view_distance,
                                0,
                            )
                        };
                        match quality {
                            RenderQuality::High if age == 0 => {
                                let sign = if (x + y).is_multiple_of(2) { 1.0 } else { -1.0 };
                                color = (color
                                    + sample((0.32, 0.32 * sign))
                                    + sample((-0.32, -0.32 * sign)))
                                    / 3.0;
                            }
                            RenderQuality::High => {
                                color = (color + sample((-jitter.0, -jitter.1))) * 0.5;
                            }
                            RenderQuality::Medium => {
                                let sign = if (x + y).is_multiple_of(2) { 1.0 } else { -1.0 };
                                color = (color + sample((0.24, 0.24 * sign))) * 0.5;
                            }
                            RenderQuality::Low => {}
                        }
                    }
                    // SAFETY: `x < width_px` and `history_row` points at a valid
                    // row of `history`; tiles are partitioned so only one worker
                    // mutates each cell during this pass.
                    let old = unsafe { &mut *history_row.add(x) };
                    if accumulate_history && age > 0 {
                        let mut weight = 1.0 / (age.min(7) + 1) as f32;
                        // Rapid local changes (e.g. highlights on water) shorten history.
                        if edge_strength(color, *old) > 0.48 {
                            weight = weight.max(0.65);
                        }
                        color = old.lerp(color, weight);
                    }
                    *old = color;
                    // SAFETY: `x < width_px` and `pixel_row` points at a valid
                    // row of `pixels`; each cell is owned by one tile worker.
                    unsafe {
                        *pixel_row.add(x) = encode_pixel(color, x as i32, y as i32);
                    }
                }
            }
        });
        let antialias_started = Instant::now();
        if quality != RenderQuality::Low {
            antialias_parallel(&mut self.pixels, width_px, &mut self.aa_scratch, &self.pool);
        }
        let finished = Instant::now();
        self.profile = RenderProfile {
            primary_ms: (resolve_started - primary_started).as_secs_f64() * 1000.0,
            resolve_ms: (antialias_started - resolve_started).as_secs_f64() * 1000.0,
            antialias_ms: (finished - antialias_started).as_secs_f64() * 1000.0,
        };
    }
}
