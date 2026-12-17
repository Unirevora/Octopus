use super::*;

pub(super) fn podzol_pixel(
    face: FaceInfo,
    tx: usize,
    ty: usize,
    seed: u32,
    bx: i32,
    by: i32,
    bz: i32,
) -> Texel {
    if face.axis == 1 {
        if face.neg {
            return opaque(remap4_range(
                dirt_pixel(tx, ty, block_seed(DIRT, face, bx, by, bz)),
                &PODZOL_DIRT_PAL,
                0.22,
                0.62,
            ));
        }
        return opaque(remap4_range(
            grass_top_pixel(tx, ty, seed),
            &PODZOL_PAL,
            0.22,
            0.76,
        ));
    }
    let height = grass_fringe_height(tx, seed);
    if ty < height {
        opaque(remap4_range(
            grass_side_pixel(tx, ty, height, seed),
            &PODZOL_PAL,
            0.22,
            0.76,
        ))
    } else {
        opaque(remap4_range(
            dirt_pixel(tx, ty, block_seed(DIRT, face, bx, by, bz)),
            &PODZOL_DIRT_PAL,
            0.22,
            0.62,
        ))
    }
}

pub(super) fn ore_pixel(tx: usize, ty: usize, seed: u32, palette: &[Vec3; 4], salt: u32) -> Vec3 {
    let gx = (tx / 4) as i32;
    let gy = (ty / 4) as i32;
    let h = hash2_i(gx, gy, seed ^ salt);
    let lx = tx & 3;
    let ly = ty & 3;
    let ore = match (h >> 8) & 3 {
        0 => (lx == 1 || lx == 2) && (ly == 1 || ly == 2),
        1 => (1..=2).contains(&lx) && (1..=2).contains(&ly) && (lx + ly) != 4,
        2 => lx == 2 && (1..=2).contains(&ly),
        _ => (lx == 1 && ly == 2) || (lx == 2 && (1..=3).contains(&ly)),
    };
    if hash_unit(h) > 0.68 && ore {
        palette[((h >> 12) & 3) as usize]
    } else {
        stone_pixel(tx, ty, seed)
    }
}

pub(super) fn mineral_block_pixel(tx: usize, ty: usize, seed: u32, palette: &[Vec3; 4]) -> Vec3 {
    let glint = matches!(
        (tx, ty),
        (3, 3) | (4, 3) | (3, 4) | (11, 10) | (12, 10) | (11, 11)
    );
    if tx == 0 || ty == 0 {
        palette[2]
    } else if tx == 15 || ty == 15 || tx == 1 || ty == 1 {
        palette[0]
    } else if glint {
        palette[3]
    } else {
        let n = tile_unit(seed, tx, ty, 0x4100);
        let base = if (tx / 3 + ty / 3) & 1 == 0 { 1 } else { 2 };
        if n > 0.82 {
            palette[2]
        } else if n < 0.16 {
            palette[0]
        } else {
            palette[base]
        }
    }
}

pub(super) fn sandstone_pixel(tx: usize, ty: usize, seed: u32, palette: &[Vec3; 4]) -> Vec3 {
    if ty == 0 {
        return palette[3];
    }
    if ty == 15 || ty % 4 == 3 {
        return palette[0];
    }
    let fine = tile_unit(seed, tx, ty, 0x4811);
    let coarse = patch_unit(seed, tx, ty, 4, 0x4812);
    let t = 0.32 + coarse * 0.34 + (fine - 0.5) * 0.18;
    ramp4_quantized(palette, t, 3.0)
}

pub(super) fn stone_bricks_variant(
    tx: usize,
    ty: usize,
    seed: u32,
    mossy: bool,
    cracked: bool,
) -> Vec3 {
    let base = remap4(stone_bricks_pixel(tx, ty, seed), &STONE_GRAY_PAL);
    if mossy {
        let moss = patch_unit(seed, tx, ty, 4, 0x4501);
        let fine = tile_unit(seed, tx, ty, 0x4502);
        if moss * 0.78 + fine * 0.22 > 0.56 {
            return MOSS_STONE_PAL[((fine * 3.99) as usize).min(3)];
        }
        return base;
    }
    if cracked {
        if (tx == 1 && ty == 1) || (tx == 14 && ty == 8) {
            return STONE_GRAY_PAL[3];
        }
        let diag = (tx + ty * 2 + (seed as usize & 3)) % 13;
        let bend = (tx * 3 + ty + (seed as usize % 5)) % 11;
        if diag == 0
            || (bend == 0 && !(tx + ty).is_multiple_of(3))
            || (tx == 7 && ty > 2 && ty < 13)
        {
            return STONE_GRAY_PAL[0];
        }
        if ty == 0 || tx == 0 || ty == 7 {
            return STONE_GRAY_PAL[2];
        }
        return base;
    }
    let border = tx == 0 || tx == 15 || ty == 0 || ty == 15;
    let inner = tx == 2 || tx == 13 || ty == 2 || ty == 13;
    let center = tx == 5 || tx == 10 || ty == 5 || ty == 10;
    if border {
        STONE_GRAY_PAL[0]
    } else if inner || center {
        STONE_GRAY_PAL[3]
    } else if tx < 5 || ty < 5 {
        STONE_GRAY_PAL[2]
    } else {
        base
    }
}

pub(super) fn bookshelf_pixel(face: FaceInfo, tx: usize, ty: usize, seed: u32) -> Vec3 {
    if face.axis == 1 {
        return remap4(planks_pixel(tx, ty, seed), &OAK_PLANKS_PAL);
    }
    let shelf = matches!(ty, 0 | 3 | 7 | 11 | 15);
    if shelf {
        return if ty == 0 || ty == 3 {
            OAK_PLANKS_PAL[3]
        } else {
            OAK_PLANKS_PAL[0]
        };
    }
    let row = (ty + 1) / 4;
    let spine = (tx + row * 3) / 2;
    let color = BOOK_SPINES[(spine + row * 2 + (seed as usize % 3)) % BOOK_SPINES.len()];
    if tx % 2 == 1 && (row + tx / 2).is_multiple_of(3) {
        mix_color(color, Vec3::new(1.0, 1.0, 1.0), 0.22)
    } else if tx.is_multiple_of(7) {
        mix_color(color, Vec3::ZERO, 0.25)
    } else {
        color
    }
}

pub(super) fn crafting_table_pixel(face: FaceInfo, tx: usize, ty: usize, seed: u32) -> Vec3 {
    if face.axis == 1 && !face.neg {
        if tx == 0 || tx == 15 || ty == 0 || ty == 15 {
            return OAK_PLANKS_PAL[0];
        }
        if tx == 5 || tx == 10 || ty == 5 || ty == 10 {
            return OAK_PLANKS_PAL[3];
        }
        let cell = ((tx > 5) as usize + 2 * (tx > 10) as usize)
            + 3 * (((ty > 5) as usize) + 2 * (ty > 10) as usize);
        return if (cell + (seed as usize & 1)) & 1 == 0 {
            OAK_PLANKS_PAL[2]
        } else {
            OAK_PLANKS_PAL[1]
        };
    }
    let wood = remap4(planks_pixel(tx, ty, seed), &OAK_PLANKS_PAL);
    if ty < 3 {
        return OAK_PLANKS_PAL[0];
    }
    let saw =
        (tx == 3 && (5..=12).contains(&ty)) || ((tx == 4 || tx == 5) && (5..=7).contains(&ty));
    let hammer = (tx == 10 && (5..=11).contains(&ty)) || ((9..=12).contains(&tx) && ty == 5);
    if saw || hammer {
        OAK_PLANKS_PAL[3]
    } else if (tx + ty).is_multiple_of(7) {
        OAK_PLANKS_PAL[0]
    } else {
        wood
    }
}

pub(super) fn furnace_pixel(face: FaceInfo, tx: usize, ty: usize, seed: u32) -> Vec3 {
    let base = remap4_range(cobble_pixel(tx, ty, seed).0, &STONE_GRAY_PAL, 0.24, 0.66);
    if face.axis == 1 {
        return if ty.is_multiple_of(3) && (4..=11).contains(&tx) {
            STONE_GRAY_PAL[0]
        } else {
            base
        };
    }
    if face.axis == 2 && !face.neg {
        if (4..=11).contains(&tx) && (5..=13).contains(&ty) {
            if (6..=9).contains(&tx) && (10..=13).contains(&ty) {
                let blaze = (tx * 2 + ty * 3 + (seed as usize & 1)) % 4;
                return FURNACE_FIRE[blaze.min(2)];
            }
            return STONE_GRAY_PAL[0];
        }
        if ty == 4 && (4..=11).contains(&tx) {
            return STONE_GRAY_PAL[3];
        }
    }
    base
}

pub(super) fn wool_pixel(tx: usize, ty: usize, seed: u32, palette: &[Vec3; 4]) -> Vec3 {
    let warp = (tx / 2 + ty / 2) & 1 == 0;
    let thread = tx.is_multiple_of(2) ^ ty.is_multiple_of(2);
    let fine = tile_unit(seed, tx, ty, 0x5401);
    let t = if thread {
        0.62 + (warp as u8 as f32) * 0.18 + (fine - 0.5) * 0.12
    } else {
        0.18 - (warp as u8 as f32) * 0.10 + (fine - 0.5) * 0.12
    };
    ramp4_quantized(palette, t, 3.0)
}

pub(super) fn pumpkin_pixel(face: FaceInfo, tx: usize, ty: usize, seed: u32) -> Vec3 {
    if face.axis == 1 {
        if (6..=9).contains(&tx) && (6..=9).contains(&ty) {
            return PUMPKIN_STEM[(tx + ty + seed as usize) & 1];
        }
        let d = (tx as i32 - 7).abs().max((ty as i32 - 7).abs());
        return PUMPKIN_PAL[((d / 3) as usize).min(3)];
    }
    let rib = tx % 4;
    let coarse = patch_unit(seed, tx, ty, 4, 0x5a01);
    let orange = match rib {
        0 => PUMPKIN_PAL[0],
        1 => PUMPKIN_PAL[2],
        2 => PUMPKIN_PAL[3],
        _ => PUMPKIN_PAL[1],
    };
    if face.axis == 2 && !face.neg {
        let eye_l = (3..=5).contains(&tx) && (4..=6).contains(&ty);
        let eye_r = (10..=12).contains(&tx) && (4..=6).contains(&ty);
        let mouth =
            (5..=10).contains(&tx) && (9..=11).contains(&ty) && !((tx == 5 || tx == 10) && ty == 9);
        if eye_l || eye_r || mouth {
            return PUMPKIN_DARK[((tx + ty) & 1).min(1)];
        }
    }
    if coarse < 0.18 {
        PUMPKIN_PAL[0]
    } else if coarse > 0.84 {
        PUMPKIN_PAL[3]
    } else {
        orange
    }
}
