#[path = "block/expansion.rs"]
mod expansion;
pub(crate) use expansion::*;

pub const AIR: u8 = 0;
pub const GRASS: u8 = 1;
pub const DIRT: u8 = 2;
pub const STONE: u8 = 3;
pub const COBBLE: u8 = 4;
pub const SAND: u8 = 5;
pub const LOG: u8 = 6;
pub const LEAVES: u8 = 7;
pub const PINE_LEAVES: u8 = 8;
pub const PLANKS: u8 = 9;
pub const BRICK: u8 = 10;
pub const GLASS: u8 = 11;
pub const SNOW: u8 = 12;
pub const GLOWSTONE: u8 = 13;
pub const WATER: u8 = 14;
pub const STONE_BRICKS: u8 = 15;
pub const MOSSY_COBBLE: u8 = 16;
pub const OBSIDIAN: u8 = 17;
pub const ICE: u8 = 18;
pub const SEA_LANTERN: u8 = 19;
pub const BEDROCK: u8 = 20;
pub const CACTUS: u8 = 21;
pub const PODZOL: u8 = 22;
pub const RED_SAND: u8 = 23;
pub const GRAVEL: u8 = 24;
pub const CLAY: u8 = 25;
pub const SPRUCE_LOG: u8 = 26;
pub const BIRCH_LOG: u8 = 27;
pub const BIRCH_LEAVES: u8 = 28;
pub const MOSS_BLOCK: u8 = 29;
pub const PUMPKIN: u8 = 30;
pub const COAL_ORE: u8 = 31;
pub const IRON_ORE: u8 = 32;
pub const GOLD_ORE: u8 = 33;
pub const DIAMOND_ORE: u8 = 34;
pub const EMERALD_ORE: u8 = 35;
pub const LAPIS_ORE: u8 = 36;
pub const COAL_BLOCK: u8 = 37;
pub const IRON_BLOCK: u8 = 38;
pub const GOLD_BLOCK: u8 = 39;
pub const DIAMOND_BLOCK: u8 = 40;
pub const EMERALD_BLOCK: u8 = 41;
pub const LAPIS_BLOCK: u8 = 42;
pub const SPRUCE_PLANKS: u8 = 43;
pub const BIRCH_PLANKS: u8 = 44;
pub const MOSSY_STONE_BRICKS: u8 = 45;
pub const CRACKED_STONE_BRICKS: u8 = 46;
pub const CHISELED_STONE_BRICKS: u8 = 47;
pub const SANDSTONE: u8 = 48;
pub const RED_SANDSTONE: u8 = 49;
pub const TERRACOTTA: u8 = 50;
pub const BOOKSHELF: u8 = 51;
pub const CRAFTING_TABLE: u8 = 52;
pub const FURNACE: u8 = 53;
pub const WHITE_WOOL: u8 = 54;
pub const RED_WOOL: u8 = 55;
pub const BLUE_WOOL: u8 = 56;
pub const JUNGLE_LOG: u8 = 57;
pub const JUNGLE_LEAVES: u8 = 58;
pub const ACACIA_LOG: u8 = 59;
pub const ACACIA_LEAVES: u8 = 60;
pub const DARK_OAK_LOG: u8 = 61;
pub const DARK_OAK_LEAVES: u8 = 62;
pub const SHORT_GRASS: u8 = 63;
pub const FERN: u8 = 64;
pub const POPPY: u8 = 65;
pub const DANDELION: u8 = 66;
pub const CORNFLOWER: u8 = 67;
pub const OXEYE_DAISY: u8 = 68;
pub const RED_MUSHROOM: u8 = 69;
pub const BROWN_MUSHROOM: u8 = 70;
pub const DEAD_BUSH: u8 = 71;
pub const ORANGE_WOOL: u8 = 72;
pub const MAGENTA_WOOL: u8 = 73;
pub const LIGHT_BLUE_WOOL: u8 = 74;
pub const YELLOW_WOOL: u8 = 75;
pub const LIME_WOOL: u8 = 76;
pub const PINK_WOOL: u8 = 77;
pub const GRAY_WOOL: u8 = 78;
pub const LIGHT_GRAY_WOOL: u8 = 79;
pub const CYAN_WOOL: u8 = 80;
pub const PURPLE_WOOL: u8 = 81;
pub const BROWN_WOOL: u8 = 82;
pub const GREEN_WOOL: u8 = 83;
pub const BLACK_WOOL: u8 = 84;
pub const WHITE_STAINED_GLASS: u8 = 85;
pub const ORANGE_STAINED_GLASS: u8 = 86;
pub const MAGENTA_STAINED_GLASS: u8 = 87;
pub const LIGHT_BLUE_STAINED_GLASS: u8 = 88;
pub const YELLOW_STAINED_GLASS: u8 = 89;
pub const LIME_STAINED_GLASS: u8 = 90;
pub const PINK_STAINED_GLASS: u8 = 91;
pub const GRAY_STAINED_GLASS: u8 = 92;
pub const LIGHT_GRAY_STAINED_GLASS: u8 = 93;
pub const CYAN_STAINED_GLASS: u8 = 94;
pub const PURPLE_STAINED_GLASS: u8 = 95;
pub const BLUE_STAINED_GLASS: u8 = 96;
pub const BROWN_STAINED_GLASS: u8 = 97;
pub const GREEN_STAINED_GLASS: u8 = 98;
pub const RED_STAINED_GLASS: u8 = 99;
pub const BLACK_STAINED_GLASS: u8 = 100;
pub const BLOCK_COUNT: u8 = {
    let count = EXPANSION_START as usize + MATERIALS.len();
    // This is an exclusive bound, not an assignable ID. EMPTY_SLOT must remain invalid.
    assert!(count <= EMPTY_SLOT as usize);
    count as u8
};
pub const LAST_BLOCK_ID: u8 = BLOCK_COUNT - 1;
pub const EMPTY_SLOT: u8 = u8::MAX;

#[inline]
pub const fn is_environment_plant(id: u8) -> bool {
    id >= SHORT_GRASS && id <= DEAD_BUSH
}

#[inline]
pub const fn is_stained_glass(id: u8) -> bool {
    id >= WHITE_STAINED_GLASS && id <= BLACK_STAINED_GLASS
}

#[inline]
pub const fn is_glass(id: u8) -> bool {
    id == GLASS || is_stained_glass(id)
}

pub const LIGHT_TRANSPARENT: u8 = 0;
pub const LIGHT_OPAQUE: u8 = 1;
pub const LIGHT_FOLIAGE: u8 = 2;

const fn build_light_classes() -> [u8; 256] {
    let mut table = [LIGHT_TRANSPARENT; 256];
    let mut index = 0usize;
    while index < 256 {
        let block = index as u8;
        if index < BLOCK_COUNT as usize {
            // Environment plants are thin crossed planes, not full cubes:
            // treating their cell as foliage would cast a full-block shadow
            // onto the ground and shade every plant with its own cell.
            if matches!(
                block,
                LEAVES
                    | PINE_LEAVES
                    | BIRCH_LEAVES
                    | JUNGLE_LEAVES
                    | ACACIA_LEAVES
                    | DARK_OAK_LEAVES
            ) {
                table[index] = LIGHT_FOLIAGE;
            } else if !matches!(block, AIR | WATER | ICE) && !is_glass(block) {
                table[index] = if is_environment_plant(block) {
                    LIGHT_TRANSPARENT
                } else {
                    LIGHT_OPAQUE
                };
            }
        }
        index += 1;
    }
    table
}

pub static LIGHT_CLASSES: [u8; 256] = build_light_classes();

#[derive(Clone, Copy, Debug)]
pub struct BlockDef {
    #[allow(dead_code)]
    pub id: u8,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    #[allow(dead_code)]
    pub solid: bool,
    #[allow(dead_code)]
    pub blocks_light: bool,
    pub emissive: f32,
}

const fn make_def(
    id: u8,
    name_zh: &'static str,
    name_en: &'static str,
    solid: bool,
    blocks_light: bool,
    emissive: f32,
) -> BlockDef {
    BlockDef {
        id,
        name_zh,
        name_en,
        solid,
        blocks_light,
        emissive,
    }
}

macro_rules! solid {
    ($id:expr, $zh:expr, $en:expr) => {
        make_def($id, $zh, $en, true, true, 0.0)
    };
}

const ORIGINAL_DEFS: [BlockDef; EXPANSION_START as usize] = [
    make_def(AIR, "空气", "AIR", false, false, 0.0),
    solid!(GRASS, "草方块", "GRASS"),
    solid!(DIRT, "泥土", "DIRT"),
    solid!(STONE, "石头", "STONE"),
    solid!(COBBLE, "圆石", "COBBLESTONE"),
    solid!(SAND, "沙子", "SAND"),
    solid!(LOG, "橡木原木", "OAK LOG"),
    solid!(LEAVES, "橡树叶", "OAK LEAVES"),
    solid!(PINE_LEAVES, "云杉叶", "PINE NEEDLES"),
    solid!(PLANKS, "橡木木板", "OAK PLANKS"),
    solid!(BRICK, "红砖", "BRICKS"),
    make_def(GLASS, "玻璃", "GLASS", true, false, 0.0),
    solid!(SNOW, "雪块", "SNOW"),
    make_def(GLOWSTONE, "萤石", "GLOWSTONE", true, true, 0.95),
    make_def(WATER, "水", "WATER", false, false, 0.0),
    solid!(STONE_BRICKS, "石砖", "STONE BRICKS"),
    solid!(MOSSY_COBBLE, "苔石", "MOSSY COBBLE"),
    solid!(OBSIDIAN, "黑曜石", "OBSIDIAN"),
    make_def(ICE, "冰", "PACKED ICE", true, false, 0.0),
    make_def(SEA_LANTERN, "海晶灯", "SEA LANTERN", true, true, 0.85),
    solid!(BEDROCK, "基岩", "BEDROCK"),
    solid!(CACTUS, "仙人掌", "CACTUS"),
    solid!(PODZOL, "灰化土", "PODZOL"),
    solid!(RED_SAND, "红沙", "RED SAND"),
    solid!(GRAVEL, "沙砾", "GRAVEL"),
    solid!(CLAY, "黏土", "CLAY"),
    solid!(SPRUCE_LOG, "云杉原木", "SPRUCE LOG"),
    solid!(BIRCH_LOG, "白桦原木", "BIRCH LOG"),
    solid!(BIRCH_LEAVES, "白桦树叶", "BIRCH LEAVES"),
    solid!(MOSS_BLOCK, "苔藓块", "MOSS BLOCK"),
    solid!(PUMPKIN, "南瓜", "PUMPKIN"),
    solid!(COAL_ORE, "煤矿石", "COAL ORE"),
    solid!(IRON_ORE, "铁矿石", "IRON ORE"),
    solid!(GOLD_ORE, "金矿石", "GOLD ORE"),
    solid!(DIAMOND_ORE, "钻石矿石", "DIAMOND ORE"),
    solid!(EMERALD_ORE, "绿宝石矿石", "EMERALD ORE"),
    solid!(LAPIS_ORE, "青金石矿石", "LAPIS ORE"),
    solid!(COAL_BLOCK, "煤炭块", "BLOCK OF COAL"),
    solid!(IRON_BLOCK, "铁块", "BLOCK OF IRON"),
    solid!(GOLD_BLOCK, "金块", "BLOCK OF GOLD"),
    solid!(DIAMOND_BLOCK, "钻石块", "BLOCK OF DIAMOND"),
    solid!(EMERALD_BLOCK, "绿宝石块", "BLOCK OF EMERALD"),
    solid!(LAPIS_BLOCK, "青金石块", "BLOCK OF LAPIS"),
    solid!(SPRUCE_PLANKS, "云杉木板", "SPRUCE PLANKS"),
    solid!(BIRCH_PLANKS, "白桦木板", "BIRCH PLANKS"),
    solid!(MOSSY_STONE_BRICKS, "苔石砖", "MOSSY STONE BRICKS"),
    solid!(CRACKED_STONE_BRICKS, "裂纹石砖", "CRACKED STONE BRICKS"),
    solid!(CHISELED_STONE_BRICKS, "雕纹石砖", "CHISELED STONE BRICKS"),
    solid!(SANDSTONE, "砂岩", "SANDSTONE"),
    solid!(RED_SANDSTONE, "红砂岩", "RED SANDSTONE"),
    solid!(TERRACOTTA, "陶瓦", "TERRACOTTA"),
    solid!(BOOKSHELF, "书架", "BOOKSHELF"),
    solid!(CRAFTING_TABLE, "工作台", "CRAFTING TABLE"),
    solid!(FURNACE, "熔炉", "FURNACE"),
    solid!(WHITE_WOOL, "白色羊毛", "WHITE WOOL"),
    solid!(RED_WOOL, "红色羊毛", "RED WOOL"),
    solid!(BLUE_WOOL, "蓝色羊毛", "BLUE WOOL"),
    solid!(JUNGLE_LOG, "丛林原木", "JUNGLE LOG"),
    solid!(JUNGLE_LEAVES, "丛林树叶", "JUNGLE LEAVES"),
    solid!(ACACIA_LOG, "金合欢原木", "ACACIA LOG"),
    solid!(ACACIA_LEAVES, "金合欢树叶", "ACACIA LEAVES"),
    solid!(DARK_OAK_LOG, "深色橡木原木", "DARK OAK LOG"),
    solid!(DARK_OAK_LEAVES, "深色橡木树叶", "DARK OAK LEAVES"),
    make_def(SHORT_GRASS, "矮草", "SHORT GRASS", false, false, 0.0),
    make_def(FERN, "蕨", "FERN", false, false, 0.0),
    make_def(POPPY, "虞美人", "POPPY", false, false, 0.0),
    make_def(DANDELION, "蒲公英", "DANDELION", false, false, 0.0),
    make_def(CORNFLOWER, "矢车菊", "CORNFLOWER", false, false, 0.0),
    make_def(OXEYE_DAISY, "滨菊", "OXEYE DAISY", false, false, 0.0),
    make_def(RED_MUSHROOM, "红蘑菇", "RED MUSHROOM", false, false, 0.0),
    make_def(
        BROWN_MUSHROOM,
        "棕蘑菇",
        "BROWN MUSHROOM",
        false,
        false,
        0.0,
    ),
    make_def(DEAD_BUSH, "枯萎灌木", "DEAD BUSH", false, false, 0.0),
    solid!(ORANGE_WOOL, "橙色羊毛", "ORANGE WOOL"),
    solid!(MAGENTA_WOOL, "品红色羊毛", "MAGENTA WOOL"),
    solid!(LIGHT_BLUE_WOOL, "淡蓝色羊毛", "LIGHT BLUE WOOL"),
    solid!(YELLOW_WOOL, "黄色羊毛", "YELLOW WOOL"),
    solid!(LIME_WOOL, "黄绿色羊毛", "LIME WOOL"),
    solid!(PINK_WOOL, "粉红色羊毛", "PINK WOOL"),
    solid!(GRAY_WOOL, "灰色羊毛", "GRAY WOOL"),
    solid!(LIGHT_GRAY_WOOL, "淡灰色羊毛", "LIGHT GRAY WOOL"),
    solid!(CYAN_WOOL, "青色羊毛", "CYAN WOOL"),
    solid!(PURPLE_WOOL, "紫色羊毛", "PURPLE WOOL"),
    solid!(BROWN_WOOL, "棕色羊毛", "BROWN WOOL"),
    solid!(GREEN_WOOL, "绿色羊毛", "GREEN WOOL"),
    solid!(BLACK_WOOL, "黑色羊毛", "BLACK WOOL"),
    make_def(
        WHITE_STAINED_GLASS,
        "白色染色玻璃",
        "WHITE STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        ORANGE_STAINED_GLASS,
        "橙色染色玻璃",
        "ORANGE STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        MAGENTA_STAINED_GLASS,
        "品红色染色玻璃",
        "MAGENTA STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        LIGHT_BLUE_STAINED_GLASS,
        "淡蓝色染色玻璃",
        "LIGHT BLUE STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        YELLOW_STAINED_GLASS,
        "黄色染色玻璃",
        "YELLOW STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        LIME_STAINED_GLASS,
        "黄绿色染色玻璃",
        "LIME STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        PINK_STAINED_GLASS,
        "粉红色染色玻璃",
        "PINK STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        GRAY_STAINED_GLASS,
        "灰色染色玻璃",
        "GRAY STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        LIGHT_GRAY_STAINED_GLASS,
        "淡灰色染色玻璃",
        "LIGHT GRAY STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        CYAN_STAINED_GLASS,
        "青色染色玻璃",
        "CYAN STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        PURPLE_STAINED_GLASS,
        "紫色染色玻璃",
        "PURPLE STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        BLUE_STAINED_GLASS,
        "蓝色染色玻璃",
        "BLUE STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        BROWN_STAINED_GLASS,
        "棕色染色玻璃",
        "BROWN STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        GREEN_STAINED_GLASS,
        "绿色染色玻璃",
        "GREEN STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        RED_STAINED_GLASS,
        "红色染色玻璃",
        "RED STAINED GLASS",
        true,
        false,
        0.0,
    ),
    make_def(
        BLACK_STAINED_GLASS,
        "黑色染色玻璃",
        "BLACK STAINED GLASS",
        true,
        false,
        0.0,
    ),
];

pub static DEFS: [BlockDef; BLOCK_COUNT as usize] = {
    let mut defs = [ORIGINAL_DEFS[0]; BLOCK_COUNT as usize];
    let mut i = 0;
    while i < ORIGINAL_DEFS.len() {
        defs[i] = ORIGINAL_DEFS[i];
        i += 1;
    }
    let mut m = 0;
    while m < MATERIALS.len() {
        let def = MATERIALS[m].definition;
        assert!(def.id as usize == i + m);
        defs[i + m] = def;
        m += 1;
    }
    defs
};

pub const PALETTE_PAGES: usize = 30;

pub const HOTBARS: [[u8; 9]; PALETTE_PAGES] = [
    [
        GRASS, DIRT, PODZOL, STONE, COBBLE, SAND, RED_SAND, GRAVEL, CLAY,
    ],
    [
        LOG,
        SPRUCE_LOG,
        BIRCH_LOG,
        LEAVES,
        PINE_LEAVES,
        BIRCH_LEAVES,
        CACTUS,
        MOSS_BLOCK,
        PUMPKIN,
    ],
    [
        COAL_ORE,
        IRON_ORE,
        GOLD_ORE,
        DIAMOND_ORE,
        EMERALD_ORE,
        LAPIS_ORE,
        COAL_BLOCK,
        IRON_BLOCK,
        GOLD_BLOCK,
    ],
    [
        DIAMOND_BLOCK,
        EMERALD_BLOCK,
        LAPIS_BLOCK,
        GLOWSTONE,
        SEA_LANTERN,
        OBSIDIAN,
        ICE,
        SNOW,
        GLASS,
    ],
    [
        PLANKS,
        SPRUCE_PLANKS,
        BIRCH_PLANKS,
        BRICK,
        STONE_BRICKS,
        MOSSY_COBBLE,
        MOSSY_STONE_BRICKS,
        CRACKED_STONE_BRICKS,
        CHISELED_STONE_BRICKS,
    ],
    [
        SANDSTONE,
        RED_SANDSTONE,
        TERRACOTTA,
        BOOKSHELF,
        CRAFTING_TABLE,
        FURNACE,
        WHITE_WOOL,
        RED_WOOL,
        BLUE_WOOL,
    ],
    [
        JUNGLE_LOG,
        JUNGLE_LEAVES,
        ACACIA_LOG,
        ACACIA_LEAVES,
        DARK_OAK_LOG,
        DARK_OAK_LEAVES,
        SHORT_GRASS,
        FERN,
        DEAD_BUSH,
    ],
    [
        POPPY,
        DANDELION,
        CORNFLOWER,
        OXEYE_DAISY,
        RED_MUSHROOM,
        BROWN_MUSHROOM,
        EMPTY_SLOT,
        EMPTY_SLOT,
        EMPTY_SLOT,
    ],
    [
        ORANGE_WOOL,
        MAGENTA_WOOL,
        LIGHT_BLUE_WOOL,
        YELLOW_WOOL,
        LIME_WOOL,
        PINK_WOOL,
        GRAY_WOOL,
        LIGHT_GRAY_WOOL,
        CYAN_WOOL,
    ],
    [
        PURPLE_WOOL,
        BROWN_WOOL,
        GREEN_WOOL,
        BLACK_WOOL,
        EMPTY_SLOT,
        EMPTY_SLOT,
        EMPTY_SLOT,
        EMPTY_SLOT,
        EMPTY_SLOT,
    ],
    [
        WHITE_STAINED_GLASS,
        ORANGE_STAINED_GLASS,
        MAGENTA_STAINED_GLASS,
        LIGHT_BLUE_STAINED_GLASS,
        YELLOW_STAINED_GLASS,
        LIME_STAINED_GLASS,
        PINK_STAINED_GLASS,
        GRAY_STAINED_GLASS,
        LIGHT_GRAY_STAINED_GLASS,
    ],
    [
        CYAN_STAINED_GLASS,
        PURPLE_STAINED_GLASS,
        BLUE_STAINED_GLASS,
        BROWN_STAINED_GLASS,
        GREEN_STAINED_GLASS,
        RED_STAINED_GLASS,
        BLACK_STAINED_GLASS,
        EMPTY_SLOT,
        EMPTY_SLOT,
    ],
    [
        GRANITE,
        POLISHED_GRANITE,
        DIORITE,
        POLISHED_DIORITE,
        ANDESITE,
        POLISHED_ANDESITE,
        CALCITE,
        TUFF,
        SMOOTH_BASALT,
    ],
    [
        DEEPSLATE,
        COBBLED_DEEPSLATE,
        POLISHED_DEEPSLATE,
        DEEPSLATE_BRICKS,
        DEEPSLATE_TILES,
        CHISELED_DEEPSLATE,
        BASALT,
        POLISHED_BASALT,
        BLACKSTONE,
    ],
    [
        PRISMARINE,
        PRISMARINE_BRICKS,
        DARK_PRISMARINE,
        QUARTZ_BLOCK,
        QUARTZ_BRICKS,
        QUARTZ_PILLAR,
        SMOOTH_QUARTZ,
        END_STONE,
        END_STONE_BRICKS,
    ],
    [
        COPPER_BLOCK,
        EXPOSED_COPPER,
        WEATHERED_COPPER,
        OXIDIZED_COPPER,
        CUT_COPPER,
        EXPOSED_CUT_COPPER,
        WEATHERED_CUT_COPPER,
        OXIDIZED_CUT_COPPER,
        AMETHYST_BLOCK,
    ],
    [
        JUNGLE_PLANKS,
        ACACIA_PLANKS,
        DARK_OAK_PLANKS,
        CHERRY_PLANKS,
        MANGROVE_PLANKS,
        BAMBOO_PLANKS,
        BAMBOO_MOSAIC,
        CHERRY_LOG,
        MANGROVE_LOG,
    ],
    [
        MUD,
        PACKED_MUD,
        MUD_BRICKS,
        NETHERRACK,
        NETHER_BRICKS,
        RED_NETHER_BRICKS,
        CRYING_OBSIDIAN,
        SHROOMLIGHT,
        OCHRE_FROGLIGHT,
    ],
    [
        WHITE_CONCRETE,
        ORANGE_CONCRETE,
        MAGENTA_CONCRETE,
        LIGHT_BLUE_CONCRETE,
        YELLOW_CONCRETE,
        LIME_CONCRETE,
        PINK_CONCRETE,
        GRAY_CONCRETE,
        LIGHT_GRAY_CONCRETE,
    ],
    [
        CYAN_CONCRETE,
        PURPLE_CONCRETE,
        BLUE_CONCRETE,
        BROWN_CONCRETE,
        GREEN_CONCRETE,
        RED_CONCRETE,
        BLACK_CONCRETE,
        EMPTY_SLOT,
        EMPTY_SLOT,
    ],
    [
        WHITE_TERRACOTTA,
        ORANGE_TERRACOTTA,
        MAGENTA_TERRACOTTA,
        LIGHT_BLUE_TERRACOTTA,
        YELLOW_TERRACOTTA,
        LIME_TERRACOTTA,
        PINK_TERRACOTTA,
        GRAY_TERRACOTTA,
        LIGHT_GRAY_TERRACOTTA,
    ],
    [
        CYAN_TERRACOTTA,
        PURPLE_TERRACOTTA,
        BLUE_TERRACOTTA,
        BROWN_TERRACOTTA,
        GREEN_TERRACOTTA,
        RED_TERRACOTTA,
        BLACK_TERRACOTTA,
        EMPTY_SLOT,
        EMPTY_SLOT,
    ],
    [
        POLISHED_TUFF,
        TUFF_BRICKS,
        CHISELED_TUFF,
        CHISELED_TUFF_BRICKS,
        SMOOTH_SANDSTONE,
        CUT_SANDSTONE,
        CHISELED_SANDSTONE,
        SMOOTH_RED_SANDSTONE,
        CUT_RED_SANDSTONE,
    ],
    [
        CHISELED_RED_SANDSTONE,
        CHISELED_QUARTZ_BLOCK,
        PURPUR_BLOCK,
        PURPUR_PILLAR,
        POLISHED_BLACKSTONE,
        POLISHED_BLACKSTONE_BRICKS,
        CRACKED_POLISHED_BLACKSTONE_BRICKS,
        CHISELED_POLISHED_BLACKSTONE,
        GILDED_BLACKSTONE,
    ],
    [
        STRIPPED_OAK_LOG,
        STRIPPED_SPRUCE_LOG,
        STRIPPED_BIRCH_LOG,
        STRIPPED_JUNGLE_LOG,
        STRIPPED_ACACIA_LOG,
        STRIPPED_DARK_OAK_LOG,
        STRIPPED_CHERRY_LOG,
        STRIPPED_MANGROVE_LOG,
        BAMBOO_BLOCK,
    ],
    [
        CRIMSON_PLANKS,
        WARPED_PLANKS,
        CRIMSON_STEM,
        WARPED_STEM,
        STRIPPED_CRIMSON_STEM,
        STRIPPED_WARPED_STEM,
        CRACKED_NETHER_BRICKS,
        CHISELED_NETHER_BRICKS,
        MAGMA_BLOCK,
    ],
    [
        CHISELED_COPPER,
        EXPOSED_CHISELED_COPPER,
        WEATHERED_CHISELED_COPPER,
        OXIDIZED_CHISELED_COPPER,
        SMOOTH_STONE,
        RAW_COPPER_BLOCK,
        RAW_IRON_BLOCK,
        RAW_GOLD_BLOCK,
        RESIN_BLOCK,
    ],
    [
        RESIN_BRICKS,
        CHISELED_RESIN_BRICKS,
        CHISELED_BOOKSHELF,
        HAY_BLOCK,
        DRIED_KELP_BLOCK,
        VERDANT_FROGLIGHT,
        PEARLESCENT_FROGLIGHT,
        EMPTY_SLOT,
        EMPTY_SLOT,
    ],
    [
        WHITE_GLAZED_TERRACOTTA,
        ORANGE_GLAZED_TERRACOTTA,
        MAGENTA_GLAZED_TERRACOTTA,
        LIGHT_BLUE_GLAZED_TERRACOTTA,
        YELLOW_GLAZED_TERRACOTTA,
        LIME_GLAZED_TERRACOTTA,
        PINK_GLAZED_TERRACOTTA,
        GRAY_GLAZED_TERRACOTTA,
        EMPTY_SLOT,
    ],
    [
        LIGHT_GRAY_GLAZED_TERRACOTTA,
        CYAN_GLAZED_TERRACOTTA,
        PURPLE_GLAZED_TERRACOTTA,
        BLUE_GLAZED_TERRACOTTA,
        BROWN_GLAZED_TERRACOTTA,
        GREEN_GLAZED_TERRACOTTA,
        RED_GLAZED_TERRACOTTA,
        BLACK_GLAZED_TERRACOTTA,
        EMPTY_SLOT,
    ],
];

pub const PAGE_NAMES: [&str; PALETTE_PAGES] = [
    "地表",
    "植被",
    "矿石",
    "晶体",
    "建筑",
    "装饰",
    "林木",
    "花草",
    "羊毛",
    "羊毛",
    "染色玻璃",
    "染色玻璃",
    "山石",
    "深岩",
    "海晶与石英",
    "铜艺与晶簇",
    "木作",
    "泥砖与异界",
    "混凝土",
    "混凝土",
    "陶瓦",
    "陶瓦",
    "凝灰与砂岩",
    "雕刻砌石",
    "去皮木与竹",
    "下界木石",
    "铜艺与矿料",
    "树脂与灯材",
    "带釉陶瓦",
    "带釉陶瓦",
];

/// Creative-inventory categories matching vanilla Minecraft's block tabs.
/// Blocks may appear in more than one tab just like the vanilla creative
/// inventory (logs, sandstone, snow, glowstone and sea lantern).
pub const INVENTORY_TAB_COUNT: usize = 4;
pub const INVENTORY_TAB_NAMES: [&str; INVENTORY_TAB_COUNT] =
    ["建筑方块", "彩色方块", "自然方块", "功能方块"];

pub static INVENTORY_TABS: [&[u8]; INVENTORY_TAB_COUNT] = [
    &[
        LOG,
        SPRUCE_LOG,
        BIRCH_LOG,
        JUNGLE_LOG,
        ACACIA_LOG,
        DARK_OAK_LOG,
        PLANKS,
        SPRUCE_PLANKS,
        BIRCH_PLANKS,
        STONE,
        COBBLE,
        MOSSY_COBBLE,
        STONE_BRICKS,
        MOSSY_STONE_BRICKS,
        CRACKED_STONE_BRICKS,
        CHISELED_STONE_BRICKS,
        BRICK,
        SANDSTONE,
        RED_SANDSTONE,
        ICE,
        SNOW,
        SEA_LANTERN,
        COAL_BLOCK,
        IRON_BLOCK,
        GOLD_BLOCK,
        DIAMOND_BLOCK,
        EMERALD_BLOCK,
        LAPIS_BLOCK,
        POLISHED_GRANITE,
        POLISHED_DIORITE,
        POLISHED_ANDESITE,
        COBBLED_DEEPSLATE,
        POLISHED_DEEPSLATE,
        DEEPSLATE_BRICKS,
        DEEPSLATE_TILES,
        CHISELED_DEEPSLATE,
        POLISHED_BASALT,
        PRISMARINE,
        PRISMARINE_BRICKS,
        DARK_PRISMARINE,
        QUARTZ_BLOCK,
        QUARTZ_BRICKS,
        QUARTZ_PILLAR,
        SMOOTH_QUARTZ,
        END_STONE_BRICKS,
        COPPER_BLOCK,
        EXPOSED_COPPER,
        WEATHERED_COPPER,
        OXIDIZED_COPPER,
        CUT_COPPER,
        EXPOSED_CUT_COPPER,
        WEATHERED_CUT_COPPER,
        OXIDIZED_CUT_COPPER,
        JUNGLE_PLANKS,
        ACACIA_PLANKS,
        DARK_OAK_PLANKS,
        CHERRY_PLANKS,
        MANGROVE_PLANKS,
        BAMBOO_PLANKS,
        BAMBOO_MOSAIC,
        PACKED_MUD,
        MUD_BRICKS,
        NETHER_BRICKS,
        RED_NETHER_BRICKS,
        POLISHED_TUFF,
        TUFF_BRICKS,
        CHISELED_TUFF,
        CHISELED_TUFF_BRICKS,
        SMOOTH_SANDSTONE,
        CUT_SANDSTONE,
        CHISELED_SANDSTONE,
        SMOOTH_RED_SANDSTONE,
        CUT_RED_SANDSTONE,
        CHISELED_RED_SANDSTONE,
        CHISELED_QUARTZ_BLOCK,
        PURPUR_BLOCK,
        PURPUR_PILLAR,
        POLISHED_BLACKSTONE,
        POLISHED_BLACKSTONE_BRICKS,
        CRACKED_POLISHED_BLACKSTONE_BRICKS,
        CHISELED_POLISHED_BLACKSTONE,
        STRIPPED_OAK_LOG,
        STRIPPED_SPRUCE_LOG,
        STRIPPED_BIRCH_LOG,
        STRIPPED_JUNGLE_LOG,
        STRIPPED_ACACIA_LOG,
        STRIPPED_DARK_OAK_LOG,
        STRIPPED_CHERRY_LOG,
        STRIPPED_MANGROVE_LOG,
        BAMBOO_BLOCK,
        CRIMSON_PLANKS,
        WARPED_PLANKS,
        CRIMSON_STEM,
        WARPED_STEM,
        STRIPPED_CRIMSON_STEM,
        STRIPPED_WARPED_STEM,
        CRACKED_NETHER_BRICKS,
        CHISELED_NETHER_BRICKS,
        CHISELED_COPPER,
        EXPOSED_CHISELED_COPPER,
        WEATHERED_CHISELED_COPPER,
        OXIDIZED_CHISELED_COPPER,
        SMOOTH_STONE,
        RESIN_BLOCK,
        RESIN_BRICKS,
        CHISELED_RESIN_BRICKS,
        HAY_BLOCK,
        DRIED_KELP_BLOCK,
    ],
    &[
        WHITE_WOOL,
        ORANGE_WOOL,
        MAGENTA_WOOL,
        LIGHT_BLUE_WOOL,
        YELLOW_WOOL,
        LIME_WOOL,
        PINK_WOOL,
        GRAY_WOOL,
        LIGHT_GRAY_WOOL,
        CYAN_WOOL,
        PURPLE_WOOL,
        BLUE_WOOL,
        BROWN_WOOL,
        GREEN_WOOL,
        RED_WOOL,
        BLACK_WOOL,
        WHITE_STAINED_GLASS,
        ORANGE_STAINED_GLASS,
        MAGENTA_STAINED_GLASS,
        LIGHT_BLUE_STAINED_GLASS,
        YELLOW_STAINED_GLASS,
        LIME_STAINED_GLASS,
        PINK_STAINED_GLASS,
        GRAY_STAINED_GLASS,
        LIGHT_GRAY_STAINED_GLASS,
        CYAN_STAINED_GLASS,
        PURPLE_STAINED_GLASS,
        BLUE_STAINED_GLASS,
        BROWN_STAINED_GLASS,
        GREEN_STAINED_GLASS,
        RED_STAINED_GLASS,
        BLACK_STAINED_GLASS,
        TERRACOTTA,
        GLASS,
        WHITE_CONCRETE,
        ORANGE_CONCRETE,
        MAGENTA_CONCRETE,
        LIGHT_BLUE_CONCRETE,
        YELLOW_CONCRETE,
        LIME_CONCRETE,
        PINK_CONCRETE,
        GRAY_CONCRETE,
        LIGHT_GRAY_CONCRETE,
        CYAN_CONCRETE,
        PURPLE_CONCRETE,
        BLUE_CONCRETE,
        BROWN_CONCRETE,
        GREEN_CONCRETE,
        RED_CONCRETE,
        BLACK_CONCRETE,
        WHITE_TERRACOTTA,
        ORANGE_TERRACOTTA,
        MAGENTA_TERRACOTTA,
        LIGHT_BLUE_TERRACOTTA,
        YELLOW_TERRACOTTA,
        LIME_TERRACOTTA,
        PINK_TERRACOTTA,
        GRAY_TERRACOTTA,
        LIGHT_GRAY_TERRACOTTA,
        CYAN_TERRACOTTA,
        PURPLE_TERRACOTTA,
        BLUE_TERRACOTTA,
        BROWN_TERRACOTTA,
        GREEN_TERRACOTTA,
        RED_TERRACOTTA,
        BLACK_TERRACOTTA,
        WHITE_GLAZED_TERRACOTTA,
        ORANGE_GLAZED_TERRACOTTA,
        MAGENTA_GLAZED_TERRACOTTA,
        LIGHT_BLUE_GLAZED_TERRACOTTA,
        YELLOW_GLAZED_TERRACOTTA,
        LIME_GLAZED_TERRACOTTA,
        PINK_GLAZED_TERRACOTTA,
        GRAY_GLAZED_TERRACOTTA,
        LIGHT_GRAY_GLAZED_TERRACOTTA,
        CYAN_GLAZED_TERRACOTTA,
        PURPLE_GLAZED_TERRACOTTA,
        BLUE_GLAZED_TERRACOTTA,
        BROWN_GLAZED_TERRACOTTA,
        GREEN_GLAZED_TERRACOTTA,
        RED_GLAZED_TERRACOTTA,
        BLACK_GLAZED_TERRACOTTA,
    ],
    &[
        GRASS,
        PODZOL,
        DIRT,
        CLAY,
        GRAVEL,
        SAND,
        RED_SAND,
        STONE,
        ICE,
        SNOW,
        OBSIDIAN,
        COAL_ORE,
        IRON_ORE,
        GOLD_ORE,
        DIAMOND_ORE,
        EMERALD_ORE,
        LAPIS_ORE,
        GLOWSTONE,
        LOG,
        SPRUCE_LOG,
        BIRCH_LOG,
        JUNGLE_LOG,
        ACACIA_LOG,
        DARK_OAK_LOG,
        LEAVES,
        PINE_LEAVES,
        BIRCH_LEAVES,
        JUNGLE_LEAVES,
        ACACIA_LEAVES,
        DARK_OAK_LEAVES,
        SHORT_GRASS,
        FERN,
        DEAD_BUSH,
        DANDELION,
        POPPY,
        CORNFLOWER,
        OXEYE_DAISY,
        RED_MUSHROOM,
        BROWN_MUSHROOM,
        CACTUS,
        MOSS_BLOCK,
        PUMPKIN,
        SANDSTONE,
        RED_SANDSTONE,
        GRANITE,
        DIORITE,
        ANDESITE,
        CALCITE,
        TUFF,
        SMOOTH_BASALT,
        DEEPSLATE,
        BASALT,
        BLACKSTONE,
        END_STONE,
        AMETHYST_BLOCK,
        CHERRY_LOG,
        MANGROVE_LOG,
        MUD,
        NETHERRACK,
        CRYING_OBSIDIAN,
        GILDED_BLACKSTONE,
        MAGMA_BLOCK,
        RAW_COPPER_BLOCK,
        RAW_IRON_BLOCK,
        RAW_GOLD_BLOCK,
    ],
    &[
        CRAFTING_TABLE,
        FURNACE,
        BOOKSHELF,
        SEA_LANTERN,
        GLOWSTONE,
        SHROOMLIGHT,
        OCHRE_FROGLIGHT,
        CHISELED_BOOKSHELF,
        VERDANT_FROGLIGHT,
        PEARLESCENT_FROGLIGHT,
    ],
];

#[inline]
pub fn inventory_tab_items(tab: usize) -> &'static [u8] {
    INVENTORY_TABS.get(tab).copied().unwrap_or(&[])
}

#[inline]
pub fn inventory_tab_for_block(block: u8) -> usize {
    INVENTORY_TABS
        .iter()
        .position(|items| items.contains(&block))
        .unwrap_or(0)
}

#[inline]
pub fn def(id: u8) -> &'static BlockDef {
    DEFS.get(id as usize).unwrap_or(&DEFS[0])
}

#[inline]
pub fn is_solid(id: u8) -> bool {
    id < BLOCK_COUNT && id != AIR && id != WATER && !is_environment_plant(id)
}

#[inline]
pub fn blocks_light(id: u8) -> bool {
    id < BLOCK_COUNT
        && !is_environment_plant(id)
        && !matches!(id, AIR | WATER | ICE)
        && !is_glass(id)
}

#[inline]
pub fn emissive(id: u8) -> f32 {
    def(id).emissive
}

#[inline]
pub fn is_targetable(id: u8) -> bool {
    is_valid_id(id) && id != AIR && id != WATER
}

#[inline]
pub fn is_valid_id(id: u8) -> bool {
    id < BLOCK_COUNT
}

#[inline]
pub fn palette_block(page: usize, slot: usize) -> Option<u8> {
    HOTBARS
        .get(page)?
        .get(slot)
        .copied()
        .filter(|&id| id != EMPTY_SLOT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_consistent() {
        assert_eq!(DEFS.len(), BLOCK_COUNT as usize);
        for (i, item) in DEFS.iter().enumerate() {
            assert_eq!(item.id as usize, i);
            assert!(is_valid_id(item.id));
        }
        assert!(!is_solid(AIR));
        assert!(!is_solid(WATER));
        assert!(!is_targetable(WATER));
        assert!(is_solid(GLASS));
        assert!(is_solid(ORANGE_WOOL));
        assert!(is_solid(WHITE_STAINED_GLASS));
        assert!(is_solid(BLACK_STAINED_GLASS));
        assert!(!is_solid(SHORT_GRASS));
        assert!(is_targetable(POPPY));
        assert!(is_environment_plant(FERN));
        assert!(!is_environment_plant(JUNGLE_LEAVES));
        assert!(!blocks_light(DEAD_BUSH));
        assert!(blocks_light(ORANGE_WOOL));
        for id in WHITE_STAINED_GLASS..=BLACK_STAINED_GLASS {
            assert!(is_stained_glass(id));
            assert!(is_glass(id));
            assert!(!blocks_light(id));
        }
        assert!(is_glass(GLASS));
        assert!(!is_stained_glass(GLASS));
        assert!(!is_glass(ORANGE_WOOL));
        assert!(blocks_light(GLOWSTONE));
        assert!(emissive(GLOWSTONE) > 0.5);
        let mut seen = std::collections::HashSet::new();
        let mut slots = 0usize;
        for page in HOTBARS {
            for id in page {
                if id == EMPTY_SLOT {
                    continue;
                }
                slots += 1;
                assert!(is_targetable(id));
                assert!(seen.insert(id), "duplicate palette block {id}");
            }
        }
        assert_eq!(slots, seen.len());
        assert_eq!(seen.len(), BLOCK_COUNT as usize - 3);
        assert_eq!(PALETTE_PAGES, 30);
        for block in [
            JUNGLE_LOG,
            JUNGLE_LEAVES,
            ACACIA_LOG,
            ACACIA_LEAVES,
            DARK_OAK_LOG,
            DARK_OAK_LEAVES,
            SHORT_GRASS,
            FERN,
            POPPY,
            DANDELION,
            CORNFLOWER,
            OXEYE_DAISY,
            RED_MUSHROOM,
            BROWN_MUSHROOM,
            DEAD_BUSH,
        ] {
            assert!(
                seen.contains(&block),
                "new block {block} should be in palette"
            );
        }
        assert_eq!(palette_block(11, 7), None);
        assert_eq!(palette_block(9, 3), Some(BLACK_WOOL));
        assert_eq!(palette_block(10, 0), Some(WHITE_STAINED_GLASS));
        assert_eq!(palette_block(11, 6), Some(BLACK_STAINED_GLASS));
        assert_eq!(palette_block(6, 0), Some(JUNGLE_LOG));

        assert_eq!(INVENTORY_TAB_COUNT, 4);
        assert_eq!(INVENTORY_TABS[0].len(), 108);
        assert_eq!(INVENTORY_TABS[1].len(), 82);
        assert_eq!(INVENTORY_TABS[2].len(), 65);
        assert_eq!(INVENTORY_TABS[3].len(), 10);
        assert_eq!(
            INVENTORY_TAB_NAMES,
            ["建筑方块", "彩色方块", "自然方块", "功能方块"]
        );
        let mut tab_seen = std::collections::HashSet::new();
        for items in INVENTORY_TABS {
            let mut unique = std::collections::HashSet::new();
            for &id in items {
                assert!(is_valid_id(id) && id != AIR && id != WATER);
                assert!(
                    seen.contains(&id),
                    "tab item {id} is not in the hotbar palette"
                );
                assert!(unique.insert(id), "duplicate block {id} within one tab");
                tab_seen.insert(id);
            }
        }
        assert_eq!(
            tab_seen.len(),
            seen.len(),
            "every material belongs to a MC tab"
        );
        assert_eq!(inventory_tab_for_block(GRASS), 2);
        assert_eq!(inventory_tab_for_block(LOG), 0);
        assert_eq!(inventory_tab_for_block(WHITE_WOOL), 1);
        assert_eq!(inventory_tab_for_block(ORANGE_WOOL), 1);
        assert_eq!(inventory_tab_for_block(BLACK_WOOL), 1);
        assert_eq!(inventory_tab_for_block(WHITE_STAINED_GLASS), 1);
        assert_eq!(inventory_tab_for_block(RED_STAINED_GLASS), 1);
        assert_eq!(inventory_tab_for_block(BLACK_STAINED_GLASS), 1);
        assert_eq!(inventory_tab_for_block(FURNACE), 3);
        assert_eq!(inventory_tab_for_block(JUNGLE_LEAVES), 2);
        assert_eq!(inventory_tab_for_block(GLOWSTONE), 2);
    }

    #[test]
    fn light_classes_match_block_rules() {
        for id in 0..=255u8 {
            let class = LIGHT_CLASSES[id as usize];
            let expected = if matches!(
                id,
                LEAVES
                    | PINE_LEAVES
                    | BIRCH_LEAVES
                    | JUNGLE_LEAVES
                    | ACACIA_LEAVES
                    | DARK_OAK_LEAVES
            ) {
                LIGHT_FOLIAGE
            } else if blocks_light(id) {
                LIGHT_OPAQUE
            } else {
                LIGHT_TRANSPARENT
            };
            assert_eq!(class, expected, "block id {id}");
        }
    }
}
