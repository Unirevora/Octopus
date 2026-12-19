//! Append-only material IDs. A single catalogue drives save IDs, labels,
//! command lookup, modern pack filenames and the procedural material finish.
use super::{make_def, BlockDef};

pub const EXPANSION_START: u8 = 101;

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
}

#[derive(Clone, Copy)]
pub(crate) struct MaterialSpec {
    pub definition: BlockDef,
    pub filenames: &'static [&'static str],
    pub finish: Finish,
    pub base_rgb: u32,
}

macro_rules! catalogue {
    ($( $id:ident = $number:literal, $zh:literal, $en:literal, $slug:literal, $finish:ident $(($detail:ident))?, $rgb:literal, $glow:literal; )+) => {
        $(pub const $id: u8 = $number;)+
        pub(crate) const MATERIALS: &[MaterialSpec] = &[$(MaterialSpec {
            definition: make_def($id, $zh, $en, true, true, $glow),
            filenames: &[$slug], finish: Finish::$finish $((DetailFinish::$detail))?, base_rgb: $rgb,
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

    // Second building collection. The byte after ID 254 is reserved for empty slots.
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
}

#[inline]
pub(crate) fn material(id: u8) -> Option<&'static MaterialSpec> {
    MATERIALS.get(usize::from(id.checked_sub(EXPANSION_START)?))
}

pub(crate) fn lookup_material(key: &str) -> Option<u8> {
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
