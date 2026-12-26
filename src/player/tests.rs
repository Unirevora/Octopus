use super::*;

fn flat_test_world() -> World {
    // Physics fixtures only need an isolated empty volume and a known floor.
    let mut world = World::from_parts(
        909,
        vec![AIR as u8; WORLD_X * crate::world::WORLD_Y * WORLD_Z],
    )
    .unwrap();
    for z in 40..60 {
        for x in 40..60 {
            world.set(x, 44, z, GRASS);
        }
    }
    world
}

#[test]
fn partial_blocks_clip_feet_head_and_fast_side_motion() {
    let mut world = flat_test_world();
    world.set(50, 48, 50, OAK_SLAB);
    let mut player = Player::new(Vec3::new(50.5, 50.0, 50.5), 0.0);
    player.vel.y = -42.0;
    update_player(&mut player, &world, MoveInput::default(), 0.08);
    assert_eq!(player.pos.y, 48.5);
    assert!(player.on_ground && !collides(&world, player.pos));

    world.set(50, 48, 50, with_state(OAK_SLAB, 1));
    player.pos.y = 46.6;
    player.vel.y = JUMP_SPEED;
    update_player(&mut player, &world, MoveInput::default(), 0.04);
    assert!((player.pos.y + PLAYER_HEIGHT - 48.5).abs() < 0.001);
    assert!(!collides(&world, player.pos));

    world.set(50, 45, 48, GLASS_PANE);
    player.pos = Vec3::new(50.5, 45., 49.);
    player.flying = true;
    player.vel = Vec3::new(0., 0., -FLY_SPEED);
    let forward = MoveInput {
        forward: 1.,
        ..MoveInput::default()
    };
    update_player(&mut player, &world, forward, 0.08);
    assert!((player.pos.z - (48. + 9. / 16. + PLAYER_HALF_WIDTH)).abs() < 0.001);
    assert!(!collides(&world, player.pos));
}

#[test]
fn stairs_climb_in_half_steps_and_stop_under_a_low_ceiling() {
    let mut world = flat_test_world();
    world.set(50, 45, 48, OAK_STAIRS);
    let mut player = Player::new(Vec3::new(50.5, 45., 49.35), 0.);
    player.on_ground = true;
    let forward = MoveInput {
        forward: 1.,
        ..MoveInput::default()
    };
    let mut half_step = false;
    for _ in 0..12 {
        update_player(&mut player, &world, forward, 1. / 60.);
        half_step |= player.pos.y == 45.5;
        assert!(!collides(&world, player.pos));
    }
    assert!(half_step);
    assert_eq!(player.pos.y, 46.);
    world.set(50, 47, 49, STONE);
    player.pos = Vec3::new(50.5, 45., 49.35);
    for _ in 0..10 {
        update_player(&mut player, &world, forward, 1. / 60.);
    }
    assert_eq!(player.pos.y, 45.);
    assert!(player.pos.z >= 49.299);
    assert!(!collides(&world, player.pos));
}

#[test]
fn fences_walls_and_closed_gates_reach_above_the_visual_cell() {
    let mut world = flat_test_world();
    for id in [OAK_FENCE, COBBLESTONE_WALL, OAK_FENCE_GATE] {
        world.set(50, 45, 48, id);
        assert!(collides(&world, Vec3::new(50.5, 46.49, 48.5)));
        assert!(!collides(&world, Vec3::new(50.5, 46.5, 48.5)));
        let mut player = Player::new(Vec3::new(50.5, 45., 49.5), 0.);
        player.on_ground = true;
        let forward = MoveInput {
            forward: 1.,
            ..MoveInput::default()
        };
        for _ in 0..15 {
            update_player(&mut player, &world, forward, 0.04);
        }
        assert_eq!(player.pos.y, 45.);
        assert!(player.pos.z > 48.8);
    }
    world.set(50, 45, 48, with_state(OAK_FENCE_GATE, 4));
    assert!(!collides(&world, Vec3::new(50.5, 45., 48.5)));
}

#[test]
fn slab_halves_merge_only_on_the_exposed_face_and_stairs_follow_aim() {
    let mut world = flat_test_world();
    let mut player = Player::new(Vec3::new(50.5, 45., 50.5), 0.);
    player.pitch = (-1.62f32).atan2(3.);
    assert!(matches!(
        place_block(&mut world, &player, OAK_SLAB),
        PlaceOutcome::Placed {
            block: OAK_SLAB,
            ..
        }
    ));
    assert_eq!(world.get(50, 45, 47), OAK_SLAB);
    player.pitch = (-1.12f32).atan2(3.);
    assert!(matches!(
        place_block(&mut world, &player, OAK_SLAB),
        PlaceOutcome::Placed { block: PLANKS, .. }
    ));
    assert_eq!(world.get(50, 45, 47), PLANKS);

    player.pitch = 0.;
    player.pos.y = 46.;
    world.set(50, 47, 47, STONE);
    place_block(&mut world, &player, OAK_SLAB);
    assert_eq!(world.get(50, 47, 48), with_state(OAK_SLAB, 1));
    player.pos.y = 45.7;
    player.pitch = (0.18f32).atan2(2.);
    place_block(&mut world, &player, OAK_SLAB);
    assert_eq!(world.get(50, 47, 48), PLANKS);

    player.pos.y = 45.;
    player.pitch = 0.;
    player.yaw = std::f32::consts::FRAC_PI_2;
    world.set(53, 46, 50, STONE);
    place_block(&mut world, &player, OAK_STAIRS);
    assert_eq!(world.get(52, 46, 50), with_state(OAK_STAIRS, 5));
    world.set(52, 46, 50, AIR);
    player.pitch = -0.12;
    place_block(&mut world, &player, OAK_STAIRS);
    assert_eq!(world.get(52, 46, 50), with_state(OAK_STAIRS, 1));
    world.set(52, 46, 50, AIR);
    place_block(&mut world, &player, GLASS_PANE);
    assert_eq!(world.get(52, 46, 50), with_state(GLASS_PANE, 1));
}

#[test]
fn doors_choose_hinges_toggle_both_halves_and_break_as_a_pair() {
    let mut world = flat_test_world();
    let mut player = Player::new(Vec3::new(50.75, 45., 50.5), 0.);
    player.pitch = (-1.62f32).atan2(3.);
    world.set(50, 46, 47, STONE);
    assert_eq!(
        place_block(&mut world, &player, OAK_DOOR),
        PlaceOutcome::Blocked
    );
    assert_eq!(world.get(50, 45, 47), AIR);
    world.set(50, 46, 47, AIR);
    place_block(&mut world, &player, OAK_DOOR);
    assert_eq!(world.get(50, 45, 47), with_state(OAK_DOOR, 16));
    assert_eq!(world.get(50, 46, 47), with_state(OAK_DOOR, 24));
    player.pos.x = 49.75;
    place_block(&mut world, &player, OAK_DOOR);
    assert_eq!(world.get(49, 45, 47), OAK_DOOR);
    player.pos.x = 50.5;
    player.pitch = 0.;
    assert!(matches!(
        use_block(&mut world, &player),
        UseOutcome::Toggled(_)
    ));
    assert_eq!(world.get(50, 45, 47), with_state(OAK_DOOR, 20));
    assert_eq!(world.get(50, 46, 47), with_state(OAK_DOOR, 28));
    player.pos.z = 47.12;
    player.yaw = std::f32::consts::FRAC_PI_2;
    assert!(!collides(&world, player.pos));
    assert_eq!(use_block(&mut world, &player), UseOutcome::Blocked);
    assert_eq!(world.get(50, 46, 47), with_state(OAK_DOOR, 28));
    assert!(matches!(
        break_block(&mut world, &player),
        BreakOutcome::Broken {
            extra_blocks: 1,
            ..
        }
    ));
    assert_eq!(world.get(50, 45, 47), AIR);
    assert_eq!(world.get(50, 46, 47), AIR);
    assert_eq!(world.get(49, 45, 47), OAK_DOOR);
}

#[test]
fn removing_the_support_clears_both_door_cells() {
    let mut world = flat_test_world();
    world.set(50, 45, 47, OAK_DOOR);
    world.set(50, 46, 47, with_state(OAK_DOOR, 8));
    let mut player = Player::new(Vec3::new(50.5, 45., 50.5), 0.);
    player.pitch = (-1.62f32).atan2(3.);
    assert!(matches!(
        break_block(&mut world, &player),
        BreakOutcome::Broken {
            extra_blocks: 2,
            cactus: false,
            ..
        }
    ));
    for y in 44..=46 {
        assert_eq!(world.get(50, y, 47), AIR);
    }
}

#[test]
fn trapdoors_and_gates_open_without_placing_another_block() {
    let mut world = flat_test_world();
    let mut player = Player::new(Vec3::new(50.5, 45., 50.5), 0.);
    world.set(50, 46, 47, STONE);
    place_block(&mut world, &player, OAK_TRAPDOOR);
    assert_eq!(world.get(50, 46, 48), with_state(OAK_TRAPDOOR, 8));
    player.pitch = (0.1925f32).atan2(2.);
    assert!(matches!(
        use_block(&mut world, &player),
        UseOutcome::Toggled(_)
    ));
    assert_eq!(world.get(50, 46, 48), with_state(OAK_TRAPDOOR, 12));
    world.set(50, 46, 48, AIR);
    player.pitch = 0.;
    place_block(&mut world, &player, OAK_FENCE_GATE);
    assert_eq!(world.get(50, 46, 48), OAK_FENCE_GATE);
    assert!(matches!(
        use_block(&mut world, &player),
        UseOutcome::Toggled(_)
    ));
    assert_eq!(world.get(50, 46, 48), with_state(OAK_FENCE_GATE, 4));
}

#[test]
fn regression_fast_fall_meets_first_solid_surface() {
    let mut world = flat_test_world();
    world.set(50, 51, 50, STONE);
    // The 80 ms low-FPS frame ends with the whole body below the slab.
    for (start_y, speed, dt) in [(52.1, -42.0, 0.08), (52.35, -17.0, 0.033)] {
        let mut player = Player::new(Vec3::new(50.5, start_y, 50.5), 0.0);
        player.vel.y = speed;
        update_player(&mut player, &world, MoveInput::default(), dt);
        assert!(
            (player.pos.y - 52.0).abs() < 0.0002,
            "feet should meet the nearest block face, got {}",
            player.pos.y
        );
        assert!(player.on_ground);
        assert_eq!(player.vel.y, 0.0);
    }
    // Do not stop a neighbouring player on the platform outside their footprint.
    let mut beside = Player::new(Vec3::new(49.65, 52.1, 50.5), 0.0);
    beside.vel.y = -42.0;
    update_player(&mut beside, &world, MoveInput::default(), 0.08);
    assert!(beside.pos.y < 50.0 && !beside.on_ground);
    let mut rising = Player::new(Vec3::new(50.5, 48.99, 50.5), 0.0);
    rising.vel.y = JUMP_SPEED;
    update_player(&mut rising, &world, MoveInput::default(), 0.05);
    assert!((rising.pos.y + PLAYER_HEIGHT - 51.0).abs() < 0.0002);
    assert!(!rising.on_ground);
    assert_eq!(rising.vel.y, 0.0);
}

#[test]
fn regression_diagonal_auto_step_is_at_most_one_block_per_update() {
    let mut world = flat_test_world();
    world.set(51, 45, 50, STONE);
    world.set(51, 45, 49, STONE);
    world.set(51, 46, 49, STONE);
    let mut player = Player::new(Vec3::new(50.69, 45.0, 50.31), 0.0);
    player.on_ground = true;
    let diagonal = MoveInput {
        forward: 1.0,
        strafe: 1.0,
        ..Default::default()
    };
    update_player(&mut player, &world, diagonal, 0.08);
    assert!(
        (player.pos.y - 46.0).abs() < 0.0002,
        "cannot climb both sides of a corner in one update: {}",
        player.pos.y
    );
    assert!(!collides(&world, player.pos));
}

#[test]
fn regression_mining_sand_clears_the_cactus_it_supported() {
    let mut world = flat_test_world();
    world.set(50, 45, 47, RED_SAND);
    world.set(50, 46, 47, CACTUS);
    world.set(50, 47, 47, CACTUS);
    let mut player = Player::new(Vec3::new(50.5, 45.0, 50.5), 0.0);
    player.pitch = -0.37;
    let outcome = break_block(&mut world, &player);
    assert!(
        matches!(
            outcome,
            BreakOutcome::Broken {
                flooded: false,
                extra_blocks: 2,
                ..
            }
        ),
        "mining a cactus' support should clear the stack: {outcome:?}"
    );
    for y in 45..48 {
        assert_eq!(world.get(50, y, 47), AIR);
    }
}

#[test]
fn regression_wet_cactus_still_breaks_unsupported_upper_column() {
    let mut world = flat_test_world();
    for y in 45..48 {
        world.set(50, y, 47, CACTUS);
    }
    world.set(51, 45, 47, WATER);
    let mut player = Player::new(Vec3::new(50.5, 45.0, 50.5), 0.0);
    player.pitch = -0.37;
    let hit = target_block(&world, &player).unwrap();
    assert_eq!((hit.x, hit.y, hit.z), (50, 45, 47));
    let outcome = break_block(&mut world, &player);
    assert!(
        matches!(
            outcome,
            BreakOutcome::Broken {
                flooded: true,
                extra_blocks: 2,
                ..
            }
        ),
        "flooding the base should not keep the rest of the cactus floating: {outcome:?}"
    );
    assert_eq!(world.get(50, 45, 47), WATER);
    assert_eq!(world.get(50, 46, 47), AIR);
    assert_eq!(world.get(50, 47, 47), AIR);
}

#[test]
fn walking_jumping_and_auto_step_work() {
    let mut world = flat_test_world();
    let mut player = Player::new(Vec3::new(50.5, 45.0, 50.5), 0.0);
    assert!(!collides(&world, player.pos));
    player.on_ground = true;

    let step = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    for _ in 0..42 {
        update_player(&mut player, &world, step, 1.0 / 60.0);
    }
    assert!(
        player.pos.z < 48.2,
        "player should walk north: {:?}",
        player.pos
    );
    assert!(player.on_ground);

    // Build a one-block ledge right in front and confirm auto-step climbs it.
    for x in 44..56 {
        for z in 42..=44 {
            world.set(x, 45, z, STONE);
        }
    }
    let mut ledge = Player::new(Vec3::new(50.5, 45.0, 46.4), 0.0);
    ledge.on_ground = true;
    for _ in 0..50 {
        update_player(&mut ledge, &world, step, 1.0 / 60.0);
    }
    assert!(
        ledge.pos.z < 44.5,
        "player should climb the ledge: {:?}",
        ledge.pos
    );
    assert!(
        (ledge.pos.y - 46.0).abs() < 0.05,
        "feet should be on ledge: {}",
        ledge.pos.y
    );

    let mut jumper = Player::new(Vec3::new(50.5, 45.0, 52.5), 0.0);
    jumper.on_ground = true;
    update_player(
        &mut jumper,
        &world,
        MoveInput {
            forward: 1.0,
            jump: true,
            ..Default::default()
        },
        1.0 / 60.0,
    );
    assert!(jumper.vel.y > 7.0);
}

#[test]
fn walking_off_a_ledge_clears_grounded_state_and_lands() {
    let mut world = flat_test_world();
    for z in 50..60 {
        for x in 40..60 {
            for y in 40..60 {
                world.set(x, y, z, AIR);
            }
            world.set(x, 39, z, GRASS);
        }
    }
    let mut walker = Player::new(Vec3::new(50.5, 45.0, 49.6), std::f32::consts::PI);
    walker.on_ground = true;
    let step = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    let mut became_airborne = false;
    for _ in 0..180 {
        update_player(&mut walker, &world, step, 1.0 / 60.0);
        if !walker.on_ground {
            became_airborne = true;
        }
        if became_airborne && walker.on_ground {
            break;
        }
    }
    assert!(
        became_airborne,
        "walking off the platform must become airborne"
    );
    assert!(
        walker.on_ground && (walker.pos.y - 40.0).abs() < 0.06,
        "walker should land at the lower ground: {:?}",
        walker.pos
    );
}

#[test]
fn flying_descends_with_shift_and_rises_with_space() {
    let world = flat_test_world();
    let mut flyer = Player::new(Vec3::new(50.5, 52.0, 50.5), 0.0);
    flyer.flying = true;
    let start_y = flyer.pos.y;
    update_player(
        &mut flyer,
        &world,
        MoveInput {
            down: true,
            ..Default::default()
        },
        1.0 / 30.0,
    );
    assert!(flyer.vel.y < 0.0, "Shift must drive flight downward");
    assert!(flyer.pos.y < start_y);
    let low_y = flyer.pos.y;
    for _ in 0..8 {
        update_player(
            &mut flyer,
            &world,
            MoveInput {
                jump: true,
                ..Default::default()
            },
            1.0 / 30.0,
        );
    }
    assert!(flyer.vel.y > 0.0, "Space must drive flight upward");
    assert!(flyer.pos.y > low_y);
}

#[test]
fn break_and_place_edit_the_targeted_block() {
    let mut world = flat_test_world();
    let target = (50, 45, 47);
    world.set(target.0, target.1, target.2, DIRT);
    let mut player = Player::new(Vec3::new(50.5, 45.0, 50.5), 0.0);
    player.pitch = -0.22;
    let hit = target_block(&world, &player).expect("should see dirt block");
    assert_eq!((hit.x, hit.y, hit.z), target);

    let placed = place_block(&mut world, &player, PLANKS);
    assert!(matches!(placed, PlaceOutcome::Placed { .. }));
    let outcome = break_block(&mut world, &player);
    assert!(matches!(outcome, BreakOutcome::Broken { .. }));
}

#[test]
fn logs_follow_clicked_faces_and_explicit_horizontal_choices_win() {
    let mut world = flat_test_world();
    let mut player = Player::new(Vec3::new(50.5, 45.0, 50.5), 0.0);
    world.set(50, 46, 47, STONE);
    assert!(matches!(
        place_block(&mut world, &player, LOG),
        PlaceOutcome::Placed {
            block: OAK_LOG_Z,
            ..
        }
    ));
    assert_eq!(world.get(50, 46, 48), OAK_LOG_Z);
    assert_eq!(target_block(&world, &player).unwrap().block, OAK_LOG_Z);
    world.set(53, 46, 50, STONE);
    player.yaw = std::f32::consts::FRAC_PI_2;
    assert!(matches!(
        place_block(&mut world, &player, QUARTZ_PILLAR),
        PlaceOutcome::Placed {
            block: QUARTZ_PILLAR_X,
            ..
        }
    ));
    world.set(52, 46, 50, AIR);
    assert!(matches!(
        place_block(&mut world, &player, OAK_LOG_Z),
        PlaceOutcome::Placed {
            block: OAK_LOG_Z,
            ..
        }
    ));
    player.yaw = 0.0;
    player.pitch = -0.65;
    assert!(matches!(
        place_block(&mut world, &player, LOG),
        PlaceOutcome::Placed { block: LOG, .. }
    ));
}

#[test]
fn placing_a_solid_replaces_a_selected_non_collision_plant() {
    let mut world = flat_test_world();
    let target = (50, 45, 47);
    world.set(target.0, target.1, target.2, SHORT_GRASS);
    let mut player = Player::new(Vec3::new(50.5, 45.0, 50.5), 0.0);
    player.pitch = -0.22;

    let hit = target_block(&world, &player).expect("should see the grass plane");
    assert_eq!((hit.x, hit.y, hit.z), target);
    assert!(is_environment_plant(hit.block));

    assert!(matches!(
        place_block(&mut world, &player, PLANKS),
        PlaceOutcome::Placed { x, y, z, block: PLANKS }
            if (x, y, z) == target
    ));
    assert_eq!(world.get(target.0, target.1, target.2), PLANKS);
}
