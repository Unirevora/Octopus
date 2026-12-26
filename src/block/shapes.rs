//! A placed shape is a catalog ID plus a validated, shape-specific state.
//! The lower ten bits are stable, player-facing IDs. Saves preserve the
//! upper six bits, while inventory searches and hotbars use canonical IDs.
use super::*;

const ID_BITS: u32 = 10;
pub(super) const ID_LIMIT: BlockId = 1 << ID_BITS;
pub const SHAPE_START: BlockId = 509;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Cube,
    Stairs,
    Slab,
    Fence,
    Pane,
    Door,
    Gate,
    Trapdoor,
    Wall,
}

impl Shape {
    pub(super) const fn state_mask(self) -> u8 {
        match self {
            Self::Slab | Self::Pane => 1,   // upper half or free-standing pane axis
            Self::Stairs | Self::Gate => 7, // direction + upside-down/open
            Self::Trapdoor => 15,           // direction + open + upper half
            Self::Door => 31,               // direction + open + upper segment + right hinge
            Self::Cube | Self::Fence | Self::Wall => 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ShapeSpec {
    pub(super) definition: BlockDef,
    kind: Shape,
    base: BlockId,
    key: &'static str,
}

macro_rules! shapes {
    ($( $name:ident = $id:literal, $kind:ident, $base:ident, $zh:literal, $en:literal, $slug:literal; )+) => {
        $(pub const $name: BlockId = $id;)+
        pub(super) const SHAPES: &[ShapeSpec] = &[$( ShapeSpec {
            definition: make_def($name, $zh, $en, true, false, 0.0),
            kind: Shape::$kind,
            base: $base,
            key: $slug,
        } ),+];
    };
}

shapes! {
    OAK_STAIRS = 509, Stairs, PLANKS, "橡木楼梯", "OAK STAIRS", "oak_stairs";
    OAK_SLAB = 510, Slab, PLANKS, "橡木台阶", "OAK SLAB", "oak_slab";
    OAK_FENCE = 511, Fence, PLANKS, "橡木栅栏", "OAK FENCE", "oak_fence";
    OAK_FENCE_GATE = 512, Gate, PLANKS, "橡木栅栏门", "OAK FENCE GATE", "oak_fence_gate";
    OAK_DOOR = 513, Door, PLANKS, "橡木门", "OAK DOOR", "oak_door";
    OAK_TRAPDOOR = 514, Trapdoor, PLANKS, "橡木活板门", "OAK TRAPDOOR", "oak_trapdoor";
    SPRUCE_STAIRS = 515, Stairs, SPRUCE_PLANKS, "云杉木楼梯", "SPRUCE STAIRS", "spruce_stairs";
    SPRUCE_SLAB = 516, Slab, SPRUCE_PLANKS, "云杉木台阶", "SPRUCE SLAB", "spruce_slab";
    SPRUCE_FENCE = 517, Fence, SPRUCE_PLANKS, "云杉木栅栏", "SPRUCE FENCE", "spruce_fence";
    SPRUCE_FENCE_GATE = 518, Gate, SPRUCE_PLANKS, "云杉木栅栏门", "SPRUCE FENCE GATE", "spruce_fence_gate";
    SPRUCE_DOOR = 519, Door, SPRUCE_PLANKS, "云杉木门", "SPRUCE DOOR", "spruce_door";
    SPRUCE_TRAPDOOR = 520, Trapdoor, SPRUCE_PLANKS, "云杉木活板门", "SPRUCE TRAPDOOR", "spruce_trapdoor";
    BIRCH_STAIRS = 521, Stairs, BIRCH_PLANKS, "白桦木楼梯", "BIRCH STAIRS", "birch_stairs";
    BIRCH_SLAB = 522, Slab, BIRCH_PLANKS, "白桦木台阶", "BIRCH SLAB", "birch_slab";
    BIRCH_FENCE = 523, Fence, BIRCH_PLANKS, "白桦木栅栏", "BIRCH FENCE", "birch_fence";
    BIRCH_FENCE_GATE = 524, Gate, BIRCH_PLANKS, "白桦木栅栏门", "BIRCH FENCE GATE", "birch_fence_gate";
    BIRCH_DOOR = 525, Door, BIRCH_PLANKS, "白桦木门", "BIRCH DOOR", "birch_door";
    BIRCH_TRAPDOOR = 526, Trapdoor, BIRCH_PLANKS, "白桦木活板门", "BIRCH TRAPDOOR", "birch_trapdoor";
    JUNGLE_STAIRS = 527, Stairs, JUNGLE_PLANKS, "丛林木楼梯", "JUNGLE STAIRS", "jungle_stairs";
    JUNGLE_SLAB = 528, Slab, JUNGLE_PLANKS, "丛林木台阶", "JUNGLE SLAB", "jungle_slab";
    JUNGLE_FENCE = 529, Fence, JUNGLE_PLANKS, "丛林木栅栏", "JUNGLE FENCE", "jungle_fence";
    JUNGLE_FENCE_GATE = 530, Gate, JUNGLE_PLANKS, "丛林木栅栏门", "JUNGLE FENCE GATE", "jungle_fence_gate";
    JUNGLE_DOOR = 531, Door, JUNGLE_PLANKS, "丛林木门", "JUNGLE DOOR", "jungle_door";
    JUNGLE_TRAPDOOR = 532, Trapdoor, JUNGLE_PLANKS, "丛林木活板门", "JUNGLE TRAPDOOR", "jungle_trapdoor";
    ACACIA_STAIRS = 533, Stairs, ACACIA_PLANKS, "金合欢木楼梯", "ACACIA STAIRS", "acacia_stairs";
    ACACIA_SLAB = 534, Slab, ACACIA_PLANKS, "金合欢木台阶", "ACACIA SLAB", "acacia_slab";
    ACACIA_FENCE = 535, Fence, ACACIA_PLANKS, "金合欢木栅栏", "ACACIA FENCE", "acacia_fence";
    ACACIA_FENCE_GATE = 536, Gate, ACACIA_PLANKS, "金合欢木栅栏门", "ACACIA FENCE GATE", "acacia_fence_gate";
    ACACIA_DOOR = 537, Door, ACACIA_PLANKS, "金合欢木门", "ACACIA DOOR", "acacia_door";
    ACACIA_TRAPDOOR = 538, Trapdoor, ACACIA_PLANKS, "金合欢木活板门", "ACACIA TRAPDOOR", "acacia_trapdoor";
    DARK_OAK_STAIRS = 539, Stairs, DARK_OAK_PLANKS, "深色橡木楼梯", "DARK OAK STAIRS", "dark_oak_stairs";
    DARK_OAK_SLAB = 540, Slab, DARK_OAK_PLANKS, "深色橡木台阶", "DARK OAK SLAB", "dark_oak_slab";
    DARK_OAK_FENCE = 541, Fence, DARK_OAK_PLANKS, "深色橡木栅栏", "DARK OAK FENCE", "dark_oak_fence";
    DARK_OAK_FENCE_GATE = 542, Gate, DARK_OAK_PLANKS, "深色橡木栅栏门", "DARK OAK FENCE GATE", "dark_oak_fence_gate";
    DARK_OAK_DOOR = 543, Door, DARK_OAK_PLANKS, "深色橡木门", "DARK OAK DOOR", "dark_oak_door";
    DARK_OAK_TRAPDOOR = 544, Trapdoor, DARK_OAK_PLANKS, "深色橡木活板门", "DARK OAK TRAPDOOR", "dark_oak_trapdoor";
    MANGROVE_STAIRS = 545, Stairs, MANGROVE_PLANKS, "红树木楼梯", "MANGROVE STAIRS", "mangrove_stairs";
    MANGROVE_SLAB = 546, Slab, MANGROVE_PLANKS, "红树木台阶", "MANGROVE SLAB", "mangrove_slab";
    MANGROVE_FENCE = 547, Fence, MANGROVE_PLANKS, "红树木栅栏", "MANGROVE FENCE", "mangrove_fence";
    MANGROVE_FENCE_GATE = 548, Gate, MANGROVE_PLANKS, "红树木栅栏门", "MANGROVE FENCE GATE", "mangrove_fence_gate";
    MANGROVE_DOOR = 549, Door, MANGROVE_PLANKS, "红树木门", "MANGROVE DOOR", "mangrove_door";
    MANGROVE_TRAPDOOR = 550, Trapdoor, MANGROVE_PLANKS, "红树木活板门", "MANGROVE TRAPDOOR", "mangrove_trapdoor";
    CHERRY_STAIRS = 551, Stairs, CHERRY_PLANKS, "樱花木楼梯", "CHERRY STAIRS", "cherry_stairs";
    CHERRY_SLAB = 552, Slab, CHERRY_PLANKS, "樱花木台阶", "CHERRY SLAB", "cherry_slab";
    CHERRY_FENCE = 553, Fence, CHERRY_PLANKS, "樱花木栅栏", "CHERRY FENCE", "cherry_fence";
    CHERRY_FENCE_GATE = 554, Gate, CHERRY_PLANKS, "樱花木栅栏门", "CHERRY FENCE GATE", "cherry_fence_gate";
    CHERRY_DOOR = 555, Door, CHERRY_PLANKS, "樱花木门", "CHERRY DOOR", "cherry_door";
    CHERRY_TRAPDOOR = 556, Trapdoor, CHERRY_PLANKS, "樱花木活板门", "CHERRY TRAPDOOR", "cherry_trapdoor";
    PALE_OAK_STAIRS = 557, Stairs, PALE_OAK_PLANKS, "苍白橡木楼梯", "PALE OAK STAIRS", "pale_oak_stairs";
    PALE_OAK_SLAB = 558, Slab, PALE_OAK_PLANKS, "苍白橡木台阶", "PALE OAK SLAB", "pale_oak_slab";
    PALE_OAK_FENCE = 559, Fence, PALE_OAK_PLANKS, "苍白橡木栅栏", "PALE OAK FENCE", "pale_oak_fence";
    PALE_OAK_FENCE_GATE = 560, Gate, PALE_OAK_PLANKS, "苍白橡木栅栏门", "PALE OAK FENCE GATE", "pale_oak_fence_gate";
    PALE_OAK_DOOR = 561, Door, PALE_OAK_PLANKS, "苍白橡木门", "PALE OAK DOOR", "pale_oak_door";
    PALE_OAK_TRAPDOOR = 562, Trapdoor, PALE_OAK_PLANKS, "苍白橡木活板门", "PALE OAK TRAPDOOR", "pale_oak_trapdoor";
    POPLAR_STAIRS = 563, Stairs, POPLAR_PLANKS, "杨木楼梯", "POPLAR STAIRS", "poplar_stairs";
    POPLAR_SLAB = 564, Slab, POPLAR_PLANKS, "杨木台阶", "POPLAR SLAB", "poplar_slab";
    POPLAR_FENCE = 565, Fence, POPLAR_PLANKS, "杨木栅栏", "POPLAR FENCE", "poplar_fence";
    POPLAR_FENCE_GATE = 566, Gate, POPLAR_PLANKS, "杨木栅栏门", "POPLAR FENCE GATE", "poplar_fence_gate";
    POPLAR_DOOR = 567, Door, POPLAR_PLANKS, "杨木门", "POPLAR DOOR", "poplar_door";
    POPLAR_TRAPDOOR = 568, Trapdoor, POPLAR_PLANKS, "杨木活板门", "POPLAR TRAPDOOR", "poplar_trapdoor";
    BAMBOO_STAIRS = 569, Stairs, BAMBOO_PLANKS, "竹楼梯", "BAMBOO STAIRS", "bamboo_stairs";
    BAMBOO_SLAB = 570, Slab, BAMBOO_PLANKS, "竹台阶", "BAMBOO SLAB", "bamboo_slab";
    BAMBOO_FENCE = 571, Fence, BAMBOO_PLANKS, "竹栅栏", "BAMBOO FENCE", "bamboo_fence";
    BAMBOO_FENCE_GATE = 572, Gate, BAMBOO_PLANKS, "竹栅栏门", "BAMBOO FENCE GATE", "bamboo_fence_gate";
    BAMBOO_DOOR = 573, Door, BAMBOO_PLANKS, "竹门", "BAMBOO DOOR", "bamboo_door";
    BAMBOO_TRAPDOOR = 574, Trapdoor, BAMBOO_PLANKS, "竹活板门", "BAMBOO TRAPDOOR", "bamboo_trapdoor";
    CRIMSON_STAIRS = 575, Stairs, CRIMSON_PLANKS, "绯红木楼梯", "CRIMSON STAIRS", "crimson_stairs";
    CRIMSON_SLAB = 576, Slab, CRIMSON_PLANKS, "绯红木台阶", "CRIMSON SLAB", "crimson_slab";
    CRIMSON_FENCE = 577, Fence, CRIMSON_PLANKS, "绯红木栅栏", "CRIMSON FENCE", "crimson_fence";
    CRIMSON_FENCE_GATE = 578, Gate, CRIMSON_PLANKS, "绯红木栅栏门", "CRIMSON FENCE GATE", "crimson_fence_gate";
    CRIMSON_DOOR = 579, Door, CRIMSON_PLANKS, "绯红木门", "CRIMSON DOOR", "crimson_door";
    CRIMSON_TRAPDOOR = 580, Trapdoor, CRIMSON_PLANKS, "绯红木活板门", "CRIMSON TRAPDOOR", "crimson_trapdoor";
    WARPED_STAIRS = 581, Stairs, WARPED_PLANKS, "诡异木楼梯", "WARPED STAIRS", "warped_stairs";
    WARPED_SLAB = 582, Slab, WARPED_PLANKS, "诡异木台阶", "WARPED SLAB", "warped_slab";
    WARPED_FENCE = 583, Fence, WARPED_PLANKS, "诡异木栅栏", "WARPED FENCE", "warped_fence";
    WARPED_FENCE_GATE = 584, Gate, WARPED_PLANKS, "诡异木栅栏门", "WARPED FENCE GATE", "warped_fence_gate";
    WARPED_DOOR = 585, Door, WARPED_PLANKS, "诡异木门", "WARPED DOOR", "warped_door";
    WARPED_TRAPDOOR = 586, Trapdoor, WARPED_PLANKS, "诡异木活板门", "WARPED TRAPDOOR", "warped_trapdoor";
    BAMBOO_MOSAIC_STAIRS = 587, Stairs, BAMBOO_MOSAIC, "竹马赛克楼梯", "BAMBOO MOSAIC STAIRS", "bamboo_mosaic_stairs";
    BAMBOO_MOSAIC_SLAB = 588, Slab, BAMBOO_MOSAIC, "竹马赛克台阶", "BAMBOO MOSAIC SLAB", "bamboo_mosaic_slab";
    STONE_STAIRS = 589, Stairs, STONE, "石楼梯", "STONE STAIRS", "stone_stairs";
    STONE_SLAB = 590, Slab, STONE, "石台阶", "STONE SLAB", "stone_slab";
    SMOOTH_STONE_SLAB = 591, Slab, SMOOTH_STONE, "平滑石台阶", "SMOOTH STONE SLAB", "smooth_stone_slab";
    COBBLESTONE_STAIRS = 592, Stairs, COBBLE, "圆石楼梯", "COBBLESTONE STAIRS", "cobblestone_stairs";
    COBBLESTONE_SLAB = 593, Slab, COBBLE, "圆石台阶", "COBBLESTONE SLAB", "cobblestone_slab";
    COBBLESTONE_WALL = 594, Wall, COBBLE, "圆石墙", "COBBLESTONE WALL", "cobblestone_wall";
    MOSSY_COBBLESTONE_STAIRS = 595, Stairs, MOSSY_COBBLE, "苔石楼梯", "MOSSY COBBLESTONE STAIRS", "mossy_cobblestone_stairs";
    MOSSY_COBBLESTONE_SLAB = 596, Slab, MOSSY_COBBLE, "苔石台阶", "MOSSY COBBLESTONE SLAB", "mossy_cobblestone_slab";
    MOSSY_COBBLESTONE_WALL = 597, Wall, MOSSY_COBBLE, "苔石墙", "MOSSY COBBLESTONE WALL", "mossy_cobblestone_wall";
    STONE_BRICK_STAIRS = 598, Stairs, STONE_BRICKS, "石砖楼梯", "STONE BRICK STAIRS", "stone_brick_stairs";
    STONE_BRICK_SLAB = 599, Slab, STONE_BRICKS, "石砖台阶", "STONE BRICK SLAB", "stone_brick_slab";
    STONE_BRICK_WALL = 600, Wall, STONE_BRICKS, "石砖墙", "STONE BRICK WALL", "stone_brick_wall";
    MOSSY_STONE_BRICK_STAIRS = 601, Stairs, MOSSY_STONE_BRICKS, "苔石砖楼梯", "MOSSY STONE BRICK STAIRS", "mossy_stone_brick_stairs";
    MOSSY_STONE_BRICK_SLAB = 602, Slab, MOSSY_STONE_BRICKS, "苔石砖台阶", "MOSSY STONE BRICK SLAB", "mossy_stone_brick_slab";
    MOSSY_STONE_BRICK_WALL = 603, Wall, MOSSY_STONE_BRICKS, "苔石砖墙", "MOSSY STONE BRICK WALL", "mossy_stone_brick_wall";
    GRANITE_STAIRS = 604, Stairs, GRANITE, "花岗岩楼梯", "GRANITE STAIRS", "granite_stairs";
    GRANITE_SLAB = 605, Slab, GRANITE, "花岗岩台阶", "GRANITE SLAB", "granite_slab";
    GRANITE_WALL = 606, Wall, GRANITE, "花岗岩墙", "GRANITE WALL", "granite_wall";
    POLISHED_GRANITE_STAIRS = 607, Stairs, POLISHED_GRANITE, "磨制花岗岩楼梯", "POLISHED GRANITE STAIRS", "polished_granite_stairs";
    POLISHED_GRANITE_SLAB = 608, Slab, POLISHED_GRANITE, "磨制花岗岩台阶", "POLISHED GRANITE SLAB", "polished_granite_slab";
    DIORITE_STAIRS = 609, Stairs, DIORITE, "闪长岩楼梯", "DIORITE STAIRS", "diorite_stairs";
    DIORITE_SLAB = 610, Slab, DIORITE, "闪长岩台阶", "DIORITE SLAB", "diorite_slab";
    DIORITE_WALL = 611, Wall, DIORITE, "闪长岩墙", "DIORITE WALL", "diorite_wall";
    POLISHED_DIORITE_STAIRS = 612, Stairs, POLISHED_DIORITE, "磨制闪长岩楼梯", "POLISHED DIORITE STAIRS", "polished_diorite_stairs";
    POLISHED_DIORITE_SLAB = 613, Slab, POLISHED_DIORITE, "磨制闪长岩台阶", "POLISHED DIORITE SLAB", "polished_diorite_slab";
    ANDESITE_STAIRS = 614, Stairs, ANDESITE, "安山岩楼梯", "ANDESITE STAIRS", "andesite_stairs";
    ANDESITE_SLAB = 615, Slab, ANDESITE, "安山岩台阶", "ANDESITE SLAB", "andesite_slab";
    ANDESITE_WALL = 616, Wall, ANDESITE, "安山岩墙", "ANDESITE WALL", "andesite_wall";
    POLISHED_ANDESITE_STAIRS = 617, Stairs, POLISHED_ANDESITE, "磨制安山岩楼梯", "POLISHED ANDESITE STAIRS", "polished_andesite_stairs";
    POLISHED_ANDESITE_SLAB = 618, Slab, POLISHED_ANDESITE, "磨制安山岩台阶", "POLISHED ANDESITE SLAB", "polished_andesite_slab";
    COBBLED_DEEPSLATE_STAIRS = 619, Stairs, COBBLED_DEEPSLATE, "深板岩圆石楼梯", "COBBLED DEEPSLATE STAIRS", "cobbled_deepslate_stairs";
    COBBLED_DEEPSLATE_SLAB = 620, Slab, COBBLED_DEEPSLATE, "深板岩圆石台阶", "COBBLED DEEPSLATE SLAB", "cobbled_deepslate_slab";
    COBBLED_DEEPSLATE_WALL = 621, Wall, COBBLED_DEEPSLATE, "深板岩圆石墙", "COBBLED DEEPSLATE WALL", "cobbled_deepslate_wall";
    POLISHED_DEEPSLATE_STAIRS = 622, Stairs, POLISHED_DEEPSLATE, "磨制深板岩楼梯", "POLISHED DEEPSLATE STAIRS", "polished_deepslate_stairs";
    POLISHED_DEEPSLATE_SLAB = 623, Slab, POLISHED_DEEPSLATE, "磨制深板岩台阶", "POLISHED DEEPSLATE SLAB", "polished_deepslate_slab";
    POLISHED_DEEPSLATE_WALL = 624, Wall, POLISHED_DEEPSLATE, "磨制深板岩墙", "POLISHED DEEPSLATE WALL", "polished_deepslate_wall";
    DEEPSLATE_BRICK_STAIRS = 625, Stairs, DEEPSLATE_BRICKS, "深板岩砖楼梯", "DEEPSLATE BRICK STAIRS", "deepslate_brick_stairs";
    DEEPSLATE_BRICK_SLAB = 626, Slab, DEEPSLATE_BRICKS, "深板岩砖台阶", "DEEPSLATE BRICK SLAB", "deepslate_brick_slab";
    DEEPSLATE_BRICK_WALL = 627, Wall, DEEPSLATE_BRICKS, "深板岩砖墙", "DEEPSLATE BRICK WALL", "deepslate_brick_wall";
    DEEPSLATE_TILE_STAIRS = 628, Stairs, DEEPSLATE_TILES, "深板岩瓦楼梯", "DEEPSLATE TILE STAIRS", "deepslate_tile_stairs";
    DEEPSLATE_TILE_SLAB = 629, Slab, DEEPSLATE_TILES, "深板岩瓦台阶", "DEEPSLATE TILE SLAB", "deepslate_tile_slab";
    DEEPSLATE_TILE_WALL = 630, Wall, DEEPSLATE_TILES, "深板岩瓦墙", "DEEPSLATE TILE WALL", "deepslate_tile_wall";
    TUFF_STAIRS = 631, Stairs, TUFF, "凝灰岩楼梯", "TUFF STAIRS", "tuff_stairs";
    TUFF_SLAB = 632, Slab, TUFF, "凝灰岩台阶", "TUFF SLAB", "tuff_slab";
    TUFF_WALL = 633, Wall, TUFF, "凝灰岩墙", "TUFF WALL", "tuff_wall";
    POLISHED_TUFF_STAIRS = 634, Stairs, POLISHED_TUFF, "磨制凝灰岩楼梯", "POLISHED TUFF STAIRS", "polished_tuff_stairs";
    POLISHED_TUFF_SLAB = 635, Slab, POLISHED_TUFF, "磨制凝灰岩台阶", "POLISHED TUFF SLAB", "polished_tuff_slab";
    POLISHED_TUFF_WALL = 636, Wall, POLISHED_TUFF, "磨制凝灰岩墙", "POLISHED TUFF WALL", "polished_tuff_wall";
    TUFF_BRICK_STAIRS = 637, Stairs, TUFF_BRICKS, "凝灰岩砖楼梯", "TUFF BRICK STAIRS", "tuff_brick_stairs";
    TUFF_BRICK_SLAB = 638, Slab, TUFF_BRICKS, "凝灰岩砖台阶", "TUFF BRICK SLAB", "tuff_brick_slab";
    TUFF_BRICK_WALL = 639, Wall, TUFF_BRICKS, "凝灰岩砖墙", "TUFF BRICK WALL", "tuff_brick_wall";
    BRICK_STAIRS = 640, Stairs, BRICK, "红砖楼梯", "BRICK STAIRS", "brick_stairs";
    BRICK_SLAB = 641, Slab, BRICK, "红砖台阶", "BRICK SLAB", "brick_slab";
    BRICK_WALL = 642, Wall, BRICK, "红砖墙", "BRICK WALL", "brick_wall";
    MUD_BRICK_STAIRS = 643, Stairs, MUD_BRICKS, "泥砖楼梯", "MUD BRICK STAIRS", "mud_brick_stairs";
    MUD_BRICK_SLAB = 644, Slab, MUD_BRICKS, "泥砖台阶", "MUD BRICK SLAB", "mud_brick_slab";
    MUD_BRICK_WALL = 645, Wall, MUD_BRICKS, "泥砖墙", "MUD BRICK WALL", "mud_brick_wall";
    RESIN_BRICK_STAIRS = 646, Stairs, RESIN_BRICKS, "树脂砖楼梯", "RESIN BRICK STAIRS", "resin_brick_stairs";
    RESIN_BRICK_SLAB = 647, Slab, RESIN_BRICKS, "树脂砖台阶", "RESIN BRICK SLAB", "resin_brick_slab";
    RESIN_BRICK_WALL = 648, Wall, RESIN_BRICKS, "树脂砖墙", "RESIN BRICK WALL", "resin_brick_wall";
    SANDSTONE_STAIRS = 649, Stairs, SANDSTONE, "砂岩楼梯", "SANDSTONE STAIRS", "sandstone_stairs";
    SANDSTONE_SLAB = 650, Slab, SANDSTONE, "砂岩台阶", "SANDSTONE SLAB", "sandstone_slab";
    SANDSTONE_WALL = 651, Wall, SANDSTONE, "砂岩墙", "SANDSTONE WALL", "sandstone_wall";
    SMOOTH_SANDSTONE_STAIRS = 652, Stairs, SMOOTH_SANDSTONE, "平滑砂岩楼梯", "SMOOTH SANDSTONE STAIRS", "smooth_sandstone_stairs";
    SMOOTH_SANDSTONE_SLAB = 653, Slab, SMOOTH_SANDSTONE, "平滑砂岩台阶", "SMOOTH SANDSTONE SLAB", "smooth_sandstone_slab";
    CUT_SANDSTONE_SLAB = 654, Slab, CUT_SANDSTONE, "切制砂岩台阶", "CUT SANDSTONE SLAB", "cut_sandstone_slab";
    RED_SANDSTONE_STAIRS = 655, Stairs, RED_SANDSTONE, "红砂岩楼梯", "RED SANDSTONE STAIRS", "red_sandstone_stairs";
    RED_SANDSTONE_SLAB = 656, Slab, RED_SANDSTONE, "红砂岩台阶", "RED SANDSTONE SLAB", "red_sandstone_slab";
    RED_SANDSTONE_WALL = 657, Wall, RED_SANDSTONE, "红砂岩墙", "RED SANDSTONE WALL", "red_sandstone_wall";
    SMOOTH_RED_SANDSTONE_STAIRS = 658, Stairs, SMOOTH_RED_SANDSTONE, "平滑红砂岩楼梯", "SMOOTH RED SANDSTONE STAIRS", "smooth_red_sandstone_stairs";
    SMOOTH_RED_SANDSTONE_SLAB = 659, Slab, SMOOTH_RED_SANDSTONE, "平滑红砂岩台阶", "SMOOTH RED SANDSTONE SLAB", "smooth_red_sandstone_slab";
    CUT_RED_SANDSTONE_SLAB = 660, Slab, CUT_RED_SANDSTONE, "切制红砂岩台阶", "CUT RED SANDSTONE SLAB", "cut_red_sandstone_slab";
    PRISMARINE_STAIRS = 661, Stairs, PRISMARINE, "海晶石楼梯", "PRISMARINE STAIRS", "prismarine_stairs";
    PRISMARINE_SLAB = 662, Slab, PRISMARINE, "海晶石台阶", "PRISMARINE SLAB", "prismarine_slab";
    PRISMARINE_WALL = 663, Wall, PRISMARINE, "海晶石墙", "PRISMARINE WALL", "prismarine_wall";
    PRISMARINE_BRICK_STAIRS = 664, Stairs, PRISMARINE_BRICKS, "海晶石砖楼梯", "PRISMARINE BRICK STAIRS", "prismarine_brick_stairs";
    PRISMARINE_BRICK_SLAB = 665, Slab, PRISMARINE_BRICKS, "海晶石砖台阶", "PRISMARINE BRICK SLAB", "prismarine_brick_slab";
    DARK_PRISMARINE_STAIRS = 666, Stairs, DARK_PRISMARINE, "暗海晶石楼梯", "DARK PRISMARINE STAIRS", "dark_prismarine_stairs";
    DARK_PRISMARINE_SLAB = 667, Slab, DARK_PRISMARINE, "暗海晶石台阶", "DARK PRISMARINE SLAB", "dark_prismarine_slab";
    NETHER_BRICK_STAIRS = 668, Stairs, NETHER_BRICKS, "下界砖楼梯", "NETHER BRICK STAIRS", "nether_brick_stairs";
    NETHER_BRICK_SLAB = 669, Slab, NETHER_BRICKS, "下界砖台阶", "NETHER BRICK SLAB", "nether_brick_slab";
    NETHER_BRICK_WALL = 670, Wall, NETHER_BRICKS, "下界砖墙", "NETHER BRICK WALL", "nether_brick_wall";
    RED_NETHER_BRICK_STAIRS = 671, Stairs, RED_NETHER_BRICKS, "红色下界砖楼梯", "RED NETHER BRICK STAIRS", "red_nether_brick_stairs";
    RED_NETHER_BRICK_SLAB = 672, Slab, RED_NETHER_BRICKS, "红色下界砖台阶", "RED NETHER BRICK SLAB", "red_nether_brick_slab";
    RED_NETHER_BRICK_WALL = 673, Wall, RED_NETHER_BRICKS, "红色下界砖墙", "RED NETHER BRICK WALL", "red_nether_brick_wall";
    BLACKSTONE_STAIRS = 674, Stairs, BLACKSTONE, "黑石楼梯", "BLACKSTONE STAIRS", "blackstone_stairs";
    BLACKSTONE_SLAB = 675, Slab, BLACKSTONE, "黑石台阶", "BLACKSTONE SLAB", "blackstone_slab";
    BLACKSTONE_WALL = 676, Wall, BLACKSTONE, "黑石墙", "BLACKSTONE WALL", "blackstone_wall";
    POLISHED_BLACKSTONE_STAIRS = 677, Stairs, POLISHED_BLACKSTONE, "磨制黑石楼梯", "POLISHED BLACKSTONE STAIRS", "polished_blackstone_stairs";
    POLISHED_BLACKSTONE_SLAB = 678, Slab, POLISHED_BLACKSTONE, "磨制黑石台阶", "POLISHED BLACKSTONE SLAB", "polished_blackstone_slab";
    POLISHED_BLACKSTONE_WALL = 679, Wall, POLISHED_BLACKSTONE, "磨制黑石墙", "POLISHED BLACKSTONE WALL", "polished_blackstone_wall";
    POLISHED_BLACKSTONE_BRICK_STAIRS = 680, Stairs, POLISHED_BLACKSTONE_BRICKS, "磨制黑石砖楼梯", "POLISHED BLACKSTONE BRICK STAIRS", "polished_blackstone_brick_stairs";
    POLISHED_BLACKSTONE_BRICK_SLAB = 681, Slab, POLISHED_BLACKSTONE_BRICKS, "磨制黑石砖台阶", "POLISHED BLACKSTONE BRICK SLAB", "polished_blackstone_brick_slab";
    POLISHED_BLACKSTONE_BRICK_WALL = 682, Wall, POLISHED_BLACKSTONE_BRICKS, "磨制黑石砖墙", "POLISHED BLACKSTONE BRICK WALL", "polished_blackstone_brick_wall";
    END_STONE_BRICK_STAIRS = 683, Stairs, END_STONE_BRICKS, "末地石砖楼梯", "END STONE BRICK STAIRS", "end_stone_brick_stairs";
    END_STONE_BRICK_SLAB = 684, Slab, END_STONE_BRICKS, "末地石砖台阶", "END STONE BRICK SLAB", "end_stone_brick_slab";
    END_STONE_BRICK_WALL = 685, Wall, END_STONE_BRICKS, "末地石砖墙", "END STONE BRICK WALL", "end_stone_brick_wall";
    PURPUR_STAIRS = 686, Stairs, PURPUR_BLOCK, "紫珀楼梯", "PURPUR STAIRS", "purpur_stairs";
    PURPUR_SLAB = 687, Slab, PURPUR_BLOCK, "紫珀台阶", "PURPUR SLAB", "purpur_slab";
    QUARTZ_STAIRS = 688, Stairs, QUARTZ_BLOCK, "石英楼梯", "QUARTZ STAIRS", "quartz_stairs";
    QUARTZ_SLAB = 689, Slab, QUARTZ_BLOCK, "石英台阶", "QUARTZ SLAB", "quartz_slab";
    SMOOTH_QUARTZ_STAIRS = 690, Stairs, SMOOTH_QUARTZ, "平滑石英楼梯", "SMOOTH QUARTZ STAIRS", "smooth_quartz_stairs";
    SMOOTH_QUARTZ_SLAB = 691, Slab, SMOOTH_QUARTZ, "平滑石英台阶", "SMOOTH QUARTZ SLAB", "smooth_quartz_slab";
    CUT_COPPER_STAIRS = 692, Stairs, CUT_COPPER, "切制铜楼梯", "CUT COPPER STAIRS", "cut_copper_stairs";
    CUT_COPPER_SLAB = 693, Slab, CUT_COPPER, "切制铜台阶", "CUT COPPER SLAB", "cut_copper_slab";
    EXPOSED_CUT_COPPER_STAIRS = 694, Stairs, EXPOSED_CUT_COPPER, "斑驳的切制铜楼梯", "EXPOSED CUT COPPER STAIRS", "exposed_cut_copper_stairs";
    EXPOSED_CUT_COPPER_SLAB = 695, Slab, EXPOSED_CUT_COPPER, "斑驳的切制铜台阶", "EXPOSED CUT COPPER SLAB", "exposed_cut_copper_slab";
    WEATHERED_CUT_COPPER_STAIRS = 696, Stairs, WEATHERED_CUT_COPPER, "锈蚀的切制铜楼梯", "WEATHERED CUT COPPER STAIRS", "weathered_cut_copper_stairs";
    WEATHERED_CUT_COPPER_SLAB = 697, Slab, WEATHERED_CUT_COPPER, "锈蚀的切制铜台阶", "WEATHERED CUT COPPER SLAB", "weathered_cut_copper_slab";
    OXIDIZED_CUT_COPPER_STAIRS = 698, Stairs, OXIDIZED_CUT_COPPER, "氧化的切制铜楼梯", "OXIDIZED CUT COPPER STAIRS", "oxidized_cut_copper_stairs";
    OXIDIZED_CUT_COPPER_SLAB = 699, Slab, OXIDIZED_CUT_COPPER, "氧化的切制铜台阶", "OXIDIZED CUT COPPER SLAB", "oxidized_cut_copper_slab";
    CINNABAR_STAIRS = 700, Stairs, CINNABAR, "辰砂楼梯", "CINNABAR STAIRS", "cinnabar_stairs";
    CINNABAR_SLAB = 701, Slab, CINNABAR, "辰砂台阶", "CINNABAR SLAB", "cinnabar_slab";
    CINNABAR_WALL = 702, Wall, CINNABAR, "辰砂墙", "CINNABAR WALL", "cinnabar_wall";
    POLISHED_CINNABAR_STAIRS = 703, Stairs, POLISHED_CINNABAR, "磨制辰砂楼梯", "POLISHED CINNABAR STAIRS", "polished_cinnabar_stairs";
    POLISHED_CINNABAR_SLAB = 704, Slab, POLISHED_CINNABAR, "磨制辰砂台阶", "POLISHED CINNABAR SLAB", "polished_cinnabar_slab";
    POLISHED_CINNABAR_WALL = 705, Wall, POLISHED_CINNABAR, "磨制辰砂墙", "POLISHED CINNABAR WALL", "polished_cinnabar_wall";
    CINNABAR_BRICK_STAIRS = 706, Stairs, CINNABAR_BRICKS, "辰砂砖楼梯", "CINNABAR BRICK STAIRS", "cinnabar_brick_stairs";
    CINNABAR_BRICK_SLAB = 707, Slab, CINNABAR_BRICKS, "辰砂砖台阶", "CINNABAR BRICK SLAB", "cinnabar_brick_slab";
    CINNABAR_BRICK_WALL = 708, Wall, CINNABAR_BRICKS, "辰砂砖墙", "CINNABAR BRICK WALL", "cinnabar_brick_wall";
    SULFUR_STAIRS = 709, Stairs, SULFUR, "硫磺楼梯", "SULFUR STAIRS", "sulfur_stairs";
    SULFUR_SLAB = 710, Slab, SULFUR, "硫磺台阶", "SULFUR SLAB", "sulfur_slab";
    SULFUR_WALL = 711, Wall, SULFUR, "硫磺墙", "SULFUR WALL", "sulfur_wall";
    POLISHED_SULFUR_STAIRS = 712, Stairs, POLISHED_SULFUR, "磨制硫磺楼梯", "POLISHED SULFUR STAIRS", "polished_sulfur_stairs";
    POLISHED_SULFUR_SLAB = 713, Slab, POLISHED_SULFUR, "磨制硫磺台阶", "POLISHED SULFUR SLAB", "polished_sulfur_slab";
    POLISHED_SULFUR_WALL = 714, Wall, POLISHED_SULFUR, "磨制硫磺墙", "POLISHED SULFUR WALL", "polished_sulfur_wall";
    SULFUR_BRICK_STAIRS = 715, Stairs, SULFUR_BRICKS, "硫磺砖楼梯", "SULFUR BRICK STAIRS", "sulfur_brick_stairs";
    SULFUR_BRICK_SLAB = 716, Slab, SULFUR_BRICKS, "硫磺砖台阶", "SULFUR BRICK SLAB", "sulfur_brick_slab";
    SULFUR_BRICK_WALL = 717, Wall, SULFUR_BRICKS, "硫磺砖墙", "SULFUR BRICK WALL", "sulfur_brick_wall";
    CALCITE_STAIRS = 718, Stairs, CALCITE, "方解石楼梯", "CALCITE STAIRS", "calcite_stairs";
    CALCITE_SLAB = 719, Slab, CALCITE, "方解石台阶", "CALCITE SLAB", "calcite_slab";
    CALCITE_WALL = 720, Wall, CALCITE, "方解石墙", "CALCITE WALL", "calcite_wall";
    POLISHED_CALCITE_STAIRS = 721, Stairs, POLISHED_CALCITE, "磨制方解石楼梯", "POLISHED CALCITE STAIRS", "polished_calcite_stairs";
    POLISHED_CALCITE_SLAB = 722, Slab, POLISHED_CALCITE, "磨制方解石台阶", "POLISHED CALCITE SLAB", "polished_calcite_slab";
    POLISHED_CALCITE_WALL = 723, Wall, POLISHED_CALCITE, "磨制方解石墙", "POLISHED CALCITE WALL", "polished_calcite_wall";
    POLISHED_CALCITE_BRICK_STAIRS = 724, Stairs, POLISHED_CALCITE_BRICKS, "磨制方解石砖楼梯", "POLISHED CALCITE BRICK STAIRS", "polished_calcite_brick_stairs";
    POLISHED_CALCITE_BRICK_SLAB = 725, Slab, POLISHED_CALCITE_BRICKS, "磨制方解石砖台阶", "POLISHED CALCITE BRICK SLAB", "polished_calcite_brick_slab";
    POLISHED_CALCITE_BRICK_WALL = 726, Wall, POLISHED_CALCITE_BRICKS, "磨制方解石砖墙", "POLISHED CALCITE BRICK WALL", "polished_calcite_brick_wall";
    SNOW_BRICK_STAIRS = 727, Stairs, SNOW_BRICKS, "雪砖楼梯", "SNOW BRICK STAIRS", "snow_brick_stairs";
    SNOW_BRICK_SLAB = 728, Slab, SNOW_BRICKS, "雪砖台阶", "SNOW BRICK SLAB", "snow_brick_slab";
    SNOW_BRICK_WALL = 729, Wall, SNOW_BRICKS, "雪砖墙", "SNOW BRICK WALL", "snow_brick_wall";
    PACKED_ICE_BRICK_STAIRS = 730, Stairs, PACKED_ICE_BRICKS, "浮冰砖楼梯", "PACKED ICE BRICK STAIRS", "packed_ice_brick_stairs";
    PACKED_ICE_BRICK_SLAB = 731, Slab, PACKED_ICE_BRICKS, "浮冰砖台阶", "PACKED ICE BRICK SLAB", "packed_ice_brick_slab";
    PACKED_ICE_BRICK_WALL = 732, Wall, PACKED_ICE_BRICKS, "浮冰砖墙", "PACKED ICE BRICK WALL", "packed_ice_brick_wall";
    NETHER_BRICK_FENCE = 733, Fence, NETHER_BRICKS, "下界砖栅栏", "NETHER BRICK FENCE", "nether_brick_fence";
    IRON_DOOR = 734, Door, IRON_BLOCK, "铁门", "IRON DOOR", "iron_door";
    IRON_TRAPDOOR = 735, Trapdoor, IRON_BLOCK, "铁活板门", "IRON TRAPDOOR", "iron_trapdoor";
    COPPER_DOOR = 736, Door, COPPER_BLOCK, "铜门", "COPPER DOOR", "copper_door";
    COPPER_TRAPDOOR = 737, Trapdoor, COPPER_BLOCK, "铜活板门", "COPPER TRAPDOOR", "copper_trapdoor";
    EXPOSED_COPPER_DOOR = 738, Door, EXPOSED_COPPER, "斑驳的铜门", "EXPOSED COPPER DOOR", "exposed_copper_door";
    EXPOSED_COPPER_TRAPDOOR = 739, Trapdoor, EXPOSED_COPPER, "斑驳的铜活板门", "EXPOSED COPPER TRAPDOOR", "exposed_copper_trapdoor";
    WEATHERED_COPPER_DOOR = 740, Door, WEATHERED_COPPER, "锈蚀的铜门", "WEATHERED COPPER DOOR", "weathered_copper_door";
    WEATHERED_COPPER_TRAPDOOR = 741, Trapdoor, WEATHERED_COPPER, "锈蚀的铜活板门", "WEATHERED COPPER TRAPDOOR", "weathered_copper_trapdoor";
    OXIDIZED_COPPER_DOOR = 742, Door, OXIDIZED_COPPER, "氧化的铜门", "OXIDIZED COPPER DOOR", "oxidized_copper_door";
    OXIDIZED_COPPER_TRAPDOOR = 743, Trapdoor, OXIDIZED_COPPER, "氧化的铜活板门", "OXIDIZED COPPER TRAPDOOR", "oxidized_copper_trapdoor";
    GLASS_PANE = 744, Pane, GLASS, "玻璃板", "GLASS PANE", "glass_pane";
    WHITE_STAINED_GLASS_PANE = 745, Pane, WHITE_STAINED_GLASS, "白色染色玻璃板", "WHITE STAINED GLASS PANE", "white_stained_glass_pane";
    ORANGE_STAINED_GLASS_PANE = 746, Pane, ORANGE_STAINED_GLASS, "橙色染色玻璃板", "ORANGE STAINED GLASS PANE", "orange_stained_glass_pane";
    MAGENTA_STAINED_GLASS_PANE = 747, Pane, MAGENTA_STAINED_GLASS, "品红色染色玻璃板", "MAGENTA STAINED GLASS PANE", "magenta_stained_glass_pane";
    LIGHT_BLUE_STAINED_GLASS_PANE = 748, Pane, LIGHT_BLUE_STAINED_GLASS, "淡蓝色染色玻璃板", "LIGHT BLUE STAINED GLASS PANE", "light_blue_stained_glass_pane";
    YELLOW_STAINED_GLASS_PANE = 749, Pane, YELLOW_STAINED_GLASS, "黄色染色玻璃板", "YELLOW STAINED GLASS PANE", "yellow_stained_glass_pane";
    LIME_STAINED_GLASS_PANE = 750, Pane, LIME_STAINED_GLASS, "黄绿色染色玻璃板", "LIME STAINED GLASS PANE", "lime_stained_glass_pane";
    PINK_STAINED_GLASS_PANE = 751, Pane, PINK_STAINED_GLASS, "粉红色染色玻璃板", "PINK STAINED GLASS PANE", "pink_stained_glass_pane";
    GRAY_STAINED_GLASS_PANE = 752, Pane, GRAY_STAINED_GLASS, "灰色染色玻璃板", "GRAY STAINED GLASS PANE", "gray_stained_glass_pane";
    LIGHT_GRAY_STAINED_GLASS_PANE = 753, Pane, LIGHT_GRAY_STAINED_GLASS, "淡灰色染色玻璃板", "LIGHT GRAY STAINED GLASS PANE", "light_gray_stained_glass_pane";
    CYAN_STAINED_GLASS_PANE = 754, Pane, CYAN_STAINED_GLASS, "青色染色玻璃板", "CYAN STAINED GLASS PANE", "cyan_stained_glass_pane";
    PURPLE_STAINED_GLASS_PANE = 755, Pane, PURPLE_STAINED_GLASS, "紫色染色玻璃板", "PURPLE STAINED GLASS PANE", "purple_stained_glass_pane";
    BLUE_STAINED_GLASS_PANE = 756, Pane, BLUE_STAINED_GLASS, "蓝色染色玻璃板", "BLUE STAINED GLASS PANE", "blue_stained_glass_pane";
    BROWN_STAINED_GLASS_PANE = 757, Pane, BROWN_STAINED_GLASS, "棕色染色玻璃板", "BROWN STAINED GLASS PANE", "brown_stained_glass_pane";
    GREEN_STAINED_GLASS_PANE = 758, Pane, GREEN_STAINED_GLASS, "绿色染色玻璃板", "GREEN STAINED GLASS PANE", "green_stained_glass_pane";
    RED_STAINED_GLASS_PANE = 759, Pane, RED_STAINED_GLASS, "红色染色玻璃板", "RED STAINED GLASS PANE", "red_stained_glass_pane";
    BLACK_STAINED_GLASS_PANE = 760, Pane, BLACK_STAINED_GLASS, "黑色染色玻璃板", "BLACK STAINED GLASS PANE", "black_stained_glass_pane";
    IRON_BARS = 761, Pane, IRON_BLOCK, "铁栏杆", "IRON BARS", "iron_bars";
    COPPER_BARS = 762, Pane, COPPER_BLOCK, "铜栏杆", "COPPER BARS", "copper_bars";
    EXPOSED_COPPER_BARS = 763, Pane, EXPOSED_COPPER, "斑驳的铜栏杆", "EXPOSED COPPER BARS", "exposed_copper_bars";
    WEATHERED_COPPER_BARS = 764, Pane, WEATHERED_COPPER, "锈蚀的铜栏杆", "WEATHERED COPPER BARS", "weathered_copper_bars";
    OXIDIZED_COPPER_BARS = 765, Pane, OXIDIZED_COPPER, "氧化的铜栏杆", "OXIDIZED COPPER BARS", "oxidized_copper_bars";
}

#[inline]
pub const fn canonical(id: BlockId) -> BlockId {
    id & (ID_LIMIT - 1)
}

#[inline]
pub const fn state(id: BlockId) -> u8 {
    (id >> ID_BITS) as u8
}

#[inline]
pub const fn shape(id: BlockId) -> Shape {
    let key = canonical(id);
    if key < SHAPE_START || key >= BLOCK_COUNT {
        Shape::Cube
    } else {
        SHAPES[(key - SHAPE_START) as usize].kind
    }
}

#[inline]
pub const fn base_material(id: BlockId) -> BlockId {
    let key = canonical(id);
    if key < SHAPE_START || key >= BLOCK_COUNT {
        key
    } else {
        SHAPES[(key - SHAPE_START) as usize].base
    }
}

#[inline]
pub const fn with_state(id: BlockId, bits: u8) -> BlockId {
    if canonical(id) >= BLOCK_COUNT {
        return id;
    }
    canonical(id) | (((bits & shape(id).state_mask()) as BlockId) << ID_BITS)
}

pub(crate) fn lookup_shape(key: &str) -> Option<BlockId> {
    if let Some(tint) = key.strip_suffix("玻璃板") {
        for id in WHITE_STAINED_GLASS_PANE..=BLACK_STAINED_GLASS_PANE {
            let dye = def(id).name_zh.trim_end_matches("染色玻璃板");
            if tint == dye || tint == dye.trim_end_matches('色') {
                return Some(id);
            }
        }
    }
    SHAPES
        .iter()
        .find(|item| {
            let zh = item.definition.name_zh;
            item.key == key
                || zh == key
                || (key.is_ascii() && item.key.bytes().filter(|&b| b != b'_').eq(key.bytes()))
                || (!key.is_ascii() && zh.chars().filter(|&c| c != '的').eq(key.chars()))
        })
        .map(|item| item.definition.id)
}

const fn is_step(id: BlockId) -> bool {
    matches!(shape(id), Shape::Stairs | Shape::Slab)
}

const fn step_count() -> usize {
    let mut count = 0;
    let mut id = SHAPE_START;
    while id < BLOCK_COUNT {
        if is_step(id) {
            count += 1;
        }
        id += 1;
    }
    count
}

// A short curated first view shows the different silhouettes. Append the rest
// from the registry in material order, without maintaining a second catalog.
const fn tab<const N: usize>(steps: bool, featured: &[BlockId]) -> [BlockId; N] {
    let mut items = [0; N];
    let mut seen = [false; SHAPES.len()];
    let mut count = 0;
    while count < featured.len() {
        let id = featured[count];
        let index = (id - SHAPE_START) as usize;
        assert!(is_step(id) == steps && !seen[index]);
        items[count] = id;
        seen[index] = true;
        count += 1;
    }
    let mut id = SHAPE_START;
    while id < BLOCK_COUNT {
        if is_step(id) == steps && !seen[(id - SHAPE_START) as usize] {
            items[count] = id;
            count += 1;
        }
        id += 1;
    }
    assert!(count == N);
    items
}

pub(super) static STEPS: [BlockId; step_count()] = tab(
    true,
    &[
        OAK_STAIRS,
        STONE_BRICK_SLAB,
        CHERRY_STAIRS,
        DARK_PRISMARINE_SLAB,
        QUARTZ_STAIRS,
        RED_NETHER_BRICK_SLAB,
        BAMBOO_STAIRS,
        DEEPSLATE_TILE_SLAB,
        OXIDIZED_CUT_COPPER_STAIRS,
        OAK_SLAB,
        STONE_BRICK_STAIRS,
        CHERRY_SLAB,
        DARK_PRISMARINE_STAIRS,
        QUARTZ_SLAB,
        RED_NETHER_BRICK_STAIRS,
        BAMBOO_SLAB,
        DEEPSLATE_TILE_STAIRS,
        OXIDIZED_CUT_COPPER_SLAB,
    ],
);

pub(super) static OPENINGS: [BlockId; SHAPES.len() - step_count()] = tab(
    false,
    &[
        OAK_DOOR,
        GLASS_PANE,
        SPRUCE_FENCE,
        OAK_FENCE_GATE,
        BIRCH_TRAPDOOR,
        COBBLESTONE_WALL,
        IRON_BARS,
        CHERRY_DOOR,
        CYAN_STAINED_GLASS_PANE,
        OXIDIZED_COPPER_TRAPDOOR,
        NETHER_BRICK_FENCE,
        BRICK_WALL,
        IRON_DOOR,
        BAMBOO_FENCE_GATE,
        YELLOW_STAINED_GLASS_PANE,
        DARK_OAK_TRAPDOOR,
        MOSSY_STONE_BRICK_WALL,
        COPPER_BARS,
    ],
);
