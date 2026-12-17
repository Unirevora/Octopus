use super::*;

#[inline]
pub(super) fn plant_texel(visible: bool, color: Vec3, background: Vec3) -> Texel {
    if visible {
        opaque(color)
    } else {
        Texel {
            color: background,
            alpha: 0.0,
        }
    }
}

pub(super) const GRASS_PLANT_BG: Vec3 = hex(0x24351c);
pub(super) const GRASS_BLADES: [Vec3; 4] =
    [hex(0x3e6f2b), hex(0x568b35), hex(0x73a943), hex(0x9bc35a)];

pub(super) fn short_grass_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let column = hash2_i(tx as i32, 13, seed ^ 0x63a1);
    let height = 3 + ((column >> 8) % 7) as usize;
    let top = 16usize.saturating_sub(height);
    let active = (column & 3) != 0;
    let gap = tx % 4 == 1 && ty + 3 < 16;
    let visible = active && ty >= top && !gap;
    let color = if ty == top {
        GRASS_BLADES[3]
    } else if (tx + ty + (seed as usize & 1)).is_multiple_of(3) {
        GRASS_BLADES[2]
    } else if ((column >> 12) & 1) == 0 {
        GRASS_BLADES[1]
    } else {
        GRASS_BLADES[0]
    };
    plant_texel(visible, color, GRASS_PLANT_BG)
}

pub(super) const FERN_BG: Vec3 = hex(0x1f331c);
pub(super) const FERN_PAL: [Vec3; 4] = [hex(0x2e5f2b), hex(0x427c36), hex(0x5d9a45), hex(0x80b55d)];

pub(super) fn fern_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let dy = 15usize.saturating_sub(ty);
    let dist = (tx as i32 - 7).abs().min((tx as i32 - 8).abs()) as usize;
    let half = match dy {
        0 | 1 => 0,
        2 | 3 => 1,
        4 | 5 => 2,
        6 | 7 => 3,
        8 | 9 => 2,
        10 | 11 => 1,
        _ => 0,
    };
    let stem = (tx == 7 || (tx == 8 && !(dy + seed as usize).is_multiple_of(3))) && ty >= 1;
    let frond = dy >= 2
        && dy.is_multiple_of(2)
        && dist >= 1
        && dist <= half
        && !(tx + dy + (seed as usize & 1)).is_multiple_of(3);
    let visible = stem || frond;
    let color = if stem {
        FERN_PAL[0]
    } else if dist == half {
        FERN_PAL[3]
    } else if dy >= 8 {
        FERN_PAL[2]
    } else {
        FERN_PAL[1]
    };
    plant_texel(visible, color, FERN_BG)
}

#[derive(Clone, Copy)]
pub(super) enum FlowerKind {
    Poppy,
    Dandelion,
    Cornflower,
    Daisy,
}

pub(super) const FLOWER_BG: Vec3 = hex(0x21341c);
pub(super) const FLOWER_STEM: [Vec3; 2] = [hex(0x35612b), hex(0x4e7d37)];
pub(super) const FLOWER_LEAF: [Vec3; 2] = [hex(0x4f8737), hex(0x6fa34a)];
pub(super) const POPPY_PETAL: [Vec3; 3] = [hex(0xa52f2f), hex(0xd5473e), hex(0xf06b58)];
pub(super) const DANDELION_PETAL: [Vec3; 3] = [hex(0xc59a19), hex(0xe7be24), hex(0xffdf4a)];
pub(super) const CORNFLOWER_PETAL: [Vec3; 3] = [hex(0x365cb3), hex(0x4f7bd8), hex(0x7ba1f0)];
pub(super) const DAISY_PETAL: [Vec3; 3] = [hex(0xcbd1c5), hex(0xe8ece4), hex(0xfbfcf8)];
pub(super) const FLOWER_CENTERS: [Vec3; 4] =
    [hex(0x321c25), hex(0x8c6114), hex(0x293c75), hex(0xe2ba32)];

pub(super) fn flower_pixel(kind: FlowerKind, tx: usize, ty: usize, seed: u32) -> Texel {
    let cx = 7i32 + (seed & 1) as i32;
    let cy = 4i32 + (((seed >> 2) % 2) as i32);
    let dx = tx as i32 - cx;
    let dy = ty as i32 - cy;
    let stem = tx as i32 == cx && ty as i32 >= cy;
    let leaf = (ty == 11 && (tx as i32 == cx - 2 || tx as i32 == cx + 2))
        || (ty == 13 && (tx as i32 == cx - 3 || tx as i32 == cx + 3))
        || (ty == 12 && (tx as i32 == cx - 1 || tx as i32 == cx + 1));
    let (center, petal, petal_color) = match kind {
        FlowerKind::Poppy => {
            let inside = dx.abs() <= 1 && dy.abs() <= 1;
            let is_center = dx == 0 && dy == 0;
            let shade = if dx.abs() == 1 && dy.abs() == 1 {
                0
            } else if dy < 0 {
                2
            } else {
                1
            };
            (
                inside && is_center,
                inside && !is_center,
                POPPY_PETAL[shade],
            )
        }
        FlowerKind::Dandelion => {
            let inside = (dx.abs() <= 1 && dy.abs() <= 1) || (dx == 0 && dy == -2);
            let is_center = dx == 0 && dy == 0;
            let shade = if dy < 0 || dx == 0 && dy.abs() == 2 {
                2
            } else if dx.abs() == 1 && dy.abs() == 1 {
                0
            } else {
                1
            };
            (
                inside && is_center,
                inside && !is_center,
                DANDELION_PETAL[shade],
            )
        }
        FlowerKind::Cornflower => {
            let inside = (dx.abs() <= 2 && dy.abs() <= 1) || (dx.abs() <= 1 && dy.abs() <= 2);
            let is_center = dx == 0 && dy == 0;
            let shade = if dy <= -1 || dx.abs() == 2 {
                2
            } else if dy == 1 && dx.abs() == 1 {
                0
            } else {
                1
            };
            (
                inside && is_center,
                inside && !is_center,
                CORNFLOWER_PETAL[shade],
            )
        }
        FlowerKind::Daisy => {
            let radius = dx.abs() + dy.abs();
            let inside = (1..=2).contains(&radius);
            let shade = if dy < 0 {
                2
            } else if radius == 2 {
                1
            } else {
                0
            };
            (dx == 0 && dy == 0, inside, DAISY_PETAL[shade])
        }
    };
    let visible = center || petal || leaf || stem;
    let color = if center {
        FLOWER_CENTERS[match kind {
            FlowerKind::Poppy => 0,
            FlowerKind::Dandelion => 1,
            FlowerKind::Cornflower => 2,
            FlowerKind::Daisy => 3,
        }]
    } else if petal {
        petal_color
    } else if leaf {
        FLOWER_LEAF[((tx + ty) & 1).min(1)]
    } else if stem {
        FLOWER_STEM[((tx + ty + seed as usize) & 1).min(1)]
    } else {
        FLOWER_BG
    };
    plant_texel(visible, color, FLOWER_BG)
}

pub(super) const MUSHROOM_BG: Vec3 = hex(0x26241d);
pub(super) const RED_MUSHROOM_PAL: [Vec3; 4] =
    [hex(0x7e2324), hex(0xa8322f), hex(0xcf4a40), hex(0xee7562)];
pub(super) const BROWN_MUSHROOM_PAL: [Vec3; 4] =
    [hex(0x5b3d28), hex(0x764f32), hex(0x976a43), hex(0xb88a5b)];

pub(super) fn mushroom_pixel(red: bool, tx: usize, ty: usize, seed: u32) -> Texel {
    let palette = if red {
        &RED_MUSHROOM_PAL
    } else {
        &BROWN_MUSHROOM_PAL
    };
    let dx = (tx as i32 - 7).abs().min((tx as i32 - 8).abs());
    let cap_half = match ty {
        4 => 2,
        5 | 6 => 4,
        7 => 5,
        8 => 4,
        9 => 2,
        _ => -1,
    };
    let cap = cap_half >= 0 && dx <= cap_half;
    let spot = cap && hash_unit(hash2_i((tx / 2) as i32, (ty / 2) as i32, seed ^ 0x6901)) > 0.72;
    let stem = (tx == 7 || tx == 8) && ty >= 9;
    let visible = cap || stem;
    let color = if cap {
        if spot {
            if red {
                hex(0xf3ded0)
            } else {
                hex(0xd8b98b)
            }
        } else if ty >= 8 {
            palette[0]
        } else if ty <= 5 {
            palette[3]
        } else if dx + 1 >= cap_half {
            palette[1]
        } else {
            palette[2]
        }
    } else if stem {
        if tx == 7 {
            hex(0xd5c7ae)
        } else {
            hex(0xb6a58b)
        }
    } else {
        MUSHROOM_BG
    };
    plant_texel(visible, color, MUSHROOM_BG)
}

pub(super) const DEAD_BUSH_BG: Vec3 = hex(0x322a20);
pub(super) const DEAD_BUSH_PAL: [Vec3; 4] =
    [hex(0x493a29), hex(0x614b32), hex(0x80623f), hex(0xa27f54)];

pub(super) fn dead_bush_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let x = tx as i32;
    let y = ty as i32;
    let stem = (x == 7 || x == 8) && y >= 4;
    let left = (x == 6 - (10 - y) / 2 || x == 7 - (10 - y) / 2) && (5..=11).contains(&y);
    let right = (x == 9 + (11 - y) / 2 || x == 10 + (11 - y) / 2) && (5..=12).contains(&y);
    let twig_left = x == 5 - (6 - y) / 2 && (1..=6).contains(&y);
    let twig_right = x == 10 + (6 - y) / 2 && (1..=6).contains(&y);
    let visible = stem || left || right || twig_left || twig_right;
    let color = if y <= 5 && visible {
        DEAD_BUSH_PAL[3]
    } else if (x + y + (seed as i32 & 3)) % 4 == 0 {
        DEAD_BUSH_PAL[2]
    } else if (x + y) % 3 == 0 {
        DEAD_BUSH_PAL[1]
    } else {
        DEAD_BUSH_PAL[0]
    };
    plant_texel(visible, color, DEAD_BUSH_BG)
}
