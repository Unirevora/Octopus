//! Finishes for the architectural extension: milled timber, carved surfaces
//! and laid tile. Each pigment has at most six shade steps.
use super::{tint, *};

#[path = "collection.rs"]
mod collection;
#[path = "workshop.rs"]
mod workshop;

#[derive(Clone, Copy)]
struct Tile {
    x: usize,
    y: usize,
    face: FaceInfo,
    grain: f32,
    seed: u32,
}

impl Tile {
    fn patch(self, size: usize) -> f32 {
        patch_unit(self.seed, self.x, self.y, size, 0xd96b) - 0.5
    }

    fn edge(self) -> usize {
        self.x.min(15 - self.x).min(self.y.min(15 - self.y))
    }

    fn end(self) -> bool {
        self.face.axis == 1
    }

    fn paint(self, pigment: u32, relief: f32) -> Texel {
        let shade = (relief + self.grain * 1.3).round().clamp(-3., 2.);
        opaque(tint(hex(pigment), 1. + shade * 0.09375))
    }
}

pub(super) fn sample_detail(
    material: &MaterialSpec,
    finish: DetailFinish,
    face: FaceInfo,
    (x, y): (usize, usize),
    seed: u32,
    grain: f32,
) -> Texel {
    use DetailFinish::*;
    let cell = Tile {
        x,
        y,
        face,
        grain,
        seed,
    };
    let id = material.definition.id;
    let base = material.base_rgb;

    match finish {
        WashedStone => {
            let wash = (y + x / 8) / 5;
            let crossbar = if id == SMOOTH_STONE && cell.edge() == 0 {
                -1.5
            } else {
                0.
            };
            cell.paint(
                base,
                [0.8, -0.4, 0.15, -0.65][wash] + crossbar + cell.patch(4) * 2.7,
            )
        }
        TrimmedStone => {
            let bevel = if cell.end() {
                if x == 0 || y == 0 {
                    1.6
                } else if x == 15 || y == 15 {
                    -2.1
                } else {
                    0.
                }
            } else {
                match y {
                    0 | 8 => 1.35,
                    6 | 14 => -1.2,
                    7 | 15 => -2.25,
                    _ => 0.,
                }
            };
            cell.paint(base, bevel + cell.patch(4) * 1.25)
        }
        Engraved => engraved(cell, id, base),
        Cracked => {
            let sx = (x + ((y / 4) & 1) * 4) & 7;
            let sy = y & 3;
            let crack = cell.patch(8) > -0.18 && (sx == sy + 2 || (sx == 5 && sy == 2));
            let brick = if sx == 0 || sy == 0 || crack {
                -2.5
            } else if sy == 1 {
                1.1
            } else {
                0.
            };
            cell.paint(base, brick + cell.patch(3) * 1.9)
        }
        Gilded => {
            let ax = (x + ((y / 4) & 1) * 3) % 7;
            let seam = (y + x / 6).is_multiple_of(5);
            let glint = ax + (y & 3) < 3 && cell.patch(3) > -0.25;
            let (pigment, relief) = if glint {
                (0xbd8b38, 1.0)
            } else {
                (base, if seam { -2.65 } else { 0. })
            };
            cell.paint(pigment, relief + cell.patch(3) * 2.4)
        }
        Sapwood => sapwood(cell, base),
        BambooStalks => {
            let reed = x % 5;
            if cell.end() {
                let border = reed == 0 || y.is_multiple_of(5);
                cell.paint(
                    if border { 0x695b3e } else { 0xbaa66e },
                    cell.patch(2) * 2.6,
                )
            } else {
                let node = (y + x / 5).is_multiple_of(6);
                let relief = if node {
                    -2.1
                } else {
                    [-2.1, 1.5, 0.5, 0.15, -0.5][reed]
                };
                cell.paint(base, relief + cell.patch(2) * 1.75)
            }
        }
        Hyphae => {
            if cell.end() {
                return sapwood(
                    cell,
                    if id == CRIMSON_STEM {
                        0x99506c
                    } else {
                        0x4d9288
                    },
                );
            }
            let path = (x + (y / 3) * 2 + (y / 7) * 3) % 11;
            let (pigment, relief) = if path == 0 || (path == 1 && y % 5 < 3) {
                (
                    if id == CRIMSON_STEM {
                        0xa44e61
                    } else {
                        0x399288
                    },
                    0.2,
                )
            } else {
                (base, if x.is_multiple_of(5) { -2.0 } else { 0.1 })
            };
            cell.paint(pigment, relief + cell.patch(3) * 2.15)
        }
        HammeredCopper => {
            let stud = x.abs_diff(7).min(x.abs_diff(8)) + y.abs_diff(7).min(y.abs_diff(8));
            let cast = if cell.edge() == 1 || stud == 6 {
                -2.65
            } else if cell.edge() == 2 || (3..=5).contains(&stud) {
                1.55
            } else {
                0.
            };
            let plate = cell.patch(3);
            let pigment = match id {
                EXPOSED_CHISELED_COPPER if plate > 0.19 => 0x638a74,
                WEATHERED_CHISELED_COPPER if plate > 0.19 => 0xa67b60,
                _ => base,
            };
            cell.paint(pigment, cast + plate * 2.1)
        }
        Aggregate => aggregate(cell, id, base),
        Molten => {
            let vein = (x + y / 3 + ((y / 6) & 1) * 2) % 8;
            let fissure = (y + x / 4) % 7;
            let (pigment, depth) = if vein == 0 || fissure == 1 {
                (0xf3922d, 0.9)
            } else if vein == 1 || fissure == 0 {
                (0xb84926, 0.1)
            } else {
                (base, -0.45)
            };
            cell.paint(pigment, depth + cell.patch(3) * 2.8)
        }
        Resin => {
            let panel = (x / 4 + ((y / 4) & 1)) % 4;
            let pool = (x + y + x / 5) % 9 == 1;
            cell.paint(
                base,
                [1.5, 0.25, -1.35, 0.5][panel] + if pool { 0.85 } else { 0. } + cell.patch(3) * 1.9,
            )
        }
        Cabinet => cabinet(cell, base),
        Bale => bale(cell, id, base),
        Glaze => glaze(cell, id, base),
        Ore => workshop::ore(cell, id, base),
        Striations => workshop::striations(cell, id, base),
        Coral => workshop::coral(cell, id, base),
        Target => workshop::target(cell, base),
        Barrel => workshop::barrel(cell, id, base),
        Beehive => workshop::beehive(cell, base),
        Speaker => workshop::speaker(cell, id, base),
        Lodestone => workshop::lodestone(cell, base),
        Lamp => workshop::lamp(cell, id, base),
        Pumpkin => workshop::pumpkin(cell, id, base),
        Bark | Planed | Roots | Heart => collection::wood(cell, id, base),
        Anchor | Braced | Carving | Geode | Sculk | Suspicious => {
            collection::mineral(cell, id, base)
        }
        SoilCap | Fungus | Nest => collection::organic(cell, id, base),
        Bench | Books | Shulker => collection::joinery(cell, id, base),
        Crafter | DarkLamp | Explosive | Kiln | Mechanism | Piston | Technical => {
            collection::device(cell, id, base)
        }
    }
}

fn engraved(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let dx = x.abs_diff(7).min(x.abs_diff(8));
    let dy = y.abs_diff(7).min(y.abs_diff(8));
    let edge = cell.edge();
    let cut = match id {
        CHISELED_TUFF => dx + dy == 7 || (dx < 2 && dy < 2),
        CHISELED_TUFF_BRICKS => (dx == 4 && dy <= 5) || (dy == 4 && dx <= 5) || (dx + dy == 3),
        CHISELED_SANDSTONE => dx + dy == 6 || (dy == 4 && dx <= 4),
        CHISELED_RED_SANDSTONE => dx + (dy / 2) == 4 || (dx <= 1 && dy == 5),
        CHISELED_QUARTZ_BLOCK => dx == 3 || dy == 3,
        CHISELED_POLISHED_BLACKSTONE => dx == dy || (dx.min(dy) == 1 && dx.max(dy) <= 5),
        CHISELED_NETHER_BRICKS => ((x + y + (y / 8) * 2) & 7) == 1 || (dy == 5 && dx <= 4),
        _ => dx + dy == 2 || (dx * dx + dy * dy).abs_diff(20) <= 3,
    };
    let relief = if edge == 1 || (cut && edge > 2) {
        -2.5
    } else if edge == 2 {
        1.5
    } else {
        0.1
    };
    cell.paint(base, relief + cell.patch(3) * 2.2)
}

fn sapwood(cell: Tile, base: u32) -> Texel {
    let Tile { x, y, seed, .. } = cell;
    if cell.end() {
        let dx = x.abs_diff(7);
        let dy = y.abs_diff(8);
        let ring = dx.max(dy) + dx.min(dy) / 3;
        let growth = [-1.55, 1.1, 0.55, -0.1][ring & 3];
        let relief = if cell.edge() == 0 {
            -2.3
        } else {
            growth + 0.18
        };
        cell.paint(base, relief + cell.patch(2) * 0.85)
    } else {
        let fiber = x + (y + x * 2) / 10;
        let streak = patch_unit(seed, fiber, y / 4, 1, 0xc1b7) - 0.5;
        let groove = if (fiber + x / 6).is_multiple_of(6) {
            -1.25
        } else {
            0.2
        };
        cell.paint(base, streak * 3.6 + cell.patch(2) * 0.6 + groove)
    }
}

fn aggregate(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let nx = (x + ((y / 5) & 1) * 3) % 6;
    let ny = y % 5;
    let flank = nx == 1 || nx == 4;
    let (gangue, lustre) = match id {
        RAW_COPPER_BLOCK => (0x64766d, 0xc38b5d),
        RAW_IRON_BLOCK => (0x6c5d56, 0xc8ac92),
        _ => (0x9e702e, 0xe8ba65),
    };
    let (pigment, depth) = if ny == 0 || nx == 0 || (flank && ny == 4) {
        (gangue, -1.2)
    } else if ny == 1 || (flank && ny == 2) {
        (lustre, 0.75)
    } else {
        (base, 0.)
    };
    cell.paint(pigment, depth + cell.patch(3) * 2.4)
}

fn cabinet(cell: Tile, base: u32) -> Texel {
    let Tile { x, y, face, .. } = cell;
    if face.axis == 2 && !face.neg {
        // A solid decorative face with two courses of three carved pockets.
        let lip = x == 0 || x == 15 || y <= 1 || (7..=8).contains(&y) || y >= 14;
        let mullion = x == 5 || x == 10;
        if !lip && !mullion {
            let backing = if y == 6 || y == 13 {
                0x65472a
            } else {
                0x38281b
            };
            return cell.paint(backing, cell.patch(2) * 2.7);
        }
    }
    let rail = if y.is_multiple_of(4) || x == 0 || x == 15 {
        -1.35
    } else {
        0.45
    };
    cell.paint(base, rail + cell.patch(2) * 2.5)
}

fn bale(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let thread = if id == HAY_BLOCK { 0x91543b } else { 0x7c7f58 };
    if !cell.end() && matches!(y, 4 | 5 | 10 | 11) {
        cell.paint(
            thread,
            (if y % 2 == 1 { -1.6 } else { 0.7 }) + cell.patch(3) * 2.2,
        )
    } else {
        let fiber = if cell.end() {
            ((x % 4) as f32 - 1.4) * 0.85
        } else {
            (((x + y / 6) % 4) as f32 - 1.3) * 0.72
        };
        cell.paint(base, fiber + cell.patch(2) * 2.3)
    }
}

fn glaze(cell: Tile, id: BlockId, base: u32) -> Texel {
    // Two pigments per dye complement the glaze bed. Motifs do not depend on
    // world coordinates so adjacent tiles meet cleanly at their borders.
    const INLAYS: [(u32, u32); 16] = [
        (0x47778a, 0xf3e5c6),
        (0xf1b865, 0x6f4138),
        (0xf1abc8, 0x643557),
        (0xc3e2db, 0x3b587e),
        (0xf9db73, 0x8e6030),
        (0xd3d468, 0x476841),
        (0xf3c3af, 0x80517c),
        (0xb2a6a6, 0x303841),
        (0xd8d5c0, 0x68827f),
        (0x99c9b6, 0x244d67),
        (0xd095b8, 0x433251),
        (0xc7d8cb, 0x283c69),
        (0xd9ad77, 0x593c33),
        (0xb4c17c, 0x324d4c),
        (0xe8a16d, 0x673c43),
        (0xb29264, 0x658086),
    ];
    let index = usize::from(id - WHITE_GLAZED_TERRACOTTA);
    let (a, b) = INLAYS[index];
    let Tile { x, y, .. } = cell;
    let dx = x.min(15 - x);
    let dy = y.min(15 - y);
    let d = dx.abs_diff(dy);
    let sum = dx + dy;
    let (motif, stroke) = match index {
        0 => (d <= 1 && sum >= 6, sum == 7 || (d == 3 && sum >= 7)), // petals
        1 => ((x * x + y * y) % 113 < 39, d == 4 || sum == 8),       // fans
        2 => (sum > 9 || sum <= 2, sum == 8 || sum == 4),            // lozenges
        3 => (((x + y * 3) % 16) < 5, d == 1 && sum >= 5),           // swept glaze
        4 => (dx >= 4 && dy >= 4, (d <= 1 || (x + y) & 5 == 0) && sum < 9), // sun
        5 => ((x % 8).abs_diff(3) + (y % 8).abs_diff(3) <= 2, sum == 7), // clover
        6 => (dx + d <= 6 && dy >= 4, dy == 2 && dx >= 2),           // crown
        7 => (d == 2 || d == 3, dx == 4 || dy == 4),                 // diagonal braid
        8 => ((dx <= 2 && dy >= 4) || (dy <= 2 && dx >= 4), d == 0), // basket weave
        9 => ((x + (y / 4) * 4).abs_diff(7) % 9 <= 2, y % 4 == 0),   // ripples
        10 => ((3..=5).contains(&dx) && sum >= 6, dy == 4 || dx == 6), // arches
        11 => ((dx == 2 || dy == 2) && sum > 5 || sum >= 12, sum == 7), // porcelain
        12 => ((x ^ y) & 5 <= 1, sum == 10 || sum == 4),             // crossing cloth
        13 => ((dx + y / 2).abs_diff(7) <= 1, (dx + y / 2).abs_diff(7) == 3), // vine
        14 => (sum == 8 || dx == 2 && dy >= 3, (dx == 1) ^ (dy == 1)), // fret
        _ => (
            d <= 1 && sum < 7 || sum >= 13,
            sum == 6 || dx == 6 || dy == 6,
        ), // midnight star
    };
    let (pigment, height) = if motif {
        (a, 0.4)
    } else if stroke {
        (b, -0.1)
    } else {
        (base, 0.)
    };
    let border = if x == 0 || y == 0 {
        0.8
    } else if x == 15 || y == 15 {
        -1.05
    } else {
        0.
    };
    cell.paint(pigment, height + border + cell.patch(3) * 2.5)
}
