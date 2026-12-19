use crate::block::*;
use crate::math::Vec3;
use crate::render::Camera;
use crate::world::{RayHit, World, WORLD_X, WORLD_Z};

pub const PLAYER_HALF_WIDTH: f32 = 0.30;
pub const PLAYER_HEIGHT: f32 = 1.80;
pub const PLAYER_EYE_HEIGHT: f32 = 1.62;
pub const MAX_PLAYER_Y: f32 = crate::world::WORLD_Y as f32 + 12.0;
pub const REACH: f32 = 6.0;
pub const WALK_SPEED: f32 = 4.8;
pub const SPRINT_SPEED: f32 = 7.3;
pub const FLY_SPEED: f32 = 14.0;
pub const FLY_VERTICAL_SPEED: f32 = 9.5;
pub const SWIM_SPEED: f32 = 3.3;
pub const GRAVITY: f32 = 27.0;
pub const JUMP_SPEED: f32 = 8.6;

#[derive(Clone, Copy, Debug, Default)]
pub struct MoveInput {
    pub forward: f32,
    pub strafe: f32,
    pub jump: bool,
    pub down: bool,
    pub sprint: bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    pub on_ground: bool,
    pub in_water: bool,
    pub eye_in_water: bool,
    pub bob_phase: f32,
    pub bob_amp: f32,
    pub step_visual: f32,
}

impl Player {
    pub fn new(pos: Vec3, yaw: f32) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            yaw,
            pitch: 0.0,
            flying: false,
            on_ground: false,
            in_water: false,
            eye_in_water: false,
            bob_phase: 0.0,
            bob_amp: 0.0,
            step_visual: 0.0,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, PLAYER_EYE_HEIGHT - self.step_visual + self.bob(), 0.0)
    }

    fn bob(&self) -> f32 {
        self.bob_phase.sin() * 0.038 * self.bob_amp
    }

    pub fn forward(&self) -> Vec3 {
        self.camera().forward()
    }

    pub fn camera(&self) -> Camera {
        Camera::new(self.eye(), self.yaw, self.pitch)
    }
}

#[inline]
fn approach(current: f32, target: f32, delta: f32) -> f32 {
    if current < target {
        (current + delta).min(target)
    } else {
        (current - delta).max(target)
    }
}

const CONTACT_EPS: f32 = 1e-4;

#[inline]
fn footprint(center: f32) -> std::ops::RangeInclusive<i32> {
    (center - PLAYER_HALF_WIDTH).floor() as i32
        ..=(center + PLAYER_HALF_WIDTH - CONTACT_EPS).floor() as i32
}

#[inline]
fn solid_layer(world: &World, pos: Vec3, y: i32) -> bool {
    footprint(pos.z).any(|z| footprint(pos.x).any(|x| is_solid(world.get(x, y, z))))
}

pub fn collides(world: &World, pos: Vec3) -> bool {
    let bottom = pos.y.floor() as i32;
    let top = (pos.y + PLAYER_HEIGHT - CONTACT_EPS).floor() as i32;
    (bottom..=top).any(|y| solid_layer(world, pos, y))
}

// Check each voxel face crossed by the feet or head, not just the final AABB:
// at terminal velocity an 80 ms frame can skip an entire one-block platform.
fn vertical_contact(world: &World, pos: Vec3, dy: f32) -> Option<f32> {
    if dy < 0.0 {
        let first = pos.y.floor() as i32 - 1;
        let last = (pos.y + dy).ceil() as i32 - 1;
        (last..=first)
            .rev()
            .find(|&y| solid_layer(world, pos, y))
            .map(|y| y as f32 + 1.0)
    } else {
        let first = (pos.y + PLAYER_HEIGHT - CONTACT_EPS).floor() as i32 + 1;
        let last = (pos.y + dy + PLAYER_HEIGHT).floor() as i32;
        (first..=last)
            .find(|&y| solid_layer(world, pos, y))
            .map(|y| y as f32 - PLAYER_HEIGHT)
    }
}

fn block_at(world: &World, pos: Vec3) -> u8 {
    world.voxel_ray(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    )
}

pub fn update_player(player: &mut Player, world: &World, input: MoveInput, dt: f32) {
    let dt = dt.clamp(0.0, 0.08);
    if dt <= 0.0 {
        return;
    }

    player.in_water = block_at(world, player.pos + Vec3::new(0.0, 0.42, 0.0)) == WATER;
    let eye = player.pos + Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    player.eye_in_water = block_at(world, eye) == WATER;

    let fwd = Vec3::new(player.yaw.sin(), 0.0, -player.yaw.cos());
    let right = Vec3::new(player.yaw.cos(), 0.0, player.yaw.sin());
    let mut wish = fwd * input.forward + right * input.strafe;
    let wish_len = wish.length();
    if wish_len > 1.0 {
        wish = wish / wish_len;
    }
    let moving_input = wish.length_squared() > 0.0004;

    if player.flying {
        let target_h = wish * FLY_SPEED;
        let target_y = (input.jump as i32 - input.down as i32) as f32 * FLY_VERTICAL_SPEED;
        let accel = 62.0 * dt;
        player.vel.x = approach(player.vel.x, target_h.x, accel);
        player.vel.z = approach(player.vel.z, target_h.z, accel);
        player.vel.y = approach(player.vel.y, target_y, accel);
        player.on_ground = false;
    } else if player.in_water {
        let target_h = wish * SWIM_SPEED;
        let accel = 16.0 * dt;
        player.vel.x = approach(player.vel.x, target_h.x, accel);
        player.vel.z = approach(player.vel.z, target_h.z, accel);
        player.vel.y -= 4.6 * dt;
        player.vel.y *= (-2.5 * dt).exp();
        if input.jump {
            player.vel.y += 27.0 * dt;
            player.vel.y = player.vel.y.min(4.7);
        }
        player.vel.y = player.vel.y.clamp(-4.5, 4.7);
        player.on_ground = false;
    } else {
        let sprinting = input.sprint && input.forward > 0.1;
        let speed = if sprinting { SPRINT_SPEED } else { WALK_SPEED };
        let target_h = wish * speed;
        let accel = if player.on_ground { 46.0 } else { 15.0 } * dt;
        player.vel.x = approach(player.vel.x, target_h.x, accel);
        player.vel.z = approach(player.vel.z, target_h.z, accel);

        if input.jump && player.on_ground {
            player.vel.y = JUMP_SPEED;
            player.on_ground = false;
        }
        player.vel.y -= GRAVITY * dt;
        player.vel.y = player.vel.y.max(-42.0);
    }

    let can_step = !player.flying && (player.on_ground || player.in_water);
    let dx = player.vel.x * dt;
    let dz = player.vel.z * dt;
    let mut stepped = 0.0f32;

    if dx.abs() > 1e-7 {
        let mut candidate = player.pos;
        candidate.x += dx;
        if !collides(world, candidate) {
            player.pos.x = candidate.x;
        } else if can_step {
            let mut step = candidate;
            step.y += 1.0;
            if !collides(world, step) {
                player.pos.x = step.x;
                player.pos.y = step.y;
                stepped += 1.0;
            } else {
                player.vel.x = 0.0;
            }
        } else {
            player.vel.x = 0.0;
        }
    }

    if dz.abs() > 1e-7 {
        let mut candidate = player.pos;
        candidate.z += dz;
        if !collides(world, candidate) {
            player.pos.z = candidate.z;
        } else if can_step && stepped == 0.0 {
            let mut step = candidate;
            step.y += 1.0;
            if !collides(world, step) {
                player.pos.z = step.z;
                player.pos.y = step.y;
                stepped += 1.0;
            } else {
                player.vel.z = 0.0;
            }
        } else {
            player.vel.z = 0.0;
        }
    }

    let dy = player.vel.y * dt;
    if dy.abs() > 1e-7 {
        if let Some(contact_y) = vertical_contact(world, player.pos, dy) {
            player.pos.y = contact_y;
            player.on_ground = dy < 0.0;
            player.vel.y = 0.0;
        } else {
            player.pos.y += dy;
            player.on_ground = false;
        }
    }

    if stepped > 0.0 {
        player.step_visual = (player.step_visual + stepped).min(2.0);
    }
    player.step_visual *= (-dt * 12.0).exp();
    if player.step_visual < 0.001 {
        player.step_visual = 0.0;
    }

    player.pos.x = player.pos.x.clamp(
        2.0 + PLAYER_HALF_WIDTH,
        WORLD_X as f32 - 2.0 - PLAYER_HALF_WIDTH,
    );
    player.pos.z = player.pos.z.clamp(
        2.0 + PLAYER_HALF_WIDTH,
        WORLD_Z as f32 - 2.0 - PLAYER_HALF_WIDTH,
    );
    if player.pos.y < 1.0 {
        player.pos.y = 1.0;
        player.vel.y = 0.0;
    }
    if player.pos.y > MAX_PLAYER_Y {
        player.pos.y = MAX_PLAYER_Y;
        player.vel.y = 0.0;
    }

    let walking = moving_input
        && player.on_ground
        && !player.flying
        && !player.in_water
        && player.vel.x * player.vel.x + player.vel.z * player.vel.z > 0.6;
    if walking {
        let rate = if input.sprint && input.forward > 0.1 {
            12.5
        } else {
            9.6
        };
        player.bob_phase += dt * rate;
        player.bob_amp = approach(player.bob_amp, 1.0, dt * 6.0);
    } else {
        player.bob_amp = approach(player.bob_amp, 0.0, dt * 7.0);
    }
}

pub fn block_intersects_player(pos: Vec3, bx: i32, by: i32, bz: i32) -> bool {
    let min_x = pos.x - PLAYER_HALF_WIDTH;
    let max_x = pos.x + PLAYER_HALF_WIDTH;
    let min_y = pos.y;
    let max_y = pos.y + PLAYER_HEIGHT;
    let min_z = pos.z - PLAYER_HALF_WIDTH;
    let max_z = pos.z + PLAYER_HALF_WIDTH;
    let eps = 1e-4;
    (bx as f32) + 1.0 > min_x + eps
        && (bx as f32) < max_x - eps
        && (by as f32) + 1.0 > min_y + eps
        && (by as f32) < max_y - eps
        && (bz as f32) + 1.0 > min_z + eps
        && (bz as f32) < max_z - eps
}

pub fn target_block(world: &World, player: &Player) -> Option<RayHit> {
    world.raycast(player.eye(), player.forward(), REACH)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BreakOutcome {
    Broken {
        hit: RayHit,
        flooded: bool,
        extra_blocks: u32,
    },
    Bedrock,
    Nothing,
}

pub fn break_block(world: &mut World, player: &Player) -> BreakOutcome {
    let Some(hit) = target_block(world, player) else {
        return BreakOutcome::Nothing;
    };
    if hit.block == BEDROCK {
        return BreakOutcome::Bedrock;
    }
    let mut flooded = false;
    for (dx, dy, dz) in [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ] {
        if world.voxel_ray(hit.x + dx, hit.y + dy, hit.z + dz) == WATER {
            flooded = true;
            break;
        }
    }
    world.set(hit.x, hit.y, hit.z, if flooded { WATER } else { AIR });
    // Losing support detaches a whole column, whether its base was a cactus
    // segment or sand and regardless of water flowing into the vacated cell.
    let mut extra = 0;
    let mut y = hit.y + 1;
    while world.get(hit.x, y, hit.z) == CACTUS {
        world.set(hit.x, y, hit.z, AIR);
        extra += 1;
        y += 1;
    }
    BreakOutcome::Broken {
        hit,
        flooded,
        extra_blocks: extra,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaceOutcome {
    Placed { x: i32, y: i32, z: i32, block: u8 },
    Nothing,
    Blocked,
    OccupiedByPlayer,
    OutOfBounds,
}

pub fn place_block(world: &mut World, player: &Player, block: u8) -> PlaceOutcome {
    let Some(hit) = target_block(world, player) else {
        return PlaceOutcome::Nothing;
    };
    // Crossed-plane vegetation has no collision face to place against. Treat
    // it as a replaceable decoration so a solid block can be placed on the
    // same soil cell instead of appearing beside an invisible full cube.
    let (x, y, z) = if is_environment_plant(hit.block) {
        (hit.x, hit.y, hit.z)
    } else {
        (
            hit.x + hit.normal.x.round() as i32,
            hit.y + hit.normal.y.round() as i32,
            hit.z + hit.normal.z.round() as i32,
        )
    };
    if !world.in_bounds(x, y, z) {
        return PlaceOutcome::OutOfBounds;
    }
    let existing = world.get(x, y, z);
    if existing != AIR && existing != WATER && !is_environment_plant(existing) {
        return PlaceOutcome::Blocked;
    }
    if block_intersects_player(player.pos, x, y, z) {
        return PlaceOutcome::OccupiedByPlayer;
    }
    if !world.set(x, y, z, block) {
        return PlaceOutcome::OutOfBounds;
    }
    PlaceOutcome::Placed { x, y, z, block }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{save_world, SaveMeta};

    fn flat_test_world() -> World {
        // Physics fixtures only need an isolated empty volume and a known floor.
        let mut world =
            World::from_parts(909, vec![AIR; WORLD_X * crate::world::WORLD_Y * WORLD_Z]).unwrap();
        for z in 40..60 {
            for x in 40..60 {
                world.set(x, 44, z, GRASS);
            }
        }
        world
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

        // Keep save helpers exercised from this module too.
        let mut path = std::env::temp_dir();
        path.push(format!("octopus-player-test-{}.octo", std::process::id()));
        save_world(&path, &world, &SaveMeta::default()).unwrap();
        let _ = std::fs::remove_file(path);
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
}
