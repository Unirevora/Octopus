#[path = "block/expansion.rs"]
mod expansion;
pub(crate) use expansion::*;

#[path = "block/shapes.rs"]
mod shapes;
pub(crate) use shapes::*;

/// World storage reserves the final byte value for extended block IDs.
/// Public IDs must not be narrowed when used in commands, hotbars or textures.
pub type BlockId = u16;

pub const AIR: BlockId = 0;
pub const GRASS: BlockId = 1;
pub const DIRT: BlockId = 2;
pub const STONE: BlockId = 3;
pub const COBBLE: BlockId = 4;
pub const SAND: BlockId = 5;
pub const LOG: BlockId = 6;
pub const LEAVES: BlockId = 7;
pub const PINE_LEAVES: BlockId = 8;
pub const PLANKS: BlockId = 9;
pub const BRICK: BlockId = 10;
pub const GLASS: BlockId = 11;
pub const SNOW: BlockId = 12;
pub const GLOWSTONE: BlockId = 13;
pub const WATER: BlockId = 14;
pub const STONE_BRICKS: BlockId = 15;
pub const MOSSY_COBBLE: BlockId = 16;
pub const OBSIDIAN: BlockId = 17;
pub const ICE: BlockId = 18;
pub const SEA_LANTERN: BlockId = 19;
pub const BEDROCK: BlockId = 20;
pub const CACTUS: BlockId = 21;
pub const PODZOL: BlockId = 22;
pub const RED_SAND: BlockId = 23;
pub const GRAVEL: BlockId = 24;
pub const CLAY: BlockId = 25;
pub const SPRUCE_LOG: BlockId = 26;
pub const BIRCH_LOG: BlockId = 27;
pub const BIRCH_LEAVES: BlockId = 28;
pub const MOSS_BLOCK: BlockId = 29;
pub const PUMPKIN: BlockId = 30;
pub const COAL_ORE: BlockId = 31;
pub const IRON_ORE: BlockId = 32;
pub const GOLD_ORE: BlockId = 33;
pub const DIAMOND_ORE: BlockId = 34;
pub const EMERALD_ORE: BlockId = 35;
pub const LAPIS_ORE: BlockId = 36;
pub const COAL_BLOCK: BlockId = 37;
pub const IRON_BLOCK: BlockId = 38;
pub const GOLD_BLOCK: BlockId = 39;
pub const DIAMOND_BLOCK: BlockId = 40;
pub const EMERALD_BLOCK: BlockId = 41;
pub const LAPIS_BLOCK: BlockId = 42;
pub const SPRUCE_PLANKS: BlockId = 43;
pub const BIRCH_PLANKS: BlockId = 44;
pub const MOSSY_STONE_BRICKS: BlockId = 45;
pub const CRACKED_STONE_BRICKS: BlockId = 46;
pub const CHISELED_STONE_BRICKS: BlockId = 47;
pub const SANDSTONE: BlockId = 48;
pub const RED_SANDSTONE: BlockId = 49;
pub const TERRACOTTA: BlockId = 50;
pub const BOOKSHELF: BlockId = 51;
pub const CRAFTING_TABLE: BlockId = 52;
pub const FURNACE: BlockId = 53;
pub const WHITE_WOOL: BlockId = 54;
pub const RED_WOOL: BlockId = 55;
pub const BLUE_WOOL: BlockId = 56;
pub const JUNGLE_LOG: BlockId = 57;
pub const JUNGLE_LEAVES: BlockId = 58;
pub const ACACIA_LOG: BlockId = 59;
pub const ACACIA_LEAVES: BlockId = 60;
pub const DARK_OAK_LOG: BlockId = 61;
pub const DARK_OAK_LEAVES: BlockId = 62;
pub const SHORT_GRASS: BlockId = 63;
pub const FERN: BlockId = 64;
pub const POPPY: BlockId = 65;
pub const DANDELION: BlockId = 66;
pub const CORNFLOWER: BlockId = 67;
pub const OXEYE_DAISY: BlockId = 68;
pub const RED_MUSHROOM: BlockId = 69;
pub const BROWN_MUSHROOM: BlockId = 70;
pub const DEAD_BUSH: BlockId = 71;
pub const ORANGE_WOOL: BlockId = 72;
pub const MAGENTA_WOOL: BlockId = 73;
pub const LIGHT_BLUE_WOOL: BlockId = 74;
pub const YELLOW_WOOL: BlockId = 75;
pub const LIME_WOOL: BlockId = 76;
pub const PINK_WOOL: BlockId = 77;
pub const GRAY_WOOL: BlockId = 78;
pub const LIGHT_GRAY_WOOL: BlockId = 79;
pub const CYAN_WOOL: BlockId = 80;
pub const PURPLE_WOOL: BlockId = 81;
pub const BROWN_WOOL: BlockId = 82;
pub const GREEN_WOOL: BlockId = 83;
pub const BLACK_WOOL: BlockId = 84;
pub const WHITE_STAINED_GLASS: BlockId = 85;
pub const ORANGE_STAINED_GLASS: BlockId = 86;
pub const MAGENTA_STAINED_GLASS: BlockId = 87;
pub const LIGHT_BLUE_STAINED_GLASS: BlockId = 88;
pub const YELLOW_STAINED_GLASS: BlockId = 89;
pub const LIME_STAINED_GLASS: BlockId = 90;
pub const PINK_STAINED_GLASS: BlockId = 91;
pub const GRAY_STAINED_GLASS: BlockId = 92;
pub const LIGHT_GRAY_STAINED_GLASS: BlockId = 93;
pub const CYAN_STAINED_GLASS: BlockId = 94;
pub const PURPLE_STAINED_GLASS: BlockId = 95;
pub const BLUE_STAINED_GLASS: BlockId = 96;
pub const BROWN_STAINED_GLASS: BlockId = 97;
pub const GREEN_STAINED_GLASS: BlockId = 98;
pub const RED_STAINED_GLASS: BlockId = 99;
pub const BLACK_STAINED_GLASS: BlockId = 100;
pub const BLOCK_COUNT: BlockId = {
    assert!(EXPANSION_START as usize + MATERIALS.len() == SHAPE_START as usize);
    let count = SHAPE_START as usize + SHAPES.len();
    // This is an exclusive bound, not an assignable ID. EMPTY_SLOT must remain invalid.
    assert!(count <= ID_LIMIT as usize);
    count as BlockId
};
pub const LAST_BLOCK_ID: BlockId = BLOCK_COUNT - 1;
pub const EMPTY_SLOT: BlockId = BlockId::MAX;

#[inline]
pub const fn is_environment_plant(id: BlockId) -> bool {
    id >= SHORT_GRASS && id <= DEAD_BUSH
}

#[inline]
pub const fn is_stained_glass(id: BlockId) -> bool {
    matches!(canonical(id), WHITE_STAINED_GLASS..=BLACK_STAINED_GLASS | WHITE_STAINED_GLASS_PANE..=BLACK_STAINED_GLASS_PANE)
}

#[inline]
pub const fn is_glass(id: BlockId) -> bool {
    matches!(canonical(id), GLASS | GLASS_PANE) || is_stained_glass(id)
}

pub const LIGHT_TRANSPARENT: u8 = 0;
pub const LIGHT_OPAQUE: u8 = 1;
pub const LIGHT_FOLIAGE: u8 = 2;

const fn build_light_classes() -> [u8; BLOCK_COUNT as usize] {
    let mut table = [LIGHT_TRANSPARENT; BLOCK_COUNT as usize];
    let mut index = 0;
    while index < table.len() {
        let block = index as BlockId;
        if matches!(
            block,
            LEAVES | PINE_LEAVES | BIRCH_LEAVES | JUNGLE_LEAVES | ACACIA_LEAVES | DARK_OAK_LEAVES
        ) {
            table[index] = LIGHT_FOLIAGE;
        } else if DEFS[index].blocks_light {
            table[index] = LIGHT_OPAQUE;
        }
        index += 1;
    }
    table
}

pub static LIGHT_CLASSES: [u8; BLOCK_COUNT as usize] = build_light_classes();

#[derive(Clone, Copy, Debug)]
pub struct BlockDef {
    pub id: BlockId,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub solid: bool,
    pub blocks_light: bool,
    pub emissive: f32,
}

const fn make_def(
    id: BlockId,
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
    let mut j = 0;
    while j < SHAPES.len() {
        let item = SHAPES[j].definition;
        assert!(item.id as usize == i + m + j);
        defs[i + m + j] = item;
        j += 1;
    }
    defs
};

/// Creative-inventory categories matching vanilla Minecraft's block tabs.
/// Blocks may appear in more than one tab just like the vanilla creative
/// inventory (logs, sandstone, snow, glowstone and sea lantern).
pub const INVENTORY_TAB_COUNT: usize = 6;
pub const INVENTORY_TAB_NAMES: [&str; INVENTORY_TAB_COUNT] = [
    "建筑方块",
    "彩色方块",
    "自然方块",
    "功能方块",
    "楼梯台阶",
    "门窗围栏",
];

pub static INVENTORY_TABS: [&[BlockId]; INVENTORY_TAB_COUNT] = [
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
        NETHERITE_BLOCK,
        BONE_BLOCK,
        CRACKED_DEEPSLATE_BRICKS,
        CRACKED_DEEPSLATE_TILES,
        PALE_OAK_PLANKS,
        STRIPPED_PALE_OAK_LOG,
        OAK_WOOD,
        SPRUCE_WOOD,
        BIRCH_WOOD,
        JUNGLE_WOOD,
        ACACIA_WOOD,
        DARK_OAK_WOOD,
        MANGROVE_WOOD,
        CHERRY_WOOD,
        PALE_OAK_WOOD,
        POPLAR_WOOD,
        STRIPPED_OAK_WOOD,
        STRIPPED_SPRUCE_WOOD,
        STRIPPED_BIRCH_WOOD,
        STRIPPED_JUNGLE_WOOD,
        STRIPPED_ACACIA_WOOD,
        STRIPPED_DARK_OAK_WOOD,
        STRIPPED_MANGROVE_WOOD,
        STRIPPED_CHERRY_WOOD,
        STRIPPED_PALE_OAK_WOOD,
        STRIPPED_POPLAR_WOOD,
        CRIMSON_HYPHAE,
        WARPED_HYPHAE,
        STRIPPED_CRIMSON_HYPHAE,
        STRIPPED_WARPED_HYPHAE,
        STRIPPED_BAMBOO_BLOCK,
        STRIPPED_POPLAR_LOG,
        POPLAR_PLANKS,
        REINFORCED_DEEPSLATE,
        POLISHED_CINNABAR,
        CINNABAR_BRICKS,
        CHISELED_CINNABAR,
        POLISHED_SULFUR,
        SULFUR_BRICKS,
        CHISELED_SULFUR,
        CALCITE_PILLAR,
        POLISHED_CALCITE,
        POLISHED_CALCITE_BRICKS,
        SNOW_BRICKS,
        PACKED_ICE_BRICKS,
        CHISELED_PACKED_ICE,
        CHISELED_SOULSHALE,
        OAK_LOG_X,
        OAK_LOG_Z,
        SPRUCE_LOG_X,
        SPRUCE_LOG_Z,
        BIRCH_LOG_X,
        BIRCH_LOG_Z,
        JUNGLE_LOG_X,
        JUNGLE_LOG_Z,
        ACACIA_LOG_X,
        ACACIA_LOG_Z,
        DARK_OAK_LOG_X,
        DARK_OAK_LOG_Z,
        MANGROVE_LOG_X,
        MANGROVE_LOG_Z,
        CHERRY_LOG_X,
        CHERRY_LOG_Z,
        PALE_OAK_LOG_X,
        PALE_OAK_LOG_Z,
        POPLAR_LOG_X,
        POPLAR_LOG_Z,
        CRIMSON_STEM_X,
        CRIMSON_STEM_Z,
        WARPED_STEM_X,
        WARPED_STEM_Z,
        STRIPPED_OAK_LOG_X,
        STRIPPED_OAK_LOG_Z,
        STRIPPED_SPRUCE_LOG_X,
        STRIPPED_SPRUCE_LOG_Z,
        STRIPPED_BIRCH_LOG_X,
        STRIPPED_BIRCH_LOG_Z,
        STRIPPED_JUNGLE_LOG_X,
        STRIPPED_JUNGLE_LOG_Z,
        STRIPPED_ACACIA_LOG_X,
        STRIPPED_ACACIA_LOG_Z,
        STRIPPED_DARK_OAK_LOG_X,
        STRIPPED_DARK_OAK_LOG_Z,
        STRIPPED_MANGROVE_LOG_X,
        STRIPPED_MANGROVE_LOG_Z,
        STRIPPED_CHERRY_LOG_X,
        STRIPPED_CHERRY_LOG_Z,
        STRIPPED_PALE_OAK_LOG_X,
        STRIPPED_PALE_OAK_LOG_Z,
        STRIPPED_POPLAR_LOG_X,
        STRIPPED_POPLAR_LOG_Z,
        STRIPPED_CRIMSON_STEM_X,
        STRIPPED_CRIMSON_STEM_Z,
        STRIPPED_WARPED_STEM_X,
        STRIPPED_WARPED_STEM_Z,
        BAMBOO_BLOCK_X,
        BAMBOO_BLOCK_Z,
        STRIPPED_BAMBOO_BLOCK_X,
        STRIPPED_BAMBOO_BLOCK_Z,
        QUARTZ_PILLAR_X,
        QUARTZ_PILLAR_Z,
        PURPUR_PILLAR_X,
        PURPUR_PILLAR_Z,
        CALCITE_PILLAR_X,
        CALCITE_PILLAR_Z,
        BONE_BLOCK_X,
        BONE_BLOCK_Z,
        BASALT_X,
        BASALT_Z,
        POLISHED_BASALT_X,
        POLISHED_BASALT_Z,
        HAY_BLOCK_X,
        HAY_BLOCK_Z,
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
        WHITE_CONCRETE_POWDER,
        ORANGE_CONCRETE_POWDER,
        MAGENTA_CONCRETE_POWDER,
        LIGHT_BLUE_CONCRETE_POWDER,
        YELLOW_CONCRETE_POWDER,
        LIME_CONCRETE_POWDER,
        PINK_CONCRETE_POWDER,
        GRAY_CONCRETE_POWDER,
        LIGHT_GRAY_CONCRETE_POWDER,
        CYAN_CONCRETE_POWDER,
        PURPLE_CONCRETE_POWDER,
        BLUE_CONCRETE_POWDER,
        BROWN_CONCRETE_POWDER,
        GREEN_CONCRETE_POWDER,
        RED_CONCRETE_POWDER,
        BLACK_CONCRETE_POWDER,
        WHITE_SHULKER_BOX,
        ORANGE_SHULKER_BOX,
        MAGENTA_SHULKER_BOX,
        LIGHT_BLUE_SHULKER_BOX,
        YELLOW_SHULKER_BOX,
        LIME_SHULKER_BOX,
        PINK_SHULKER_BOX,
        GRAY_SHULKER_BOX,
        LIGHT_GRAY_SHULKER_BOX,
        CYAN_SHULKER_BOX,
        PURPLE_SHULKER_BOX,
        BLUE_SHULKER_BOX,
        BROWN_SHULKER_BOX,
        GREEN_SHULKER_BOX,
        RED_SHULKER_BOX,
        BLACK_SHULKER_BOX,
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
        COPPER_ORE,
        REDSTONE_ORE,
        DEEPSLATE_COAL_ORE,
        DEEPSLATE_IRON_ORE,
        DEEPSLATE_COPPER_ORE,
        DEEPSLATE_GOLD_ORE,
        DEEPSLATE_REDSTONE_ORE,
        DEEPSLATE_EMERALD_ORE,
        DEEPSLATE_LAPIS_ORE,
        DEEPSLATE_DIAMOND_ORE,
        NETHER_GOLD_ORE,
        NETHER_QUARTZ_ORE,
        ANCIENT_DEBRIS,
        TUBE_CORAL_BLOCK,
        BRAIN_CORAL_BLOCK,
        BUBBLE_CORAL_BLOCK,
        FIRE_CORAL_BLOCK,
        HORN_CORAL_BLOCK,
        DEAD_TUBE_CORAL_BLOCK,
        DEAD_BRAIN_CORAL_BLOCK,
        DEAD_BUBBLE_CORAL_BLOCK,
        DEAD_FIRE_CORAL_BLOCK,
        DEAD_HORN_CORAL_BLOCK,
        SPONGE,
        WET_SPONGE,
        BLUE_ICE,
        MELON,
        HONEYCOMB_BLOCK,
        DRIPSTONE_BLOCK,
        SOUL_SAND,
        SOUL_SOIL,
        PALE_OAK_LOG,
        POPLAR_LOG,
        COARSE_DIRT,
        ROOTED_DIRT,
        MYCELIUM,
        MUDDY_MANGROVE_ROOTS,
        PALE_MOSS_BLOCK,
        BUDDING_AMETHYST,
        BROWN_MUSHROOM_BLOCK,
        RED_MUSHROOM_BLOCK,
        MUSHROOM_STEM,
        BEE_NEST,
        CRIMSON_NYLIUM,
        WARPED_NYLIUM,
        NETHER_WART_BLOCK,
        WARPED_WART_BLOCK,
        SCULK,
        SCULK_CATALYST,
        SUSPICIOUS_SAND,
        SUSPICIOUS_GRAVEL,
        CARVED_PUMPKIN,
        CREAKING_HEART,
        CINNABAR,
        SULFUR,
        POTENT_SULFUR,
        FULL_BEE_NEST,
        BLOOMING_SCULK_CATALYST,
        AWAKE_CREAKING_HEART,
        SNOWY_GRASS_BLOCK,
        SNOWY_PODZOL,
        SNOWY_MYCELIUM,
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
        REDSTONE_BLOCK,
        TARGET,
        BARREL,
        BEEHIVE,
        NOTE_BLOCK,
        JUKEBOX,
        LODESTONE,
        REDSTONE_LAMP,
        JACK_O_LANTERN,
        COPPER_BULB,
        EXPOSED_COPPER_BULB,
        WEATHERED_COPPER_BULB,
        OXIDIZED_COPPER_BULB,
        SHULKER_BOX,
        CARTOGRAPHY_TABLE,
        FLETCHING_TABLE,
        SMITHING_TABLE,
        LOOM,
        BLAST_FURNACE,
        SMOKER,
        DISPENSER,
        DROPPER,
        PISTON,
        STICKY_PISTON,
        OBSERVER,
        CRAFTER,
        TNT,
        RESPAWN_ANCHOR,
        COMMAND_BLOCK,
        CHAIN_COMMAND_BLOCK,
        REPEATING_COMMAND_BLOCK,
        STRUCTURE_BLOCK,
        JIGSAW,
        TEST_BLOCK,
        TEST_INSTANCE_BLOCK,
        LIT_FURNACE,
        LIT_BLAST_FURNACE,
        LIT_SMOKER,
        FULL_BEEHIVE,
        CHARGED_RESPAWN_ANCHOR,
        FULL_CHISELED_BOOKSHELF,
        UNLIT_REDSTONE_LAMP,
        UNLIT_COPPER_BULB,
        UNLIT_EXPOSED_COPPER_BULB,
        UNLIT_WEATHERED_COPPER_BULB,
        UNLIT_OXIDIZED_COPPER_BULB,
        OPEN_BARREL,
    ],
    &shapes::STEPS,
    &shapes::OPENINGS,
];

#[inline]
pub fn inventory_tab_items(tab: usize) -> &'static [BlockId] {
    INVENTORY_TABS.get(tab).copied().unwrap_or(&[])
}

#[inline]
pub fn inventory_tab_for_block(block: BlockId) -> usize {
    INVENTORY_TABS
        .iter()
        .position(|items| items.contains(&canonical(block)))
        .unwrap_or(0)
}

#[inline]
pub fn def(id: BlockId) -> &'static BlockDef {
    DEFS.get(canonical(id) as usize).unwrap_or(&DEFS[0])
}

#[inline]
pub fn is_solid(id: BlockId) -> bool {
    def(id).solid
}

#[inline]
pub fn blocks_light(id: BlockId) -> bool {
    def(id).blocks_light
}

#[inline]
pub fn emissive(id: BlockId) -> f32 {
    def(id).emissive
}

#[inline]
pub fn is_targetable(id: BlockId) -> bool {
    is_valid_id(id) && id != AIR && id != WATER
}

#[inline]
pub const fn is_valid_id(id: BlockId) -> bool {
    canonical(id) < BLOCK_COUNT && state(id) <= shape(id).state_mask()
}

#[inline]
pub const fn is_selectable(id: BlockId) -> bool {
    id <= LAST_BLOCK_ID && !matches!(id, AIR | WATER | BEDROCK)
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
        assert_eq!(INVENTORY_TAB_COUNT, 6);
        assert!(!is_selectable(EMPTY_SLOT));
        assert!(!is_selectable(BLOCK_COUNT));
        for id in 255..SHAPE_START {
            assert!(is_solid(id));
            assert_eq!(LIGHT_CLASSES[id as usize], LIGHT_OPAQUE);
        }
        assert_eq!(
            INVENTORY_TAB_NAMES,
            [
                "建筑方块",
                "彩色方块",
                "自然方块",
                "功能方块",
                "楼梯台阶",
                "门窗围栏"
            ]
        );
        let mut tab_seen = std::collections::HashSet::new();
        for items in INVENTORY_TABS {
            let mut unique = std::collections::HashSet::new();
            for &id in items {
                assert!(is_selectable(id));
                assert!(unique.insert(id), "duplicate block {id} within one tab");
                tab_seen.insert(id);
            }
        }
        assert_eq!(
            tab_seen.len(),
            BLOCK_COUNT as usize - 3,
            "every material belongs to a MC tab"
        );
        assert_eq!(
            INVENTORY_TABS.map(|tab| tab.len()),
            [221, 114, 127, 57, 135, 122]
        );
        for id in SHAPE_START..BLOCK_COUNT {
            let tab = if matches!(shape(id), Shape::Stairs | Shape::Slab) {
                4
            } else {
                5
            };
            assert_eq!(inventory_tab_for_block(id), tab);
            assert_eq!(
                INVENTORY_TABS
                    .iter()
                    .filter(|items| items.contains(&id))
                    .count(),
                1
            );
        }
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
    fn only_legal_placed_states_are_accepted_and_hotbars_are_canonical() {
        for raw in 0..=BlockId::MAX {
            let id = canonical(raw);
            let max = match shape(raw) {
                Shape::Cube | Shape::Fence | Shape::Wall => 0,
                Shape::Slab | Shape::Pane => 1,
                Shape::Stairs | Shape::Gate => 7,
                Shape::Trapdoor => 15,
                Shape::Door => 31,
            };
            assert_eq!(is_valid_id(raw), id < BLOCK_COUNT && state(raw) <= max);
            if !is_valid_id(raw) {
                assert!(!is_selectable(raw));
                continue;
            }
            assert_eq!(with_state(id, state(raw)), raw);
            assert_eq!(with_state(raw, 0), id);
            assert_eq!(def(raw).id, id);
            assert_eq!(shape(base_material(raw)), Shape::Cube);
            if raw != id {
                assert!(!is_selectable(raw));
            }
            if id >= SHAPE_START {
                assert!(is_solid(raw) && is_targetable(raw));
                assert_eq!(LIGHT_CLASSES[id as usize], LIGHT_TRANSPARENT);
                assert!(!blocks_light(raw));
                assert_eq!(base_material(raw), base_material(id));
            }
        }
        assert!(is_glass(with_state(GLASS_PANE, 1)));
        assert!(is_stained_glass(with_state(ORANGE_STAINED_GLASS_PANE, 1)));
        assert!(!is_glass(with_state(IRON_BARS, 1)));
        assert_eq!(with_state(OAK_DOOR, 0xff), with_state(OAK_DOOR, 31));
    }

    #[test]
    fn horizontal_pillars_preserve_manual_orientation() {
        let mut count = 0;
        for id in 0..BLOCK_COUNT {
            assert_eq!(orient_for_placement(id, 1), id);
            assert_eq!(orient_for_placement(id, 255), id);
            if let Some((upright, axis)) = beam(id) {
                count += 1;
                assert!(matches!(axis, 0 | 2));
                assert!(beam(upright).is_none());
                assert_eq!(orient_for_placement(upright, axis), id);
                assert_eq!(orient_for_placement(id, 0), id);
                assert_eq!(orient_for_placement(id, 2), id);
            }
        }
        assert_eq!(count, 66);
        assert_eq!(orient_for_placement(STONE, 2), STONE);
    }

    #[test]
    fn light_classes_match_block_rules() {
        for id in 0..BLOCK_COUNT {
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
