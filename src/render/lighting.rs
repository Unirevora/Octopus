use super::*;

#[derive(Clone, Copy)]
pub(super) struct TraceEnv<'a> {
    pub(super) world: &'a World,
    pub(super) grids: &'a WorldGrids,
    pub(super) sky: &'a SkyState,
    pub(super) clouds: &'a Perlin,
    pub(super) caches: &'a RayCaches,
    pub(super) time: f32,
    pub(super) camera_underwater: bool,
    pub(super) reflection_distance: f32,
    pub(super) texels_per_unit: f32,
    pub(super) light_samples: [LightRay; 12],
    pub(super) sun_ray: LightRay,
    pub(super) key_ray: LightRay,
}

#[derive(Clone, Copy)]
pub(super) struct LightRay {
    dir: Vec3,
    step_x: i32,
    step_y: i32,
    step_z: i32,
    inv_x: f32,
    inv_y: f32,
    inv_z: f32,
    pub(super) rise: u16,
}

impl LightRay {
    #[inline]
    pub(super) fn new(dir: Vec3) -> Self {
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
        Self {
            dir,
            step_x,
            step_y,
            step_z,
            inv_x,
            inv_y,
            inv_z,
            // Round down and allow for floating-point drift over the light path.
            rise: (dir.y * (1 << TILE_SHIFT) as f32 * 15.9 / (dir.x.abs() + dir.z.abs()).max(1e-6))
                .clamp(0.0, 128.0) as u16,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct LightOrigin {
    x: i32,
    y: i32,
    z: i32,
    cell: i32,
    hi_x: f32,
    lo_x: f32,
    hi_y: f32,
    lo_y: f32,
    hi_z: f32,
    lo_z: f32,
}

impl LightOrigin {
    #[inline]
    pub(super) fn new(origin: Vec3) -> Self {
        let x = origin.x.floor() as i32;
        let y = origin.y.floor() as i32;
        let z = origin.z.floor() as i32;
        Self {
            x,
            y,
            z,
            cell: x + (z << Z_STRIDE_SHIFT) + (y << Y_STRIDE_SHIFT),
            hi_x: (x + 1) as f32 - origin.x,
            lo_x: origin.x - x as f32,
            hi_y: (y + 1) as f32 - origin.y,
            lo_y: origin.y - y as f32,
            hi_z: (z + 1) as f32 - origin.z,
            lo_z: origin.z - z as f32,
        }
    }
}

pub(super) fn light_visibility(
    world: &World,
    grids: &WorldGrids,
    origin: &LightOrigin,
    ray: &LightRay,
    max_dist: f32,
) -> f32 {
    let mut x = origin.x;
    let mut y = origin.y;
    let mut z = origin.z;
    let mut cell = origin.cell;
    let step_x = ray.step_x;
    let step_y = ray.step_y;
    let step_z = ray.step_z;
    let inv_x = ray.inv_x;
    let inv_y = ray.inv_y;
    let inv_z = ray.inv_z;
    let mut t_max_x = if step_x > 0 {
        origin.hi_x * inv_x
    } else if step_x < 0 {
        origin.lo_x * inv_x
    } else {
        f32::INFINITY
    };
    let mut t_max_y = if step_y > 0 {
        origin.hi_y * inv_y
    } else if step_y < 0 {
        origin.lo_y * inv_y
    } else {
        f32::INFINITY
    };
    let mut t_max_z = if step_z > 0 {
        origin.hi_z * inv_z
    } else if step_z < 0 {
        origin.lo_z * inv_z
    } else {
        f32::INFINITY
    };

    let classes = &grids.light_classes;
    let tops = &grids.column_tops;
    let tiles = &grids.tile_tops;
    let mut tx = x >> TILE_SHIFT;
    let mut tz = z >> TILE_SHIFT;
    let mut tile_top = tile_top_at(tiles, tx, tz);
    let mut col_top = column_top_at(tops, x, z);
    let mut visibility = 1.0;
    let [dx, dz] = grids.shadow_direction;
    let bounded = grids.shadow_rise != 0
        && ray.rise >= grids.shadow_rise
        && step_x * dx >= 0
        && step_z * dz >= 0;
    loop {
        if y >= crate::world::WORLD_Y as i32 {
            if step_y >= 0 {
                return visibility;
            }
        } else if y < 0 {
            return 0.0;
        } else if step_y >= 0 && y >= tile_top as i32 {
            if bounded
                && ((tx as u32) | (tz as u32)) < TILE_GRID as u32
                && y >= grids.shadow_tops[tx as usize + tz as usize * TILE_GRID] as i32
            {
                return visibility;
            }
            loop {
                let t;
                if t_max_x <= t_max_y && t_max_x <= t_max_z {
                    t = t_max_x;
                    t_max_x += inv_x;
                    x += step_x;
                    cell += step_x;
                    if t > max_dist {
                        return visibility;
                    }
                    let next_tx = x >> TILE_SHIFT;
                    if next_tx != tx {
                        tx = next_tx;
                        break;
                    }
                } else if t_max_y <= t_max_z {
                    t = t_max_y;
                    t_max_y += inv_y;
                    y += step_y;
                    cell += step_y << Y_STRIDE_SHIFT;
                    if t > max_dist {
                        return visibility;
                    }
                    if y >= crate::world::WORLD_Y as i32 {
                        return visibility;
                    }
                } else {
                    t = t_max_z;
                    t_max_z += inv_z;
                    z += step_z;
                    cell += step_z << Z_STRIDE_SHIFT;
                    if t > max_dist {
                        return visibility;
                    }
                    let next_tz = z >> TILE_SHIFT;
                    if next_tz != tz {
                        tz = next_tz;
                        break;
                    }
                }
            }
            tile_top = tile_top_at(tiles, tx, tz);
            col_top = column_top_at(tops, x, z);
            continue;
        } else if y < col_top as i32 && ((x as u32) | (z as u32)) < crate::world::WORLD_X as u32 {
            let cell = cell as usize;
            // SAFETY: The branch conditions ensure `0 <= y < col_top <= WORLD_Y`
            // (negative y returned earlier) and x/z are in the world bounds, so
            // `cell` is a valid index and `cell >> 2` is within `light_classes`.
            let byte = unsafe { *classes.get_unchecked(cell >> 2) };
            let class = (byte >> ((cell & 3) << 1)) & 3;
            if class != LIGHT_TRANSPARENT {
                if class == LIGHT_SHAPED {
                    let id = world.get(x, y, z);
                    let local = Vec3::new(
                        (origin.x - x) as f32 + origin.lo_x,
                        (origin.y - y) as f32 + origin.lo_y,
                        (origin.z - z) as f32 + origin.lo_z,
                    );
                    if let Some(hit) = model_surface(world, (x, y, z), id, local, ray.dir, max_dist)
                    {
                        if !matches!(shape(id), Shape::Door | Shape::Trapdoor) {
                            return 0.0;
                        }
                        let p = local + ray.dir * hit.dist;
                        let (face, u, v) = hit_face(hit.axis, hit.sign, p, 0, 0, 0);
                        if texture::sample(id, face, u, v, x, y, z).alpha >= 0.5 {
                            return 0.0;
                        }
                    }
                } else if class == LIGHT_FOLIAGE {
                    visibility *= 0.43;
                    if visibility < 0.025 {
                        return 0.0;
                    }
                } else {
                    return 0.0;
                }
            }
        }

        let t;
        if t_max_x <= t_max_y && t_max_x <= t_max_z {
            t = t_max_x;
            t_max_x += inv_x;
            x += step_x;
            cell += step_x;
            if t > max_dist {
                return visibility;
            }
            let next_tx = x >> TILE_SHIFT;
            if next_tx != tx {
                tx = next_tx;
                tile_top = tile_top_at(tiles, tx, tz);
            }
            col_top = column_top_at(tops, x, z);
        } else if t_max_y <= t_max_z {
            t = t_max_y;
            t_max_y += inv_y;
            y += step_y;
            cell += step_y << Y_STRIDE_SHIFT;
            if t > max_dist {
                return visibility;
            }
        } else {
            t = t_max_z;
            t_max_z += inv_z;
            z += step_z;
            cell += step_z << Z_STRIDE_SHIFT;
            if t > max_dist {
                return visibility;
            }
            let next_tz = z >> TILE_SHIFT;
            if next_tz != tz {
                tz = next_tz;
                tile_top = tile_top_at(tiles, tx, tz);
            }
            col_top = column_top_at(tops, x, z);
        }
    }
}

#[inline]
fn tile_top_at(tiles: &[u8], tx: i32, tz: i32) -> u8 {
    if (tx as u32) < TILE_GRID as u32 && (tz as u32) < TILE_GRID as u32 {
        // SAFETY: The bounds check above guarantees `tx < TILE_GRID` and
        // `tz < TILE_GRID`, so `tx + tz * TILE_GRID` is within the
        // `TILE_GRID * TILE_GRID` tile-top buffer.
        unsafe { *tiles.get_unchecked(tx as usize + tz as usize * TILE_GRID) }
    } else {
        0
    }
}

#[inline]
fn column_top_at(tops: &[u8], x: i32, z: i32) -> u8 {
    if ((x as u32) | (z as u32)) < crate::world::WORLD_X as u32 {
        // SAFETY: `WORLD_X` is a power of two larger than either masked
        // coordinate, so both x and z are in `0..WORLD_X`; the column index
        // `x | (z << Z_STRIDE_SHIFT)` is therefore within `WORLD_X * WORLD_Z`.
        unsafe { *tops.get_unchecked((x as usize) | ((z as usize) << Z_STRIDE_SHIFT)) }
    } else {
        0
    }
}

// Start with four probes covering the disc. Refine only partial shadows.
pub(super) fn light_disc(dir: Vec3, phase: f32) -> [Vec3; 12] {
    let right = dir.cross(Vec3::UP).normalized() * 0.023;
    let up = right.cross(dir);
    std::array::from_fn(|i| {
        let ring = i / 4;
        let radius = [0.72, 0.37, 0.95][ring];
        let angle = phase + (i % 4) as f32 * TAU * 0.25 + ring as f32 * 0.61;
        let (s, c) = angle.sin_cos();
        (dir + (right * c + up * s) * radius).normalized()
    })
}

pub(super) fn shadow_visibility(env: &TraceEnv, origin: Vec3, normal: Vec3) -> f32 {
    sample_disc(env, origin, |ray| normal.dot(ray.dir) > 0.0)
}

// A crossed plant plane is lit on both sides.
pub(super) fn shadow_visibility_both_sides(env: &TraceEnv, origin: Vec3) -> f32 {
    sample_disc(env, origin, |_| true)
}

#[inline]
fn sample_disc(env: &TraceEnv, origin: Vec3, faces_light: impl Fn(&LightRay) -> bool) -> f32 {
    let light_origin = LightOrigin::new(origin);
    let mut sum = 0.0;
    for (i, ray) in env.light_samples.iter().enumerate() {
        if faces_light(ray) {
            sum += light_visibility(env.world, env.grids, &light_origin, ray, 76.0);
        }
        if i == 3 && (sum == 0.0 || sum == 4.0) {
            return sum * 0.25;
        }
    }
    sum / env.light_samples.len() as f32
}

// Integrate forward scattering through the visible segment, testing sunlight at each sample.
pub(super) fn shafts(env: &TraceEnv, origin: Vec3, dir: Vec3, distance: f32) -> Vec3 {
    let sky = env.sky;
    let facing = dir.dot(sky.sun_dir);
    if env.camera_underwater || sky.elev <= 0.0 || facing <= 0.28 || distance < 1.0 {
        return Vec3::ZERO;
    }
    let mut lit = 0.0;
    let mut start = 0.0;
    for end in [3.0, 7.0, 12.0, 19.0, 28.0] {
        let len = (distance.min(end) - start).max(0.0);
        if len == 0.0 {
            break;
        }
        let p = origin + dir * (start + len * 0.5);
        let light_origin = LightOrigin::new(p);
        lit += len * light_visibility(env.world, env.grids, &light_origin, &env.sun_ray, 54.0)
            / (1.0 + start * 0.055);
        start = end;
    }
    let phase = smoothstep(0.28, 1.0, facing).powi(2);
    sky.sun_color * (phase * lit * (0.0026 + sky.mist * 0.55) * smoothstep(0.0, 0.14, sky.elev))
}
