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

mod collision;
pub use collision::collides;
use collision::{move_horizontal, move_vertical};

mod edits;
pub use edits::{
    break_block, command_blocks, place_block, use_block, BreakOutcome, PlaceOutcome, UseOutcome,
};

fn block_at(world: &World, pos: Vec3) -> BlockId {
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
    let stepped = move_horizontal(world, player, dt, can_step);
    move_vertical(world, player, dt);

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

pub fn target_block(world: &World, player: &Player) -> Option<RayHit> {
    world.raycast(player.eye(), player.forward(), REACH)
}

#[cfg(test)]
mod tests;
