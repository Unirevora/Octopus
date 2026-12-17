use super::*;

pub(super) fn grass_top_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let coarse = patch_unit(seed, tx, ty, 4, 0x6a11_0001);
    let medium = patch_unit(seed, tx, ty, 2, 0x6a11_0002);
    let mut t = 0.24 + coarse * 0.40 + medium * 0.22;

    let shift = (seed & 7) as usize;
    let line = (tx + ty * 2 + shift) & 7;
    if line == 0 {
        t -= 0.08;
    } else if line == 1 {
        t += 0.05;
    }

    let col_h = hash2_i(tx as i32, 41, seed ^ 0x6a11_0003);
    let col_u = hash_unit(col_h);
    let phase = ((col_h >> 8) & 7) as usize;
    let sy = (ty + phase) & 7;
    let seg = (ty + phase) >> 3;
    let gate = hash_unit(hash2_i(tx as i32, seg as i32, seed ^ 0x6a11_0004));
    if col_u > 0.34 && gate > 0.28 && sy < 2 {
        t += if sy == 0 { 0.28 } else { 0.17 };
        if sy == 0 && hash_unit(hash2_i(seg as i32, tx as i32, seed ^ 0x6a11_0005)) > 0.58 {
            t += 0.10;
        }
    }

    let col_h2 = hash2_i(tx as i32, 73, seed ^ 0x6a11_0006);
    let col_u2 = hash_unit(col_h2);
    let phase2 = ((col_h2 >> 6) & 7) as usize;
    let sy2 = (ty + phase2) & 7;
    let seg2 = (ty + phase2) >> 3;
    let gate2 = hash_unit(hash2_i(tx as i32, seg2 as i32, seed ^ 0x6a11_0007));
    if col_u2 > 0.38 && gate2 > 0.30 && (sy2 == 4 || sy2 == 5) {
        t -= if sy2 == 4 { 0.24 } else { 0.15 };
    }

    ramp6_quantized(&GRASS_PAL, t, 5.0)
}

pub(super) fn grass_fringe_height(tx: usize, seed: u32) -> usize {
    let h = hash2_i(tx as i32, 17, seed ^ 0x6a11_0008) % 5;
    match h {
        0 | 1 => 3,
        2 | 3 => 4,
        _ => 5,
    }
}

pub(super) fn grass_side_pixel(tx: usize, ty: usize, height: usize, seed: u32) -> Vec3 {
    let fine = tile_unit(seed, tx, ty, 0x6a11_0009);
    let col = hash_unit(hash2_i(tx as i32, 9, seed ^ 0x6a11_000a));
    let near = patch_unit(seed, tx, ty, 2, 0x6a11_000b);
    let mut t = 0.28 + col * 0.25 + fine * 0.10 + (near - 0.5) * 0.10;

    if ty == 0 {
        t += 0.24;
        if col > 0.55 {
            t += 0.08;
        }
    } else if ty == 1 {
        t += 0.08;
    }

    if ty + 1 == height {
        t -= 0.24;
    } else if ty + 2 == height {
        t -= 0.09;
    }

    ramp6_quantized(&GRASS_PAL, t, 5.0)
}

pub(super) fn dirt_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let coarse = patch_unit(seed, tx, ty, 4, 0x0d17_1001);
    let medium = patch_unit(seed, tx, ty, 2, 0x0d17_1002);
    let fine = tile_unit(seed, tx, ty, 0x0d17_1003);
    let mut t = 0.24 + coarse * 0.36 + medium * 0.26 + (fine - 0.5) * 0.08;

    let stripe = (tx + ty * 2 + ((seed >> 4) & 7) as usize) & 7;
    if stripe == 0 {
        t -= 0.06;
    } else if stripe == 2 {
        t += 0.04;
    }

    let mut color = ramp6_quantized(&DIRT_PAL, t, 5.0);

    for i in 0..2 {
        let h = hash2_i(i + 3, 29, seed ^ 0x0d17_1005);
        let cx = 2 + ((h & 15) as usize % 12);
        let cy = 2 + (((h >> 4) & 15) as usize % 12);
        let dx = tx as i32 - cx as i32;
        let dy = ty as i32 - cy as i32;
        if i == 0 {
            if dx == 0 && dy == 0 {
                color = PEBBLE_PAL[3];
            } else if (dx == 1 && dy == 0) || (dx == 0 && dy == 1) {
                color = PEBBLE_PAL[2];
            } else if dx == 1 && dy == 1 {
                color = PEBBLE_PAL[1];
            }
        } else if dx == 0 && dy == 0 {
            color = PEBBLE_PAL[2];
        } else if dx == 0 && dy == 1 {
            color = PEBBLE_PAL[1];
        }
    }

    for i in 0..4 {
        let h = hash2_i(i + 17, 37, seed ^ 0x0d17_1006);
        let sx = 1 + ((h & 15) as usize % 14);
        let sy = 1 + (((h >> 4) & 15) as usize % 14);
        if tx == sx && ty == sy {
            color = DIRT_PAL[1];
        }
    }

    for i in 0..2 {
        let h = hash2_i(i + 31, 41, seed ^ 0x0d17_1007);
        let sx = 1 + ((h & 15) as usize % 14);
        let sy = 1 + (((h >> 4) & 15) as usize % 14);
        if tx == sx && ty == sy {
            color = DIRT_PAL[4];
        }
    }

    color
}

pub(super) fn stone_crack(tx: usize, ty: usize, seed: u32) -> u8 {
    let xi = tx as i32;
    let yi = ty as i32;

    let x0 = 3 + (hash2_i(1, 31, seed ^ 0x5709_e001) % 9) as i32;
    let y0 = 2 + (hash2_i(2, 31, seed ^ 0x5709_e001) % 8) as i32;
    let len = 4 + (hash2_i(3, 31, seed ^ 0x5709_e001) % 2) as i32;
    if yi >= y0 && yi < y0 + len && yi < 14 {
        let dy = yi - y0;
        let x = x0 + dy / 2;
        if xi == x {
            return 1;
        }
        if (dy == 1 && xi == x + 1) || (dy == 3 && xi == x - 1) {
            return 2;
        }
    }

    let x1 = 2 + (hash2_i(4, 31, seed ^ 0x5709_e002) % 8) as i32;
    let y1 = 9 + (hash2_i(5, 31, seed ^ 0x5709_e002) % 5) as i32;
    if yi == y1 && xi >= x1 && xi <= x1 + 2 {
        return if xi == x1 + 1 { 1 } else { 2 };
    }

    0
}

pub(super) fn stone_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let coarse = patch_unit(seed, tx, ty, 4, 0x5709_e010);
    let cloud = patch_unit(seed, tx, ty, 3, 0x5709_e011);
    let medium = patch_unit(seed, tx, ty, 2, 0x5709_e012);
    let fine = tile_unit(seed, tx, ty, 0x5709_e013);
    let mut t = 0.24 + coarse * 0.36 + cloud * 0.20 + medium * 0.20 + (fine - 0.5) * 0.08;

    let band = (tx * 2 + ty + (seed & 7) as usize) & 15;
    if band < 2 {
        t += 0.05;
    } else if band == 7 || band == 8 {
        t -= 0.05;
    }

    let mut color = ramp6_quantized(&STONE_PAL, t, 5.0);
    match stone_crack(tx, ty, seed) {
        1 => color = STONE_PAL[0],
        2 => color = STONE_PAL[1],
        _ => {}
    }
    color
}

#[derive(Clone, Copy)]
pub(super) struct VoronoiField {
    cell_x: i32,
    cell_y: i32,
    nearest: i32,
    gap: i32,
    dx: i32,
    dy: i32,
}

pub(super) const COBBLE_CENTERS: [(i32, i32); 7] =
    [(3, 2), (11, 2), (2, 8), (8, 8), (13, 8), (4, 13), (11, 13)];
pub(super) const GLOWSTONE_CENTERS: [(i32, i32); 9] = [
    (2, 2),
    (8, 2),
    (13, 2),
    (3, 8),
    (9, 7),
    (13, 8),
    (2, 13),
    (8, 13),
    (13, 13),
];
pub(super) const BEDROCK_CENTERS: [(i32, i32); 10] = [
    (2, 2),
    (8, 2),
    (13, 2),
    (4, 7),
    (10, 6),
    (14, 9),
    (1, 10),
    (7, 11),
    (4, 14),
    (11, 14),
];

#[inline]
pub(super) fn voronoi_custom<const N: usize>(
    tx: usize,
    ty: usize,
    seed: u32,
    salt: u32,
    centers: &[(i32, i32); N],
) -> VoronoiField {
    let mut best = i32::MAX;
    let mut second = i32::MAX;
    let mut best_x = 0;
    let mut best_y = 0;
    let mut best_dx = 0;
    let mut best_dy = 0;

    for (idx, &(base_x, base_y)) in centers.iter().enumerate() {
        let h = hash2_i(idx as i32 + 3, 53, seed ^ salt);
        let jx = (h & 3).min(2) as i32 - 1;
        let jy = ((h >> 2) & 3).min(2) as i32 - 1;
        let dx = base_x + jx - tx as i32;
        let dy = base_y + jy - ty as i32;
        let d = dx * dx + dy * dy;
        if d < best {
            second = best;
            best = d;
            best_x = idx as i32;
            best_y = 19;
            best_dx = dx;
            best_dy = dy;
        } else if d < second {
            second = d;
        }
    }

    VoronoiField {
        cell_x: best_x,
        cell_y: best_y,
        nearest: best,
        gap: second.saturating_sub(best),
        dx: best_dx,
        dy: best_dy,
    }
}

#[inline]
pub(super) fn voronoi_blocky<const N: usize>(
    tx: usize,
    ty: usize,
    seed: u32,
    salt: u32,
    centers: &[(i32, i32); N],
) -> VoronoiField {
    let mut best = i32::MAX;
    let mut second = i32::MAX;
    let mut best_x = 0;
    let mut best_y = 0;
    let mut best_dx = 0;
    let mut best_dy = 0;

    for (idx, &(base_x, base_y)) in centers.iter().enumerate() {
        let h = hash2_i(idx as i32 + 5, 67, seed ^ salt);
        let jx = (h & 3).min(2) as i32 - 1;
        let jy = ((h >> 2) & 3).min(2) as i32 - 1;
        let dx = base_x + jx - tx as i32;
        let dy = base_y + jy - ty as i32;
        let d = dx.abs().max(dy.abs()) * 8 + dx.abs() + dy.abs();
        if d < best {
            second = best;
            best = d;
            best_x = idx as i32;
            best_y = 29;
            best_dx = dx;
            best_dy = dy;
        } else if d < second {
            second = d;
        }
    }

    VoronoiField {
        cell_x: best_x,
        cell_y: best_y,
        nearest: best,
        gap: second.saturating_sub(best),
        dx: best_dx,
        dy: best_dy,
    }
}

pub(super) fn cobble_pixel(tx: usize, ty: usize, seed: u32) -> (Vec3, bool) {
    let field = voronoi_custom(tx, ty, seed, 0xc0bb_1e01, &COBBLE_CENTERS);
    let border = tx == 0 || ty == 0;
    let is_mortar = border || field.gap <= 4;
    let fine = tile_unit(seed, tx, ty, 0xc0bb_1e02);

    if is_mortar {
        let coarse = patch_unit(seed, tx, ty, 2, 0xc0bb_1e03);
        let t = 0.22 + fine * 0.26 + coarse * 0.14;
        return (ramp6_quantized(&COBBLE_MORTAR_PAL, t, 5.0), true);
    }

    let cell_h = hash2_i(field.cell_x, field.cell_y, seed ^ 0xc0bb_1e04);
    let cell_u = hash_unit(cell_h);
    let base = match (cell_u * 4.0) as usize {
        0 => 0.34,
        1 => 0.44,
        2 => 0.54,
        _ => 0.64,
    };
    let grain_h = hash2_i(
        (tx / 2) as i32,
        (ty / 2) as i32,
        seed ^ 0xc0bb_1e05 ^ cell_h,
    );
    let grain = hash_unit(grain_h);
    let mut t = base + (grain - 0.5) * 0.08;
    let light = field.dx + field.dy;

    if field.gap <= 8 && light < 2 {
        t -= 0.14;
    }
    if light >= 2 {
        t += 0.36;
    } else if light <= -2 {
        t -= 0.26;
    }
    if light >= 2 && field.nearest <= 3 {
        t = 0.98;
    }
    if (cell_h & 7) == 0 && field.dx == field.dy {
        t -= 0.22;
    }

    (ramp6_quantized(&COBBLE_PAL, t, 5.0), false)
}

#[inline]
pub(super) fn orient_coords(tx: usize, ty: usize, orient: u8) -> (usize, usize) {
    let (x, y) = match orient & 3 {
        0 => (tx, ty),
        1 => (ty, 15 - tx),
        2 => (15 - tx, 15 - ty),
        _ => (15 - ty, tx),
    };
    if orient >= 4 {
        (y, x)
    } else {
        (x, y)
    }
}

pub(super) fn mossy_cobble_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let (base, is_mortar) = cobble_pixel(tx, ty, seed);
    let variant = hash2_i(1, 83, seed ^ 0x3055_2000) % 3;
    let orient = (hash2_i(2, 83, seed ^ 0x3055_2001) & 7) as u8;
    let (ux, uy) = orient_coords(tx, ty, orient);
    let variant_slot = match variant {
        0 => 0u32,
        1 => 4,
        _ => 12,
    };
    let local_seed = 0x3055_2100u32.wrapping_add(variant_slot.wrapping_mul(0x0001_3d91));
    let coarse = patch_unit(local_seed, ux, uy, 4, 0x3055_1001);
    let medium = patch_unit(local_seed, ux, uy, 2, 0x3055_1002);
    let fine = tile_unit(local_seed, ux, uy, 0x3055_1003);
    let field = coarse * 0.56 + medium * 0.30 + fine * 0.14;
    let threshold = 0.55;

    if field <= threshold {
        return base;
    }

    let mut t = 0.34
        + (coarse - 0.5) * 0.30
        + (medium - 0.5) * 0.25
        + (fine - 0.5) * 0.14
        + (base.x - 0.52) * 0.70;
    if is_mortar {
        t -= 0.22;
    }
    ramp6_quantized(&MOSS_PAL, t, 5.0)
}

pub(super) fn sand_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let phase = seed_unit(seed, 0x5a4d_0001) * TAU;
    let coarse = patch_unit(seed, tx, ty, 4, 0x5a4d_0002);
    let medium = patch_unit(seed, tx, ty, 2, 0x5a4d_0003);
    let fine = tile_unit(seed, tx, ty, 0x5a4d_0004);
    let x = tx as f32;
    let y = ty as f32;
    let wave = (x * 0.50 + y * 0.24 + phase + (y * 0.45 + phase * 0.60).sin() * 0.75).sin();
    let crest = smoothstep(0.15, 0.90, wave);
    let trough = smoothstep(-0.15, -0.90, wave);
    let t =
        0.46 + coarse * 0.16 + medium * 0.12 + crest * 0.12 - trough * 0.06 + (fine - 0.5) * 0.04;
    let mut color = ramp6_quantized(&SAND_PAL, t, 5.0);

    for i in 0..10 {
        let h = hash2_i(i + 3, 59, seed ^ 0x5a4d_0005);
        let sx = (h & 15) as usize;
        let sy = ((h >> 4) & 15) as usize;
        if tx == sx && ty == sy {
            color = if i & 1 == 0 { SAND_PAL[5] } else { SAND_PAL[1] };
        }
    }
    color
}

pub(super) fn snow_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let phase = seed_unit(seed, 0x5a0f_0001) * TAU;
    let coarse = patch_unit(seed, tx, ty, 4, 0x5a0f_0002);
    let medium = patch_unit(seed, tx, ty, 2, 0x5a0f_0003);
    let fine = tile_unit(seed, tx, ty, 0x5a0f_0004);
    let slope = 0.08 - (tx + ty) as f32 * 0.006;
    let wave = (tx as f32 * 0.28 + ty as f32 * 0.14 + phase).sin();
    let shadow = smoothstep(0.34, 0.12, coarse) * smoothstep(0.58, 0.30, medium);
    let t = 0.55 + coarse * 0.28 + medium * 0.14 + slope * 0.55 + wave * 0.03 + (fine - 0.5) * 0.03
        - shadow * 0.20;
    let mut color = ramp6_quantized(&SNOW_PAL, t, 5.0);

    for i in 0..2 {
        let h = hash2_i(i + 7, 71, seed ^ 0x5a0f_0005);
        let sx = 1 + ((h & 15) as usize % 14);
        let sy = 1 + (((h >> 4) & 15) as usize % 14);
        if tx == sx && ty == sy {
            color = SNOW_SHADOW_DOT;
        }
    }
    for i in 0..3 {
        let h = hash2_i(i + 19, 73, seed ^ 0x5a0f_0006);
        let sx = 1 + ((h & 15) as usize % 14);
        let sy = 1 + (((h >> 4) & 15) as usize % 14);
        if tx == sx && ty == sy {
            color = SNOW_WHITE;
        }
    }
    color
}

pub(super) const BARK_COLUMNS: [usize; 16] = [2, 4, 3, 1, 2, 5, 3, 2, 0, 3, 4, 2, 1, 4, 3, 1];

pub(super) fn log_side_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let base_idx = BARK_COLUMNS[tx];
    let stripe_h = hash2_i((tx / 2) as i32, 7, seed ^ 0x1066_1001);
    let stripe_shift = (hash_unit(stripe_h) - 0.5) * 0.14;
    let col_off = ((hash2_i(tx as i32, 11, seed ^ 0x1066_1002) >> 8) & 7) as usize;
    let seg = (ty + col_off) / 8;
    let seg_u = hash_unit(hash2_i(tx as i32, seg as i32, seed ^ 0x1066_1003));
    let fine = tile_unit(seed, tx, ty, 0x1066_1004);
    let mut t = base_idx as f32 / 5.0 * 0.74
        + 0.08
        + stripe_shift
        + (seg_u - 0.5) * 0.18
        + (fine - 0.5) * 0.05;

    for i in 0..2 {
        let h = hash2_i(i + 5, 47, seed ^ 0x1066_1005);
        let nx = 2 + ((h & 15) as usize % 11);
        let ny = 2 + (((h >> 4) & 15) as usize % 12);
        let len = 2 + (((h >> 8) & 1) as usize);
        if ty == ny && tx >= nx && tx < nx + len {
            t -= 0.22;
        }
    }

    let mut color = ramp6_quantized(&BARK_PAL, t, 5.0);

    if seed_unit(seed, 0x1066_1006) < 0.58 {
        let kx = 4 + (hash2_i(1, 37, seed ^ 0x1066_1007) % 8) as i32;
        let ky = 4 + (hash2_i(2, 37, seed ^ 0x1066_1007) % 8) as i32;
        let dx = tx as i32 - kx;
        let dy = ty as i32 - ky;
        let q = dx * dx * 2 + dy * dy;
        if q == 0 {
            color = BARK_PAL[0];
        } else if q <= 2 {
            color = if (dx + dy) & 1 == 0 {
                BARK_PAL[4]
            } else {
                BARK_PAL[3]
            };
        } else if q <= 4 {
            color = BARK_PAL[1];
        }
    }

    color
}

pub(super) fn log_cross_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let fine = tile_unit(seed, tx, ty, 0x1066_2001);
    let medium = patch_unit(seed, tx, ty, 2, 0x1066_2002);
    let coarse = patch_unit(seed, tx, ty, 4, 0x1066_2003);
    let edge = tx.min(ty).min(15 - tx).min(15 - ty);
    let corner_cut = edge == 2 && ((tx == 2 || tx == 13) && (ty == 2 || ty == 13));

    if edge <= 1 || corner_cut {
        let mut bt = 0.18 + (fine - 0.5) * 0.30 + (medium - 0.5) * 0.24;
        if edge == 0 {
            bt -= 0.08;
        }
        return ramp6_quantized(&BARK_PAL, bt, 5.0);
    }

    let cx2 = tx as i32 * 2 - 15;
    let cy2 = ty as i32 * 2 - 15;
    let sq = cx2.abs().max(cy2.abs());
    let wobble = (medium - 0.5) * 1.4 + (coarse - 0.5) * 0.8;
    let ring = if sq <= 1 {
        0
    } else {
        (((sq as f32 + wobble) * 0.5).floor() as i32).clamp(0, 5)
    };
    let ring_t = match ring {
        0 => 0.64,
        1 => 0.42,
        2 => 0.02,
        3 => 0.82,
        4 => 0.30,
        _ => 0.0,
    };
    let t = ring_t + (fine - 0.5) * 0.10 - (cx2 + cy2) as f32 * 0.0025;
    ramp6_quantized(&WOOD_PAL, t, 5.0)
}

pub(super) const LEAF_SHAPES: [[u16; 3]; 4] = [
    [0b0110, 0b1111, 0b0110],
    [0b0110, 0b1111, 0b1110],
    [0b1111, 0b0111, 0b0110],
    [0b0110, 0b1111, 0b1111],
];

#[inline]
pub(super) fn leaf_hole(tx: usize, ty: usize, seed: u32) -> bool {
    let qx = tx / 8;
    let qy = ty / 8;
    let lx = tx & 7;
    let ly = ty & 7;
    let h = hash2_i(qx as i32, qy as i32, seed ^ 0x51ed_270b);
    let shape = (h & 3) as usize;
    let ox = (((h >> 8) & 7) as usize) % 5;
    let oy = (((h >> 11) & 7) as usize) % 5;
    if lx < ox || lx >= ox + 4 || ly < oy || ly >= oy + 3 {
        return false;
    }
    let col = lx - ox;
    let row = ly - oy;
    ((LEAF_SHAPES[shape][row] >> col) & 1) != 0
}

pub(super) fn leaf_pixel(pine: bool, tx: usize, ty: usize, seed: u32) -> Texel {
    let hole = leaf_hole(tx, ty, seed);
    let fine_salt = if pine { 0x1eaf_2001 } else { 0x1eaf_1001 };
    let fine = tile_unit(seed, tx, ty, fine_salt);
    if hole {
        let palette = if pine {
            &PINE_HOLE_PAL
        } else {
            &BROADLEAF_HOLE_PAL
        };
        let t = ((fine * 3.0).round() / 3.0).clamp(0.0, 1.0);
        return Texel {
            color: ramp4(palette, t),
            alpha: 0.0,
        };
    }

    let palette = if pine { &PINE_PAL } else { &BROADLEAF_PAL };
    let coarse_salt = if pine { 0x1eaf_2002 } else { 0x1eaf_1002 };
    let cell_salt = if pine { 0x1eaf_2003 } else { 0x1eaf_1003 };
    let coarse = patch_unit(seed, tx, ty, 4, coarse_salt);
    let cell_h = hash2_i((tx / 2) as i32, (ty / 2) as i32, seed ^ cell_salt);
    let cell = hash_unit(cell_h);
    let lx = tx & 1;
    let ly = ty & 1;
    let mut t = 0.20 + coarse * 0.32 + cell * 0.28 + (fine - 0.5) * 0.06;

    if pine {
        let mode = (cell_h >> 8) & 3;
        let lit = match mode {
            0 => lx == 0,
            1 => lx == 1,
            2 => (lx == 0 && ly == 0) || (lx == 1 && ly == 1),
            _ => (lx == 1 && ly == 0) || (lx == 0 && ly == 1),
        };
        if lit {
            t += 0.11;
        } else {
            t -= 0.05;
        }
    } else {
        let swap = ((cell_h >> 8) & 1) != 0;
        let pair = if swap {
            (lx == 1 && ly == 0) || (lx == 0 && ly == 1)
        } else {
            (lx == 0 && ly == 0) || (lx == 1 && ly == 1)
        };
        if pair {
            t += 0.12;
        } else {
            t -= 0.04;
        }
        if cell > 0.84 && lx == 0 && ly == 0 {
            t += 0.10;
        }
    }

    if ty > 0 && leaf_hole(tx, ty - 1, seed) {
        t += 0.08;
    }
    if tx > 0 && leaf_hole(tx - 1, ty, seed) {
        t += 0.08;
    }
    if ty < 15 && leaf_hole(tx, ty + 1, seed) {
        t -= 0.11;
    }
    if tx < 15 && leaf_hole(tx + 1, ty, seed) {
        t -= 0.11;
    }
    if tx == 0 || ty == 0 || tx == 15 || ty == 15 {
        t -= 0.03;
    }

    opaque(ramp6_quantized(palette, t, 5.0))
}

pub(super) fn planks_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let band = ty / 4;
    let ly = ty % 4;
    let phase = ((seed_unit(seed, 0x91a0_1001) * 12.0) as usize) % 12;
    let joint = 2 + (phase + band * 3) % 12;
    let fine = tile_unit(seed, tx, ty, 0x91a0_1002);

    if ly == 3 || tx == joint {
        let seg = (tx / 3) as i32;
        let seg_h = hash2_i(band as i32, seg, seed ^ 0x91a0_1003);
        let mt = 0.32 + (hash_unit(seg_h) - 0.5) * 0.22 + (fine - 0.5) * 0.24;
        return ramp6_quantized(&PLANK_SEAM_PAL, mt, 5.0);
    }

    let bh = hash2_i(band as i32, 47, seed ^ 0x91a0_1004);
    let band_tone = (hash_unit(bh) - 0.5) * 0.26;
    let row_h = hash2_i(band as i32, ly as i32 + 7, seed ^ 0x91a0_1005);
    let row_tone = (hash_unit(row_h) - 0.5) * 0.10;
    let dash_h = hash2_i((tx / 4) as i32, (band * 4 + ly) as i32, seed ^ 0x91a0_1006);
    let dash = hash_unit(dash_h);
    let streak = hash_unit(hash2_i(
        (tx / 6) as i32,
        (band * 4 + ly) as i32,
        seed ^ 0x91a0_1008,
    ));
    let wave_phase = hash_unit(hash2_i(band as i32, 53, seed ^ 0x91a0_1007)) * TAU;
    let wave = (tx as f32 * 0.38 + ly as f32 * 0.90 + wave_phase).sin() * 0.5 + 0.5;
    let mut t = 0.47
        + band_tone
        + row_tone
        + (dash - 0.50) * 0.10
        + (streak - 0.50) * 0.06
        + (wave - 0.5) * 0.12
        + (fine - 0.5) * 0.02;

    if ly == 0 {
        t += 0.12;
    } else if ly == 2 {
        t -= 0.07;
    }
    if tx == joint + 1 {
        t -= 0.06;
    } else if tx + 1 == joint && ly == 0 {
        t += 0.04;
    }
    if dash > 0.90 && ly == 1 {
        t -= 0.08;
    } else if dash < 0.10 && ly == 0 {
        t += 0.05;
    }

    ramp6_quantized(&PLANKS_PAL, t, 5.0)
}

pub(super) fn brick_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let course = ty / 4;
    let ly = ty % 4;
    let row_mortar = ly == 3;

    let (seg, left, right, v_seam) = if (course & 1) == 0 {
        if tx == 0 {
            (0usize, 1usize, 7usize, true)
        } else if tx < 8 {
            (0, 1, 7, false)
        } else if tx == 8 {
            (1, 9, 15, true)
        } else {
            (1, 9, 15, false)
        }
    } else if tx == 0 {
        (0, 1, 3, true)
    } else if tx < 4 {
        (0, 1, 3, false)
    } else if tx == 4 {
        (1, 5, 11, true)
    } else if tx < 12 {
        (1, 5, 11, false)
    } else if tx == 12 {
        (2, 13, 15, true)
    } else {
        (2, 13, 15, false)
    };

    let fine = tile_unit(seed, tx, ty, 0xb21c_1001);
    if row_mortar || v_seam {
        let coarse = patch_unit(seed, tx, ty, 4, 0xb21c_1002);
        let mt = 0.40 + (fine - 0.5) * 0.30 + (coarse - 0.5) * 0.18;
        return ramp6_quantized(&BRICK_MORTAR_PAL, mt, 5.0);
    }

    let bh = hash2_i(seg as i32, course as i32, seed ^ 0xb21c_1003);
    let bu = hash_unit(bh);
    let coarse = patch_unit(seed, tx, ty, 4, 0xb21c_1004);
    let medium = patch_unit(seed, tx, ty, 2, 0xb21c_1005);
    let mut t =
        0.28 + bu * 0.24 + (coarse - 0.5) * 0.10 + (medium - 0.5) * 0.08 + (fine - 0.5) * 0.04;

    if ly == 0 {
        t += 0.16;
    } else if ly == 2 {
        t -= 0.14;
    }
    if tx == left {
        t += 0.08;
    } else if tx == right {
        t -= 0.08;
    }
    if ly == 0 && tx == left {
        t += 0.08;
    }

    ramp6_quantized(&BRICK_PAL, t, 5.0)
}

pub(super) fn stone_bricks_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let course = ty / 8;
    let ly = ty % 8;
    let row_mortar = ly == 0;
    let (seg, left, right, v_seam) = if course == 0 {
        if tx == 0 {
            (0usize, 1usize, 7usize, true)
        } else if tx < 8 {
            (0, 1, 7, false)
        } else if tx == 8 {
            (1, 9, 15, true)
        } else {
            (1, 9, 15, false)
        }
    } else if tx == 0 {
        (0, 1, 3, true)
    } else if tx < 4 {
        (0, 1, 3, false)
    } else if tx == 4 {
        (1, 5, 11, true)
    } else if tx < 12 {
        (1, 5, 11, false)
    } else if tx == 12 {
        (2, 13, 15, true)
    } else {
        (2, 13, 15, false)
    };

    let fine = tile_unit(seed, tx, ty, 0x5b1c_1001);
    if row_mortar || v_seam {
        let coarse = patch_unit(seed, tx, ty, 4, 0x5b1c_1002);
        let mt = 0.42 + (fine - 0.5) * 0.30 + (coarse - 0.5) * 0.16;
        return ramp6_quantized(&STONE_BRICK_MORTAR_PAL, mt, 5.0);
    }

    let bh = hash2_i(seg as i32, course as i32, seed ^ 0x5b1c_1003);
    let bu = hash_unit(bh);
    let coarse = patch_unit(seed, tx, ty, 4, 0x5b1c_1004);
    let medium = patch_unit(seed, tx, ty, 2, 0x5b1c_1005);
    let mut t = 0.38
        + (bu - 0.5) * 0.18
        + (coarse - 0.5) * 0.16
        + (medium - 0.5) * 0.12
        + (fine - 0.5) * 0.03;

    let streak = (tx as i32 + ly as i32 * 2 + (bh & 7) as i32) & 7;
    if streak == 0 {
        t -= 0.06;
    } else if streak == 1 {
        t += 0.04;
    }
    if ly == 1 {
        t += 0.20;
    }
    if ly == 7 {
        t -= 0.18;
    }
    if tx == left {
        t += 0.10;
    }
    if tx == right {
        t -= 0.10;
    }
    if ly == 1 && tx == left {
        t += 0.10;
    }
    if ly == 7 && tx == right {
        t -= 0.06;
    }

    ramp6_quantized(&STONE_BRICK_PAL, t, 5.0)
}

pub(super) fn glass_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let fine = tile_unit(seed, tx, ty, 0x6105_5001);
    let border = tx == 0 || tx == 15 || ty == 0 || ty == 15;

    if border {
        let top_left = tx == 0 || ty == 0;
        let ft = 0.58 + if top_left { 0.18 } else { -0.10 } + (fine - 0.5) * 0.22;
        let alpha = (0.55 + (fine - 0.5) * 0.04).clamp(0.45, 0.65);
        return Texel {
            color: ramp6_quantized(&GLASS_FRAME_PAL, ft, 5.0),
            alpha,
        };
    }

    let sum = tx + ty;
    let seg1 = sum == 14 && (8..=10).contains(&tx);
    let seg2 = sum == 14 && (5..=6).contains(&tx);
    let seg3 = sum == 19 && (7..=9).contains(&tx);
    if seg1 || seg2 {
        return Texel {
            color: ramp4_quantized(&GLASS_GLINT_PAL, 0.72 + fine * 0.26, 3.0),
            alpha: 0.61 + (fine - 0.5) * 0.05,
        };
    }
    if seg3 {
        return Texel {
            color: ramp4_quantized(&GLASS_GLINT_PAL, 0.42 + fine * 0.25, 3.0),
            alpha: 0.53 + (fine - 0.5) * 0.04,
        };
    }

    let body_h = hash_unit(hash2_i(
        (tx / 4) as i32,
        (ty / 4) as i32,
        seed ^ 0x6105_5002,
    ));
    let shift = ((seed >> 6) & 7) as usize;
    let mut bt = 0.40 + (body_h - 0.5) * 0.22 + (fine - 0.5) * 0.08;
    let sheen = (tx + ty * 2 + shift) & 15;
    if sheen < 2 {
        bt += 0.20;
    } else if sheen == 9 {
        bt -= 0.10;
    }
    let alpha = (0.065 + fine * 0.025 + (body_h - 0.5) * 0.008).clamp(0.05, 0.10);

    Texel {
        color: ramp4_quantized(&GLASS_BODY_PAL, bt, 3.0),
        alpha,
    }
}

pub(super) fn stained_glass_pixel(
    tx: usize,
    ty: usize,
    seed: u32,
    palette: &StainedGlassPalette,
) -> Texel {
    let fine = tile_unit(seed, tx, ty, 0x6105_5001);
    let border = tx == 0 || tx == 15 || ty == 0 || ty == 15;

    if border {
        let top_left = tx == 0 || ty == 0;
        let ft = 0.50 + if top_left { 0.16 } else { -0.10 } + (fine - 0.5) * 0.22;
        let alpha = (0.62 + (fine - 0.5) * 0.06).clamp(0.54, 0.70);
        return Texel {
            color: ramp6_quantized(&palette.frame, ft, 5.0),
            alpha,
        };
    }

    let sum = tx + ty;
    let seg1 = sum == 14 && (8..=10).contains(&tx);
    let seg2 = sum == 14 && (5..=6).contains(&tx);
    let seg3 = sum == 19 && (7..=9).contains(&tx);
    if seg1 || seg2 {
        return Texel {
            color: ramp4_quantized(&palette.glint, 0.66 + fine * 0.30, 3.0),
            alpha: 0.72 + (fine - 0.5) * 0.05,
        };
    }
    if seg3 {
        return Texel {
            color: ramp4_quantized(&palette.glint, 0.34 + fine * 0.28, 3.0),
            alpha: 0.65 + (fine - 0.5) * 0.04,
        };
    }

    let body_h = hash_unit(hash2_i(
        (tx / 4) as i32,
        (ty / 4) as i32,
        seed ^ 0x6105_5002,
    ));
    let shift = ((seed >> 6) & 7) as usize;
    let mut bt = 0.38 + (body_h - 0.5) * 0.30 + (fine - 0.5) * 0.12;
    let sheen = (tx + ty * 2 + shift) & 15;
    if sheen < 2 {
        bt += 0.20;
    } else if sheen == 9 {
        bt -= 0.10;
    }
    let alpha = (0.26 + fine * 0.06 + (body_h - 0.5) * 0.02).clamp(0.22, 0.34);

    Texel {
        color: ramp4_quantized(&palette.body, bt, 3.0),
        alpha,
    }
}

pub(super) fn ice_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let fine = tile_unit(seed, tx, ty, 0x1ce0_0001);
    let border = tx == 0 || tx == 15 || ty == 0 || ty == 15;
    if border {
        let corner = (tx == 0 || tx == 15) && (ty == 0 || ty == 15);
        let top_left = tx == 0 || ty == 0;
        let bt = if corner {
            0.06 + fine * 0.08
        } else if top_left {
            0.20 + fine * 0.10
        } else {
            0.04 + fine * 0.08
        };
        return Texel {
            color: ramp6_quantized(&ICE_PAL, bt, 5.0),
            alpha: 0.60 + fine * 0.025,
        };
    }

    let coarse = patch_unit(seed, tx, ty, 4, 0x1ce0_0002);
    let medium = patch_unit(seed, tx, ty, 2, 0x1ce0_0003);
    let dx = tx as f32 - 7.5;
    let dy = ty as f32 - 7.5;
    let r = (dx * dx + dy * dy).sqrt();
    let sheen = smoothstep(11.0, 2.0, (tx + ty) as f32);
    let mut t =
        0.58 + (coarse - 0.5) * 0.26 + (medium - 0.5) * 0.20 + (fine - 0.5) * 0.06 + sheen * 0.10
            - (r / 10.0) * 0.08;
    if tx == 1 || ty == 1 {
        t += 0.06;
    } else if tx == 14 || ty == 14 {
        t -= 0.06;
    }

    let mut color = ramp6_quantized(&ICE_PAL, t, 5.0);
    let mut alpha = 0.655 + (coarse - 0.5) * 0.03 + (fine - 0.5) * 0.015;

    let d1 = 14 + (hash2_i(1, 71, seed ^ 0x1ce0_0004) % 3) as i32;
    let start = 2 + (hash2_i(2, 71, seed ^ 0x1ce0_0004) % 2) as i32;
    let end = 12 + (hash2_i(3, 71, seed ^ 0x1ce0_0004) % 2) as i32;
    let d2 = -2 + (hash2_i(4, 71, seed ^ 0x1ce0_0005) % 5) as i32;
    let xi = tx as i32;
    let yi = ty as i32;
    let sum = xi + yi;
    let diff = xi - yi;

    let on_main = sum == d1 && xi >= start && xi <= end;
    let on_branch = diff == d2 && (7..=10).contains(&xi) && (4..=10).contains(&yi);
    let on_soft = sum == d1 - 1 && xi > start + 1 && xi <= start + 5;
    let on_edge = sum == d1 + 1 && xi > start && xi < end && (xi & 1) == 0;

    if on_main || on_branch {
        color = ICE_CRACK;
        alpha = 0.71 + fine * 0.01;
    } else if on_soft {
        color = ICE_CRACK_SOFT;
        alpha = 0.695 + fine * 0.01;
    } else if on_edge {
        color = ICE_PAL[5];
        alpha = 0.69 + fine * 0.01;
    }

    Texel {
        color,
        alpha: alpha.clamp(0.58, 0.72),
    }
}

pub(super) fn water_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let phase = seed_unit(seed, 0x3a7e_0001) * TAU;
    let coarse = patch_unit(seed, tx, ty, 4, 0x3a7e_0002);
    let medium = patch_unit(seed, tx, ty, 2, 0x3a7e_0003);
    let x = tx as f32;
    let y = ty as f32;
    let wave_a = (x * 0.56 + y * 0.25 + phase + (y * 0.46 + phase * 0.6).sin() * 0.8).sin();
    let wave_b = (x * 0.22 - y * 0.66 + phase * 0.5 + 1.1).sin();
    let crest = smoothstep(0.18, 0.90, wave_a);
    let trough = smoothstep(-0.15, -0.90, wave_a);
    let mut t = 0.34 + wave_a * 0.22 + wave_b * 0.06 + crest * 0.22 - trough * 0.10
        + (coarse - 0.5) * 0.10
        + (medium - 0.5) * 0.08;
    let ripple = hash_unit(hash2_i(
        (tx / 2) as i32,
        (ty / 4) as i32,
        seed ^ 0x3a7e_0005,
    ));
    if crest > 0.60 && ripple > 0.42 {
        t += 0.18;
    } else if trough > 0.70 {
        t -= 0.06;
    }
    Texel {
        color: ramp6_quantized(&WATER_PAL, t, 5.0),
        alpha: 0.85,
    }
}

pub(super) fn glowstone_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let field = voronoi_custom(tx, ty, seed, 0x6105_1001, &GLOWSTONE_CENTERS);
    let fine = tile_unit(seed, tx, ty, 0x6105_1002);
    let medium = patch_unit(seed, tx, ty, 2, 0x6105_1003);

    if field.gap <= 3 {
        let t = 0.08 + fine * 0.20 + medium * 0.12;
        return ramp6_quantized(&GLOWSTONE_PAL, t, 5.0);
    }

    let cell_h = hash2_i(field.cell_x, field.cell_y, seed ^ 0x6105_1004);
    let bias = (hash_unit(cell_h) - 0.5) * 0.26;
    let radial = (1.0 - field.nearest as f32 / 10.5).clamp(0.0, 1.0);
    let glow = smoothstep(0.04, 0.76, radial);
    let dir = (field.dx + field.dy) as f32 * 0.025;
    let mut t = 0.32 + glow * 0.58 + bias + dir + (fine - 0.5) * 0.10 + (medium - 0.5) * 0.05;
    if field.gap <= 8 {
        t -= 0.13;
    }
    if field.nearest <= 1 && fine > 0.35 {
        t = 1.0;
    }
    ramp6_quantized(&GLOWSTONE_PAL, t, 5.0)
}

pub(super) fn sea_lantern_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let fine = tile_unit(seed, tx, ty, 0x5ea1_0001);
    let medium = patch_unit(seed, tx, ty, 2, 0x5ea1_0002);
    let border = tx == 0 || tx == 15 || ty == 0 || ty == 15;

    if border {
        let corner = (tx == 0 || tx == 15) && (ty == 0 || ty == 15);
        let light_edge = tx == 0 || ty == 0;
        let mut t = 0.34 + (fine - 0.5) * 0.28 + (medium - 0.5) * 0.12;
        if light_edge {
            t += 0.16;
        } else {
            t -= 0.10;
        }
        if corner {
            t += 0.06;
        }
        return ramp6_quantized(&SEA_FRAME_PAL, t, 5.0);
    }

    let gx = tx == 5 || tx == 10;
    let gy = ty == 5 || ty == 10;
    if gx || gy {
        let mut t = 0.30 + (fine - 0.5) * 0.18 + (medium - 0.5) * 0.10;
        if gx && gy {
            t -= 0.14;
        }
        return ramp6_quantized(&SEA_GLOW_PAL, t, 5.0);
    }

    let cell_x = if tx < 5 {
        0usize
    } else if tx < 10 {
        1
    } else {
        2
    };
    let cell_y = if ty < 5 {
        0usize
    } else if ty < 10 {
        1
    } else {
        2
    };
    let lx = match cell_x {
        0 => tx - 1,
        1 => tx - 6,
        _ => tx - 11,
    };
    let ly = match cell_y {
        0 => ty - 1,
        1 => ty - 6,
        _ => ty - 11,
    };
    let kind = match (cell_x, cell_y) {
        (1, 1) => 0usize,
        (0, 1) | (1, 0) | (2, 1) | (1, 2) => 1,
        _ => 2,
    };
    let base = match kind {
        0 => 0.82,
        1 => 0.58,
        _ => 0.34,
    };
    let bevel = if lx == 0 || ly == 0 {
        0.08
    } else if lx == 3 || ly == 3 {
        -0.08
    } else {
        0.0
    };
    let core_boost = if (1..=2).contains(&lx) && (1..=2).contains(&ly) {
        0.06
    } else {
        0.0
    };
    let cell_h = hash2_i(cell_x as i32 + 1, cell_y as i32 + 1, seed ^ 0x5ea1_0003);
    let cell_var = (hash_unit(cell_h) - 0.5) * 0.10;
    let t = base + bevel + core_boost + cell_var + (fine - 0.5) * 0.06;
    let mut color = ramp6_quantized(&SEA_GLOW_PAL, t, 5.0);
    if kind == 0 && lx == 0 && ly == 0 {
        color = SEA_HIGHLIGHT;
    }
    color
}

pub(super) fn obsidian_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let coarse = patch_unit(seed, tx, ty, 4, 0x0b51_0010);
    let medium = patch_unit(seed, tx, ty, 2, 0x0b51_0011);
    let fine = tile_unit(seed, tx, ty, 0x0b51_0012);
    let cell_h = hash2_i((tx / 4) as i32, (ty / 4) as i32, seed ^ 0x0b51_0013);
    let cell_u = hash_unit(cell_h);
    let mut t = 0.31 + (coarse - 0.5) * 0.26 + (medium - 0.5) * 0.24 + (fine - 0.5) * 0.05;

    let lx = tx & 3;
    let ly = ty & 3;
    if cell_u > 0.60 {
        if lx + ly == 1 {
            t += 0.28 + (cell_u - 0.60) * 0.50;
        } else if lx + ly == 2 && cell_u > 0.78 {
            t += 0.18;
        }
    } else if cell_u < 0.20 && lx + ly >= 5 {
        t -= 0.14;
    }

    let mut color = ramp6_quantized(&OBSIDIAN_PAL, t, 5.0);

    let shift = (hash2_i(7, 61, seed ^ 0x0b51_0014) % 3) as i32;
    let c1 = 12 + shift;
    let start = 2 + (hash2_i(8, 61, seed ^ 0x0b51_0014) % 5) as i32;
    let xi = tx as i32;
    let s = xi + ty as i32;
    let on_streak_a = s == c1 && xi >= start && xi < start + 4;
    let on_streak_b = s == c1 + 5 && (9..12).contains(&xi);
    if on_streak_a || on_streak_b {
        color = OBSIDIAN_PAL[5];
    } else if (s == c1 + 1 && xi > start && xi < start + 3)
        || (s == c1 + 4 && (9..11).contains(&xi))
    {
        color = OBSIDIAN_PAL[4];
    }
    color
}

pub(super) fn bedrock_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let field = voronoi_blocky(tx, ty, seed, 0xbed0_0001, &BEDROCK_CENTERS);
    let fine = tile_unit(seed, tx, ty, 0xbed0_0002);
    let coarse = patch_unit(seed, tx, ty, 2, 0xbed0_0003);

    if field.gap <= 7 {
        let t = 0.02 + fine * 0.12 + coarse * 0.05;
        return ramp6_quantized(&BEDROCK_PAL, t, 5.0);
    }

    let cell_h = hash2_i(field.cell_x, field.cell_y, seed ^ 0xbed0_0004);
    let cell_u = hash_unit(cell_h);
    let base = match (cell_u * 4.0) as usize {
        0 => 0.18,
        1 => 0.38,
        2 => 0.56,
        _ => 0.74,
    };
    let sub_h = hash2_i(
        ((tx / 2) as i32) + 31 * field.cell_x,
        ((ty / 2) as i32) + 17 * field.cell_y,
        seed ^ 0xbed0_0005,
    );
    let sub = (hash_unit(sub_h) - 0.5) * 0.16;
    let mut t = base + sub + (fine - 0.5) * 0.04;
    let light = field.dx + field.dy;
    if field.gap <= 16 && light >= 2 {
        t += 0.22;
    } else if field.gap <= 16 && light <= -2 {
        t -= 0.14;
    }
    if (cell_h & 3) == 0 && (field.dx == field.dy || field.dx + field.dy == 0) {
        t = 0.04;
    }

    ramp6_quantized(&BEDROCK_PAL, t, 5.0)
}

pub(super) fn cactus_side_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let rib = tx / 4;
    let col = tx & 3;
    let phase = ((hash2_i(rib as i32, 19, seed ^ 0xca0c_1001) >> 4) % 3) as usize;
    let ry = (ty + phase) % 3;
    let row_band = (ty + phase) / 3;
    let tone_band = (ty + phase) / 6;
    let fine = tile_unit(seed, tx, ty, 0xca0c_1002);
    let seg_u = hash_unit(hash2_i(rib as i32, tone_band as i32, seed ^ 0xca0c_1003));
    let col_u = hash_unit(hash2_i(tx as i32, 7, seed ^ 0xca0c_1004));
    let base = match col {
        0 => 0.10,
        1 => 0.62,
        2 => 0.84,
        _ => 0.46,
    };
    let t = base + (col_u - 0.5) * 0.12 + (seg_u - 0.5) * 0.16 + (fine - 0.5) * 0.06;
    let mut color = ramp6_quantized(&CACTUS_PAL, t, 5.0);

    let spine_h = hash2_i(rib as i32, row_band as i32, seed ^ 0xca0c_1005);
    if ry == 0 && hash_unit(spine_h) > 0.20 {
        let slot = 1 + ((spine_h >> 8) & 1) as usize;
        if col == slot {
            color = if ((spine_h >> 10) & 3) == 0 {
                CACTUS_SPINE_BRIGHT
            } else {
                CACTUS_SPINE
            };
        } else if col == slot + 1 {
            color = CACTUS_SPINE_BASE;
        }
    }

    color
}

pub(super) const CACTUS_TOP_SPINES: [(usize, usize); 8] = [
    (12, 8),
    (10, 10),
    (8, 12),
    (5, 10),
    (3, 8),
    (5, 5),
    (8, 3),
    (10, 5),
];

pub(super) fn cactus_top_pixel(tx: usize, ty: usize, seed: u32) -> Vec3 {
    let dx = tx as f32 - 7.5;
    let dy = ty as f32 - 7.5;
    let r = (dx * dx + dy * dy).sqrt();
    let angle = dy.atan2(dx);
    let fine = tile_unit(seed, tx, ty, 0xca0c_2001);
    let medium = patch_unit(seed, tx, ty, 2, 0xca0c_2002);
    let wave = (angle * 8.0).cos();
    let groove = 0.5 - 0.5 * wave;
    let star_r = r - wave.max(0.0) * 0.9 + (fine - 0.5) * 0.08;
    let mut t = 0.80 - star_r * 0.078 - groove * 0.17 + (medium - 0.5) * 0.08;
    let scallop = r + groove * 0.75;
    if scallop > 6.85 {
        t = 0.10 + (scallop - 6.85) * 0.04 + (fine - 0.5) * 0.08;
    }
    let center_mask = smoothstep(2.3, 0.2, r);

    let mut color = ramp6_quantized(&CACTUS_PAL, t, 5.0);
    color = mix_color(color, CACTUS_CENTER, center_mask * 0.55);

    for (idx, &(sx, sy)) in CACTUS_TOP_SPINES.iter().enumerate() {
        if tx == sx && ty == sy && scallop <= 6.85 {
            color = if idx & 1 == 0 {
                CACTUS_SPINE
            } else {
                CACTUS_SPINE_BRIGHT
            };
        }
    }
    color
}
