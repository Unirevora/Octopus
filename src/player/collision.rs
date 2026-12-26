//! Sweep the player's box one axis at a time. Vertical broad phase includes
//! the cell underneath because walls, fences and gates reach 1½ blocks.
use super::*;
use crate::geometry::{collision_boxes, collision_boxes_with};

// One f32 ULP at the far end of the map can exceed 0.0001.
const EPS: f32 = 0.0002;

fn overlaps(a: f32, b: f32, c: f32, d: f32) -> bool {
    b > c + EPS && a < d - EPS
}

fn bounds(pos: Vec3) -> (Vec3, Vec3) {
    let extent = Vec3::new(PLAYER_HALF_WIDTH, 0.0, PLAYER_HALF_WIDTH);
    (pos - extent, pos + extent + Vec3::UP * PLAYER_HEIGHT)
}

/// Used for both the live world and the prospective result of an edit.
/// Looking up neighbours through the same function includes new connections.
pub(super) fn collides_with(pos: Vec3, get: impl Fn(i32, i32, i32) -> BlockId + Copy) -> bool {
    let (lo, hi) = bounds(pos);
    for y in (lo.y.floor() as i32 - 1)..=hi.y.floor() as i32 {
        for z in lo.z.floor() as i32..=hi.z.floor() as i32 {
            for x in lo.x.floor() as i32..=hi.x.floor() as i32 {
                let id = get(x, y, z);
                if id == AIR {
                    continue;
                }
                let origin = Vec3::new(x as f32, y as f32, z as f32);
                for b in collision_boxes_with(x, y, z, id, get).iter() {
                    let min = origin + b.min;
                    let max = origin + b.max;
                    if overlaps(lo.x, hi.x, min.x, max.x)
                        && overlaps(lo.y, hi.y, min.y, max.y)
                        && overlaps(lo.z, hi.z, min.z, max.z)
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn collides(world: &World, pos: Vec3) -> bool {
    collides_with(pos, |x, y, z| world.get(x, y, z))
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    fn offset(self, delta: f32) -> Vec3 {
        match self {
            Axis::X => Vec3::new(delta, 0., 0.),
            Axis::Y => Vec3::new(0., delta, 0.),
            Axis::Z => Vec3::new(0., 0., delta),
        }
    }

    // Map the sweep direction to x so the same face tests handle all axes.
    fn local(self, v: Vec3) -> Vec3 {
        match self {
            Axis::X => v,
            Axis::Y => Vec3::new(v.y, v.x, v.z),
            Axis::Z => Vec3::new(v.z, v.y, v.x),
        }
    }
}

struct Contact {
    travel: f32,
    top: f32,
}

fn sweep(world: &World, pos: Vec3, axis: Axis, delta: f32) -> Option<Contact> {
    let (lo, hi) = bounds(pos);
    let min = lo + axis.offset(delta.min(0.));
    let max = hi + axis.offset(delta.max(0.));
    let (lo, hi) = (axis.local(lo), axis.local(hi));
    let mut closest: Option<Contact> = None;
    for y in (min.y.floor() as i32 - 1)..=max.y.floor() as i32 {
        for z in (min.z - EPS).floor() as i32..=max.z.floor() as i32 {
            for x in (min.x - EPS).floor() as i32..=max.x.floor() as i32 {
                let id = world.get(x, y, z);
                if id == AIR {
                    continue;
                }
                let origin = Vec3::new(x as f32, y as f32, z as f32);
                for b in collision_boxes(world, x, y, z, id).iter() {
                    let a = axis.local(origin + b.min);
                    let c = axis.local(origin + b.max);
                    if !overlaps(lo.y, hi.y, a.y, c.y) || !overlaps(lo.z, hi.z, a.z, c.z) {
                        continue;
                    }
                    let gap = if delta > 0.0 { a.x - hi.x } else { lo.x - c.x };
                    if gap < -EPS || gap > delta.abs() + EPS {
                        continue;
                    }
                    let travel = gap.max(0.0).copysign(delta);
                    let top = origin.y + b.max.y;
                    if let Some(hit) = &mut closest {
                        if (hit.travel - travel).abs() <= EPS {
                            hit.top = hit.top.max(top);
                            continue;
                        }
                        if hit.travel.abs() < travel.abs() {
                            continue;
                        }
                    }
                    closest = Some(Contact { travel, top });
                }
            }
        }
    }
    closest
}

pub(super) fn move_horizontal(world: &World, player: &mut Player, dt: f32, can_step: bool) -> f32 {
    let start_y = player.pos.y;
    for (axis, speed) in [(Axis::X, &mut player.vel.x), (Axis::Z, &mut player.vel.z)] {
        let mut remaining = *speed * dt;
        while remaining.abs() > 1e-7 {
            let Some(hit) = sweep(world, player.pos, axis, remaining) else {
                player.pos += axis.offset(remaining);
                break;
            };
            player.pos += axis.offset(hit.travel);
            remaining -= hit.travel;
            let rise = hit.top - player.pos.y;
            // A stair may require two half-steps in a long frame. Share the
            // one-block budget across both axes, and check headroom first.
            if !can_step
                || rise <= EPS
                || hit.top > start_y + 1.0 + EPS
                || remaining.abs() <= EPS
                || sweep(world, player.pos, Axis::Y, rise).is_some_and(|c| c.travel < rise - EPS)
                || collides(
                    world,
                    player.pos + Vec3::UP * rise + axis.offset(0.001f32.copysign(remaining)),
                )
            {
                *speed = 0.;
                break;
            }
            player.pos.y = hit.top;
        }
    }
    player.pos.y - start_y
}

pub(super) fn move_vertical(world: &World, player: &mut Player, dt: f32) {
    let dy = player.vel.y * dt;
    if dy.abs() <= 1e-7 {
        return;
    }
    if let Some(contact) = sweep(world, player.pos, Axis::Y, dy) {
        player.pos.y += contact.travel;
        player.on_ground = dy < 0.0;
        player.vel.y = 0.0;
    } else {
        player.pos.y += dy;
        player.on_ground = false;
    }
}
