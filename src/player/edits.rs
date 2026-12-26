//! Block interactions and atomic edits. The same preview is used for commands,
//! placements and toggles, so connected shapes see the whole proposed edit.
use super::*;
use std::collections::BTreeMap;

type Cell = (i32, i32, i32);
const OPEN: u8 = 4;
const UPPER: u8 = 8;
const RIGHT_HINGE: u8 = 16;

fn replaceable(id: BlockId) -> bool {
    matches!(id, AIR | WATER) || is_environment_plant(id)
}

fn supports_door(id: BlockId) -> bool {
    match shape(id) {
        Shape::Cube => is_solid(id),
        Shape::Slab => state(id) == 1,
        Shape::Stairs => state(id) & 4 != 0,
        _ => false,
    }
}

fn other_half(world: &World, (x, y, z): Cell, id: BlockId) -> Option<Cell> {
    if shape(id) != Shape::Door {
        return None;
    }
    let y = if state(id) & UPPER == 0 { y + 1 } else { y - 1 };
    (world.get(x, y, z) == with_state(id, state(id) ^ UPPER)).then_some((x, y, z))
}

#[derive(Default)]
struct Edit(BTreeMap<Cell, BlockId>);

impl Edit {
    /// Removing or overwriting either half removes its matching partner. An
    /// explicit write to that partner always wins, independent of iteration order.
    fn replace(&mut self, world: &World, at @ (x, y, z): Cell, id: BlockId) {
        let old = world.get(x, y, z);
        if let Some(other) = other_half(world, at, old) {
            self.0.entry(other).or_insert(AIR);
        }
        if supports_door(old) && !supports_door(id) {
            let above = (x, y + 1, z);
            let door = world.get(x, y + 1, z);
            if shape(door) == Shape::Door && state(door) & UPPER == 0 {
                self.0.entry(above).or_insert(AIR);
                if let Some(other) = other_half(world, above, door) {
                    self.0.entry(other).or_insert(AIR);
                }
            }
        }
        self.0.insert(at, id);
    }

    fn intersects(&self, world: &World, pos: Vec3) -> bool {
        collision::collides_with(pos, |x, y, z| {
            self.0
                .get(&(x, y, z))
                .copied()
                .unwrap_or_else(|| world.get(x, y, z))
        })
    }

    /// Bounds and block IDs have been validated by the caller. Count changes
    /// to the requested material separately from implicit door removal.
    fn commit(self, world: &mut World, material: BlockId) -> u64 {
        let mut count = 0;
        for ((x, y, z), id) in self.0 {
            if world.get(x, y, z) != id {
                let written = world.set(x, y, z, id);
                debug_assert!(written);
                count += u64::from(canonical(id) == canonical(material));
            }
        }
        count
    }
}

/// A one-layer door command names the lower halves. A taller explicit box
/// must contain complete two-cell pairs and may not spill beyond its top.
pub fn command_blocks(
    world: &mut World,
    pos: Vec3,
    from: Cell,
    to: Cell,
    block: BlockId,
) -> Result<u64, String> {
    let (x0, y0, z0) = (from.0.min(to.0), from.1.min(to.1), from.2.min(to.2));
    let (x1, mut y1, z1) = (from.0.max(to.0), from.1.max(to.1), from.2.max(to.2));
    if !world.in_bounds(x0, y0, z0) || !world.in_bounds(x1, y1, z1) {
        return Err("坐标超出世界范围".into());
    }
    if !is_valid_id(block) {
        return Err("未知方块".into());
    }
    let door = shape(block) == Shape::Door;
    let extend = door && y0 == y1;
    if extend {
        y1 += 1;
        if !world.in_bounds(x1, y1, z1) {
            return Err("门的上半部分超出世界范围".into());
        }
    } else if door && (y1 - y0) % 2 == 0 {
        return Err("门需要完整的上下两格，请指定一层或偶数层".into());
    }
    if (x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1) > 4096 {
        return Err("填充区域过大（最多 4096 格）".into());
    }
    let mut edit = Edit::default();
    for y in y0..=y1 {
        let upper = door && (y - y0) % 2 == 1;
        let id = if door {
            with_state(
                block,
                (state(block) & !UPPER) | if upper { UPPER } else { 0 },
            )
        } else {
            block
        };
        for z in z0..=z1 {
            for x in x0..=x1 {
                if extend
                    && upper
                    && !replaceable(world.get(x, y, z))
                    && other_half(world, (x, y0, z), world.get(x, y0, z)) != Some((x, y, z))
                {
                    return Err("门的上方已有方块".into());
                }
                edit.replace(world, (x, y, z), id);
            }
        }
    }
    if edit.intersects(world, pos) {
        return Err("目标区域与玩家重叠".into());
    }
    Ok(edit.commit(world, block))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BreakOutcome {
    Broken {
        hit: RayHit,
        flooded: bool,
        extra_blocks: u32,
        cactus: bool,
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
    let flooded = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ]
    .into_iter()
    .any(|(dx, dy, dz)| world.voxel_ray(hit.x + dx, hit.y + dy, hit.z + dz) == WATER);
    let mut edit = Edit::default();
    edit.replace(
        world,
        (hit.x, hit.y, hit.z),
        if flooded { WATER } else { AIR },
    );
    let mut y = hit.y + 1;
    while world.get(hit.x, y, hit.z) == CACTUS {
        edit.replace(world, (hit.x, y, hit.z), AIR);
        y += 1;
    }
    let extra_blocks = (edit.0.len() - 1) as u32;
    edit.commit(world, AIR);
    BreakOutcome::Broken {
        hit,
        flooded,
        extra_blocks,
        cactus: y > hit.y + 1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UseOutcome {
    Toggled(BlockId),
    Blocked,
    NotInteractive,
}

fn facing(yaw: f32) -> u8 {
    let turn = (yaw / std::f32::consts::FRAC_PI_2).round() as i32;
    turn.rem_euclid(4) as u8
}

pub fn use_block(world: &mut World, player: &Player) -> UseOutcome {
    let Some(hit) = target_block(world, player) else {
        return UseOutcome::NotInteractive;
    };
    let id = hit.block;
    if !matches!(shape(id), Shape::Door | Shape::Gate | Shape::Trapdoor) {
        return UseOutcome::NotInteractive;
    }
    let mut edit = Edit::default();
    let at = (hit.x, hit.y, hit.z);
    let mut bits = state(id) ^ OPEN;
    if shape(id) == Shape::Gate && bits & OPEN != 0 && (bits & 3) == (facing(player.yaw) ^ 2) {
        // Opening a gate from the reverse side pushes the panels away.
        bits ^= 2;
    }
    let toggled = with_state(id, bits);
    edit.0.insert(at, toggled);
    if shape(id) == Shape::Door {
        let Some(partner) = other_half(world, at, id) else {
            return UseOutcome::Blocked;
        };
        edit.0
            .insert(partner, with_state(toggled, state(toggled) ^ UPPER));
    }
    if edit.intersects(world, player.pos) {
        return UseOutcome::Blocked;
    }
    edit.commit(world, id);
    UseOutcome::Toggled(toggled)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaceOutcome {
    Placed {
        x: i32,
        y: i32,
        z: i32,
        block: BlockId,
    },
    Nothing,
    Blocked,
    OccupiedByPlayer,
    OutOfBounds,
}

fn right_hinge(world: &World, (x, y, z): Cell, facing: u8, point: Vec3) -> bool {
    let (dx, dz) = [(1, 0), (0, 1), (-1, 0), (0, -1)][facing as usize];
    let side = |sign| {
        let (sx, sz) = (x + dx * sign, z + dz * sign);
        let lower = world.get(sx, y, sz);
        if shape(lower) == Shape::Door && state(lower) & (UPPER | 3) == facing {
            // Keep a neighbouring door on the latch side for double doors.
            -1
        } else {
            i32::from(supports_door(lower)) + i32::from(supports_door(world.get(sx, y + 1, sz)))
        }
    };
    let (left, right) = (side(-1), side(1));
    if left != right {
        right > left
    } else {
        (point.x - x as f32 - 0.5) * dx as f32 + (point.z - z as f32 - 0.5) * dz as f32 > 0.
    }
}

fn placement_id(
    world: &World,
    player: &Player,
    cell: Cell,
    hit: RayHit,
    block: BlockId,
) -> BlockId {
    let facing = facing(player.yaw);
    let point = player.eye() + player.forward() * hit.dist;
    let n = if is_environment_plant(hit.block) {
        Vec3::UP
    } else {
        hit.normal
    };
    let upper = n.y < -0.5 || (n.y.abs() < 0.5 && point.y - cell.1 as f32 > 0.5);
    let bits = match shape(block) {
        Shape::Cube => {
            return orient_for_placement(
                block,
                if n.y.abs() > 0.5 {
                    1
                } else if n.x.abs() > 0.5 {
                    0
                } else {
                    2
                },
            )
        }
        Shape::Slab => u8::from(upper),
        Shape::Stairs => facing | (u8::from(upper) << 2),
        Shape::Pane => facing & 1,
        Shape::Gate => facing,
        Shape::Door => {
            facing
                | if right_hinge(world, cell, facing, point) {
                    RIGHT_HINGE
                } else {
                    0
                }
        }
        Shape::Trapdoor => {
            let side = if n.y.abs() > 0.5 {
                facing
            } else if n.z > 0.5 {
                0
            } else if n.x < -0.5 {
                1
            } else if n.z < -0.5 {
                2
            } else {
                3
            };
            side | (u8::from(upper) << 3)
        }
        Shape::Fence | Shape::Wall => 0,
    };
    with_state(block, bits)
}

pub fn place_block(world: &mut World, player: &Player, block: BlockId) -> PlaceOutcome {
    let Some(hit) = target_block(world, player) else {
        return PlaceOutcome::Nothing;
    };
    let slab = shape(block) == Shape::Slab;
    let merge = slab
        && canonical(hit.block) == canonical(block)
        && ((state(hit.block) == 0 && hit.normal.y > 0.5)
            || (state(hit.block) == 1 && hit.normal.y < -0.5));
    let at @ (x, y, z) = if merge || is_environment_plant(hit.block) {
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
    let old = world.get(x, y, z);
    let mut id = placement_id(world, player, at, hit, block);
    if merge || (slab && canonical(old) == canonical(block) && state(id) != state(old)) {
        id = base_material(block);
    } else if !replaceable(old) {
        return PlaceOutcome::Blocked;
    }
    let mut edit = Edit::default();
    if shape(id) == Shape::Door {
        if !world.in_bounds(x, y + 1, z) {
            return PlaceOutcome::OutOfBounds;
        }
        if !replaceable(world.get(x, y + 1, z)) || !supports_door(world.get(x, y - 1, z)) {
            return PlaceOutcome::Blocked;
        }
        edit.replace(world, (x, y + 1, z), with_state(id, state(id) | UPPER));
    }
    edit.replace(world, at, id);
    if edit.intersects(world, player.pos) {
        return PlaceOutcome::OccupiedByPlayer;
    }
    edit.commit(world, id);
    PlaceOutcome::Placed { x, y, z, block: id }
}
