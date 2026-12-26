use super::*;

pub(super) fn caustic(p: Vec3, time: f32) -> f32 {
    let a = (p.x * 3.8 + p.z * 2.3 + time * 1.4).sin();
    let b = (p.z * 4.7 - p.x * 1.5 - time * 1.1).sin();
    let c = ((p.x + p.z) * 2.1 + time * 0.75).cos();
    let ridge = (a + b + c * 0.65).abs();
    (1.0 - smoothstep(0.0, 0.38, ridge)).powi(2)
}

pub(super) fn wave_normal(p: Vec3, time: f32) -> Vec3 {
    let x = p.x;
    let z = p.z;
    let gx = 0.085 * (x * 1.65 + z * 0.45 + time * 1.35).cos()
        + 0.045 * (x * 3.30 - z * 2.10 + time * 2.10).cos()
        + 0.025 * (x * 6.10 + z * 4.20 - time * 2.80).cos();
    let gz = 0.060 * (z * 1.75 - x * 0.35 + time * 1.20).cos()
        + 0.045 * (z * 3.10 + x * 2.40 - time * 1.90).cos()
        + 0.025 * (z * 5.70 - x * 3.40 + time * 2.50).cos();
    Vec3::new(-gx, 1.0, -gz).normalized()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn shade_surface(
    env: &TraceEnv,
    block: BlockId,
    bx: i32,
    by: i32,
    bz: i32,
    normal: Vec3,
    face: FaceInfo,
    u: f32,
    v: f32,
    hit_pos: Vec3,
    albedo: Vec3,
) -> Vec3 {
    let tex_lin = to_linear(albedo);
    let emission = emissive(block);
    if emission > 0.001 {
        let pulse = 0.95 + 0.05 * (env.time * 1.7 + (bx + by + bz) as f32 * 0.7).sin();
        let ao = ambient_occlusion(env, bx, by, bz, normal, face.axis, u, v);
        let light = env.sky.ambient * (0.35 * ao)
            + Vec3::splat(emission * 1.52 * pulse)
            + env.sky.key_color * 0.08;
        return tex_lin.mul_elem(light);
    }

    let ao = ambient_occlusion(env, bx, by, bz, normal, face.axis, u, v);
    let light_dir = env.sky.key_dir;
    let n_dot_l = normal.dot(light_dir).max(0.0);
    let mut direct = 0.0;
    if n_dot_l > 0.001 {
        let shadow_origin = hit_pos + normal * 0.006;
        direct = n_dot_l * shadow_visibility(env, shadow_origin, normal);
    }
    let sky_face = match (face.axis, normal.y > 0.0) {
        (1, true) => 1.0,
        (1, false) => 0.42,
        _ => 0.76,
    };
    // Broad sky fill and warm ground bounce keep shaded vertical faces legible.
    let fill = env.sky.ambient * ((0.30 + 0.70 * ao) * sky_face);
    let bounce = Vec3::new(0.095, 0.081, 0.050) * (env.sky.day * (1.0 - normal.y.max(0.0)) * ao);
    let light = fill + bounce + env.sky.key_color * (direct * (0.58 + 0.42 * ao));
    let mut lit = tex_lin.mul_elem(light);
    if foliage(block) {
        // Diffuse transmission from the opposite face, strongest for thin, sunlit crowns.
        let back = (-normal.dot(light_dir)).max(0.0);
        if back > 0.0 {
            let light_origin = LightOrigin::new(hit_pos + light_dir * 0.01);
            let through = light_visibility(env.world, env.grids, &light_origin, &env.key_ray, 48.0);
            lit += tex_lin.mul_elem(env.sky.key_color) * (back * through * 1.35);
        }
    }
    // Lift the toe before tone mapping without changing bright highlights.
    let luma = lit.dot(Vec3::new(0.213, 0.715, 0.072));
    lit * (1.0 + 0.8 / (1.0 + luma * 52.0)) + env.sky.ambient * (0.018 * ao)
}

pub(super) fn finalize_color(env: &TraceEnv, mut color: Vec3, water_len: f32, dist: f32) -> Vec3 {
    if water_len > 0.001 {
        let att = Vec3::new(
            (-water_len * 0.34).exp(),
            (-water_len * 0.105).exp(),
            (-water_len * 0.06).exp(),
        );
        let shallows = Vec3::new(0.022, 0.32, 0.31);
        let tint = shallows.lerp(env.sky.deep_water, smoothstep(0.4, 7.0, water_len));
        let scatter = (1.0 - (-water_len * 0.26).exp()) * (0.14 + 0.60 * env.sky.day);
        color = color.mul_elem(att) + tint * scatter;
    }
    if env.camera_underwater {
        let fog = (1.0 - (-(dist * 0.075)).exp()).clamp(0.0, 1.0);
        let tint = env.sky.deep_water * 0.80;
        color = color.lerp(tint, fog * 0.93);
    }
    color.max_elem(Vec3::ZERO)
}

// Normal faces the incident medium. A negative discriminant gives total internal reflection.
pub(super) fn refract(dir: Vec3, normal: Vec3, eta: f32) -> Option<Vec3> {
    let cos_i = (-dir).dot(normal).clamp(0.0, 1.0);
    let k = 1.0 - eta * eta * (1.0 - cos_i * cos_i);
    (k >= 0.0).then(|| (dir * eta + normal * (eta * cos_i - k.sqrt())).normalized())
}

pub(super) fn water_surface(
    env: &TraceEnv,
    pos: Vec3,
    dir: Vec3,
    normal: Vec3,
    t: f32,
    remaining: f32,
) -> Vec3 {
    let exiting = env.camera_underwater;
    let mut wave = if normal.y.abs() > 0.5 {
        (wave_normal(pos, env.time) * normal.y)
            .lerp(normal, 0.82 * smoothstep(8.0, 45.0, t))
            .normalized()
    } else {
        normal
    };
    // Keep reflected rays on the incident side even at grazing angles.
    let mut reflected = dir - wave * (2.0 * dir.dot(wave));
    if reflected.dot(normal) <= 0.0 {
        wave = normal;
        reflected = dir - normal * (2.0 * dir.dot(normal));
    }
    let reflection = trace_ray(
        env,
        pos + normal * 0.004,
        reflected,
        remaining.min(env.reflection_distance),
        1,
    );
    let eta = if exiting { 1.333 } else { 1.0 / 1.333 };
    let Some(bent) = refract(dir, wave, eta).filter(|r| r.dot(normal) < 0.0) else {
        return reflection;
    };
    let air = TraceEnv {
        camera_underwater: false,
        ..*env
    };
    let transmitted = trace_ray(&air, pos - normal * 0.004, bent, remaining, 1);
    let cos = if exiting {
        -bent.dot(wave)
    } else {
        -dir.dot(wave)
    };
    let fresnel = 0.0204 + 0.9796 * (1.0 - cos.clamp(0.0, 1.0)).powi(5);
    let mut result = transmitted.lerp(reflection, fresnel);
    if !exiting {
        let sun = reflected.dot(env.sky.sun_dir).max(0.0).powi(180) * env.sky.sun_visible;
        let moon = reflected.dot(env.sky.moon_dir).max(0.0).powi(180) * env.sky.moon_visible;
        result += env.sky.sun_color * (sun * 2.6) + env.sky.moon_glow * (moon * 1.1);
        result = result.lerp(
            env.sky.fog_color(dir),
            env.sky.haze(t, pos.y - dir.y * t * 0.5),
        );
    }
    result
}

#[inline]
pub(super) fn intersect_plant_plane(
    origin: Vec3,
    dir: Vec3,
    entry_t: f32,
    bx: i32,
    by: i32,
    bz: i32,
    plane: u8,
) -> Option<(f32, Vec3, f32, f32)> {
    let ox = origin.x - bx as f32;
    let oy = origin.y - by as f32;
    let oz = origin.z - bz as f32;
    let px = ox + dir.x * entry_t;
    let pz = oz + dir.z * entry_t;
    let (value, slope, nx, nz) = if plane == 0 {
        (px - pz, dir.x - dir.z, 1.0, -1.0)
    } else {
        (px + pz - 1.0, dir.x + dir.z, 1.0, 1.0)
    };
    if slope.abs() < 1e-5 {
        return None;
    }
    let hit_t = entry_t - value / slope;
    if hit_t < entry_t - 1e-4 {
        return None;
    }
    let local_x = ox + dir.x * hit_t;
    let local_y = oy + dir.y * hit_t;
    let local_z = oz + dir.z * hit_t;
    if !(-0.002..=1.002).contains(&local_x)
        || !(-0.002..=1.002).contains(&local_y)
        || !(-0.002..=1.002).contains(&local_z)
    {
        return None;
    }
    let mut normal = Vec3::new(nx, 0.0, nz).normalized();
    if normal.dot(dir) > 0.0 {
        normal = -normal;
    }
    Some((
        hit_t,
        normal,
        local_x.clamp(0.0, 1.0),
        local_y.clamp(0.0, 1.0),
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn trace_plant_planes(
    env: &TraceEnv,
    block: BlockId,
    bx: i32,
    by: i32,
    bz: i32,
    origin: Vec3,
    dir: Vec3,
    entry_t: f32,
) -> Option<(Vec3, f32)> {
    let mut first = intersect_plant_plane(origin, dir, entry_t, bx, by, bz, 0);
    let mut second = intersect_plant_plane(origin, dir, entry_t, bx, by, bz, 1);
    if let (Some(a), Some(b)) = (first, second) {
        if b.0 < a.0 {
            first = Some(b);
            second = Some(a);
        }
    }
    let face = FaceInfo {
        axis: 2,
        neg: false,
    };
    for (hit_t, normal, u, v) in [first, second].into_iter().flatten() {
        let hit_pos = origin + dir * hit_t;
        let incidence = normal.dot(dir).abs().max(0.16);
        let footprint = hit_t * env.texels_per_unit / incidence.sqrt();
        let gust = env.time * 1.45 + hit_pos.x * 0.85 + hit_pos.z * 0.67 + hit_pos.y * 0.31;
        let wind = (1.0 - smoothstep(1.0, 3.5, footprint)) * 0.018;
        let uv = (u + wind * gust.sin(), v);
        let texel = texture::filtered(block, face, uv, (bx, by, bz), footprint);
        if texel.alpha < 0.5 {
            continue;
        }
        let mut layer = shade_plant_surface(env, texel.color, hit_pos, normal);
        if !env.camera_underwater {
            let fog = env.sky.haze(hit_t, (origin.y + hit_pos.y) * 0.5);
            layer = layer.lerp(env.sky.fog_color(dir), fog);
        }
        return Some((layer, hit_t));
    }
    None
}

pub(super) fn shade_plant_surface(
    env: &TraceEnv,
    albedo: Vec3,
    hit_pos: Vec3,
    normal: Vec3,
) -> Vec3 {
    let tex_lin = to_linear(albedo);
    let light_dir = env.sky.key_dir;
    // Crossed planes are double-sided cutouts: keep sun response independent
    // of which side the camera sees, with a gentle overhead bias so vertical
    // grass and flowers still catch high sun.
    let plane_facing = normal.dot(light_dir).abs();
    let facing = (0.32 + 0.68 * light_dir.y.max(0.0)) * (0.55 + 0.45 * plane_facing);
    let shadow_origin = hit_pos + light_dir * 0.02;
    let direct = facing * shadow_visibility_both_sides(env, shadow_origin);
    let fill = env.sky.ambient * 0.72;
    let bounce = Vec3::new(0.095, 0.081, 0.050) * (env.sky.day * 0.55);
    let light = fill + bounce + env.sky.key_color * direct;
    let lit = tex_lin.mul_elem(light);
    // Lift the toe before tone mapping without changing bright highlights.
    let luma = lit.dot(Vec3::new(0.213, 0.715, 0.072));
    lit * (1.0 + 0.8 / (1.0 + luma * 52.0)) + env.sky.ambient * 0.018
}

pub(super) fn trace_ray(env: &TraceEnv, origin: Vec3, dir: Vec3, max_dist: f32, depth: u8) -> Vec3 {
    let mut x = origin.x.floor() as i32;
    let mut y = origin.y.floor() as i32;
    let mut z = origin.z.floor() as i32;
    let mut cell = x + (z << Z_STRIDE_SHIFT) + (y << Y_STRIDE_SHIFT);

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
    let mut entry_axis = 3u8;
    let mut entry_sign = 0i32;
    let mut accum = Vec3::ZERO;
    let mut trans = 1.0f32;
    let underwater = env.camera_underwater;
    let mut water_len = 0.0f32;
    let blocks = env.world.blocks_raw();
    let solid_bits = &env.grids.solid_bits;
    let escape_y = if step_y > 0 && depth == 0 && !underwater {
        let q = usize::from(dir.x < 0.0) | (usize::from(dir.z < 0.0) << 1);
        let slope = dir.y / dir.x.abs().max(dir.z.abs()).max(1e-8);
        let slopes = &env.grids.sky_slopes[q];
        let start = (y.max(0) as usize).min(slopes.len() - 1);
        if slope > slopes[start] {
            let sky = env.sky.sky_color(dir, origin, env.clouds, env.time);
            return sky.max_elem(Vec3::ZERO) + shafts(env, origin, dir, max_dist);
        }
        slopes.partition_point(|&limit| limit >= slope) as i32
    } else if step_y > 0 && depth != 0 {
        env.grids.visible_top
    } else {
        i32::MAX
    };
    loop {
        let mut block = if (y as u32) < crate::world::WORLD_Y as u32 {
            if ((x as u32) | (z as u32)) < crate::world::WORLD_X as u32 {
                let index = cell as usize;
                // SAFETY: x, z and y were range-checked just above, so `index`
                // is below `WORLD_X * WORLD_Y * WORLD_Z` and `index >> 6` is
                // within the `(cells + 63) / 64` words of `solid_bits`.
                let solid = unsafe { *solid_bits.get_unchecked(index >> 6) };
                if (solid >> (index & 63)) & 1 == 0 {
                    AIR
                } else {
                    // SAFETY: `index` is in bounds as established above, and
                    // `blocks` is the full dense world block buffer.
                    env.world
                        .resolve_block(index, unsafe { *blocks.get_unchecked(index) })
                }
            } else if y <= crate::world::SEA_LEVEL {
                WATER
            } else {
                AIR
            }
        } else if y < 0 {
            BEDROCK
        } else {
            AIR
        };
        // DDA only identifies a candidate cell. A ray may still pass
        // through an empty half, an open gate, or a gap between rails.
        if block >= SHAPE_START {
            let local = origin - Vec3::new(x as f32, y as f32, z as f32);
            if let Some(hit) = model_surface(env.world, (x, y, z), block, local, dir, max_dist) {
                t = hit.dist;
                entry_axis = hit.axis;
                entry_sign = hit.sign;
            } else {
                block = AIR;
            }
        }
        let boundary = depth == 0
            && entry_axis != 3
            && ((!underwater && block == WATER) || (underwater && block == AIR));
        if is_environment_plant(block) {
            if let Some((layer, hit_t)) = trace_plant_planes(env, block, x, y, z, origin, dir, t) {
                accum += layer * trans;
                let color = finalize_color(env, accum, water_len, hit_t);
                return if depth == 0 {
                    color + shafts(env, origin, dir, hit_t)
                } else {
                    color
                };
            }
        } else if block != AIR || boundary {
            let normal = match entry_axis {
                0 => Vec3::new(-entry_sign as f32, 0.0, 0.0),
                1 => Vec3::new(0.0, -entry_sign as f32, 0.0),
                2 => Vec3::new(0.0, 0.0, -entry_sign as f32),
                _ => Vec3::ZERO,
            };
            let hit_pos = origin + dir * t;

            if boundary {
                let surface = water_surface(env, hit_pos, dir, normal, t, max_dist - t);
                return finalize_color(env, accum + surface * trans, water_len, t)
                    + shafts(env, origin, dir, t) * trans;
            }
            if block != WATER {
                let (face, u, v) = hit_face(entry_axis, entry_sign, hit_pos, x, y, z);
                let incidence = normal.dot(dir).abs().max(0.16);
                let footprint = t * env.texels_per_unit / incidence.sqrt();
                let leaves = foliage(block);
                let uv = if leaves && footprint < 3.5 {
                    let gust =
                        env.time * 1.65 + hit_pos.x * 0.68 + hit_pos.z * 0.53 + hit_pos.y * 0.34;
                    let wind = (1.0 - smoothstep(1.0, 3.5, footprint)) * 0.036;
                    (u + wind * gust.sin(), v + wind * 0.5 * (gust * 1.37).cos())
                } else {
                    (u, v)
                };
                let texel = texture::filtered(block, face, uv, (x, y, z), footprint);
                let glass = block == ICE || is_glass(block);
                let cutout = matches!(shape(block), Shape::Door | Shape::Trapdoor | Shape::Pane);
                let alpha = if glass || ((leaves || cutout) && footprint > 1.0) {
                    texel.alpha.clamp(0.0, 1.0)
                } else if (leaves || cutout) && texel.alpha < 0.5 {
                    0.0
                } else {
                    1.0
                };
                if alpha > 0.003 {
                    let layer = if glass {
                        let ao = ambient_occlusion(env, x, y, z, normal, face.axis, u, v);
                        let light = env.sky.ambient * (0.88 * ao) + env.sky.key_color * (0.30 * ao);
                        to_linear(texel.color).mul_elem(light)
                    } else {
                        shade_surface(
                            env,
                            block,
                            x,
                            y,
                            z,
                            normal,
                            face,
                            u,
                            v,
                            hit_pos,
                            texel.color,
                        )
                    };
                    let layer = if water_len > 0.0
                        && water_len < 8.0
                        && normal.y > 0.5
                        && env.sky.day > 0.0
                    {
                        let gain =
                            caustic(hit_pos, env.time) * env.sky.day * (1.0 - water_len / 8.0);
                        layer
                            * (1.0
                                + 0.58
                                    * gain
                                    * light_visibility(
                                        env.world,
                                        env.grids,
                                        &LightOrigin::new(hit_pos + normal * 0.01),
                                        &env.sun_ray,
                                        48.0,
                                    ))
                    } else {
                        layer
                    };
                    // Fog each visible layer at its own depth before compositing foliage and glass.
                    let layer = if env.camera_underwater {
                        layer
                    } else {
                        let fog = env.sky.haze(t, (origin.y + hit_pos.y) * 0.5);
                        layer.lerp(env.sky.fog_color(dir), fog)
                    };
                    accum += layer * (trans * alpha);
                    trans *= 1.0 - alpha;
                    if trans < 0.012 {
                        let color = finalize_color(env, accum, water_len, t);
                        return if depth == 0 {
                            color + shafts(env, origin, dir, t)
                        } else {
                            color
                        };
                    }
                }
            }
        }

        let (t_next, next_axis, next_sign) = if t_max_x <= t_max_y && t_max_x <= t_max_z {
            let t_next = t_max_x;
            t_max_x += inv_x;
            x += step_x;
            cell += step_x;
            (t_next, 0, step_x)
        } else if t_max_y <= t_max_z {
            let t_next = t_max_y;
            t_max_y += inv_y;
            y += step_y;
            if y >= escape_y {
                if block == WATER {
                    water_len += (t_next.min(max_dist) - t).max(0.0);
                }
                break;
            }
            cell += step_y << Y_STRIDE_SHIFT;
            (t_next, 1, step_y)
        } else {
            let t_next = t_max_z;
            t_max_z += inv_z;
            z += step_z;
            cell += step_z << Z_STRIDE_SHIFT;
            (t_next, 2, step_z)
        };

        if block == WATER && t_next > t {
            water_len += (t_next.min(max_dist) - t).max(0.0);
        }
        if t_next > max_dist {
            break;
        }
        t = t_next;
        entry_axis = next_axis;
        entry_sign = next_sign;
    }

    let sky_color = env.sky.sky_color(dir, origin, env.clouds, env.time);
    let color = finalize_color(env, accum + sky_color * trans, water_len, max_dist);
    if depth == 0 {
        color + shafts(env, origin, dir, max_dist)
    } else {
        color
    }
}
