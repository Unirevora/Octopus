use super::color::pow22;
use super::pipeline::antialias;
use super::*;

fn test_pool() -> WorkerPool {
    let threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(4)
        .clamp(2, 8);
    WorkerPool::new(threads)
}

fn blank_world(seed: u64) -> World {
    World::from_parts(
        seed,
        vec![AIR as u8; crate::world::WORLD_X * crate::world::WORLD_Y * crate::world::WORLD_Z],
    )
    .unwrap()
}

fn sync_test_grids(grids: &mut WorldGrids, world: &World) {
    let pool = test_pool();
    grids.sync_parallel(world, &pool);
}

#[test]
fn low_ground_gets_morning_mist_but_nearby_blocks_stay_clear() {
    let morning = SkyState::new(6.3);
    let noon = SkyState::new(12.0);
    assert_eq!(morning.haze(4.0, 23.0), 0.0);
    assert!(morning.haze(40.0, 23.0) > morning.haze(40.0, 55.0));
    assert!(morning.haze(40.0, 23.0) > noon.haze(40.0, 23.0));
    assert!(noon.haze(80.0, 23.0) > noon.haze(40.0, 23.0));
}

#[test]
fn sight_contrasts_with_both_snow_and_shadows() {
    for value in [0, 255] {
        let mut frame = [[value; 3]; 81];
        draw_crosshair(&mut frame, 9, 9);
        assert!(value.abs_diff(frame[40][0]) > 220);
    }
}

#[test]
fn plant_crossed_planes_hit_in_ray_order_with_local_uvs() {
    let origin = Vec3::new(0.25, 0.5, -2.0);
    let dir = Vec3::new(0.0, 0.0, 1.0);

    let first = intersect_plant_plane(origin, dir, 2.0, 0, 0, 0, 0)
        .expect("ray should cross the X=Z plant plane");
    let second = intersect_plant_plane(origin, dir, 2.0, 0, 0, 0, 1)
        .expect("ray should cross the X+Z=1 plant plane");
    assert!((first.0 - 2.25).abs() < 1e-4);
    assert!((second.0 - 2.75).abs() < 1e-4);
    assert!((first.2 - 0.25).abs() < 1e-4 && (first.3 - 0.5).abs() < 1e-4);
    assert!((second.2 - 0.25).abs() < 1e-4 && (second.3 - 0.5).abs() < 1e-4);
    assert!(first.1.x > 0.0 && first.1.z < 0.0);
    assert!(second.1.x < 0.0 && second.1.z < 0.0);
    assert!(first.1.dot(dir) < 0.0 && second.1.dot(dir) < 0.0);

    let parallel = Vec3::new(0.5, 0.0, 0.5).normalized();
    assert!(intersect_plant_plane(origin, parallel, 2.0, 0, 0, 0, 0).is_none());
}

#[test]
fn plant_selection_draws_a_compact_non_collision_outline() {
    let camera = Camera::new(Vec3::new(0.5, 0.5, 3.0), 0.0, 0.0);
    let basis = camera.basis(96, 64, 1.0);
    let mut frame = vec![[24, 36, 48]; 96 * 64];
    let before = frame.clone();
    let plant_hit = RayHit {
        block: POPPY,
        x: 0,
        y: 0,
        z: 0,
        normal: Vec3::UP,
        dist: 2.5,
    };
    draw_selection_outline(&mut frame, 96, 64, &basis, &plant_hit, 0.0, None);
    let plant_pixels = frame
        .iter()
        .zip(&before)
        .filter(|(actual, original)| actual != original)
        .count();
    assert!(
        plant_pixels > 0,
        "a selectable plant needs a visible outline"
    );

    let stone_hit = RayHit {
        block: STONE,
        ..plant_hit
    };
    let mut stone_frame = before.clone();
    draw_selection_outline(&mut stone_frame, 96, 64, &basis, &stone_hit, 0.0, None);
    let stone_pixels = stone_frame
        .iter()
        .zip(&before)
        .filter(|(actual, original)| actual != original)
        .count();
    assert!(
        stone_pixels > plant_pixels,
        "plant bounds should be smaller than a full cube"
    );
}

#[test]
fn plants_stay_light_transparent_and_shade_independently_of_view_side() {
    assert_eq!(LIGHT_CLASSES[LEAVES as usize], LIGHT_FOLIAGE);
    assert_eq!(LIGHT_CLASSES[POPPY as usize], LIGHT_TRANSPARENT);
    assert_eq!(LIGHT_CLASSES[SHORT_GRASS as usize], LIGHT_TRANSPARENT);
    assert_eq!(LIGHT_CLASSES[FERN as usize], LIGHT_TRANSPARENT);

    let mut world = blank_world(9);
    world.set(10, 10, 10, POPPY);
    world.set(12, 10, 10, LEAVES);
    world.set(20, 10, 20, DANDELION);
    for x in 18..23 {
        for z in 18..23 {
            world.set(x, 14, z, STONE);
        }
    }
    let mut grids = WorldGrids::new();
    sync_test_grids(&mut grids, &world);

    let down = LightRay::new(Vec3::new(0.0, -1.0, 0.0));
    let open_plant = light_visibility(
        &world,
        &grids,
        &LightOrigin::new(Vec3::new(10.5, 11.5, 10.5)),
        &down,
        4.0,
    );
    assert_eq!(
        open_plant, 1.0,
        "open-sky rays must pass through a plant cell"
    );
    let under_leaves = light_visibility(
        &world,
        &grids,
        &LightOrigin::new(Vec3::new(12.5, 11.5, 10.5)),
        &down,
        4.0,
    );
    assert!((under_leaves - 0.43).abs() < 1e-5);

    let sky = SkyState::new(12.0);
    let clouds = Perlin::new(1);
    let mut caches = RayCaches::new();
    caches.begin_frame();
    let env = TraceEnv {
        world: &world,
        grids: &grids,
        sky: &sky,
        clouds: &clouds,
        caches: &caches,
        time: 0.0,
        camera_underwater: false,
        reflection_distance: DEFAULT_REFLECT_MAX_DIST,
        texels_per_unit: 0.06,
        light_samples: light_disc(sky.key_dir, 0.0).map(LightRay::new),
        sun_ray: LightRay::new(sky.sun_dir),
        key_ray: LightRay::new(sky.key_dir),
    };
    let albedo = Vec3::new(0.35, 0.62, 0.24);
    let normal = Vec3::new(1.0, 0.0, -1.0).normalized();
    let open = shade_plant_surface(&env, albedo, Vec3::new(10.5, 10.6, 10.5), normal);
    let flipped = shade_plant_surface(&env, albedo, Vec3::new(10.5, 10.6, 10.5), -normal);
    assert_eq!(open.x.to_bits(), flipped.x.to_bits());
    assert_eq!(open.y.to_bits(), flipped.y.to_bits());
    assert_eq!(open.z.to_bits(), flipped.z.to_bits());
    let shaded = shade_plant_surface(&env, albedo, Vec3::new(20.5, 10.6, 20.5), normal);
    let luma = |c: Vec3| c.dot(Vec3::new(0.213, 0.715, 0.072));
    assert!(
        luma(open) > luma(shaded) * 1.15,
        "open plant {:?} should be clearly brighter than roof-shaded {:?}",
        open,
        shaded
    );
}

#[test]
fn antialias_smooths_only_staircase_corners() {
    let mut pixels = [[0; 3]; 9];
    pixels[1] = [255; 3];
    let mut scratch = Vec::new();
    antialias(&mut pixels, 3, &mut scratch);
    assert_eq!(pixels[4], [0; 3]);
    pixels[3] = [255; 3];
    antialias(&mut pixels, 3, &mut scratch);
    assert!((1..80).contains(&pixels[4][0]));
}

#[test]
fn water_and_history_follow_view_and_world_changes() {
    let oblique = Vec3::new(0.8, -0.6, 0.0);
    let bent = refract(oblique, Vec3::UP, 1.0 / 1.333).unwrap();
    assert!(bent.x < oblique.x && bent.y < oblique.y);
    assert!(refract(oblique, Vec3::UP, 1.333).is_none());
    let mut world = World::from_parts(
        1,
        vec![AIR as u8; crate::world::WORLD_X * crate::world::WORLD_Y * crate::world::WORLD_Z],
    )
    .unwrap();
    for x in 8..24 {
        for z in 8..24 {
            world.set(x, 10, z, STONE);
            world.set(x, 11, z, WATER);
        }
    }
    let mut renderer = Renderer::new(Some(8));
    let mut cam = Camera::new(Vec3::new(16.5, 14.0, 16.5), 0.0, -0.8);
    let render = |r: &mut Renderer, w: &World, c: &Camera| r.render(w, c, 24, 16, 1.0, 12.0, 1.0);
    render(&mut renderer, &world, &cam);
    let first = renderer.pixels.clone();
    render(&mut renderer, &world, &cam);
    assert_eq!(renderer.still_frames, 1);
    assert_ne!(renderer.pixels, first);
    world.set(16, 12, 14, BRICK);
    render(&mut renderer, &world, &cam);
    assert_eq!(renderer.still_frames, 0);
    render(&mut renderer, &world, &cam);
    cam.pos.y = 11.5;
    cam.pitch = 0.9;
    render(&mut renderer, &world, &cam);
    assert_eq!(renderer.still_frames, 0);
    assert!(renderer
        .history
        .iter()
        .all(|v| v.length_squared().is_finite()));
}

#[test]
fn sky_cycles_between_night_and_day() {
    let noon = SkyState::new(12.5);
    let midnight = SkyState::new(0.0);
    let dusk = SkyState::new(18.2);
    assert!(noon.day > 0.9);
    assert!(midnight.night > 0.9);
    assert!(dusk.elev < 0.05);
    assert!(noon.zenith.length() > midnight.zenith.length());
    assert!(noon.key_color.length() > midnight.key_color.length());
}

#[test]
fn renderer_produces_a_rich_image_and_overlays_are_safe() {
    let mut world = blank_world(20261215);
    let x0 = 96;
    let z0 = 96;
    let ground = 32;
    for z in 0..48 {
        for x in 0..48 {
            let surface = match ((x / 4) + (z / 4)) % 6 {
                0 => GRASS,
                1 => SAND,
                2 => DIRT,
                3 => STONE,
                4 => BRICK,
                _ => PLANKS,
            };
            for y in (ground - 5)..ground {
                world.set(
                    x0 + x,
                    y,
                    z0 + z,
                    if (y + x) % 3 == 0 { DIRT } else { STONE },
                );
            }
            world.set(x0 + x, ground, z0 + z, surface);
        }
    }
    for z in 18..30 {
        for x in 16..30 {
            for y in 30..=ground {
                world.set(x0 + x, y, z0 + z, AIR);
            }
            world.set(x0 + x, 29, z0 + z, STONE);
            for y in 30..=ground {
                world.set(x0 + x, y, z0 + z, WATER);
            }
        }
    }
    for (tx, tz, log, leaf) in [
        (5i32, 10i32, LOG, LEAVES),
        (38, 12, BIRCH_LOG, BIRCH_LEAVES),
        (8, 38, SPRUCE_LOG, PINE_LEAVES),
        (38, 38, JUNGLE_LOG, JUNGLE_LEAVES),
    ] {
        for y in (ground + 1)..=(ground + 7) {
            world.set(x0 + tx, y, z0 + tz, log);
        }
        for dy in 5..=8 {
            for dz in -2..=2 {
                for dx in -2..=2 {
                    if dx * dx + dz * dz <= 5
                        && world.get(x0 + tx + dx, ground + dy, z0 + tz + dz) == AIR
                    {
                        world.set(x0 + tx + dx, ground + dy, z0 + tz + dz, leaf);
                    }
                }
            }
        }
    }
    for y in 0..=6 {
        for dz in 0..3 {
            world.set(
                x0 + 34,
                ground + 1 + y,
                z0 + 38 + dz,
                if y == 6 { GLOWSTONE } else { RED_WOOL },
            );
            world.set(
                x0 + 35,
                ground + 1 + y,
                z0 + 38 + dz,
                if y == 6 { GLOWSTONE } else { BLUE_WOOL },
            );
        }
    }
    let camera = Camera::new(
        Vec3::new((x0 + 24) as f32, (ground + 4) as f32, (z0 + 4) as f32),
        std::f32::consts::PI,
        -0.10,
    );
    let mut renderer = Renderer::new(Some(8));
    let w = 96;
    let h = 54;
    renderer.render(&world, &camera, w, h, 1.0, 14.0, 2.0);
    assert_eq!(renderer.pixels.len(), w * h);
    let bright = renderer
        .pixels
        .iter()
        .filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 60)
        .count();
    assert!(bright > (w * h) / 2);
    let unique = renderer
        .pixels
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len();
    assert!(
        unique > 150,
        "image should not be flat, got {unique} colors"
    );
    draw_crosshair(&mut renderer.pixels, w, h);
    let basis = camera.basis(w, h, 1.0);
    let hit = RayHit {
        block: STONE,
        x: x0 + 24,
        y: ground,
        z: z0 + 8,
        normal: Vec3::UP,
        dist: 2.0,
    };
    draw_selection_outline(&mut renderer.pixels, w, h, &basis, &hit, 0.0, None);
}

#[test]
fn linear_cache_is_bit_exact_with_direct_powf() {
    let mut values = vec![0.0f32, -1.0, 0.01, 0.5, 1.0, 0.333_333_34, 0.123_456_79];
    let mut rng = Rng::new(7);
    for _ in 0..256 {
        values.push(rng.next_f32());
    }
    for value in values {
        let expected = value.max(0.0).powf(2.2).to_bits();
        assert_eq!(pow22(value).to_bits(), expected);
        assert_eq!(pow22(value).to_bits(), expected);
    }
    let color = Vec3::new(0.2, 0.7, 0.9);
    assert_eq!(
        to_linear(color),
        Vec3::new(0.2f32.powf(2.2), 0.7f32.powf(2.2), 0.9f32.powf(2.2))
    );
}

fn reference_light_visibility(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> f32 {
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
    let mut visibility = 1.0f32;
    loop {
        if y >= crate::world::WORLD_Y as i32 && step_y >= 0 {
            return visibility;
        }
        let block = world.voxel_ray(x, y, z);
        if foliage(block) {
            visibility *= 0.43;
            if visibility < 0.025 {
                return 0.0;
            }
        } else if blocks_light(block) {
            return 0.0;
        }
        let t;
        if t_max_x <= t_max_y && t_max_x <= t_max_z {
            t = t_max_x;
            t_max_x += inv_x;
            x += step_x;
        } else if t_max_y <= t_max_z {
            t = t_max_y;
            t_max_y += inv_y;
            y += step_y;
        } else {
            t = t_max_z;
            t_max_z += inv_z;
            z += step_z;
        }
        if t > max_dist {
            return visibility;
        }
    }
}

#[test]
fn optimized_light_visibility_matches_reference_dda() {
    let mut world = World::from_parts(
        3,
        vec![AIR as u8; crate::world::WORLD_X * crate::world::WORLD_Y * crate::world::WORLD_Z],
    )
    .unwrap();
    for x in 24..72 {
        for z in 24..72 {
            let h = 12 + ((x * 7 + z * 13) % 9);
            for y in 0..h {
                world.set(x, y, z, STONE);
            }
            world.set(x, h, z, GRASS);
            if (x + z) % 11 == 0 {
                for y in h + 1..h + 4 {
                    world.set(x, y, z, LEAVES);
                }
            }
            if (x * 5 + z) % 19 == 0 {
                world.set(x, h + 1, z, SHORT_GRASS);
            }
            if (x * 3 + z) % 17 == 0 {
                world.set(x, h + 1, z, GLASS);
            }
        }
    }
    let mut grids = WorldGrids::new();
    sync_test_grids(&mut grids, &world);
    let mut rng = Rng::new(91);
    for i in 0..18000 {
        if i % 1500 == 0 {
            let phase = i / 1500;
            if phase < 4 {
                grids.prepare_shadows([0, 4, 16, 64][phase]);
            } else {
                let dirs = [
                    [1, 1],
                    [-1, 1],
                    [1, -1],
                    [-1, -1],
                    [0, -1],
                    [1, 0],
                    [0, 1],
                    [-1, 0],
                ];
                grids.prepare_directional_shadows(12, dirs[phase - 4]);
            }
        }
        let origin = Vec3::new(
            28.0 + rng.next_f32() * 40.0,
            14.0 + rng.next_f32() * 18.0,
            28.0 + rng.next_f32() * 40.0,
        );
        let dir = Vec3::new(
            rng.next_f32() * 2.0 - 1.0,
            rng.next_f32() * 2.0 - 1.0,
            rng.next_f32() * 2.0 - 1.0,
        )
        .normalized();
        let max_dist = if rng.next_f32() < 0.5 { 54.0 } else { 76.0 };
        assert_eq!(
            light_visibility(
                &world,
                &grids,
                &LightOrigin::new(origin),
                &LightRay::new(dir),
                max_dist
            )
            .to_bits(),
            reference_light_visibility(&world, origin, dir, max_dist).to_bits()
        );
    }
}

#[test]
fn world_grids_and_ao_cache_match_direct_lookups() {
    let mut world = World::from_parts(
        5,
        vec![AIR as u8; crate::world::WORLD_X * crate::world::WORLD_Y * crate::world::WORLD_Z],
    )
    .unwrap();
    world.set(10, 10, 10, STONE);
    world.set(11, 10, 10, LEAVES);
    world.set(12, 10, 10, GLASS);
    world.set(13, 10, 10, RED_STAINED_GLASS);
    world.set(10, 11, 11, WATER);
    let mut grids = WorldGrids::new();
    sync_test_grids(&mut grids, &world);
    for &((x, y, z), expected) in &[
        ((10, 10, 10), LIGHT_OPAQUE),
        ((11, 10, 10), LIGHT_FOLIAGE),
        ((12, 10, 10), LIGHT_TRANSPARENT),
        ((13, 10, 10), LIGHT_TRANSPARENT),
        ((10, 11, 11), LIGHT_TRANSPARENT),
        ((0, 0, 0), LIGHT_TRANSPARENT),
    ] {
        let cell =
            (x as usize) | ((z as usize) << Z_STRIDE_SHIFT) | ((y as usize) << Y_STRIDE_SHIFT);
        let word = grids.light_classes[cell >> 2];
        let class = (word >> ((cell & 3) << 1)) & 3;
        assert_eq!(class, expected);
        let solid = (grids.solid_bits[cell >> 6] >> (cell & 63)) & 1;
        assert_eq!(solid, (world.get(x, y, z) != AIR) as u64);
    }
    assert_eq!(grids.column_tops[10 | (10 << Z_STRIDE_SHIFT)], 11);
    assert_eq!(grids.column_tops[11 | (10 << Z_STRIDE_SHIFT)], 11);
    assert_eq!(grids.column_tops[10 | (11 << Z_STRIDE_SHIFT)], 0);

    let sky = SkyState::new(12.0);
    let clouds = Perlin::new(1);
    let mut caches = RayCaches::new();
    caches.begin_frame();
    let env = TraceEnv {
        world: &world,
        grids: &grids,
        sky: &sky,
        clouds: &clouds,
        caches: &caches,
        time: 0.0,
        camera_underwater: false,
        reflection_distance: DEFAULT_REFLECT_MAX_DIST,
        texels_per_unit: 0.06,
        light_samples: light_disc(sky.key_dir, 0.0).map(LightRay::new),
        sun_ray: LightRay::new(sky.sun_dir),
        key_ray: LightRay::new(sky.key_dir),
    };
    let normal = Vec3::new(-1.0, 0.0, 0.0);
    let levels = ao_levels(&world, 10, 10, 10, normal, 0);
    for (u, v) in [(0.0, 0.0), (0.3, 0.7), (1.0, 0.5)] {
        let cached = ambient_occlusion(&env, 10, 10, 10, normal, 0, u, v);
        let direct = ao_value(levels, u, v);
        assert_eq!(cached.to_bits(), direct.to_bits());
    }
}

#[test]
fn incremental_world_grid_updates_match_a_full_rebuild() {
    let mut world = World::from_parts(
        17,
        vec![AIR as u8; crate::world::WORLD_X * crate::world::WORLD_Y * crate::world::WORLD_Z],
    )
    .unwrap();
    world.set(200, 30, 260, STONE);
    world.set(201, 30, 260, LEAVES);
    world.set(203, 44, 260, GLASS);
    let pool = test_pool();
    let mut grids = WorldGrids::new();
    grids.sync_parallel(&world, &pool);
    assert_eq!(grids.column_tops[200 | (260 << Z_STRIDE_SHIFT)], 31);
    assert_eq!(grids.column_tops[201 | (260 << Z_STRIDE_SHIFT)], 31);
    assert_eq!(grids.column_tops[203 | (260 << Z_STRIDE_SHIFT)], 0);

    grids.prepare_shadows(16);
    world.set(200, 52, 260, STONE);
    grids.sync_parallel(&world, &pool);
    assert_eq!(grids.shadow_rise, 0);
    assert_eq!(grids.column_tops[200 | (260 << Z_STRIDE_SHIFT)], 53);
    world.set(200, 52, 260, AIR);
    world.set(201, 30, 260, AIR);
    grids.sync_parallel(&world, &pool);

    let mut rebuilt = WorldGrids::new();
    rebuilt.sync_parallel(&world, &pool);
    assert_eq!(grids.solid_bits, rebuilt.solid_bits);
    assert_eq!(grids.occupied_tops, rebuilt.occupied_tops);
    grids.prepare_visible_top(Vec3::new(201.0, 0.0, 260.0), 96.0);
    assert_eq!(grids.visible_top, 45); // glass is visible despite casting no shadow
    assert_eq!(grids.light_classes, rebuilt.light_classes);
    assert_eq!(grids.column_tops, rebuilt.column_tops);
    assert_eq!(grids.tile_tops, rebuilt.tile_tops);
    assert_eq!(grids.column_tops[200 | (260 << Z_STRIDE_SHIFT)], 31);
    assert_eq!(grids.column_tops[201 | (260 << Z_STRIDE_SHIFT)], 0);
}

#[test]
fn renderer_settings_clamp_and_reset_temporal_state() {
    let mut renderer = Renderer::new(Some(1));
    assert_eq!(renderer.render_settings(), RenderSettings::default());
    renderer.still_frames = 5;
    renderer.set_render_settings(&RenderSettings {
        view_distance: 999.0,
        quality: RenderQuality::Low,
    });
    assert_eq!(renderer.view_distance, MAX_VIEW_DISTANCE);
    assert_eq!(renderer.quality, RenderQuality::Low);
    assert_eq!(renderer.still_frames, 0);
    assert!(renderer.previous.is_none());
    renderer.set_render_settings(&RenderSettings {
        view_distance: f32::NAN,
        quality: RenderQuality::High,
    });
    assert_eq!(renderer.view_distance, DEFAULT_VIEW_DISTANCE);
    assert_eq!(renderer.quality, RenderQuality::High);
    renderer.set_render_settings(&RenderSettings {
        view_distance: 1.0,
        quality: RenderQuality::Medium,
    });
    assert_eq!(renderer.view_distance, MIN_VIEW_DISTANCE);
    assert_eq!(renderer.render_settings().quality, RenderQuality::Medium);
}

#[test]
fn ao_cache_keys_preserve_full_world_cell_bits_and_generation() {
    let table = CacheTable::new(10);
    let mut caches = RayCaches::new();
    caches.begin_frame();
    let cell = (1u32 << CELL_BITS) - 17;
    let key = caches.face_key(cell, 5);
    table.set(key, 0xa5);
    assert_eq!(table.get(key), Some(0xa5));
    assert_eq!(table.get(caches.face_key(cell - 1, 5)), None);
    assert_eq!(table.get(caches.face_key(cell, 4)), None);
    for _ in 0..CACHE_GENERATIONS {
        caches.begin_frame();
    }
    assert_eq!(caches.generation, 1);
    assert_eq!(table.get(key), Some(0xa5));
}

#[test]
fn skyline_culling_matches_full_walk_in_all_quadrants() {
    let mut world = blank_world(32);
    let mut grids = WorldGrids::new();
    let pool = test_pool();
    let sky = SkyState::new(16.8);
    let clouds = Perlin::new(32);
    let mut caches = RayCaches::new();
    caches.begin_frame();
    let origin = Vec3::new(64.0, 32.5, 64.0);
    for (dx, dz, block) in [
        (1, 1, GLASS),
        (-1, 1, LEAVES),
        (1, -1, STONE),
        (-1, -1, WATER),
    ] {
        for i in 4..24 {
            world.set(64 + dx * i, 32 + i / 2, 64 + dz * i, block);
        }
    }
    grids.sync_parallel(&world, &pool);
    let sample = |grids: &WorldGrids| {
        let env = TraceEnv {
            world: &world,
            grids,
            sky: &sky,
            clouds: &clouds,
            caches: &caches,
            time: 0.2,
            camera_underwater: false,
            reflection_distance: DEFAULT_REFLECT_MAX_DIST,
            texels_per_unit: 0.06,
            light_samples: light_disc(sky.key_dir, 0.0).map(LightRay::new),
            sun_ray: LightRay::new(sky.sun_dir),
            key_ray: LightRay::new(sky.key_dir),
        };
        let mut colors = Vec::new();
        for x in -8..=8 {
            for z in -8..=8 {
                for y in [0.01, 1.0, 3.99, 4.0, 4.01, 8.0, 16.0] {
                    let dir = Vec3::new(x as f32, y, z as f32).normalized();
                    let c = trace_ray(&env, origin, dir, 54.0, 0);
                    colors.push([c.x.to_bits(), c.y.to_bits(), c.z.to_bits()]);
                }
            }
        }
        colors
    };
    let reference = sample(&grids);
    grids.prepare_visible_top(origin, 54.0);
    grids.prepare_shadows(12);
    for (index, (a, b)) in reference.iter().zip(sample(&grids)).enumerate() {
        assert_eq!(*a, b, "ray {index}");
    }
}

#[test]
fn model_rays_and_shadows_follow_state_after_a_grid_rebuild_or_an_edit() {
    let mut world = blank_world(72);
    let mut grids = WorldGrids::new();
    let pool = test_pool();
    let fixed = (10, 32, 10);
    let ray = Vec3::new(0., 0., -1.);
    let point = |x: f32, y: f32| Vec3::new(10. + x, 32. + y, 12.);
    let pick = |w: &World, x, y| w.raycast(point(x, y), ray, 4.);
    let visible = |w: &World, g: &WorldGrids, x, y| {
        light_visibility(
            w,
            g,
            &LightOrigin::new(point(x, y)),
            &LightRay::new(ray),
            2.5,
        )
    };
    let set = |w: &mut World, id| assert!(w.set(fixed.0, fixed.1, fixed.2, id));
    let upper = with_state(OAK_SLAB, 1);
    set(&mut world, upper);
    world.set(10, 32, 8, BRICK);
    world.set(12, 32, 10, with_state(GLASS_PANE, 1));
    grids.sync_parallel(&world, &pool);
    assert_eq!(pick(&world, 0.5, 0.75).unwrap().block, upper);
    assert_eq!(pick(&world, 0.5, 0.25).unwrap().block, BRICK);
    assert_eq!(visible(&world, &grids, 0.5, 0.75), 0.);
    assert_eq!(visible(&world, &grids, 0.5, 0.25), 1.);
    assert_eq!(grids.column_tops[12 | (10 << Z_STRIDE_SHIFT)], 0);
    set(&mut world, OAK_STAIRS);
    let tread = world
        .raycast(Vec3::new(10.5, 34., 10.8), -Vec3::UP, 2.)
        .unwrap();
    assert_eq!((tread.dist, tread.normal), (1.5, Vec3::UP));
    assert_eq!(pick(&world, 0.4, 0.75).unwrap().dist, 1.5);
    set(&mut world, OAK_FENCE);
    world.set(11, 32, 10, STONE);
    grids.sync_parallel(&world, &pool);
    assert_eq!(pick(&world, 0.8, 0.5).unwrap().block, OAK_FENCE);
    assert_eq!(pick(&world, 0.8, 0.65).unwrap().block, BRICK);
    assert_eq!(visible(&world, &grids, 0.8, 0.65), 1.);
    set(&mut world, with_state(OAK_FENCE_GATE, 4));
    grids.sync_parallel(&world, &pool);
    assert_eq!(visible(&world, &grids, 0.5, 0.5), 1.);
    assert_eq!(pick(&world, 0.5, 0.5).unwrap().block, BRICK);
    set(&mut world, OAK_FENCE_GATE);
    grids.sync_parallel(&world, &pool);
    assert_eq!(visible(&world, &grids, 0.5, 0.5), 0.);
    assert_eq!(pick(&world, 0.5, 0.5).unwrap().block, OAK_FENCE_GATE);
    set(&mut world, with_state(OAK_DOOR, 4 | 16));
    assert_eq!(pick(&world, 0.5, 0.5).unwrap().block, BRICK);
    assert_eq!(
        pick(&world, 0.92, 0.5).unwrap().block,
        with_state(OAK_DOOR, 4 | 16)
    );
    let mut rebuilt = WorldGrids::new();
    rebuilt.sync_parallel(&world, &pool);
    grids.sync_parallel(&world, &pool);
    assert_eq!(rebuilt.column_tops, grids.column_tops);
    assert_eq!(rebuilt.light_classes, grids.light_classes);
    assert_eq!(rebuilt.solid_bits, grids.solid_bits);
}
