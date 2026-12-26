//! A cut block keeps its parent material's grain. Openwork has independent
//! pixel masks for the frame, hinges, muntins and gaps between metal rods.
use super::*;

const GAP: Texel = Texel {
    color: Vec3::ZERO,
    alpha: 0.0,
};

pub(super) fn sample_shape(
    id: BlockId,
    face: FaceInfo,
    x: usize,
    y: usize,
    pos: (i32, i32, i32),
) -> Texel {
    let base = base_material(id);
    match shape(id) {
        Shape::Door | Shape::Trapdoor => panel(id, face, x, y, pos),
        Shape::Pane if !is_glass(id) => bars(base, x, y, face),
        Shape::Pane if face.axis == 1 => {
            // Carry the dyed border across the thin exposed rim.
            let border = texel(base, face, x, 0, pos);
            opaque(border.color)
        }
        _ => texel(base, face, x, y, pos),
    }
}

fn pigment(base: BlockId) -> u32 {
    match base {
        PLANKS => 0xb98953,
        SPRUCE_PLANKS => 0x735139,
        BIRCH_PLANKS => 0xd9c690,
        IRON_BLOCK => 0xb8bdc1,
        _ => material(base).expect("panel material").base_rgb,
    }
}

fn shade(rgb: u32, value: i32) -> Texel {
    let color = hex(rgb);
    opaque(match value.clamp(-3, 2) {
        -3 => color * 0.47,
        -2 => color * 0.67,
        -1 => color * 0.85,
        0 => color,
        1 => color.lerp(Vec3::splat(1.0), 0.12),
        _ => color.lerp(Vec3::splat(1.0), 0.29),
    })
}

fn bars(base: BlockId, x: usize, y: usize, face: FaceInfo) -> Texel {
    let level = if face.axis == 1 {
        (x % 4) as i32 - 2
    } else if x % 5 < 2 {
        if x.is_multiple_of(5) {
            2
        } else {
            -2
        }
    } else if matches!(y, 3 | 12) {
        -1
    } else if matches!(y, 2 | 11) {
        1
    } else {
        return GAP;
    };
    shade(pigment(base), level)
}

fn panel(id: BlockId, face: FaceInfo, x: usize, y: usize, pos: (i32, i32, i32)) -> Texel {
    let base = base_material(id);
    let color = pigment(base);
    let bits = state(id);
    let door = shape(id) == Shape::Door;
    let upper = bits & 8 != 0;
    let open = bits & 4 != 0;
    let along_x = (bits & 1 == 0) ^ (door && open);
    let broad_face = if !door && !open {
        1
    } else if along_x {
        2
    } else {
        0
    };
    let dx = x.min(15 - x);
    let dy = y.min(15 - y);
    let grain =
        (hash3_i(pos.0 ^ x as i32, pos.1, pos.2 ^ (y / 4) as i32, base as u32) % 3) as i32 - 1;
    if face.axis != broad_face {
        return shade(color, grain + if x.is_multiple_of(4) { -2 } else { 1 });
    }
    if (door && x <= 2 && (5..=7).contains(&y)) || (!door && dx == 3 && dy <= 1) {
        return shade(0x504945, if y.is_multiple_of(2) { 1 } else { -1 });
    }
    if door && !upper && (11..=13).contains(&x) && (2..=3).contains(&y) {
        return shade(0xcc9d51, if y == 2 { 2 } else { -1 });
    }
    let frame = if door {
        dx < 2 || (upper && y < 2) || (!upper && y >= 14)
    } else {
        dx.min(dy) < 2
    };
    if frame {
        return shade(color, if x == 0 || y == 0 { 1 } else { -1 } + grain);
    }
    let cut = match base {
        DARK_OAK_PLANKS | SPRUCE_PLANKS => false,
        BIRCH_PLANKS | PALE_OAK_PLANKS => dx > 3 && (5..=10).contains(&y) && dx != 6,
        ACACIA_PLANKS | BAMBOO_PLANKS => !x.is_multiple_of(3) && dy > 2,
        CHERRY_PLANKS | CRIMSON_PLANKS => dx.abs_diff(dy) <= 1 && (4..=6).contains(&dx),
        MANGROVE_PLANKS | WARPED_PLANKS => (4..=5).contains(&dx) && dy > 2,
        _ => (3..=6).contains(&dx) && (3..=6).contains(&dy),
    };
    if (!door || upper) && cut {
        return GAP;
    }
    let relief = match base {
        SPRUCE_PLANKS => {
            if dy == 4 {
                -3
            } else {
                (x % 3) as i32 - 1
            }
        }
        DARK_OAK_PLANKS => {
            if dx == 3 || dy == 3 {
                -2
            } else {
                0
            }
        }
        BAMBOO_PLANKS | ACACIA_PLANKS => (x % 3) as i32 - 1,
        _ => {
            if dx == 2 || dy == 2 {
                -2
            } else if dx == 3 || dy == 3 {
                1
            } else {
                0
            }
        }
    };
    shade(color, relief + grain)
}
