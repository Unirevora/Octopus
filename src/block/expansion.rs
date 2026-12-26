//! Append-only material IDs. A single catalogue drives save IDs, labels,
//! command lookup, modern pack filenames and the procedural material finish.
use super::{make_def, BlockDef, BlockId};

pub const EXPANSION_START: BlockId = 101;

#[derive(Clone, Copy)]
pub(crate) enum DetailFinish {
    WashedStone,
    TrimmedStone,
    Engraved,
    Cracked,
    Gilded,
    Sapwood,
    BambooStalks,
    Hyphae,
    HammeredCopper,
    Aggregate,
    Molten,
    Resin,
    Cabinet,
    Bale,
    Glaze,
    Ore,
    Striations,
    Coral,
    Target,
    Barrel,
    Beehive,
    Speaker,
    Lodestone,
    Lamp,
    Pumpkin,
    Anchor,
    Bark,
    Bench,
    Books,
    Braced,
    Carving,
    Crafter,
    DarkLamp,
    Explosive,
    Fungus,
    Geode,
    Heart,
    Kiln,
    Mechanism,
    Nest,
    Piston,
    Planed,
    Roots,
    Sculk,
    Shulker,
    SoilCap,
    Suspicious,
    Technical,
}

#[derive(Clone, Copy)]
pub(crate) enum Finish {
    Granular,
    Polished,
    Veined,
    Crag,
    Strata,
    Bricks,
    Tiles,
    Chisel,
    Basalt,
    Pillar,
    Shards,
    Marble,
    Pores,
    Copper,
    CutCopper,
    Crystal,
    Planks,
    Bamboo,
    Mosaic,
    CherryLog,
    MangroveLog,
    Clay,
    Fissure,
    Cells,
    Lantern,
    Concrete,
    FiredClay,
    Detail(DetailFinish),
    Beam { source: BlockId, axis: u8 },
}

#[derive(Clone, Copy)]
pub(crate) struct MaterialSpec {
    pub definition: BlockDef,
    pub filenames: &'static [&'static str],
    pub finish: Finish,
    pub base_rgb: u32,
}

macro_rules! catalogue {
    ($( $id:ident = $number:literal, $zh:literal, $en:literal, $slug:literal, $finish:ident $(($detail:ident))?, $rgb:literal, $glow:literal; )+
        @beams $( $x:ident $z:ident = $first:literal, $source:ident, $label:literal, $english:literal, $slug_pair:literal; )+
    ) => {
        $(pub const $id: BlockId = $number;)+
        $(pub const $x: BlockId = $first; pub const $z: BlockId = $first + 1;)+
        pub fn orient_for_placement(id: BlockId, axis: u8) -> BlockId {
            match (id, axis) {
                $((super::$source, 0) => $x, (super::$source, 2) => $z,)+
                _ => id,
            }
        }
        pub(crate) const MATERIALS: &[MaterialSpec] = &[$(MaterialSpec {
            definition: make_def($id, $zh, $en, true, true, $glow),
            filenames: &[$slug], finish: Finish::$finish $((DetailFinish::$detail))?, base_rgb: $rgb,
        }),+,
        $(MaterialSpec {
            definition: make_def($x, concat!("东西向", $label), concat!($english, " X"), true, true, 0.0),
            filenames: &[concat!($slug_pair,"_x")], finish: Finish::Beam {source: super::$source, axis: 0}, base_rgb: 0,
        }, MaterialSpec {
            definition: make_def($z, concat!("南北向", $label), concat!($english, " Z"), true, true, 0.0),
            filenames: &[concat!($slug_pair,"_z")], finish: Finish::Beam {source: super::$source, axis: 2}, base_rgb: 0,
        }),+];
    };
}

catalogue! {
    GRANITE = 101, "花岗岩", "GRANITE", "granite", Granular, 0x9d6e5a, 0.0;
    POLISHED_GRANITE = 102, "磨制花岗岩", "POLISHED GRANITE", "polished_granite", Polished, 0xa37867, 0.0;
    DIORITE = 103, "闪长岩", "DIORITE", "diorite", Granular, 0xc3c1bd, 0.0;
    POLISHED_DIORITE = 104, "磨制闪长岩", "POLISHED DIORITE", "polished_diorite", Polished, 0xbcbeb9, 0.0;
    ANDESITE = 105, "安山岩", "ANDESITE", "andesite", Granular, 0x777b78, 0.0;
    POLISHED_ANDESITE = 106, "磨制安山岩", "POLISHED ANDESITE", "polished_andesite", Polished, 0x858984, 0.0;
    CALCITE = 107, "方解石", "CALCITE", "calcite", Veined, 0xdedbd1, 0.0;
    TUFF = 108, "凝灰岩", "TUFF", "tuff", Crag, 0x666b60, 0.0;
    SMOOTH_BASALT = 109, "平滑玄武岩", "SMOOTH BASALT", "smooth_basalt", Strata, 0x484447, 0.0;
    DEEPSLATE = 110, "深板岩", "DEEPSLATE", "deepslate", Strata, 0x51505a, 0.0;
    COBBLED_DEEPSLATE = 111, "深板岩圆石", "COBBLED DEEPSLATE", "cobbled_deepslate", Crag, 0x52515c, 0.0;
    POLISHED_DEEPSLATE = 112, "磨制深板岩", "POLISHED DEEPSLATE", "polished_deepslate", Polished, 0x50515b, 0.0;
    DEEPSLATE_BRICKS = 113, "深板岩砖", "DEEPSLATE BRICKS", "deepslate_bricks", Bricks, 0x50505a, 0.0;
    DEEPSLATE_TILES = 114, "深板岩瓦", "DEEPSLATE TILES", "deepslate_tiles", Tiles, 0x383945, 0.0;
    CHISELED_DEEPSLATE = 115, "錾制深板岩", "CHISELED DEEPSLATE", "chiseled_deepslate", Chisel, 0x52515c, 0.0;
    BASALT = 116, "玄武岩", "BASALT", "basalt", Basalt, 0x555258, 0.0;
    POLISHED_BASALT = 117, "磨制玄武岩", "POLISHED BASALT", "polished_basalt", Pillar, 0x6e6d75, 0.0;
    BLACKSTONE = 118, "黑石", "BLACKSTONE", "blackstone", Crag, 0x322b39, 0.0;
    PRISMARINE = 119, "海晶石", "PRISMARINE", "prismarine", Shards, 0x629d90, 0.0;
    PRISMARINE_BRICKS = 120, "海晶石砖", "PRISMARINE BRICKS", "prismarine_bricks", Bricks, 0x68aca0, 0.0;
    DARK_PRISMARINE = 121, "暗海晶石", "DARK PRISMARINE", "dark_prismarine", Tiles, 0x395d56, 0.0;
    QUARTZ_BLOCK = 122, "石英块", "QUARTZ BLOCK", "quartz_block", Marble, 0xe8e1d7, 0.0;
    QUARTZ_BRICKS = 123, "石英砖", "QUARTZ BRICKS", "quartz_bricks", Bricks, 0xe2dacd, 0.0;
    QUARTZ_PILLAR = 124, "石英柱", "QUARTZ PILLAR", "quartz_pillar", Pillar, 0xe9e1d5, 0.0;
    SMOOTH_QUARTZ = 125, "平滑石英块", "SMOOTH QUARTZ", "smooth_quartz", Polished, 0xe5dfd5, 0.0;
    END_STONE = 126, "末地石", "END STONE", "end_stone", Pores, 0xd8d994, 0.0;
    END_STONE_BRICKS = 127, "末地石砖", "END STONE BRICKS", "end_stone_bricks", Bricks, 0xd6d494, 0.0;
    COPPER_BLOCK = 128, "铜块", "COPPER BLOCK", "copper_block", Copper, 0xbf724f, 0.0;
    EXPOSED_COPPER = 129, "斑驳的铜块", "EXPOSED COPPER", "exposed_copper", Copper, 0xaa8068, 0.0;
    WEATHERED_COPPER = 130, "锈蚀的铜块", "WEATHERED COPPER", "weathered_copper", Copper, 0x68a38c, 0.0;
    OXIDIZED_COPPER = 131, "氧化的铜块", "OXIDIZED COPPER", "oxidized_copper", Copper, 0x4d9980, 0.0;
    CUT_COPPER = 132, "切制铜块", "CUT COPPER", "cut_copper", CutCopper, 0xc87853, 0.0;
    EXPOSED_CUT_COPPER = 133, "斑驳的切制铜块", "EXPOSED CUT COPPER", "exposed_cut_copper", CutCopper, 0xa18169, 0.0;
    WEATHERED_CUT_COPPER = 134, "锈蚀的切制铜块", "WEATHERED CUT COPPER", "weathered_cut_copper", CutCopper, 0x6c9a81, 0.0;
    OXIDIZED_CUT_COPPER = 135, "氧化的切制铜块", "OXIDIZED CUT COPPER", "oxidized_cut_copper", CutCopper, 0x4b907d, 0.0;
    AMETHYST_BLOCK = 136, "紫水晶块", "AMETHYST BLOCK", "amethyst_block", Crystal, 0x9677b6, 0.0;
    JUNGLE_PLANKS = 137, "丛林木板", "JUNGLE PLANKS", "jungle_planks", Planks, 0xa07851, 0.0;
    ACACIA_PLANKS = 138, "金合欢木板", "ACACIA PLANKS", "acacia_planks", Planks, 0xae603b, 0.0;
    DARK_OAK_PLANKS = 139, "深色橡木木板", "DARK OAK PLANKS", "dark_oak_planks", Planks, 0x513b24, 0.0;
    CHERRY_PLANKS = 140, "樱花木板", "CHERRY PLANKS", "cherry_planks", Planks, 0xe8bebc, 0.0;
    MANGROVE_PLANKS = 141, "红树木板", "MANGROVE PLANKS", "mangrove_planks", Planks, 0x77382f, 0.0;
    BAMBOO_PLANKS = 142, "竹板", "BAMBOO PLANKS", "bamboo_planks", Bamboo, 0xc2ab62, 0.0;
    BAMBOO_MOSAIC = 143, "竹马赛克", "BAMBOO MOSAIC", "bamboo_mosaic", Mosaic, 0xc7a762, 0.0;
    CHERRY_LOG = 144, "樱花原木", "CHERRY LOG", "cherry_log", CherryLog, 0x55404d, 0.0;
    MANGROVE_LOG = 145, "红树原木", "MANGROVE LOG", "mangrove_log", MangroveLog, 0x605041, 0.0;
    MUD = 146, "泥巴", "MUD", "mud", Clay, 0x433f4c, 0.0;
    PACKED_MUD = 147, "泥坯", "PACKED MUD", "packed_mud", Clay, 0x917054, 0.0;
    MUD_BRICKS = 148, "泥砖", "MUD BRICKS", "mud_bricks", Bricks, 0x88694e, 0.0;
    NETHERRACK = 149, "下界岩", "NETHERRACK", "netherrack", Crag, 0x733c3e, 0.0;
    NETHER_BRICKS = 150, "下界砖块", "NETHER BRICKS", "nether_bricks", Bricks, 0x44282e, 0.0;
    RED_NETHER_BRICKS = 151, "红色下界砖块", "RED NETHER BRICKS", "red_nether_bricks", Bricks, 0x763330, 0.0;
    CRYING_OBSIDIAN = 152, "哭泣的黑曜石", "CRYING OBSIDIAN", "crying_obsidian", Fissure, 0x30263f, 0.38;
    SHROOMLIGHT = 153, "菌光体", "SHROOMLIGHT", "shroomlight", Cells, 0xeba566, 0.94;
    OCHRE_FROGLIGHT = 154, "赭黄蛙明灯", "OCHRE FROGLIGHT", "ochre_froglight", Lantern, 0xeed8a4, 0.98;
    WHITE_CONCRETE = 155, "白色混凝土", "WHITE CONCRETE", "white_concrete", Concrete, 0xcfd1c9, 0.0;
    ORANGE_CONCRETE = 156, "橙色混凝土", "ORANGE CONCRETE", "orange_concrete", Concrete, 0xdf7220, 0.0;
    MAGENTA_CONCRETE = 157, "品红色混凝土", "MAGENTA CONCRETE", "magenta_concrete", Concrete, 0xaa379b, 0.0;
    LIGHT_BLUE_CONCRETE = 158, "淡蓝色混凝土", "LIGHT BLUE CONCRETE", "light_blue_concrete", Concrete, 0x3498c6, 0.0;
    YELLOW_CONCRETE = 159, "黄色混凝土", "YELLOW CONCRETE", "yellow_concrete", Concrete, 0xefb828, 0.0;
    LIME_CONCRETE = 160, "黄绿色混凝土", "LIME CONCRETE", "lime_concrete", Concrete, 0x69b02b, 0.0;
    PINK_CONCRETE = 161, "粉红色混凝土", "PINK CONCRETE", "pink_concrete", Concrete, 0xd9769d, 0.0;
    GRAY_CONCRETE = 162, "灰色混凝土", "GRAY CONCRETE", "gray_concrete", Concrete, 0x414447, 0.0;
    LIGHT_GRAY_CONCRETE = 163, "淡灰色混凝土", "LIGHT GRAY CONCRETE", "light_gray_concrete", Concrete, 0x8b9087, 0.0;
    CYAN_CONCRETE = 164, "青色混凝土", "CYAN CONCRETE", "cyan_concrete", Concrete, 0x22818d, 0.0;
    PURPLE_CONCRETE = 165, "紫色混凝土", "PURPLE CONCRETE", "purple_concrete", Concrete, 0x763ca5, 0.0;
    BLUE_CONCRETE = 166, "蓝色混凝土", "BLUE CONCRETE", "blue_concrete", Concrete, 0x3a48a0, 0.0;
    BROWN_CONCRETE = 167, "棕色混凝土", "BROWN CONCRETE", "brown_concrete", Concrete, 0x795338, 0.0;
    GREEN_CONCRETE = 168, "绿色混凝土", "GREEN CONCRETE", "green_concrete", Concrete, 0x516939, 0.0;
    RED_CONCRETE = 169, "红色混凝土", "RED CONCRETE", "red_concrete", Concrete, 0xab4334, 0.0;
    BLACK_CONCRETE = 170, "黑色混凝土", "BLACK CONCRETE", "black_concrete", Concrete, 0x24262b, 0.0;
    WHITE_TERRACOTTA = 171, "白色陶瓦", "WHITE TERRACOTTA", "white_terracotta", FiredClay, 0xd2b4a1, 0.0;
    ORANGE_TERRACOTTA = 172, "橙色陶瓦", "ORANGE TERRACOTTA", "orange_terracotta", FiredClay, 0xb6673f, 0.0;
    MAGENTA_TERRACOTTA = 173, "品红色陶瓦", "MAGENTA TERRACOTTA", "magenta_terracotta", FiredClay, 0x9f626f, 0.0;
    LIGHT_BLUE_TERRACOTTA = 174, "淡蓝色陶瓦", "LIGHT BLUE TERRACOTTA", "light_blue_terracotta", FiredClay, 0x777a94, 0.0;
    YELLOW_TERRACOTTA = 175, "黄色陶瓦", "YELLOW TERRACOTTA", "yellow_terracotta", FiredClay, 0xb78b48, 0.0;
    LIME_TERRACOTTA = 176, "黄绿色陶瓦", "LIME TERRACOTTA", "lime_terracotta", FiredClay, 0x74834a, 0.0;
    PINK_TERRACOTTA = 177, "粉红色陶瓦", "PINK TERRACOTTA", "pink_terracotta", FiredClay, 0xad706b, 0.0;
    GRAY_TERRACOTTA = 178, "灰色陶瓦", "GRAY TERRACOTTA", "gray_terracotta", FiredClay, 0x514442, 0.0;
    LIGHT_GRAY_TERRACOTTA = 179, "淡灰色陶瓦", "LIGHT GRAY TERRACOTTA", "light_gray_terracotta", FiredClay, 0x907e72, 0.0;
    CYAN_TERRACOTTA = 180, "青色陶瓦", "CYAN TERRACOTTA", "cyan_terracotta", FiredClay, 0x5b7271, 0.0;
    PURPLE_TERRACOTTA = 181, "紫色陶瓦", "PURPLE TERRACOTTA", "purple_terracotta", FiredClay, 0x806077, 0.0;
    BLUE_TERRACOTTA = 182, "蓝色陶瓦", "BLUE TERRACOTTA", "blue_terracotta", FiredClay, 0x565d78, 0.0;
    BROWN_TERRACOTTA = 183, "棕色陶瓦", "BROWN TERRACOTTA", "brown_terracotta", FiredClay, 0x715546, 0.0;
    GREEN_TERRACOTTA = 184, "绿色陶瓦", "GREEN TERRACOTTA", "green_terracotta", FiredClay, 0x616346, 0.0;
    RED_TERRACOTTA = 185, "红色陶瓦", "RED TERRACOTTA", "red_terracotta", FiredClay, 0x965a4b, 0.0;
    BLACK_TERRACOTTA = 186, "黑色陶瓦", "BLACK TERRACOTTA", "black_terracotta", FiredClay, 0x463a36, 0.0;

    // Legacy save IDs end at 254. Keep their order stable.
    POLISHED_TUFF = 187, "磨制凝灰岩", "POLISHED TUFF", "polished_tuff", Polished, 0x737976, 0.0;
    TUFF_BRICKS = 188, "凝灰岩砖", "TUFF BRICKS", "tuff_bricks", Bricks, 0x717c74, 0.0;
    CHISELED_TUFF = 189, "錾制凝灰岩", "CHISELED TUFF", "chiseled_tuff", Detail(Engraved), 0x81877d, 0.0;
    CHISELED_TUFF_BRICKS = 190, "錾制凝灰岩砖", "CHISELED TUFF BRICKS", "chiseled_tuff_bricks", Detail(Engraved), 0x727e72, 0.0;
    SMOOTH_SANDSTONE = 191, "平滑砂岩", "SMOOTH SANDSTONE", "smooth_sandstone", Detail(WashedStone), 0xd9c291, 0.0;
    CUT_SANDSTONE = 192, "切制砂岩", "CUT SANDSTONE", "cut_sandstone", Detail(TrimmedStone), 0xcfb483, 0.0;
    CHISELED_SANDSTONE = 193, "錾制砂岩", "CHISELED SANDSTONE", "chiseled_sandstone", Detail(Engraved), 0xdbc391, 0.0;
    SMOOTH_RED_SANDSTONE = 194, "平滑红砂岩", "SMOOTH RED SANDSTONE", "smooth_red_sandstone", Detail(WashedStone), 0xbd7241, 0.0;
    CUT_RED_SANDSTONE = 195, "切制红砂岩", "CUT RED SANDSTONE", "cut_red_sandstone", Detail(TrimmedStone), 0xbd713e, 0.0;
    CHISELED_RED_SANDSTONE = 196, "錾制红砂岩", "CHISELED RED SANDSTONE", "chiseled_red_sandstone", Detail(Engraved), 0xbb713f, 0.0;
    CHISELED_QUARTZ_BLOCK = 197, "錾制石英块", "CHISELED QUARTZ BLOCK", "chiseled_quartz_block", Detail(Engraved), 0xe8e2d7, 0.0;
    PURPUR_BLOCK = 198, "紫珀块", "PURPUR BLOCK", "purpur_block", Tiles, 0xae84b0, 0.0;
    PURPUR_PILLAR = 199, "紫珀柱", "PURPUR PILLAR", "purpur_pillar", Pillar, 0xb487b4, 0.0;
    POLISHED_BLACKSTONE = 200, "磨制黑石", "POLISHED BLACKSTONE", "polished_blackstone", Polished, 0x3b343f, 0.0;
    POLISHED_BLACKSTONE_BRICKS = 201, "磨制黑石砖", "POLISHED BLACKSTONE BRICKS", "polished_blackstone_bricks", Bricks, 0x3f3846, 0.0;
    CRACKED_POLISHED_BLACKSTONE_BRICKS = 202, "裂纹磨制黑石砖", "CRACKED POLISHED BLACKSTONE BRICKS", "cracked_polished_blackstone_bricks", Detail(Cracked), 0x463c49, 0.0;
    CHISELED_POLISHED_BLACKSTONE = 203, "錾制磨制黑石", "CHISELED POLISHED BLACKSTONE", "chiseled_polished_blackstone", Detail(Engraved), 0x453c4c, 0.0;
    GILDED_BLACKSTONE = 204, "镶金黑石", "GILDED BLACKSTONE", "gilded_blackstone", Detail(Gilded), 0x382f40, 0.0;
    STRIPPED_OAK_LOG = 205, "去皮橡木原木", "STRIPPED OAK LOG", "stripped_oak_log", Detail(Sapwood), 0xb49761, 0.0;
    STRIPPED_SPRUCE_LOG = 206, "去皮云杉原木", "STRIPPED SPRUCE LOG", "stripped_spruce_log", Detail(Sapwood), 0x7b5d3c, 0.0;
    STRIPPED_BIRCH_LOG = 207, "去皮白桦原木", "STRIPPED BIRCH LOG", "stripped_birch_log", Detail(Sapwood), 0xd7c698, 0.0;
    STRIPPED_JUNGLE_LOG = 208, "去皮丛林原木", "STRIPPED JUNGLE LOG", "stripped_jungle_log", Detail(Sapwood), 0xa98860, 0.0;
    STRIPPED_ACACIA_LOG = 209, "去皮金合欢原木", "STRIPPED ACACIA LOG", "stripped_acacia_log", Detail(Sapwood), 0xbd794c, 0.0;
    STRIPPED_DARK_OAK_LOG = 210, "去皮深色橡木原木", "STRIPPED DARK OAK LOG", "stripped_dark_oak_log", Detail(Sapwood), 0x644a32, 0.0;
    STRIPPED_CHERRY_LOG = 211, "去皮樱花原木", "STRIPPED CHERRY LOG", "stripped_cherry_log", Detail(Sapwood), 0xe0a7a7, 0.0;
    STRIPPED_MANGROVE_LOG = 212, "去皮红树原木", "STRIPPED MANGROVE LOG", "stripped_mangrove_log", Detail(Sapwood), 0xa55546, 0.0;
    BAMBOO_BLOCK = 213, "竹块", "BAMBOO BLOCK", "bamboo_block", Detail(BambooStalks), 0x94a155, 0.0;
    CRIMSON_PLANKS = 214, "绯红木板", "CRIMSON PLANKS", "crimson_planks", Planks, 0x7d3c5c, 0.0;
    WARPED_PLANKS = 215, "诡异木板", "WARPED PLANKS", "warped_planks", Planks, 0x337a75, 0.0;
    CRIMSON_STEM = 216, "绯红菌柄", "CRIMSON STEM", "crimson_stem", Detail(Hyphae), 0x5a293d, 0.0;
    WARPED_STEM = 217, "诡异菌柄", "WARPED STEM", "warped_stem", Detail(Hyphae), 0x3d4962, 0.0;
    STRIPPED_CRIMSON_STEM = 218, "去皮绯红菌柄", "STRIPPED CRIMSON STEM", "stripped_crimson_stem", Detail(Sapwood), 0x995168, 0.0;
    STRIPPED_WARPED_STEM = 219, "去皮诡异菌柄", "STRIPPED WARPED STEM", "stripped_warped_stem", Detail(Sapwood), 0x4d9289, 0.0;
    CRACKED_NETHER_BRICKS = 220, "裂纹下界砖块", "CRACKED NETHER BRICKS", "cracked_nether_bricks", Detail(Cracked), 0x552e37, 0.0;
    CHISELED_NETHER_BRICKS = 221, "錾制下界砖块", "CHISELED NETHER BRICKS", "chiseled_nether_bricks", Detail(Engraved), 0x53313f, 0.0;
    MAGMA_BLOCK = 222, "岩浆块", "MAGMA BLOCK", "magma_block", Detail(Molten), 0x49302b, 0.32;
    CHISELED_COPPER = 223, "雕纹铜块", "CHISELED COPPER", "chiseled_copper", Detail(HammeredCopper), 0xc87952, 0.0;
    EXPOSED_CHISELED_COPPER = 224, "斑驳的雕纹铜块", "EXPOSED CHISELED COPPER", "exposed_chiseled_copper", Detail(HammeredCopper), 0xa58265, 0.0;
    WEATHERED_CHISELED_COPPER = 225, "锈蚀的雕纹铜块", "WEATHERED CHISELED COPPER", "weathered_chiseled_copper", Detail(HammeredCopper), 0x679d82, 0.0;
    OXIDIZED_CHISELED_COPPER = 226, "氧化的雕纹铜块", "OXIDIZED CHISELED COPPER", "oxidized_chiseled_copper", Detail(HammeredCopper), 0x4a9381, 0.0;
    SMOOTH_STONE = 227, "平滑石头", "SMOOTH STONE", "smooth_stone", Detail(WashedStone), 0x9c9b97, 0.0;
    RAW_COPPER_BLOCK = 228, "粗铜块", "RAW COPPER BLOCK", "raw_copper_block", Detail(Aggregate), 0xaa654a, 0.0;
    RAW_IRON_BLOCK = 229, "粗铁块", "RAW IRON BLOCK", "raw_iron_block", Detail(Aggregate), 0xa48e7b, 0.0;
    RAW_GOLD_BLOCK = 230, "粗金块", "RAW GOLD BLOCK", "raw_gold_block", Detail(Aggregate), 0xd7a54a, 0.0;
    RESIN_BLOCK = 231, "树脂块", "RESIN BLOCK", "resin_block", Detail(Resin), 0xd86226, 0.0;
    RESIN_BRICKS = 232, "树脂砖块", "RESIN BRICKS", "resin_bricks", Bricks, 0xc65721, 0.0;
    CHISELED_RESIN_BRICKS = 233, "錾制树脂砖块", "CHISELED RESIN BRICKS", "chiseled_resin_bricks", Detail(Engraved), 0xc45522, 0.0;
    CHISELED_BOOKSHELF = 234, "雕纹书架", "CHISELED BOOKSHELF", "chiseled_bookshelf", Detail(Cabinet), 0xa87c48, 0.0;
    HAY_BLOCK = 235, "干草块", "HAY BLOCK", "hay_block", Detail(Bale), 0xb4a146, 0.0;
    DRIED_KELP_BLOCK = 236, "干海带块", "DRIED KELP BLOCK", "dried_kelp_block", Detail(Bale), 0x58634e, 0.0;
    VERDANT_FROGLIGHT = 237, "翠绿蛙明灯", "VERDANT FROGLIGHT", "verdant_froglight", Lantern, 0xcce2a9, 0.98;
    PEARLESCENT_FROGLIGHT = 238, "珠光蛙明灯", "PEARLESCENT FROGLIGHT", "pearlescent_froglight", Lantern, 0xe5c7e5, 0.98;
    WHITE_GLAZED_TERRACOTTA = 239, "白色带釉陶瓦", "WHITE GLAZED TERRACOTTA", "white_glazed_terracotta", Detail(Glaze), 0xdecba7, 0.0;
    ORANGE_GLAZED_TERRACOTTA = 240, "橙色带釉陶瓦", "ORANGE GLAZED TERRACOTTA", "orange_glazed_terracotta", Detail(Glaze), 0xd47735, 0.0;
    MAGENTA_GLAZED_TERRACOTTA = 241, "品红色带釉陶瓦", "MAGENTA GLAZED TERRACOTTA", "magenta_glazed_terracotta", Detail(Glaze), 0xa24592, 0.0;
    LIGHT_BLUE_GLAZED_TERRACOTTA = 242, "淡蓝色带釉陶瓦", "LIGHT BLUE GLAZED TERRACOTTA", "light_blue_glazed_terracotta", Detail(Glaze), 0x4889b1, 0.0;
    YELLOW_GLAZED_TERRACOTTA = 243, "黄色带釉陶瓦", "YELLOW GLAZED TERRACOTTA", "yellow_glazed_terracotta", Detail(Glaze), 0xd2a534, 0.0;
    LIME_GLAZED_TERRACOTTA = 244, "黄绿色带釉陶瓦", "LIME GLAZED TERRACOTTA", "lime_glazed_terracotta", Detail(Glaze), 0x84a237, 0.0;
    PINK_GLAZED_TERRACOTTA = 245, "粉红色带釉陶瓦", "PINK GLAZED TERRACOTTA", "pink_glazed_terracotta", Detail(Glaze), 0xcb798d, 0.0;
    GRAY_GLAZED_TERRACOTTA = 246, "灰色带釉陶瓦", "GRAY GLAZED TERRACOTTA", "gray_glazed_terracotta", Detail(Glaze), 0x4e5461, 0.0;
    LIGHT_GRAY_GLAZED_TERRACOTTA = 247, "淡灰色带釉陶瓦", "LIGHT GRAY GLAZED TERRACOTTA", "light_gray_glazed_terracotta", Detail(Glaze), 0x98a2a0, 0.0;
    CYAN_GLAZED_TERRACOTTA = 248, "青色带釉陶瓦", "CYAN GLAZED TERRACOTTA", "cyan_glazed_terracotta", Detail(Glaze), 0x36787e, 0.0;
    PURPLE_GLAZED_TERRACOTTA = 249, "紫色带釉陶瓦", "PURPLE GLAZED TERRACOTTA", "purple_glazed_terracotta", Detail(Glaze), 0x673d77, 0.0;
    BLUE_GLAZED_TERRACOTTA = 250, "蓝色带釉陶瓦", "BLUE GLAZED TERRACOTTA", "blue_glazed_terracotta", Detail(Glaze), 0x3e527f, 0.0;
    BROWN_GLAZED_TERRACOTTA = 251, "棕色带釉陶瓦", "BROWN GLAZED TERRACOTTA", "brown_glazed_terracotta", Detail(Glaze), 0x7e5339, 0.0;
    GREEN_GLAZED_TERRACOTTA = 252, "绿色带釉陶瓦", "GREEN GLAZED TERRACOTTA", "green_glazed_terracotta", Detail(Glaze), 0x53744e, 0.0;
    RED_GLAZED_TERRACOTTA = 253, "红色带釉陶瓦", "RED GLAZED TERRACOTTA", "red_glazed_terracotta", Detail(Glaze), 0xa33f3c, 0.0;
    BLACK_GLAZED_TERRACOTTA = 254, "黑色带釉陶瓦", "BLACK GLAZED TERRACOTTA", "black_glazed_terracotta", Detail(Glaze), 0x25283a, 0.0;

    // Extended materials have full cubes with opaque light masks. Dense
    // world storage uses one marker for all such IDs.
    COPPER_ORE = 255, "铜矿石", "COPPER ORE", "copper_ore", Detail(Ore), 0xd68051, 0.0;
    REDSTONE_ORE = 256, "红石矿石", "REDSTONE ORE", "redstone_ore", Detail(Ore), 0xce2924, 0.0;
    DEEPSLATE_COAL_ORE = 257, "深层煤矿石", "DEEPSLATE COAL ORE", "deepslate_coal_ore", Detail(Ore), 0x242329, 0.0;
    DEEPSLATE_IRON_ORE = 258, "深层铁矿石", "DEEPSLATE IRON ORE", "deepslate_iron_ore", Detail(Ore), 0xdcad8e, 0.0;
    DEEPSLATE_COPPER_ORE = 259, "深层铜矿石", "DEEPSLATE COPPER ORE", "deepslate_copper_ore", Detail(Ore), 0xd68051, 0.0;
    DEEPSLATE_GOLD_ORE = 260, "深层金矿石", "DEEPSLATE GOLD ORE", "deepslate_gold_ore", Detail(Ore), 0xf3bd43, 0.0;
    DEEPSLATE_REDSTONE_ORE = 261, "深层红石矿石", "DEEPSLATE REDSTONE ORE", "deepslate_redstone_ore", Detail(Ore), 0xce2924, 0.0;
    DEEPSLATE_EMERALD_ORE = 262, "深层绿宝石矿石", "DEEPSLATE EMERALD ORE", "deepslate_emerald_ore", Detail(Ore), 0x29ca78, 0.0;
    DEEPSLATE_LAPIS_ORE = 263, "深层青金石矿石", "DEEPSLATE LAPIS ORE", "deepslate_lapis_ore", Detail(Ore), 0x345eb7, 0.0;
    DEEPSLATE_DIAMOND_ORE = 264, "深层钻石矿石", "DEEPSLATE DIAMOND ORE", "deepslate_diamond_ore", Detail(Ore), 0x62d9de, 0.0;
    NETHER_GOLD_ORE = 265, "下界金矿石", "NETHER GOLD ORE", "nether_gold_ore", Detail(Ore), 0xf8cd4b, 0.0;
    NETHER_QUARTZ_ORE = 266, "下界石英矿石", "NETHER QUARTZ ORE", "nether_quartz_ore", Detail(Ore), 0xece1cb, 0.0;
    ANCIENT_DEBRIS = 267, "远古残骸", "ANCIENT DEBRIS", "ancient_debris", Detail(Striations), 0x81594e, 0.0;
    NETHERITE_BLOCK = 268, "下界合金块", "NETHERITE BLOCK", "netherite_block", Copper, 0x45414b, 0.0;
    REDSTONE_BLOCK = 269, "红石块", "REDSTONE BLOCK", "redstone_block", Crystal, 0xbc221d, 0.0;
    BONE_BLOCK = 270, "骨块", "BONE BLOCK", "bone_block", Detail(Striations), 0xe6dfc9, 0.0;
    CRACKED_DEEPSLATE_BRICKS = 271, "裂纹深板岩砖", "CRACKED DEEPSLATE BRICKS", "cracked_deepslate_bricks", Detail(Cracked), 0x4a4854, 0.0;
    CRACKED_DEEPSLATE_TILES = 272, "裂纹深板岩瓦", "CRACKED DEEPSLATE TILES", "cracked_deepslate_tiles", Detail(Cracked), 0x363641, 0.0;
    PALE_OAK_PLANKS = 273, "苍白橡木木板", "PALE OAK PLANKS", "pale_oak_planks", Planks, 0xe3d8ca, 0.0;
    STRIPPED_PALE_OAK_LOG = 274, "去皮苍白橡木原木", "STRIPPED PALE OAK LOG", "stripped_pale_oak_log", Detail(Sapwood), 0xdfd5c2, 0.0;
    WHITE_CONCRETE_POWDER = 275, "白色混凝土粉末", "WHITE CONCRETE POWDER", "white_concrete_powder", Granular, 0xe5e5de, 0.0;
    ORANGE_CONCRETE_POWDER = 276, "橙色混凝土粉末", "ORANGE CONCRETE POWDER", "orange_concrete_powder", Granular, 0xe7862f, 0.0;
    MAGENTA_CONCRETE_POWDER = 277, "品红色混凝土粉末", "MAGENTA CONCRETE POWDER", "magenta_concrete_powder", Granular, 0xc652b2, 0.0;
    LIGHT_BLUE_CONCRETE_POWDER = 278, "淡蓝色混凝土粉末", "LIGHT BLUE CONCRETE POWDER", "light_blue_concrete_powder", Granular, 0x59add5, 0.0;
    YELLOW_CONCRETE_POWDER = 279, "黄色混凝土粉末", "YELLOW CONCRETE POWDER", "yellow_concrete_powder", Granular, 0xeec644, 0.0;
    LIME_CONCRETE_POWDER = 280, "黄绿色混凝土粉末", "LIME CONCRETE POWDER", "lime_concrete_powder", Granular, 0x8cbd41, 0.0;
    PINK_CONCRETE_POWDER = 281, "粉红色混凝土粉末", "PINK CONCRETE POWDER", "pink_concrete_powder", Granular, 0xdf91a8, 0.0;
    GRAY_CONCRETE_POWDER = 282, "灰色混凝土粉末", "GRAY CONCRETE POWDER", "gray_concrete_powder", Granular, 0x545961, 0.0;
    LIGHT_GRAY_CONCRETE_POWDER = 283, "淡灰色混凝土粉末", "LIGHT GRAY CONCRETE POWDER", "light_gray_concrete_powder", Granular, 0xa1a197, 0.0;
    CYAN_CONCRETE_POWDER = 284, "青色混凝土粉末", "CYAN CONCRETE POWDER", "cyan_concrete_powder", Granular, 0x3296a1, 0.0;
    PURPLE_CONCRETE_POWDER = 285, "紫色混凝土粉末", "PURPLE CONCRETE POWDER", "purple_concrete_powder", Granular, 0x8a4bbb, 0.0;
    BLUE_CONCRETE_POWDER = 286, "蓝色混凝土粉末", "BLUE CONCRETE POWDER", "blue_concrete_powder", Granular, 0x4b58a7, 0.0;
    BROWN_CONCRETE_POWDER = 287, "棕色混凝土粉末", "BROWN CONCRETE POWDER", "brown_concrete_powder", Granular, 0x856043, 0.0;
    GREEN_CONCRETE_POWDER = 288, "绿色混凝土粉末", "GREEN CONCRETE POWDER", "green_concrete_powder", Granular, 0x698235, 0.0;
    RED_CONCRETE_POWDER = 289, "红色混凝土粉末", "RED CONCRETE POWDER", "red_concrete_powder", Granular, 0xb73e39, 0.0;
    BLACK_CONCRETE_POWDER = 290, "黑色混凝土粉末", "BLACK CONCRETE POWDER", "black_concrete_powder", Granular, 0x322e34, 0.0;
    TUBE_CORAL_BLOCK = 291, "管珊瑚块", "TUBE CORAL BLOCK", "tube_coral_block", Detail(Coral), 0x3656bb, 0.0;
    BRAIN_CORAL_BLOCK = 292, "脑纹珊瑚块", "BRAIN CORAL BLOCK", "brain_coral_block", Detail(Coral), 0xd96b9e, 0.0;
    BUBBLE_CORAL_BLOCK = 293, "气泡珊瑚块", "BUBBLE CORAL BLOCK", "bubble_coral_block", Detail(Coral), 0x9f49af, 0.0;
    FIRE_CORAL_BLOCK = 294, "火珊瑚块", "FIRE CORAL BLOCK", "fire_coral_block", Detail(Coral), 0xcf353d, 0.0;
    HORN_CORAL_BLOCK = 295, "鹿角珊瑚块", "HORN CORAL BLOCK", "horn_coral_block", Detail(Coral), 0xdcc749, 0.0;
    DEAD_TUBE_CORAL_BLOCK = 296, "失活的管珊瑚块", "DEAD TUBE CORAL BLOCK", "dead_tube_coral_block", Detail(Coral), 0x807f79, 0.0;
    DEAD_BRAIN_CORAL_BLOCK = 297, "失活的脑纹珊瑚块", "DEAD BRAIN CORAL BLOCK", "dead_brain_coral_block", Detail(Coral), 0x87847b, 0.0;
    DEAD_BUBBLE_CORAL_BLOCK = 298, "失活的气泡珊瑚块", "DEAD BUBBLE CORAL BLOCK", "dead_bubble_coral_block", Detail(Coral), 0x88847e, 0.0;
    DEAD_FIRE_CORAL_BLOCK = 299, "失活的火珊瑚块", "DEAD FIRE CORAL BLOCK", "dead_fire_coral_block", Detail(Coral), 0x837e79, 0.0;
    DEAD_HORN_CORAL_BLOCK = 300, "失活的鹿角珊瑚块", "DEAD HORN CORAL BLOCK", "dead_horn_coral_block", Detail(Coral), 0x908b81, 0.0;
    SPONGE = 301, "海绵", "SPONGE", "sponge", Pores, 0xc7bf52, 0.0;
    WET_SPONGE = 302, "湿海绵", "WET SPONGE", "wet_sponge", Pores, 0x999744, 0.0;
    BLUE_ICE = 303, "蓝冰", "BLUE ICE", "blue_ice", Shards, 0x77a8f2, 0.0;
    MELON = 304, "西瓜", "MELON", "melon", Detail(Striations), 0x8eaa37, 0.0;
    HONEYCOMB_BLOCK = 305, "蜜脾块", "HONEYCOMB BLOCK", "honeycomb_block", Cells, 0xefaa3c, 0.0;
    DRIPSTONE_BLOCK = 306, "滴水石块", "DRIPSTONE BLOCK", "dripstone_block", Crag, 0x886c61, 0.0;
    SOUL_SAND = 307, "灵魂沙", "SOUL SAND", "soul_sand", Pores, 0x60463c, 0.0;
    SOUL_SOIL = 308, "灵魂土", "SOUL SOIL", "soul_soil", Strata, 0x503831, 0.0;
    PALE_OAK_LOG = 309, "苍白橡木原木", "PALE OAK LOG", "pale_oak_log", Detail(Striations), 0x665f5c, 0.0;
    TARGET = 310, "标靶", "TARGET", "target", Detail(Target), 0xe4d2aa, 0.0;
    BARREL = 311, "木桶", "BARREL", "barrel", Detail(Barrel), 0x92643c, 0.0;
    BEEHIVE = 312, "蜂箱", "BEEHIVE", "beehive", Detail(Beehive), 0xb18a53, 0.0;
    NOTE_BLOCK = 313, "音符盒", "NOTE BLOCK", "note_block", Detail(Speaker), 0x9a5c40, 0.0;
    JUKEBOX = 314, "唱片机", "JUKEBOX", "jukebox", Detail(Speaker), 0x7d4830, 0.0;
    LODESTONE = 315, "磁石", "LODESTONE", "lodestone", Detail(Lodestone), 0x929198, 0.0;
    REDSTONE_LAMP = 316, "红石灯", "REDSTONE LAMP", "redstone_lamp", Detail(Lamp), 0xffb153, 0.9;
    JACK_O_LANTERN = 317, "南瓜灯", "JACK O LANTERN", "jack_o_lantern", Detail(Pumpkin), 0xda7526, 0.95;
    COPPER_BULB = 318, "铜灯", "COPPER BULB", "copper_bulb", Detail(Lamp), 0xc47959, 0.95;
    EXPOSED_COPPER_BULB = 319, "斑驳的铜灯", "EXPOSED COPPER BULB", "exposed_copper_bulb", Detail(Lamp), 0xae846f, 0.72;
    WEATHERED_COPPER_BULB = 320, "锈蚀的铜灯", "WEATHERED COPPER BULB", "weathered_copper_bulb", Detail(Lamp), 0x67a286, 0.47;
    OXIDIZED_COPPER_BULB = 321, "氧化的铜灯", "OXIDIZED COPPER BULB", "oxidized_copper_bulb", Detail(Lamp), 0x54a88d, 0.24;

    OAK_WOOD = 322, "六面橡木", "OAK WOOD", "oak_wood", Detail(Bark), 0x725130, 0.0;
    SPRUCE_WOOD = 323, "六面云杉木", "SPRUCE WOOD", "spruce_wood", Detail(Bark), 0x453023, 0.0;
    BIRCH_WOOD = 324, "六面白桦木", "BIRCH WOOD", "birch_wood", Detail(Bark), 0xd7d3be, 0.0;
    JUNGLE_WOOD = 325, "六面丛林木", "JUNGLE WOOD", "jungle_wood", Detail(Bark), 0x65503b, 0.0;
    ACACIA_WOOD = 326, "六面金合欢木", "ACACIA WOOD", "acacia_wood", Detail(Bark), 0x6f645c, 0.0;
    DARK_OAK_WOOD = 327, "六面深色橡木", "DARK OAK WOOD", "dark_oak_wood", Detail(Bark), 0x43301d, 0.0;
    MANGROVE_WOOD = 328, "六面红树木", "MANGROVE WOOD", "mangrove_wood", Detail(Bark), 0x624a3a, 0.0;
    CHERRY_WOOD = 329, "六面樱花木", "CHERRY WOOD", "cherry_wood", Detail(Bark), 0x523e4a, 0.0;
    PALE_OAK_WOOD = 330, "六面苍白橡木", "PALE OAK WOOD", "pale_oak_wood", Detail(Bark), 0x625f59, 0.0;
    POPLAR_WOOD = 331, "六面杨木", "POPLAR WOOD", "poplar_wood", Detail(Bark), 0x635037, 0.0;
    STRIPPED_OAK_WOOD = 332, "去皮六面橡木", "STRIPPED OAK WOOD", "stripped_oak_wood", Detail(Planed), 0xb89967, 0.0;
    STRIPPED_SPRUCE_WOOD = 333, "去皮六面云杉木", "STRIPPED SPRUCE WOOD", "stripped_spruce_wood", Detail(Planed), 0x825f42, 0.0;
    STRIPPED_BIRCH_WOOD = 334, "去皮六面白桦木", "STRIPPED BIRCH WOOD", "stripped_birch_wood", Detail(Planed), 0xd3bf87, 0.0;
    STRIPPED_JUNGLE_WOOD = 335, "去皮六面丛林木", "STRIPPED JUNGLE WOOD", "stripped_jungle_wood", Detail(Planed), 0xac8052, 0.0;
    STRIPPED_ACACIA_WOOD = 336, "去皮六面金合欢木", "STRIPPED ACACIA WOOD", "stripped_acacia_wood", Detail(Planed), 0xb4683d, 0.0;
    STRIPPED_DARK_OAK_WOOD = 337, "去皮六面深色橡木", "STRIPPED DARK OAK WOOD", "stripped_dark_oak_wood", Detail(Planed), 0x61452e, 0.0;
    STRIPPED_MANGROVE_WOOD = 338, "去皮六面红树木", "STRIPPED MANGROVE WOOD", "stripped_mangrove_wood", Detail(Planed), 0xa14c3f, 0.0;
    STRIPPED_CHERRY_WOOD = 339, "去皮六面樱花木", "STRIPPED CHERRY WOOD", "stripped_cherry_wood", Detail(Planed), 0xdda4ab, 0.0;
    STRIPPED_PALE_OAK_WOOD = 340, "去皮六面苍白橡木", "STRIPPED PALE OAK WOOD", "stripped_pale_oak_wood", Detail(Planed), 0xdbd5c5, 0.0;
    STRIPPED_POPLAR_WOOD = 341, "去皮六面杨木", "STRIPPED POPLAR WOOD", "stripped_poplar_wood", Detail(Planed), 0xbf8e55, 0.0;
    CRIMSON_HYPHAE = 342, "绯红菌核", "CRIMSON HYPHAE", "crimson_hyphae", Detail(Bark), 0x66263f, 0.0;
    WARPED_HYPHAE = 343, "诡异菌核", "WARPED HYPHAE", "warped_hyphae", Detail(Bark), 0x326863, 0.0;
    STRIPPED_CRIMSON_HYPHAE = 344, "去皮绯红菌核", "STRIPPED CRIMSON HYPHAE", "stripped_crimson_hyphae", Detail(Planed), 0x954562, 0.0;
    STRIPPED_WARPED_HYPHAE = 345, "去皮诡异菌核", "STRIPPED WARPED HYPHAE", "stripped_warped_hyphae", Detail(Planed), 0x40979b, 0.0;
    STRIPPED_BAMBOO_BLOCK = 346, "去皮竹块", "STRIPPED BAMBOO BLOCK", "stripped_bamboo_block", Detail(BambooStalks), 0xd5b566, 0.0;
    SHULKER_BOX = 347, "潜影盒", "SHULKER BOX", "shulker_box", Detail(Shulker), 0x9d6eaa, 0.0;
    WHITE_SHULKER_BOX = 348, "白色潜影盒", "WHITE SHULKER BOX", "white_shulker_box", Detail(Shulker), 0xdedbd2, 0.0;
    ORANGE_SHULKER_BOX = 349, "橙色潜影盒", "ORANGE SHULKER BOX", "orange_shulker_box", Detail(Shulker), 0xe68730, 0.0;
    MAGENTA_SHULKER_BOX = 350, "品红色潜影盒", "MAGENTA SHULKER BOX", "magenta_shulker_box", Detail(Shulker), 0xaf429f, 0.0;
    LIGHT_BLUE_SHULKER_BOX = 351, "淡蓝色潜影盒", "LIGHT BLUE SHULKER BOX", "light_blue_shulker_box", Detail(Shulker), 0x63aad5, 0.0;
    YELLOW_SHULKER_BOX = 352, "黄色潜影盒", "YELLOW SHULKER BOX", "yellow_shulker_box", Detail(Shulker), 0xdeba38, 0.0;
    LIME_SHULKER_BOX = 353, "黄绿色潜影盒", "LIME SHULKER BOX", "lime_shulker_box", Detail(Shulker), 0x85b941, 0.0;
    PINK_SHULKER_BOX = 354, "粉红色潜影盒", "PINK SHULKER BOX", "pink_shulker_box", Detail(Shulker), 0xdc93aa, 0.0;
    GRAY_SHULKER_BOX = 355, "灰色潜影盒", "GRAY SHULKER BOX", "gray_shulker_box", Detail(Shulker), 0x54575e, 0.0;
    LIGHT_GRAY_SHULKER_BOX = 356, "淡灰色潜影盒", "LIGHT GRAY SHULKER BOX", "light_gray_shulker_box", Detail(Shulker), 0xa3a29b, 0.0;
    CYAN_SHULKER_BOX = 357, "青色潜影盒", "CYAN SHULKER BOX", "cyan_shulker_box", Detail(Shulker), 0x31858e, 0.0;
    PURPLE_SHULKER_BOX = 358, "紫色潜影盒", "PURPLE SHULKER BOX", "purple_shulker_box", Detail(Shulker), 0x764095, 0.0;
    BLUE_SHULKER_BOX = 359, "蓝色潜影盒", "BLUE SHULKER BOX", "blue_shulker_box", Detail(Shulker), 0x434c9a, 0.0;
    BROWN_SHULKER_BOX = 360, "棕色潜影盒", "BROWN SHULKER BOX", "brown_shulker_box", Detail(Shulker), 0x825731, 0.0;
    GREEN_SHULKER_BOX = 361, "绿色潜影盒", "GREEN SHULKER BOX", "green_shulker_box", Detail(Shulker), 0x5b782e, 0.0;
    RED_SHULKER_BOX = 362, "红色潜影盒", "RED SHULKER BOX", "red_shulker_box", Detail(Shulker), 0xaa3f3b, 0.0;
    BLACK_SHULKER_BOX = 363, "黑色潜影盒", "BLACK SHULKER BOX", "black_shulker_box", Detail(Shulker), 0x313035, 0.0;
    POPLAR_LOG = 364, "杨木原木", "POPLAR LOG", "poplar_log", Detail(Striations), 0x66513a, 0.0;
    STRIPPED_POPLAR_LOG = 365, "去皮杨木原木", "STRIPPED POPLAR LOG", "stripped_poplar_log", Detail(Sapwood), 0xc4985f, 0.0;
    POPLAR_PLANKS = 366, "杨木木板", "POPLAR PLANKS", "poplar_planks", Planks, 0xbd8b58, 0.0;
    COARSE_DIRT = 367, "砂土", "COARSE DIRT", "coarse_dirt", Granular, 0x77543a, 0.0;
    ROOTED_DIRT = 368, "缠根泥土", "ROOTED DIRT", "rooted_dirt", Detail(Roots), 0x896343, 0.0;
    MYCELIUM = 369, "菌丝", "MYCELIUM", "mycelium", Detail(SoilCap), 0x887990, 0.0;
    MUDDY_MANGROVE_ROOTS = 370, "沾泥的红树根", "MUDDY MANGROVE ROOTS", "muddy_mangrove_roots", Detail(Roots), 0x443c38, 0.0;
    PALE_MOSS_BLOCK = 371, "苍白苔藓块", "PALE MOSS BLOCK", "pale_moss_block", Granular, 0x99978b, 0.0;
    BUDDING_AMETHYST = 372, "紫水晶母岩", "BUDDING AMETHYST", "budding_amethyst", Detail(Geode), 0x9669b9, 0.0;
    BROWN_MUSHROOM_BLOCK = 373, "棕色蘑菇方块", "BROWN MUSHROOM BLOCK", "brown_mushroom_block", Detail(Fungus), 0x986e5e, 0.0;
    RED_MUSHROOM_BLOCK = 374, "红色蘑菇方块", "RED MUSHROOM BLOCK", "red_mushroom_block", Detail(Fungus), 0xbd3d36, 0.0;
    MUSHROOM_STEM = 375, "蘑菇柄", "MUSHROOM STEM", "mushroom_stem", Detail(Fungus), 0xd2c6b1, 0.0;
    BEE_NEST = 376, "蜂巢", "BEE NEST", "bee_nest", Detail(Nest), 0xd9a044, 0.0;
    CRIMSON_NYLIUM = 377, "绯红菌岩", "CRIMSON NYLIUM", "crimson_nylium", Detail(SoilCap), 0x9a2837, 0.0;
    WARPED_NYLIUM = 378, "诡异菌岩", "WARPED NYLIUM", "warped_nylium", Detail(SoilCap), 0x258985, 0.0;
    NETHER_WART_BLOCK = 379, "下界疣块", "NETHER WART BLOCK", "nether_wart_block", Detail(Fungus), 0x851922, 0.0;
    WARPED_WART_BLOCK = 380, "诡异疣块", "WARPED WART BLOCK", "warped_wart_block", Detail(Fungus), 0x257a78, 0.0;
    SCULK = 381, "幽匿块", "SCULK", "sculk", Detail(Sculk), 0x103337, 0.0;
    SCULK_CATALYST = 382, "幽匿催发体", "SCULK CATALYST", "sculk_catalyst", Detail(Sculk), 0x17373e, 0.35;
    SUSPICIOUS_SAND = 383, "可疑的沙子", "SUSPICIOUS SAND", "suspicious_sand", Detail(Suspicious), 0xd4c18d, 0.0;
    SUSPICIOUS_GRAVEL = 384, "可疑的沙砾", "SUSPICIOUS GRAVEL", "suspicious_gravel", Detail(Suspicious), 0x938d8b, 0.0;
    REINFORCED_DEEPSLATE = 385, "强化深板岩", "REINFORCED DEEPSLATE", "reinforced_deepslate", Detail(Braced), 0x46444a, 0.0;
    CARVED_PUMPKIN = 386, "雕刻南瓜", "CARVED PUMPKIN", "carved_pumpkin", Detail(Pumpkin), 0xc16b28, 0.0;
    CREAKING_HEART = 387, "嘎枝之心", "CREAKING HEART", "creaking_heart", Detail(Heart), 0x645b50, 0.0;
    CINNABAR = 388, "辰砂", "CINNABAR", "cinnabar", Granular, 0xa53f30, 0.0;
    POLISHED_CINNABAR = 389, "磨制辰砂", "POLISHED CINNABAR", "polished_cinnabar", Polished, 0xb34a34, 0.0;
    CINNABAR_BRICKS = 390, "辰砂砖", "CINNABAR BRICKS", "cinnabar_bricks", Bricks, 0xa74133, 0.0;
    CHISELED_CINNABAR = 391, "錾制辰砂", "CHISELED CINNABAR", "chiseled_cinnabar", Detail(Carving), 0xb4533b, 0.0;
    SULFUR = 392, "硫磺", "SULFUR", "sulfur", Granular, 0xcbbb4c, 0.0;
    POLISHED_SULFUR = 393, "磨制硫磺", "POLISHED SULFUR", "polished_sulfur", Polished, 0xd2bf53, 0.0;
    SULFUR_BRICKS = 394, "硫磺砖", "SULFUR BRICKS", "sulfur_bricks", Bricks, 0xcfb857, 0.0;
    CHISELED_SULFUR = 395, "錾制硫磺", "CHISELED SULFUR", "chiseled_sulfur", Detail(Carving), 0xcab553, 0.0;
    POTENT_SULFUR = 396, "强效硫磺", "POTENT SULFUR", "potent_sulfur", Detail(Geode), 0xd1bb37, 0.0;
    CALCITE_PILLAR = 397, "方解石柱", "CALCITE PILLAR", "calcite_pillar", Pillar, 0xe2dbce, 0.0;
    POLISHED_CALCITE = 398, "磨制方解石", "POLISHED CALCITE", "polished_calcite", Polished, 0xe4dccf, 0.0;
    POLISHED_CALCITE_BRICKS = 399, "磨制方解石砖", "POLISHED CALCITE BRICKS", "polished_calcite_bricks", Bricks, 0xe0d9cf, 0.0;
    SNOW_BRICKS = 400, "雪砖", "SNOW BRICKS", "snow_bricks", Bricks, 0xe6eff1, 0.0;
    PACKED_ICE_BRICKS = 401, "浮冰砖", "PACKED ICE BRICKS", "packed_ice_bricks", Bricks, 0x97c3e1, 0.0;
    CHISELED_PACKED_ICE = 402, "錾制浮冰", "CHISELED PACKED ICE", "chiseled_packed_ice", Detail(Carving), 0xa8cce5, 0.0;
    CHISELED_SOULSHALE = 403, "錾制灵魂页岩", "CHISELED SOULSHALE", "chiseled_soulshale", Detail(Carving), 0x564340, 0.0;
    CARTOGRAPHY_TABLE = 404, "制图台", "CARTOGRAPHY TABLE", "cartography_table", Detail(Bench), 0x795139, 0.0;
    FLETCHING_TABLE = 405, "制箭台", "FLETCHING TABLE", "fletching_table", Detail(Bench), 0xbd9b68, 0.0;
    SMITHING_TABLE = 406, "锻造台", "SMITHING TABLE", "smithing_table", Detail(Bench), 0x632e28, 0.0;
    LOOM = 407, "织布机", "LOOM", "loom", Detail(Bench), 0xb39065, 0.0;
    BLAST_FURNACE = 408, "高炉", "BLAST FURNACE", "blast_furnace", Detail(Kiln), 0x69696b, 0.0;
    SMOKER = 409, "烟熏炉", "SMOKER", "smoker", Detail(Kiln), 0x665241, 0.0;
    DISPENSER = 410, "发射器", "DISPENSER", "dispenser", Detail(Mechanism), 0x777675, 0.0;
    DROPPER = 411, "投掷器", "DROPPER", "dropper", Detail(Mechanism), 0x878382, 0.0;
    PISTON = 412, "活塞", "PISTON", "piston", Detail(Piston), 0x87705b, 0.0;
    STICKY_PISTON = 413, "黏性活塞", "STICKY PISTON", "sticky_piston", Detail(Piston), 0x988265, 0.0;
    OBSERVER = 414, "侦测器", "OBSERVER", "observer", Detail(Mechanism), 0x636369, 0.0;
    CRAFTER = 415, "合成器", "CRAFTER", "crafter", Detail(Crafter), 0x715749, 0.0;
    TNT = 416, "TNT", "TNT", "tnt", Detail(Explosive), 0xcb4334, 0.0;
    RESPAWN_ANCHOR = 417, "重生锚", "RESPAWN ANCHOR", "respawn_anchor", Detail(Anchor), 0x392b4e, 0.0;
    COMMAND_BLOCK = 418, "命令方块", "COMMAND BLOCK", "command_block", Detail(Technical), 0xbf895f, 0.0;
    CHAIN_COMMAND_BLOCK = 419, "连锁型命令方块", "CHAIN COMMAND BLOCK", "chain_command_block", Detail(Technical), 0x6aa484, 0.0;
    REPEATING_COMMAND_BLOCK = 420, "循环型命令方块", "REPEATING COMMAND BLOCK", "repeating_command_block", Detail(Technical), 0x8574aa, 0.0;
    STRUCTURE_BLOCK = 421, "结构方块", "STRUCTURE BLOCK", "structure_block", Detail(Technical), 0x655563, 0.0;
    JIGSAW = 422, "拼图方块", "JIGSAW", "jigsaw", Detail(Technical), 0x826276, 0.0;
    TEST_BLOCK = 423, "测试方块", "TEST BLOCK", "test_block", Detail(Technical), 0x63855e, 0.0;
    TEST_INSTANCE_BLOCK = 424, "测试实例方块", "TEST INSTANCE BLOCK", "test_instance_block", Detail(Technical), 0x567291, 0.0;

    // Distinct display states use separate IDs so they survive edits and saves.
    LIT_FURNACE = 425, "燃烧的熔炉", "LIT FURNACE", "lit_furnace", Detail(Kiln), 0x828180, 0.83;
    LIT_BLAST_FURNACE = 426, "燃烧的高炉", "LIT BLAST FURNACE", "lit_blast_furnace", Detail(Kiln), 0x787577, 0.83;
    LIT_SMOKER = 427, "燃烧的烟熏炉", "LIT SMOKER", "lit_smoker", Detail(Kiln), 0x745c46, 0.83;
    FULL_BEE_NEST = 428, "满蜜蜂巢", "FULL BEE NEST", "full_bee_nest", Detail(Nest), 0xdb9e44, 0.0;
    FULL_BEEHIVE = 429, "满蜜蜂箱", "FULL BEEHIVE", "full_beehive", Detail(Nest), 0xbb9662, 0.0;
    CHARGED_RESPAWN_ANCHOR = 430, "充能重生锚", "CHARGED RESPAWN ANCHOR", "charged_respawn_anchor", Detail(Anchor), 0x4d356a, 0.97;
    FULL_CHISELED_BOOKSHELF = 431, "满架雕纹书架", "FULL CHISELED BOOKSHELF", "full_chiseled_bookshelf", Detail(Books), 0xa68151, 0.0;
    BLOOMING_SCULK_CATALYST = 432, "绽放的幽匿催发体", "BLOOMING SCULK CATALYST", "blooming_sculk_catalyst", Detail(Sculk), 0x17646d, 0.55;
    AWAKE_CREAKING_HEART = 433, "苏醒的嘎枝之心", "AWAKE CREAKING HEART", "awake_creaking_heart", Detail(Heart), 0x65513f, 0.44;
    UNLIT_REDSTONE_LAMP = 434, "熄灭的红石灯", "UNLIT REDSTONE LAMP", "unlit_redstone_lamp", Detail(DarkLamp), 0x704931, 0.0;
    UNLIT_COPPER_BULB = 435, "熄灭的铜灯", "UNLIT COPPER BULB", "unlit_copper_bulb", Detail(DarkLamp), 0xc67b55, 0.0;
    UNLIT_EXPOSED_COPPER_BULB = 436, "熄灭的斑驳铜灯", "UNLIT EXPOSED COPPER BULB", "unlit_exposed_copper_bulb", Detail(DarkLamp), 0xad8168, 0.0;
    UNLIT_WEATHERED_COPPER_BULB = 437, "熄灭的锈蚀铜灯", "UNLIT WEATHERED COPPER BULB", "unlit_weathered_copper_bulb", Detail(DarkLamp), 0x639f88, 0.0;
    UNLIT_OXIDIZED_COPPER_BULB = 438, "熄灭的氧化铜灯", "UNLIT OXIDIZED COPPER BULB", "unlit_oxidized_copper_bulb", Detail(DarkLamp), 0x4ea58d, 0.0;
    SNOWY_GRASS_BLOCK = 439, "覆雪草方块", "SNOWY GRASS BLOCK", "snowy_grass_block", Detail(SoilCap), 0xe6eff5, 0.0;
    SNOWY_PODZOL = 440, "覆雪灰化土", "SNOWY PODZOL", "snowy_podzol", Detail(SoilCap), 0xdfebf2, 0.0;
    SNOWY_MYCELIUM = 441, "覆雪菌丝", "SNOWY MYCELIUM", "snowy_mycelium", Detail(SoilCap), 0xdedfea, 0.0;
    OPEN_BARREL = 442, "开盖木桶", "OPEN BARREL", "open_barrel", Detail(Barrel), 0xa07246, 0.0;

    // X and Z variants reuse the upright material, including external face bindings.
    @beams
    OAK_LOG_X OAK_LOG_Z = 443, LOG, "橡木原木", "OAK LOG", "oak_log";
    SPRUCE_LOG_X SPRUCE_LOG_Z = 445, SPRUCE_LOG, "云杉原木", "SPRUCE LOG", "spruce_log";
    BIRCH_LOG_X BIRCH_LOG_Z = 447, BIRCH_LOG, "白桦原木", "BIRCH LOG", "birch_log";
    JUNGLE_LOG_X JUNGLE_LOG_Z = 449, JUNGLE_LOG, "丛林原木", "JUNGLE LOG", "jungle_log";
    ACACIA_LOG_X ACACIA_LOG_Z = 451, ACACIA_LOG, "金合欢原木", "ACACIA LOG", "acacia_log";
    DARK_OAK_LOG_X DARK_OAK_LOG_Z = 453, DARK_OAK_LOG, "深色橡木原木", "DARK OAK LOG", "dark_oak_log";
    MANGROVE_LOG_X MANGROVE_LOG_Z = 455, MANGROVE_LOG, "红树原木", "MANGROVE LOG", "mangrove_log";
    CHERRY_LOG_X CHERRY_LOG_Z = 457, CHERRY_LOG, "樱花原木", "CHERRY LOG", "cherry_log";
    PALE_OAK_LOG_X PALE_OAK_LOG_Z = 459, PALE_OAK_LOG, "苍白橡木原木", "PALE OAK LOG", "pale_oak_log";
    POPLAR_LOG_X POPLAR_LOG_Z = 461, POPLAR_LOG, "杨木原木", "POPLAR LOG", "poplar_log";
    CRIMSON_STEM_X CRIMSON_STEM_Z = 463, CRIMSON_STEM, "绯红菌柄", "CRIMSON STEM", "crimson_stem";
    WARPED_STEM_X WARPED_STEM_Z = 465, WARPED_STEM, "诡异菌柄", "WARPED STEM", "warped_stem";
    STRIPPED_OAK_LOG_X STRIPPED_OAK_LOG_Z = 467, STRIPPED_OAK_LOG, "去皮橡木原木", "STRIPPED OAK LOG", "stripped_oak_log";
    STRIPPED_SPRUCE_LOG_X STRIPPED_SPRUCE_LOG_Z = 469, STRIPPED_SPRUCE_LOG, "去皮云杉原木", "STRIPPED SPRUCE LOG", "stripped_spruce_log";
    STRIPPED_BIRCH_LOG_X STRIPPED_BIRCH_LOG_Z = 471, STRIPPED_BIRCH_LOG, "去皮白桦原木", "STRIPPED BIRCH LOG", "stripped_birch_log";
    STRIPPED_JUNGLE_LOG_X STRIPPED_JUNGLE_LOG_Z = 473, STRIPPED_JUNGLE_LOG, "去皮丛林原木", "STRIPPED JUNGLE LOG", "stripped_jungle_log";
    STRIPPED_ACACIA_LOG_X STRIPPED_ACACIA_LOG_Z = 475, STRIPPED_ACACIA_LOG, "去皮金合欢原木", "STRIPPED ACACIA LOG", "stripped_acacia_log";
    STRIPPED_DARK_OAK_LOG_X STRIPPED_DARK_OAK_LOG_Z = 477, STRIPPED_DARK_OAK_LOG, "去皮深色橡木原木", "STRIPPED DARK OAK LOG", "stripped_dark_oak_log";
    STRIPPED_MANGROVE_LOG_X STRIPPED_MANGROVE_LOG_Z = 479, STRIPPED_MANGROVE_LOG, "去皮红树原木", "STRIPPED MANGROVE LOG", "stripped_mangrove_log";
    STRIPPED_CHERRY_LOG_X STRIPPED_CHERRY_LOG_Z = 481, STRIPPED_CHERRY_LOG, "去皮樱花原木", "STRIPPED CHERRY LOG", "stripped_cherry_log";
    STRIPPED_PALE_OAK_LOG_X STRIPPED_PALE_OAK_LOG_Z = 483, STRIPPED_PALE_OAK_LOG, "去皮苍白橡木原木", "STRIPPED PALE OAK LOG", "stripped_pale_oak_log";
    STRIPPED_POPLAR_LOG_X STRIPPED_POPLAR_LOG_Z = 485, STRIPPED_POPLAR_LOG, "去皮杨木原木", "STRIPPED POPLAR LOG", "stripped_poplar_log";
    STRIPPED_CRIMSON_STEM_X STRIPPED_CRIMSON_STEM_Z = 487, STRIPPED_CRIMSON_STEM, "去皮绯红菌柄", "STRIPPED CRIMSON STEM", "stripped_crimson_stem";
    STRIPPED_WARPED_STEM_X STRIPPED_WARPED_STEM_Z = 489, STRIPPED_WARPED_STEM, "去皮诡异菌柄", "STRIPPED WARPED STEM", "stripped_warped_stem";
    BAMBOO_BLOCK_X BAMBOO_BLOCK_Z = 491, BAMBOO_BLOCK, "竹块", "BAMBOO BLOCK", "bamboo_block";
    STRIPPED_BAMBOO_BLOCK_X STRIPPED_BAMBOO_BLOCK_Z = 493, STRIPPED_BAMBOO_BLOCK, "去皮竹块", "STRIPPED BAMBOO BLOCK", "stripped_bamboo_block";
    QUARTZ_PILLAR_X QUARTZ_PILLAR_Z = 495, QUARTZ_PILLAR, "石英柱", "QUARTZ PILLAR", "quartz_pillar";
    PURPUR_PILLAR_X PURPUR_PILLAR_Z = 497, PURPUR_PILLAR, "紫珀柱", "PURPUR PILLAR", "purpur_pillar";
    CALCITE_PILLAR_X CALCITE_PILLAR_Z = 499, CALCITE_PILLAR, "方解石柱", "CALCITE PILLAR", "calcite_pillar";
    BONE_BLOCK_X BONE_BLOCK_Z = 501, BONE_BLOCK, "骨块", "BONE BLOCK", "bone_block";
    BASALT_X BASALT_Z = 503, BASALT, "玄武岩", "BASALT", "basalt";
    POLISHED_BASALT_X POLISHED_BASALT_Z = 505, POLISHED_BASALT, "磨制玄武岩", "POLISHED BASALT", "polished_basalt";
    HAY_BLOCK_X HAY_BLOCK_Z = 507, HAY_BLOCK, "干草块", "HAY BLOCK", "hay_block";
}

#[inline]
pub(crate) fn material(id: BlockId) -> Option<&'static MaterialSpec> {
    MATERIALS.get(usize::from(id.checked_sub(EXPANSION_START)?))
}

pub(crate) fn lookup_material(key: &str) -> Option<BlockId> {
    // Both the full Chinese label and common short forms without “的” are accepted.
    let compact = key.is_ascii() && !key.contains('_');
    MATERIALS
        .iter()
        .find(|m| {
            let slug = m.filenames[0];
            let zh = m.definition.name_zh;
            slug == key
                || zh == key
                || (compact && slug.bytes().filter(|&b| b != b'_').eq(key.bytes()))
                || (!key.is_ascii() && zh.chars().filter(|&c| c != '的').eq(key.chars()))
        })
        .map(|m| m.definition.id)
}

/// ID of the original, vertical pillar and the world axis of its end grain.
pub(crate) fn beam(id: BlockId) -> Option<(BlockId, u8)> {
    if id < OAK_LOG_X {
        return None;
    }
    match material(id)?.finish {
        Finish::Beam { source, axis } => Some((source, axis)),
        _ => None,
    }
}

/// Side UVs run upwards, top UVs run south. A horizontal X pillar needs
/// rotated grain on top and on its Z faces; a Z pillar only on its X faces.
pub(crate) fn rotate_grain(axis: u8, face_axis: u8) -> bool {
    face_axis != axis && (face_axis != 1 || axis == 0)
}
