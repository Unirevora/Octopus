//! Pigment masks for geodes, reefs and worked block faces. The same masks
//! drive held icons and full-size tiles, including end grain and front panels.
use super::{Tile, *};

pub(super) fn ore(cell: Tile, id: BlockId, pigment: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let (rock, seam) = match id {
        COPPER_ORE | REDSTONE_ORE => (0x838182, 0.0),
        NETHER_GOLD_ORE | NETHER_QUARTZ_ORE => (0x773c3c, cell.patch(4) * 2.0),
        _ => (
            0x515057,
            if (y + x / 6).is_multiple_of(5) {
                -1.5
            } else {
                0.0
            },
        ),
    };
    // Staggered pockets with a pale glint on the upper edge of the vein.
    let cx = (x + (y / 5 % 2) * 3) % 6;
    let cy = y % 5;
    let vein = cx.abs_diff(3) + cy.abs_diff(2) <= 2 && cell.patch(3) > -0.17;
    if !vein {
        return cell.paint(rock, seam + cell.patch(2) * 3.6);
    }
    let oxidized = matches!(id, COPPER_ORE | DEEPSLATE_COPPER_ORE) && cell.patch(2) > 0.1;
    cell.paint(if oxidized { 0x64ad8f } else { pigment }, 1.8 - cy as f32)
}

pub(super) fn striations(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    if cell.end() {
        let edge = cell.edge();
        let pigment = match id {
            PALE_OAK_LOG if edge > 0 => 0xd8ccba,
            MELON if edge > 5 => 0x625439,
            ANCIENT_DEBRIS if edge % 3 == 1 => 0xc29276,
            _ => base,
        };
        return cell.paint(pigment, [-1.6, 1.2, 0.1][edge % 3] + cell.patch(3) * 1.7);
    }
    let (along, across) = if id == ANCIENT_DEBRIS { (x, y) } else { (y, x) };
    let band = (across + ((along / 5 + across / 3) & 1)) % 5;
    let relief = [-2.3, 1.4, 0.5, 0.2, -0.6][band];
    let strength = if id == BONE_BLOCK { 0.4 } else { 1.0 };
    cell.paint(base, relief * strength + cell.patch(2) * 2.2)
}

pub(super) fn coral(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let sx = (x + (y / 6 % 2) * 3) % 6;
    let sy = y % 6;
    let radius = sx.abs_diff(3) + sy.abs_diff(3);
    // Dead coral retains the pores and branches of its living counterpart.
    let groove = match (id - TUBE_CORAL_BLOCK) % 5 {
        0 => sx.abs_diff(3) + sy.abs_diff(2) / 2,
        1 => (x + y.abs_diff(8) / 2 + (x / 6) * 2) % 5,
        2 => radius,
        3 => (sx + sy / 2) % 4,
        _ => sx.min(sx.abs_diff(sy)),
    };
    let relief = match groove {
        0 => -3.0,
        1 => 1.8,
        _ => -0.3,
    };
    cell.paint(base, relief + cell.patch(2) * 3.0)
}

pub(super) fn target(cell: Tile, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let r2 = (2 * x).abs_diff(15).pow(2) + (2 * y).abs_diff(15).pow(2);
    let paint = matches!(r2, 0..=10 | 36..=81 | 144..=196);
    cell.paint(if paint { 0xb23c31 } else { base }, cell.patch(2) * 3.5)
}

pub(super) fn barrel(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    if cell.end() {
        if id == OPEN_BARREL && !cell.face.neg && cell.edge() >= 2 {
            return cell.paint(0x33231b, 1.5 - cell.edge() as f32 * 0.7);
        }
        if !cell.face.neg && (10..=12).contains(&x) && (6..=9).contains(&y) {
            return cell.paint(0x51403a, 1.0);
        }
        if cell.edge() < 2 {
            return cell.paint(0x593820, cell.edge() as f32 - 0.7);
        }
    } else if matches!(y, 2 | 3 | 12 | 13) {
        return cell.paint(0x525050, if y % 2 == 0 { 1.7 } else { -1.5 });
    }
    let stave = [-2.0, 1.1, 0.0, -0.1][x % 4];
    cell.paint(base, stave + cell.patch(3) * 2.6)
}

pub(super) fn beehive(cell: Tile, base: u32) -> Texel {
    let Tile { x, y, face, .. } = cell;
    if face.axis == 2 && !face.neg && (4..=11).contains(&x) && (8..=9).contains(&y) {
        return cell.paint(0x51311b, -1.0);
    }
    let strip = if cell.end() { x } else { y };
    cell.paint(
        base,
        [1.7, 0.4, -0.2, -1.7][strip % 4] + cell.patch(3) * 2.4,
    )
}

pub(super) fn speaker(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    if id == JUKEBOX && cell.end() && !cell.face.neg {
        if (2..=13).contains(&x) && (7..=8).contains(&y) {
            return cell.paint(0x271d1b, -1.0);
        }
        return cell.paint(base, if cell.edge() == 1 { -2.0 } else { 1.1 });
    }
    let relief = match cell.edge() {
        0 => -2.1,
        1 => 1.35,
        _ if (x + y) % 2 == 0 => -2.6,
        _ => 0.2,
    };
    cell.paint(base, relief + cell.patch(3) * 2.8)
}

pub(super) fn lodestone(cell: Tile, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    if cell.end() {
        let rose = x.abs_diff(7) + y.abs_diff(7);
        let inset = rose == 5 || x == 7 || y == 7;
        return cell.paint(if inset { 0x5e556b } else { base }, cell.patch(3) * 3.2);
    }
    let relief = match y % 8 {
        0 => -2.3,
        1 => 1.3,
        _ if x % 8 == 0 => -1.6,
        _ => 0.1,
    };
    cell.paint(base, relief + cell.patch(3) * 2.3)
}

pub(super) fn lamp(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = cell;
    let edge = cell.edge();
    let (frame, light, lattice) = if id == REDSTONE_LAMP {
        (
            0x61352a,
            base,
            edge == 0 || x.abs_diff(y) < 2 || (x + y).abs_diff(15) < 2,
        )
    } else {
        (
            base,
            0xffcf72,
            edge < 2 || (7..=8).contains(&x) || (7..=8).contains(&y),
        )
    };
    if lattice {
        cell.paint(
            frame,
            if edge == 0 { -2.4 } else { 0.4 } + cell.patch(2) * 2.6,
        )
    } else {
        cell.paint(light, 0.7 + cell.patch(3) * 3.4)
    }
}

pub(super) fn pumpkin(cell: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, face, .. } = cell;
    if face.axis == 2 && !face.neg {
        let dx = x.min(15 - x);
        let eye = (3..=5).contains(&y) && (3..=5).contains(&dx) && dx <= y;
        let grin = (2..=7).contains(&dx) && (9..=11).contains(&(y + (dx / 2) % 2));
        if eye || grin {
            return cell.paint(
                if id == CARVED_PUMPKIN {
                    0x422218
                } else {
                    0xffe488
                },
                1.3,
            );
        }
    }
    if cell.end() && cell.edge() > 5 {
        return cell.paint(0x705130, cell.patch(2) * 2.0);
    }
    let stripe = if cell.end() { cell.edge() } else { x };
    cell.paint(
        base,
        [-1.9, 1.4, 0.0, -0.3][stripe % 4] + cell.patch(3) * 2.1,
    )
}
