use super::*;

pub(super) const RED_SAND_PAL: [Vec3; 4] =
    [hex(0xa64a2e), hex(0xbd5b36), hex(0xd27042), hex(0xe08a52)];
pub(super) const GRAVEL_PAL: [Vec3; 4] =
    [hex(0x514c4d), hex(0x716c6d), hex(0x918b87), hex(0xb8b0a4)];
pub(super) const CLAY_PAL: [Vec3; 4] = [hex(0x828e9f), hex(0x95a2b1), hex(0xa9b5c2), hex(0xbcc7d0)];
pub(super) const SPRUCE_BARK_PAL: [Vec3; 4] =
    [hex(0x2f1e12), hex(0x452d1b), hex(0x5b3d25), hex(0x765235)];
pub(super) const SPRUCE_WOOD_PAL: [Vec3; 4] =
    [hex(0x4e321d), hex(0x6a472a), hex(0x88613b), hex(0xa3774a)];
pub(super) const BIRCH_BARK_PAL: [Vec3; 4] =
    [hex(0x3c3833), hex(0x716c63), hex(0xb8b4aa), hex(0xe6e1d4)];
pub(super) const BIRCH_WOOD_PAL: [Vec3; 4] =
    [hex(0x9a794b), hex(0xbb9863), hex(0xd2b27a), hex(0xe3c895)];
pub(super) const MOSS_BLOCK_PAL: [Vec3; 4] =
    [hex(0x355524), hex(0x4a6d2e), hex(0x60883b), hex(0x7da34e)];
pub(super) const BIRCH_LEAVES_PAL: [Vec3; 4] =
    [hex(0x5e852b), hex(0x7fa83b), hex(0xa0c54b), hex(0xc5df68)];
pub(super) const BIRCH_HOLE_PAL: [Vec3; 4] =
    [hex(0x40531a), hex(0x50651f), hex(0x607826), hex(0x708c2e)];
pub(super) const COAL_ORE_PAL: [Vec3; 4] =
    [hex(0x1b1a1c), hex(0x2c2b2c), hex(0x444344), hex(0x676462)];
pub(super) const IRON_ORE_PAL: [Vec3; 4] =
    [hex(0x8f6f54), hex(0xb18a67), hex(0xd1aa80), hex(0xe7c59a)];
pub(super) const GOLD_ORE_PAL: [Vec3; 4] =
    [hex(0xc59123), hex(0xe3b93b), hex(0xf5d65c), hex(0xffed97)];
pub(super) const DIAMOND_ORE_PAL: [Vec3; 4] =
    [hex(0x2b9bae), hex(0x49c7d1), hex(0x7ce6e5), hex(0xc7fbf6)];
pub(super) const EMERALD_ORE_PAL: [Vec3; 4] =
    [hex(0x1e8b4c), hex(0x2fbd68), hex(0x5be08f), hex(0xb0f5c5)];
pub(super) const LAPIS_ORE_PAL: [Vec3; 4] =
    [hex(0x1c3b88), hex(0x2759b8), hex(0x3f7fe0), hex(0x7aa8f4)];
pub(super) const COAL_BLOCK_PAL: [Vec3; 4] =
    [hex(0x131416), hex(0x222428), hex(0x34373c), hex(0x51545a)];
pub(super) const IRON_BLOCK_PAL: [Vec3; 4] =
    [hex(0x737d82), hex(0xa5afb2), hex(0xd6dcdc), hex(0xf2f5f4)];
pub(super) const GOLD_BLOCK_PAL: [Vec3; 4] =
    [hex(0xa77615), hex(0xdca82a), hex(0xf5cf4c), hex(0xffef9a)];
pub(super) const DIAMOND_BLOCK_PAL: [Vec3; 4] =
    [hex(0x217f9e), hex(0x41bfd0), hex(0x7de5e7), hex(0xd4fbf8)];
pub(super) const EMERALD_BLOCK_PAL: [Vec3; 4] =
    [hex(0x196d3e), hex(0x2ba85d), hex(0x55d889), hex(0xa4f2bd)];
pub(super) const LAPIS_BLOCK_PAL: [Vec3; 4] =
    [hex(0x182b69), hex(0x254b9f), hex(0x396ac9), hex(0x769be7)];
pub(super) const SPRUCE_PLANKS_PAL: [Vec3; 4] =
    [hex(0x4d331f), hex(0x68482c), hex(0x835e3b), hex(0xa27a4f)];
pub(super) const BIRCH_PLANKS_PAL: [Vec3; 4] =
    [hex(0xa68654), hex(0xc2a26e), hex(0xd7bb87), hex(0xe6d0a3)];
pub(super) const OAK_PLANKS_PAL: [Vec3; 4] =
    [hex(0x62442a), hex(0x8f693f), hex(0xb58c57), hex(0xd7b47b)];
pub(super) const STONE_GRAY_PAL: [Vec3; 4] =
    [hex(0x4f5354), hex(0x707575), hex(0x929797), hex(0xb8bcb9)];
pub(super) const MOSS_STONE_PAL: [Vec3; 4] =
    [hex(0x48602b), hex(0x627e36), hex(0x7d9945), hex(0x99b25b)];
pub(super) const SANDSTONE_PAL: [Vec3; 4] =
    [hex(0xb69d65), hex(0xceb67c), hex(0xdfca92), hex(0xeddaa8)];
pub(super) const RED_SANDSTONE_PAL: [Vec3; 4] =
    [hex(0x9c4d32), hex(0xb85f3d), hex(0xcf774e), hex(0xe19265)];
pub(super) const TERRACOTTA_PAL: [Vec3; 4] =
    [hex(0x8d4b35), hex(0xaa6247), hex(0xc47a58), hex(0xd99971)];
pub(super) const PODZOL_PAL: [Vec3; 4] =
    [hex(0x54361d), hex(0x704821), hex(0x8d602a), hex(0xad7b39)];
pub(super) const PODZOL_DIRT_PAL: [Vec3; 4] =
    [hex(0x49311f), hex(0x5f4129), hex(0x755136), hex(0x896343)];
pub(super) const WHITE_WOOL_PAL: [Vec3; 4] =
    [hex(0xb9b8b2), hex(0xd5d3cc), hex(0xe9e7df), hex(0xf7f5ee)];
pub(super) const ORANGE_WOOL_PAL: [Vec3; 4] =
    [hex(0x8f3609), hex(0xc0510e), hex(0xe67820), hex(0xf6a046)];
pub(super) const MAGENTA_WOOL_PAL: [Vec3; 4] =
    [hex(0x7f246e), hex(0xb02e96), hex(0xd64ec0), hex(0xec84da)];
pub(super) const LIGHT_BLUE_WOOL_PAL: [Vec3; 4] =
    [hex(0x3d87a8), hex(0x5cb1cc), hex(0x82cce2), hex(0xb2e5f2)];
pub(super) const YELLOW_WOOL_PAL: [Vec3; 4] =
    [hex(0xa88a19), hex(0xd4b322), hex(0xf1d43c), hex(0xf9e978)];
pub(super) const LIME_WOOL_PAL: [Vec3; 4] =
    [hex(0x3f7f12), hex(0x5fa61e), hex(0x82c832), hex(0xb1e35a)];
pub(super) const PINK_WOOL_PAL: [Vec3; 4] =
    [hex(0xa24a68), hex(0xcf6e8f), hex(0xec98b5), hex(0xf8bfd2)];
pub(super) const GRAY_WOOL_PAL: [Vec3; 4] =
    [hex(0x283238), hex(0x3e4a52), hex(0x56636c), hex(0x77858e)];
pub(super) const LIGHT_GRAY_WOOL_PAL: [Vec3; 4] =
    [hex(0x62696e), hex(0x8a9399), hex(0xb2b8bd), hex(0xd5d9dc)];
pub(super) const CYAN_WOOL_PAL: [Vec3; 4] =
    [hex(0x124e62), hex(0x1b748b), hex(0x2898b2), hex(0x52bfd7)];
pub(super) const PURPLE_WOOL_PAL: [Vec3; 4] =
    [hex(0x491f7a), hex(0x6a2ca8), hex(0x8d46cc), hex(0xaf72e4)];
pub(super) const RED_WOOL_PAL: [Vec3; 4] =
    [hex(0x7d2024), hex(0xa32d31), hex(0xc94345), hex(0xe16462)];
pub(super) const BROWN_WOOL_PAL: [Vec3; 4] =
    [hex(0x4a2d1b), hex(0x6c4328), hex(0x8e5b36), hex(0xb07a4d)];
pub(super) const GREEN_WOOL_PAL: [Vec3; 4] =
    [hex(0x223d1b), hex(0x355b27), hex(0x4b7b34), hex(0x6b9c4d)];
pub(super) const BLUE_WOOL_PAL: [Vec3; 4] =
    [hex(0x1e397d), hex(0x2c56a5), hex(0x4479ca), hex(0x75a3e6)];
pub(super) const BLACK_WOOL_PAL: [Vec3; 4] =
    [hex(0x111518), hex(0x1d2327), hex(0x2c3439), hex(0x424d53)];

pub(super) struct StainedGlassPalette {
    pub(super) body: [Vec3; 4],
    pub(super) frame: [Vec3; 6],
    pub(super) glint: [Vec3; 4],
}

const fn lighten(color: Vec3, amount: f32) -> Vec3 {
    let t = if amount < 0.0 {
        0.0
    } else if amount > 1.0 {
        1.0
    } else {
        amount
    };
    Vec3::new(
        color.x + (1.0 - color.x) * t,
        color.y + (1.0 - color.y) * t,
        color.z + (1.0 - color.z) * t,
    )
}

const fn stained_glass_palette(body: [Vec3; 4]) -> StainedGlassPalette {
    let mut frame = [body[3]; 6];
    let mut glint = [body[3]; 4];
    let mut index = 0usize;
    while index < 6 {
        frame[index] = lighten(body[3], 0.24 + index as f32 * 0.10);
        index += 1;
    }
    index = 0;
    while index < 4 {
        glint[index] = lighten(body[3], 0.50 + index as f32 * 0.12);
        index += 1;
    }
    StainedGlassPalette { body, frame, glint }
}

pub(super) const WHITE_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0xc8d1d2), hex(0xdce4e3), hex(0xedf2f0), hex(0xf9fcfb)]);
pub(super) const ORANGE_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0xc76012), hex(0xe07a22), hex(0xf09a45), hex(0xf8bd7c)]);
pub(super) const MAGENTA_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0xa63a96), hex(0xc752b7), hex(0xe476d6), hex(0xf2a7e8)]);
pub(super) const LIGHT_BLUE_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x5aa8c7), hex(0x74bfe0), hex(0x97d5ee), hex(0xc1e9f8)]);
pub(super) const YELLOW_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0xc7a52a), hex(0xe2c03c), hex(0xf2d75a), hex(0xfae993)]);
pub(super) const LIME_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x68a832), hex(0x83c044), hex(0xa1d75e), hex(0xc6eb8b)]);
pub(super) const PINK_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0xc97e9a), hex(0xe298b2), hex(0xf3b8cc), hex(0xfad5e1)]);
pub(super) const GRAY_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x525b60), hex(0x6f797f), hex(0x8f999f), hex(0xb7c0c4)]);
pub(super) const LIGHT_GRAY_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x939b9e), hex(0xb1b8ba), hex(0xcbd0d2), hex(0xe3e7e8)]);
pub(super) const CYAN_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x288ea6), hex(0x3fafc7), hex(0x63c8dc), hex(0x99e0ed)]);
pub(super) const PURPLE_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x7a46b5), hex(0x9861cf), hex(0xb886e3), hex(0xd4b0f0)]);
pub(super) const BLUE_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x365fb0), hex(0x4d7bd1), hex(0x6f9ae6), hex(0xa0bdf4)]);
pub(super) const BROWN_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x755131), hex(0x916945), hex(0xad855f), hex(0xc9a784)]);
pub(super) const GREEN_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x3f6c34), hex(0x588a47), hex(0x79a965), hex(0xa2c58f)]);
pub(super) const RED_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0xa53d3e), hex(0xc45454), hex(0xdf7572), hex(0xf0a19d)]);
pub(super) const BLACK_STAINED_GLASS_PAL: StainedGlassPalette =
    stained_glass_palette([hex(0x272d31), hex(0x3d464b), hex(0x596369), hex(0x7e898f)]);
pub(super) const PUMPKIN_PAL: [Vec3; 4] =
    [hex(0xb85b16), hex(0xd0721d), hex(0xe48b2a), hex(0xf2a743)];
pub(super) const PUMPKIN_DARK: [Vec3; 2] = [hex(0x3b2110), hex(0x592f16)];
pub(super) const PUMPKIN_STEM: [Vec3; 2] = [hex(0x405c24), hex(0x668437)];
pub(super) const FURNACE_FIRE: [Vec3; 3] = [hex(0x7a2a13), hex(0xe37b25), hex(0xffc84b)];
pub(super) const BOOK_SPINES: [Vec3; 6] = [
    hex(0x923b32),
    hex(0x2f6b78),
    hex(0xb28a3e),
    hex(0x568343),
    hex(0x704c82),
    hex(0xb7653e),
];

pub(super) fn remap4_range(color: Vec3, palette: &[Vec3; 4], low: f32, high: f32) -> Vec3 {
    let luma = (color.x + color.y + color.z) / 3.0;
    let t = ((luma - low) / (high - low)).clamp(0.0, 0.999);
    palette[(t * 4.0) as usize]
}

pub(super) fn remap4(color: Vec3, palette: &[Vec3; 4]) -> Vec3 {
    remap4_range(color, palette, 0.24, 0.68)
}

pub(super) fn planks_variant_pixel(tx: usize, ty: usize, seed: u32, palette: &[Vec3; 4]) -> Vec3 {
    match (tx, ty) {
        (0, 0) => palette[0],
        (14, 1) => palette[1],
        (2, 14) => palette[2],
        (15, 15) => palette[3],
        _ => remap4_range(planks_pixel(tx, ty, seed), palette, 0.27, 0.58),
    }
}

pub(super) fn speckled_pixel(
    tx: usize,
    ty: usize,
    seed: u32,
    palette: &[Vec3; 4],
    cell: usize,
    salt: u32,
) -> Vec3 {
    let coarse = patch_unit(seed, tx, ty, cell, salt);
    let fine = tile_unit(seed, tx, ty, salt ^ 0x55aa);
    let mut level = (((coarse * 0.70 + fine * 0.30) * 4.0) as usize).min(3);
    if (tx, ty) == (1, 1) {
        level = 0;
    } else if (tx, ty) == (14, 2) {
        level = 3;
    }
    palette[level]
}

pub(super) fn remap_log(
    face: FaceInfo,
    tx: usize,
    ty: usize,
    seed: u32,
    bark: &[Vec3; 4],
    wood: &[Vec3; 4],
) -> Texel {
    if face.axis == 1 {
        opaque(remap4_range(
            log_cross_pixel(tx, ty, seed),
            wood,
            0.37,
            0.68,
        ))
    } else {
        opaque(remap4_range(log_side_pixel(tx, ty, seed), bark, 0.18, 0.42))
    }
}

pub(super) fn accented_log(
    face: FaceInfo,
    tx: usize,
    ty: usize,
    seed: u32,
    bark: &[Vec3; 4],
    wood: &[Vec3; 4],
) -> Texel {
    let palette = if face.axis == 1 { wood } else { bark };
    let accent = if face.axis == 1 {
        match (tx, ty) {
            (4, 4) => Some(palette[0]),
            (11, 4) => Some(palette[1]),
            (4, 11) => Some(palette[2]),
            (11, 11) => Some(palette[3]),
            _ => None,
        }
    } else {
        match (tx, ty) {
            (2, 3) => Some(palette[0]),
            (3, 5) => Some(palette[1]),
            (12, 4) => Some(palette[2]),
            (13, 2) => Some(palette[3]),
            _ => None,
        }
    };
    accent.map_or_else(|| remap_log(face, tx, ty, seed, bark, wood), opaque)
}

pub(super) fn birch_leaves_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let base = leaf_pixel(false, tx, ty, seed);
    if base.alpha == 0.0 {
        Texel {
            color: remap4(base.color, &BIRCH_HOLE_PAL),
            alpha: 0.0,
        }
    } else {
        opaque(remap4_range(base.color, &BIRCH_LEAVES_PAL, 0.18, 0.70))
    }
}

pub(super) const JUNGLE_BARK_PAL: [Vec3; 4] =
    [hex(0x33291a), hex(0x4c3b22), hex(0x68502d), hex(0x84663a)];
pub(super) const JUNGLE_WOOD_PAL: [Vec3; 4] =
    [hex(0x8a6e43), hex(0xac8d57), hex(0xc4a56a), hex(0xd9bc80)];
pub(super) const ACACIA_BARK_PAL: [Vec3; 4] =
    [hex(0x4e4034), hex(0x6b5947), hex(0x8a745b), hex(0xa89176)];
pub(super) const ACACIA_WOOD_PAL: [Vec3; 4] =
    [hex(0x8a4b2a), hex(0xa75c32), hex(0xc2733e), hex(0xd68a50)];
pub(super) const DARK_OAK_BARK_PAL: [Vec3; 4] =
    [hex(0x24180f), hex(0x362417), hex(0x493222), hex(0x5e412c)];
pub(super) const DARK_OAK_WOOD_PAL: [Vec3; 4] =
    [hex(0x4e3422), hex(0x66452d), hex(0x805a3c), hex(0x9a704e)];
pub(super) const JUNGLE_LEAVES_PAL: [Vec3; 4] =
    [hex(0x2c721f), hex(0x3d8d2b), hex(0x58aa38), hex(0x77c24b)];
pub(super) const JUNGLE_HOLE_PAL: [Vec3; 4] =
    [hex(0x1f4e19), hex(0x27601e), hex(0x317322), hex(0x3b8427)];
pub(super) const ACACIA_LEAVES_PAL: [Vec3; 4] =
    [hex(0x657a25), hex(0x84972f), hex(0xa3ad3d), hex(0xbfc255)];
pub(super) const ACACIA_HOLE_PAL: [Vec3; 4] =
    [hex(0x46551a), hex(0x596a20), hex(0x6d7e27), hex(0x81912e)];
pub(super) const DARK_OAK_LEAVES_PAL: [Vec3; 4] =
    [hex(0x254819), hex(0x335e20), hex(0x44742a), hex(0x598a37)];
pub(super) const DARK_OAK_HOLE_PAL: [Vec3; 4] =
    [hex(0x183112), hex(0x203f16), hex(0x294f1b), hex(0x325e21)];

pub(super) fn remap_leaf(base: Texel, palette: &[Vec3; 4], holes: &[Vec3; 4]) -> Texel {
    if base.alpha == 0.0 {
        Texel {
            color: remap4(base.color, holes),
            alpha: 0.0,
        }
    } else {
        opaque(remap4_range(base.color, palette, 0.18, 0.70))
    }
}

pub(super) fn jungle_leaves_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let mut base = leaf_pixel(false, tx, ty, seed);
    if base.alpha == 0.0 {
        let fill = hash_unit(hash2_i(tx as i32, ty as i32, seed ^ 0x4a47_0001));
        if fill < 0.24 {
            return opaque(JUNGLE_LEAVES_PAL[2 + ((fill * 20.0) as usize & 1)]);
        }
        base = Texel {
            color: JUNGLE_HOLE_PAL[((fill * 16.0) as usize) & 3],
            alpha: 0.0,
        };
    }
    remap_leaf(base, &JUNGLE_LEAVES_PAL, &JUNGLE_HOLE_PAL)
}

pub(super) fn acacia_leaves_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let mut base = leaf_pixel(false, tx, ty, seed);
    if base.alpha != 0.0 {
        let grain = hash_unit(hash2_i(
            (tx / 2) as i32,
            (ty / 2) as i32,
            seed ^ 0xacac_0001,
        ));
        if grain < 0.20 {
            base = Texel {
                color: ACACIA_HOLE_PAL[((grain * 16.0) as usize) & 3],
                alpha: 0.0,
            };
        }
    }
    remap_leaf(base, &ACACIA_LEAVES_PAL, &ACACIA_HOLE_PAL)
}

pub(super) fn dark_oak_leaves_pixel(tx: usize, ty: usize, seed: u32) -> Texel {
    let mut base = leaf_pixel(false, tx, ty, seed);
    if base.alpha == 0.0 {
        let fill = hash_unit(hash2_i(tx as i32, ty as i32, seed ^ 0xd0a0_0001));
        if fill < 0.42 {
            return opaque(DARK_OAK_LEAVES_PAL[1 + ((fill * 20.0) as usize & 1)]);
        }
        base = Texel {
            color: DARK_OAK_HOLE_PAL[((fill * 16.0) as usize) & 3],
            alpha: 0.0,
        };
    }
    remap_leaf(base, &DARK_OAK_LEAVES_PAL, &DARK_OAK_HOLE_PAL)
}
