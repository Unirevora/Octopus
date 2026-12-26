//! Voxel-local geometry shared by the renderer, picking, icons and physics.
//! Dimensions are in sixteenths; +X east, +Z south, and 0..3 run clockwise.
use crate::block::{is_solid, shape, state, BlockId, Shape, AIR, NETHER_BRICK_FENCE};
use crate::math::Vec3;
use crate::world::World;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    fn pixels(x0: u8, y0: u8, z0: u8, x1: u8, y1: u8, z1: u8) -> Self {
        let unit = |x, y, z| Vec3::new(x as f32, y as f32, z as f32) * (1.0 / 16.0);
        Self {
            min: unit(x0, y0, z0),
            max: unit(x1, y1, z1),
        }
    }

    fn rotated(mut self, direction: u8) -> Self {
        for _ in 0..(direction & 3) {
            (self.min.x, self.min.z, self.max.x, self.max.z) =
                (1.0 - self.max.z, self.min.x, 1.0 - self.min.z, self.max.x);
        }
        self
    }

    // A parallel ray lying exactly on a seam belongs to just one interval.
    fn intersect(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<Surface> {
        let mut near = f32::NEG_INFINITY;
        let mut far = f32::INFINITY;
        let mut entry = (0, 0);
        let mut exit = (0, 0);
        for (axis, (p, d, min, max)) in [
            (origin.x, dir.x, self.min.x, self.max.x),
            (origin.y, dir.y, self.min.y, self.max.y),
            (origin.z, dir.z, self.min.z, self.max.z),
        ]
        .into_iter()
        .enumerate()
        {
            if d == 0.0 {
                if p < min || p >= max {
                    return None;
                }
                continue;
            }
            let (a, b, sign) = if d < 0.0 {
                (max, min, -1)
            } else {
                (min, max, 1)
            };
            let a = (a - p) / d;
            let b = (b - p) / d;
            if a > near {
                near = a;
                entry = (axis as u8, sign);
            }
            if b < far {
                far = b;
                exit = (axis as u8, -sign);
            }
            if near >= far || far <= 0.0 || near > max_dist {
                return None;
            }
        }
        let (dist, (axis, sign)) = if near >= 0.0 {
            (near, entry)
        } else {
            (far, exit)
        };
        (dist <= max_dist && dist.is_finite()).then_some(Surface { dist, axis, sign })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub dist: f32,
    pub axis: u8,
    /// Crossing direction. The outward normal has the opposite sign.
    pub sign: i32,
}

impl Surface {
    pub fn normal(self) -> Vec3 {
        let n = -self.sign as f32;
        match self.axis {
            0 => Vec3::new(n, 0., 0.),
            1 => Vec3::new(0., n, 0.),
            _ => Vec3::new(0., 0., n),
        }
    }
}

// The largest model is a fence post with two rails on each of four sides.
#[derive(Clone, Debug, Default)]
pub struct Boxes {
    parts: [Aabb; 9],
    len: usize,
}

impl Boxes {
    fn add(&mut self, part: Aabb) {
        self.parts[self.len] = part;
        self.len += 1;
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Aabb> {
        self.parts[..self.len].iter()
    }

    pub fn intersect(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<Surface> {
        self.intersect_where(origin, dir, max_dist, |_| true)
    }

    pub fn intersect_where(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_dist: f32,
        accept: impl Fn(Surface) -> bool,
    ) -> Option<Surface> {
        let mut nearest = None;
        let mut limit = max_dist;
        for part in self.iter() {
            if let Some(hit) = part.intersect(origin, dir, limit) {
                if !accept(hit) {
                    continue;
                }
                limit = hit.dist;
                nearest = Some(hit);
            }
        }
        nearest
    }
}

const NEIGHBORS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

pub fn visual_boxes(world: &World, x: i32, y: i32, z: i32, id: BlockId) -> Boxes {
    model(id, false, |dx, dz| world.get(x + dx, y, z + dz))
}

pub fn collision_boxes(world: &World, x: i32, y: i32, z: i32, id: BlockId) -> Boxes {
    collision_boxes_with(x, y, z, id, |a, b, c| world.get(a, b, c))
}

pub fn collision_boxes_with(
    x: i32,
    y: i32,
    z: i32,
    id: BlockId,
    get: impl Fn(i32, i32, i32) -> BlockId,
) -> Boxes {
    model(id, true, |dx, dz| get(x + dx, y, z + dz))
}

/// Standalone inventory models use two opposing arms to show the profile.
pub fn icon_boxes(id: BlockId) -> Boxes {
    if shape(id) == Shape::Fence {
        let mut section = Boxes::default();
        for x in [0, 12] {
            section.add(Aabb::pixels(x, 0, 6, x + 4, 16, 10));
        }
        for y in [6, 12] {
            section.add(Aabb::pixels(4, y, 7, 12, y + 3, 9));
        }
        return section;
    }
    model(id, false, |_, dz| if dz == 0 { id } else { AIR })
}

fn model(id: BlockId, collision: bool, get: impl Fn(i32, i32) -> BlockId) -> Boxes {
    use Aabb as B;
    let mut boxes = Boxes::default();
    let s = state(id);
    let dir = s & 3;
    let kind = shape(id);
    let neighbor = |d: u8| {
        let (dx, dz) = NEIGHBORS[(d & 3) as usize];
        get(dx, dz)
    };
    match kind {
        Shape::Cube => {
            if is_solid(id) {
                boxes.add(B::pixels(0, 0, 0, 16, 16, 16));
            }
        }
        Shape::Slab => {
            let y = 8 * (s & 1);
            boxes.add(B::pixels(0, y, 0, 16, y + 8, 16));
        }
        Shape::Stairs => stairs(&mut boxes, s, neighbor),
        Shape::Fence | Shape::Wall | Shape::Pane => {
            let mut arms = 0;
            for d in 0..4 {
                let other = neighbor(d);
                let joins = match shape(other) {
                    Shape::Cube => is_solid(other),
                    Shape::Fence if kind == Shape::Fence => {
                        (id == NETHER_BRICK_FENCE) == (other == NETHER_BRICK_FENCE)
                    }
                    Shape::Gate => kind != Shape::Pane && (state(other) ^ d) & 1 != 0,
                    Shape::Stairs => (state(other) & 3) == (d + 2) % 4,
                    other_kind => kind == other_kind,
                };
                if joins {
                    arms |= 1 << d;
                }
            }
            match kind {
                Shape::Pane => {
                    if arms == 0 {
                        arms = if dir == 0 { 0b1010 } else { 0b0101 };
                    }
                    boxes.add(B::pixels(7, 0, 7, 9, 16, 9));
                }
                Shape::Fence => {
                    boxes.add(B::pixels(6, 0, 6, 10, if collision { 24 } else { 16 }, 10));
                }
                _ => {
                    if !matches!(arms, 0b1010 | 0b0101) {
                        boxes.add(B::pixels(4, 0, 4, 12, if collision { 24 } else { 16 }, 12));
                    }
                }
            }
            for d in 0..4 {
                if arms & (1 << d) == 0 {
                    continue;
                }
                let mut arm = |part: B| boxes.add(part.rotated(d));
                match kind {
                    Shape::Pane => arm(B::pixels(7, 0, 0, 9, 16, 7)),
                    Shape::Fence if collision => arm(B::pixels(6, 0, 0, 10, 24, 6)),
                    Shape::Fence => {
                        arm(B::pixels(7, 6, 0, 9, 9, 6));
                        arm(B::pixels(7, 12, 0, 9, 15, 6));
                    }
                    _ => arm(B::pixels(5, 0, 0, 11, if collision { 24 } else { 13 }, 8)),
                }
            }
        }
        Shape::Door | Shape::Trapdoor => {
            let open = s & 4 != 0;
            if kind == Shape::Trapdoor && !open {
                let y = if s & 8 == 0 { 0 } else { 13 };
                boxes.add(B::pixels(0, y, 0, 16, y + 3, 16));
            } else {
                let side = if kind == Shape::Door && open {
                    dir + if s & 16 != 0 { 1 } else { 3 }
                } else {
                    dir
                };
                boxes.add(B::pixels(0, 0, 0, 16, 16, 3).rotated(side));
            }
        }
        Shape::Gate => {
            let open = s & 4 != 0;
            let mut part = |b: B| boxes.add(b.rotated(dir));
            if collision {
                if !open {
                    part(B::pixels(0, 0, 6, 16, 24, 10));
                }
            } else {
                for x in [0, 14] {
                    part(B::pixels(x, 5, 6, x + 2, 16, 10));
                }
                if open {
                    for x in [0, 14] {
                        part(B::pixels(x, 6, 0, x + 2, 15, 2));
                        for y in [6, 12] {
                            part(B::pixels(x, y, 2, x + 2, y + 3, 6));
                        }
                    }
                } else {
                    part(B::pixels(6, 6, 7, 10, 15, 9));
                    for y in [6, 12] {
                        part(B::pixels(2, y, 7, 14, y + 3, 9));
                    }
                }
            }
        }
    }
    boxes
}

fn stairs(boxes: &mut Boxes, s: u8, neighbor: impl Fn(u8) -> BlockId) {
    let dir = s & 3;
    let bottom = if s & 4 == 0 { 0 } else { 8 };
    let step = 8 - bottom;
    boxes.add(Aabb::pixels(0, bottom, 0, 16, bottom + 8, 16));
    // A perpendicular tread ahead cuts an outer corner; one behind fills
    // an inner corner. A parallel run at the side keeps the flight straight.
    let same_half = |id| shape(id) == Shape::Stairs && (state(id) ^ s) & 4 == 0;
    let turn = |d, outer| {
        let next = neighbor(d);
        let facing = state(next) & 3;
        if !same_half(next) || (facing ^ dir) & 1 == 0 {
            return None;
        }
        let side = neighbor(if outer { facing + 2 } else { facing });
        if same_half(side) && state(side) & 3 == dir {
            return None;
        }
        Some(facing == ((dir + 1) & 3))
    };
    let mut tread =
        |x, z, w, h| boxes.add(Aabb::pixels(x, step, z, x + w, step + 8, z + h).rotated(dir));
    if let Some(right) = turn(dir, true) {
        tread(if right { 8 } else { 0 }, 0, 8, 8);
    } else {
        tread(0, 0, 16, 8);
        if let Some(right) = turn(dir + 2, false) {
            tread(if right { 8 } else { 0 }, 8, 8, 8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::*;

    fn boxes(id: BlockId, around: [BlockId; 4]) -> Boxes {
        model(id, false, |dx, dz| {
            around[NEIGHBORS.iter().position(|&p| p == (dx, dz)).unwrap()]
        })
    }

    #[test]
    fn directional_corner_stairs_keep_their_half_and_connect_only_matching_treads() {
        let occupied = |b: &Boxes| {
            let mut mask = 0;
            for z in 0..2 {
                for x in 0..2 {
                    let p = Vec3::new(0.25 + 0.5 * x as f32, 2., 0.25 + 0.5 * z as f32);
                    if b.intersect(p, -Vec3::UP, 1.25).is_some() {
                        mask |= 1 << (2 * z + x);
                    }
                }
            }
            mask
        };
        let east = with_state(OAK_STAIRS, 1);
        assert_eq!(occupied(&boxes(OAK_STAIRS, [AIR; 4])), 0b0011);
        assert_eq!(occupied(&boxes(east, [AIR; 4])), 0b1010);
        assert_eq!(occupied(&boxes(OAK_STAIRS, [east, AIR, AIR, AIR])), 0b0010);
        assert_eq!(occupied(&boxes(OAK_STAIRS, [AIR, AIR, east, AIR])), 0b1011);
        assert_eq!(
            occupied(&boxes(OAK_STAIRS, [east, AIR, AIR, OAK_STAIRS])),
            0b0011
        );
        assert_eq!(
            occupied(&boxes(OAK_STAIRS, [with_state(east, 5), AIR, AIR, AIR])),
            0b0011
        );
        let inverted = boxes(with_state(OAK_STAIRS, 4), [east, AIR, AIR, AIR]);
        assert_eq!(occupied(&inverted), 0b1111);
        assert_eq!(
            inverted
                .intersect(Vec3::new(0.25, -1., 0.75), Vec3::UP, 4.)
                .unwrap()
                .dist,
            1.5
        );
    }

    #[test]
    fn fences_panes_and_walls_react_to_neighbors_without_saved_connection_flags() {
        let fence = boxes(OAK_FENCE, [STONE, OAK_FENCE_GATE, SPRUCE_FENCE, OAK_FENCE]);
        assert_eq!(fence.iter().len(), 9);
        let fence_collision = collision_boxes_with(0, 0, 0, OAK_FENCE, |_, _, _| OAK_FENCE);
        assert!(fence_collision.iter().all(|b| b.max.y == 1.5));
        let pane = boxes(GLASS_PANE, [AIR, STONE, AIR, GLASS_PANE]);
        let ray = Vec3::new(0., 0., -1.);
        let origin = Vec3::new(0.9, 0.48, 1.1);
        let hit = pane.intersect(origin, ray, 2.).unwrap();
        assert!((hit.dist - 0.5375).abs() < 1e-5);
        assert_eq!(hit.normal(), -ray);
        assert!(pane.intersect(origin, ray, 0.5).is_none());
        let wall = boxes(COBBLESTONE_WALL, [STONE, AIR, STONE, AIR]);
        assert!(wall.iter().all(|b| b.max.y == 13. / 16.));
        let corner = boxes(COBBLESTONE_WALL, [STONE, STONE, AIR, AIR]);
        assert!(corner.iter().any(|b| b.max.y == 1.0));
    }

    #[test]
    fn swinging_models_leave_the_center_clear_and_move_to_the_hinge() {
        for facing in 0..4 {
            for hinge in [0, 16] {
                let id = with_state(OAK_DOOR, hinge + facing);
                let shut = boxes(id, [AIR; 4]);
                let open = boxes(with_state(id, hinge + facing + 4), [AIR; 4]);
                assert_eq!(
                    shut.iter()
                        .next()
                        .unwrap()
                        .rotated(if hinge == 0 { 3 } else { 1 }),
                    *open.iter().next().unwrap()
                );
                assert_eq!(
                    open.iter().as_slice(),
                    boxes(with_state(id, hinge + facing + 12), [AIR; 4])
                        .iter()
                        .as_slice()
                );
            }
        }
        let origin = Vec3::new(0.5, 0.5, 1.5);
        let ray = Vec3::new(0., 0., -1.);
        for id in [OAK_DOOR, OAK_FENCE_GATE] {
            assert!(boxes(id, [AIR; 4]).intersect(origin, ray, 2.).is_some());
            assert!(boxes(with_state(id, 4), [AIR; 4])
                .intersect(origin, ray, 2.)
                .is_none());
        }
        assert_eq!(
            collision_boxes_with(0, 0, 0, with_state(OAK_FENCE_GATE, 4), |_, _, _| AIR)
                .iter()
                .len(),
            0
        );
        for half in [0, 8] {
            let lid = with_state(OAK_TRAPDOOR, half);
            let from = Vec3::new(0.5, 2., 0.5);
            assert!(boxes(lid, [AIR; 4])
                .intersect(from, -Vec3::UP, 3.)
                .is_some());
            assert!(boxes(with_state(lid, half | 4), [AIR; 4])
                .intersect(from, -Vec3::UP, 3.)
                .is_none());
        }
    }
}
