//! Shared runtime and private-build face bindings. Slots are +X, -X, +Y, -Y, +Z, -Z.
use crate::block::*;

pub(super) const FACE_SLOTS: usize = 6;
pub(super) const GRASS_OVERLAY: &[&str] = &["grass_block_side_overlay", "grass_side_overlay"];
const NO_NAMES: &[&str] = &[];

const N_DIRT: &[&str] = &["dirt"];
const N_OAK_PLANKS: &[&str] = &["oak_planks", "planks_oak"];
const N_OAK_LOG_TOP: &[&str] = &["oak_log_top", "log_oak_top"];
const N_SPRUCE_LOG_TOP: &[&str] = &["spruce_log_top", "log_spruce_top"];
const N_BIRCH_LOG_TOP: &[&str] = &["birch_log_top", "log_birch_top"];
const N_JUNGLE_LOG_TOP: &[&str] = &["jungle_log_top", "log_jungle_top"];
const N_ACACIA_LOG_TOP: &[&str] = &["acacia_log_top", "log_acacia_top"];
const N_DARK_OAK_LOG_TOP: &[&str] = &["dark_oak_log_top", "log_big_oak_top"];
const N_SANDSTONE_TOP: &[&str] = &["sandstone_top"];
const N_SANDSTONE_BOTTOM: &[&str] = &["sandstone_bottom"];
const N_RED_SANDSTONE_TOP: &[&str] = &["red_sandstone_top"];
const N_RED_SANDSTONE_BOTTOM: &[&str] = &["red_sandstone_bottom"];
const N_FURNACE_TOP: &[&str] = &["furnace_top"];
const N_FURNACE_SIDE: &[&str] = &["furnace_side"];
const N_CACTUS_TOP: &[&str] = &["cactus_top"];
const N_CACTUS_BOTTOM: &[&str] = &["cactus_bottom"];
const N_PUMPKIN_TOP: &[&str] = &["pumpkin_top"];

#[derive(Clone, Copy)]
pub(super) struct FaceSpec {
    top: &'static [&'static str],
    bottom: &'static [&'static str],
    side: &'static [&'static str],
    front: &'static [&'static str],
    west: &'static [&'static str],
    north: &'static [&'static str],
}

impl FaceSpec {
    pub(super) fn aliases(self, slot: usize) -> &'static [&'static str] {
        match slot {
            1 if !self.west.is_empty() => self.west,
            5 if !self.north.is_empty() => self.north,
            2 => self.top,
            3 => self.bottom,
            4 if !self.front.is_empty() => self.front,
            _ => self.side,
        }
    }
}

fn simple(names: &'static [&'static str]) -> FaceSpec {
    FaceSpec {
        top: names,
        bottom: names,
        side: names,
        front: NO_NAMES,
        west: NO_NAMES,
        north: NO_NAMES,
    }
}

fn layered(
    top: &'static [&'static str],
    bottom: &'static [&'static str],
    side: &'static [&'static str],
) -> FaceSpec {
    FaceSpec {
        top,
        bottom,
        side,
        front: NO_NAMES,
        west: NO_NAMES,
        north: NO_NAMES,
    }
}

fn fronted(
    top: &'static [&'static str],
    bottom: &'static [&'static str],
    side: &'static [&'static str],
    front: &'static [&'static str],
) -> FaceSpec {
    FaceSpec {
        top,
        bottom,
        side,
        front,
        west: NO_NAMES,
        north: NO_NAMES,
    }
}

// Most vanilla-facing resource pack columns use <texture>_top for both ends.
macro_rules! column {
    ($texture:literal) => {
        layered(
            &[concat!($texture, "_top")],
            &[concat!($texture, "_top")],
            &[$texture],
        )
    };
}

pub(super) fn block_spec(block: u8) -> FaceSpec {
    let none = simple(NO_NAMES);
    match block {
        GRASS => layered(
            &["grass_block_top", "grass_top"],
            N_DIRT,
            &["grass_block_side", "grass_side"],
        ),
        DIRT => simple(N_DIRT),
        STONE => simple(&["stone"]),
        COBBLE => simple(&["cobblestone"]),
        SAND => simple(&["sand"]),
        LOG => layered(N_OAK_LOG_TOP, N_OAK_LOG_TOP, &["oak_log", "log_oak"]),
        LEAVES => simple(&["oak_leaves", "leaves_oak"]),
        PINE_LEAVES => simple(&["spruce_leaves", "leaves_spruce"]),
        PLANKS => simple(N_OAK_PLANKS),
        BRICK => simple(&["bricks"]),
        GLASS => simple(&["glass"]),
        SNOW => simple(&["snow", "snow_block"]),
        GLOWSTONE => simple(&["glowstone"]),
        WATER => layered(
            &["water_still", "water"],
            &["water_still", "water"],
            &["water_flow", "water_still", "water"],
        ),
        STONE_BRICKS => simple(&["stone_bricks", "stonebrick"]),
        MOSSY_COBBLE => simple(&["mossy_cobblestone", "cobblestone_mossy"]),
        OBSIDIAN => simple(&["obsidian"]),
        ICE => simple(&["ice", "packed_ice"]),
        SEA_LANTERN => simple(&["sea_lantern"]),
        BEDROCK => simple(&["bedrock"]),
        CACTUS => layered(N_CACTUS_TOP, N_CACTUS_BOTTOM, &["cactus_side"]),
        PODZOL => layered(&["podzol_top"], N_DIRT, &["podzol_side"]),
        RED_SAND => simple(&["red_sand"]),
        GRAVEL => simple(&["gravel"]),
        CLAY => simple(&["clay"]),
        SPRUCE_LOG => layered(
            N_SPRUCE_LOG_TOP,
            N_SPRUCE_LOG_TOP,
            &["spruce_log", "log_spruce"],
        ),
        BIRCH_LOG => layered(
            N_BIRCH_LOG_TOP,
            N_BIRCH_LOG_TOP,
            &["birch_log", "log_birch"],
        ),
        BIRCH_LEAVES => simple(&["birch_leaves", "leaves_birch"]),
        MOSS_BLOCK => simple(&["moss_block"]),
        PUMPKIN => layered(N_PUMPKIN_TOP, N_PUMPKIN_TOP, &["pumpkin_side"]),
        COAL_ORE => simple(&["coal_ore"]),
        IRON_ORE => simple(&["iron_ore"]),
        GOLD_ORE => simple(&["gold_ore"]),
        DIAMOND_ORE => simple(&["diamond_ore"]),
        EMERALD_ORE => simple(&["emerald_ore"]),
        LAPIS_ORE => simple(&["lapis_ore"]),
        COAL_BLOCK => simple(&["coal_block"]),
        IRON_BLOCK => simple(&["iron_block"]),
        GOLD_BLOCK => simple(&["gold_block"]),
        DIAMOND_BLOCK => simple(&["diamond_block"]),
        EMERALD_BLOCK => simple(&["emerald_block"]),
        LAPIS_BLOCK => simple(&["lapis_block"]),
        SPRUCE_PLANKS => simple(&["spruce_planks", "planks_spruce"]),
        BIRCH_PLANKS => simple(&["birch_planks", "planks_birch"]),
        MOSSY_STONE_BRICKS => simple(&["mossy_stone_bricks", "stonebrick_mossy"]),
        CRACKED_STONE_BRICKS => simple(&["cracked_stone_bricks", "stonebrick_cracked"]),
        CHISELED_STONE_BRICKS => simple(&["chiseled_stone_bricks", "stonebrick_carved"]),
        SANDSTONE => layered(
            N_SANDSTONE_TOP,
            N_SANDSTONE_BOTTOM,
            &["sandstone", "sandstone_normal"],
        ),
        RED_SANDSTONE => layered(
            N_RED_SANDSTONE_TOP,
            N_RED_SANDSTONE_BOTTOM,
            &["red_sandstone", "red_sandstone_normal"],
        ),
        TERRACOTTA => simple(&["terracotta", "hardened_clay"]),
        BOOKSHELF => layered(N_OAK_PLANKS, N_OAK_PLANKS, &["bookshelf"]),
        CRAFTING_TABLE => FaceSpec {
            top: &["crafting_table_top"],
            bottom: N_OAK_PLANKS,
            side: &["crafting_table_side"],
            front: NO_NAMES,
            west: &["crafting_table_front", "crafting_table_side"],
            north: &["crafting_table_front", "crafting_table_side"],
        },
        FURNACE => fronted(
            N_FURNACE_TOP,
            N_FURNACE_TOP,
            N_FURNACE_SIDE,
            &["furnace_front", "furnace_front_on", "furnace_side"],
        ),
        WHITE_WOOL => simple(&["white_wool", "wool_colored_white"]),
        RED_WOOL => simple(&["red_wool", "wool_colored_red"]),
        BLUE_WOOL => simple(&["blue_wool", "wool_colored_blue"]),
        JUNGLE_LOG => layered(
            N_JUNGLE_LOG_TOP,
            N_JUNGLE_LOG_TOP,
            &["jungle_log", "log_jungle"],
        ),
        JUNGLE_LEAVES => simple(&["jungle_leaves", "leaves_jungle"]),
        ACACIA_LOG => layered(
            N_ACACIA_LOG_TOP,
            N_ACACIA_LOG_TOP,
            &["acacia_log", "log_acacia"],
        ),
        ACACIA_LEAVES => simple(&["acacia_leaves", "leaves_acacia"]),
        DARK_OAK_LOG => layered(
            N_DARK_OAK_LOG_TOP,
            N_DARK_OAK_LOG_TOP,
            &["dark_oak_log", "log_big_oak"],
        ),
        DARK_OAK_LEAVES => simple(&["dark_oak_leaves", "leaves_big_oak"]),
        SHORT_GRASS => simple(&["short_grass", "grass"]),
        FERN => simple(&["fern"]),
        POPPY => simple(&["poppy"]),
        DANDELION => simple(&["dandelion"]),
        CORNFLOWER => simple(&["cornflower"]),
        OXEYE_DAISY => simple(&["oxeye_daisy"]),
        RED_MUSHROOM => simple(&["red_mushroom"]),
        BROWN_MUSHROOM => simple(&["brown_mushroom"]),
        DEAD_BUSH => simple(&["dead_bush"]),
        ORANGE_WOOL => simple(&["orange_wool", "wool_colored_orange"]),
        MAGENTA_WOOL => simple(&["magenta_wool", "wool_colored_magenta"]),
        LIGHT_BLUE_WOOL => simple(&["light_blue_wool", "wool_colored_light_blue"]),
        YELLOW_WOOL => simple(&["yellow_wool", "wool_colored_yellow"]),
        LIME_WOOL => simple(&["lime_wool", "wool_colored_lime"]),
        PINK_WOOL => simple(&["pink_wool", "wool_colored_pink"]),
        GRAY_WOOL => simple(&["gray_wool", "wool_colored_gray"]),
        LIGHT_GRAY_WOOL => simple(&["light_gray_wool", "wool_colored_silver"]),
        CYAN_WOOL => simple(&["cyan_wool", "wool_colored_cyan"]),
        PURPLE_WOOL => simple(&["purple_wool", "wool_colored_purple"]),
        BROWN_WOOL => simple(&["brown_wool", "wool_colored_brown"]),
        GREEN_WOOL => simple(&["green_wool", "wool_colored_green"]),
        BLACK_WOOL => simple(&["black_wool", "wool_colored_black"]),
        WHITE_STAINED_GLASS => simple(&["white_stained_glass", "glass_white"]),
        ORANGE_STAINED_GLASS => simple(&["orange_stained_glass", "glass_orange"]),
        MAGENTA_STAINED_GLASS => simple(&["magenta_stained_glass", "glass_magenta"]),
        LIGHT_BLUE_STAINED_GLASS => simple(&["light_blue_stained_glass", "glass_light_blue"]),
        YELLOW_STAINED_GLASS => simple(&["yellow_stained_glass", "glass_yellow"]),
        LIME_STAINED_GLASS => simple(&["lime_stained_glass", "glass_lime"]),
        PINK_STAINED_GLASS => simple(&["pink_stained_glass", "glass_pink"]),
        GRAY_STAINED_GLASS => simple(&["gray_stained_glass", "glass_gray"]),
        LIGHT_GRAY_STAINED_GLASS => simple(&["light_gray_stained_glass", "glass_silver"]),
        CYAN_STAINED_GLASS => simple(&["cyan_stained_glass", "glass_cyan"]),
        PURPLE_STAINED_GLASS => simple(&["purple_stained_glass", "glass_purple"]),
        BLUE_STAINED_GLASS => simple(&["blue_stained_glass", "glass_blue"]),
        BROWN_STAINED_GLASS => simple(&["brown_stained_glass", "glass_brown"]),
        GREEN_STAINED_GLASS => simple(&["green_stained_glass", "glass_green"]),
        RED_STAINED_GLASS => simple(&["red_stained_glass", "glass_red"]),
        BLACK_STAINED_GLASS => simple(&["black_stained_glass", "glass_black"]),
        CHERRY_LOG => layered(&["cherry_log_top"], &["cherry_log_top"], &["cherry_log"]),
        MANGROVE_LOG => layered(
            &["mangrove_log_top"],
            &["mangrove_log_top"],
            &["mangrove_log"],
        ),
        BASALT => layered(&["basalt_top"], &["basalt_top"], &["basalt_side"]),
        POLISHED_BASALT => layered(
            &["polished_basalt_top"],
            &["polished_basalt_top"],
            &["polished_basalt_side"],
        ),
        DEEPSLATE => layered(&["deepslate_top"], &["deepslate_top"], &["deepslate"]),
        QUARTZ_BLOCK => layered(
            &["quartz_block_top"],
            &["quartz_block_bottom"],
            &["quartz_block_side"],
        ),
        QUARTZ_PILLAR => layered(
            &["quartz_pillar_top"],
            &["quartz_pillar_top"],
            &["quartz_pillar"],
        ),
        SMOOTH_QUARTZ => simple(&["quartz_block_bottom", "smooth_quartz"]),
        OCHRE_FROGLIGHT => layered(
            &["ochre_froglight_top"],
            &["ochre_froglight_top"],
            &["ochre_froglight_side"],
        ),
        SMOOTH_SANDSTONE => simple(&["sandstone_top", "smooth_sandstone"]),
        SMOOTH_RED_SANDSTONE => simple(&["red_sandstone_top", "smooth_red_sandstone"]),
        CUT_SANDSTONE => layered(&["sandstone_top"], &["sandstone_top"], &["cut_sandstone"]),
        CUT_RED_SANDSTONE => layered(
            &["red_sandstone_top"],
            &["red_sandstone_top"],
            &["cut_red_sandstone"],
        ),
        CHISELED_SANDSTONE => layered(
            &["sandstone_top"],
            &["sandstone_top"],
            &["chiseled_sandstone"],
        ),
        CHISELED_RED_SANDSTONE => layered(
            &["red_sandstone_top"],
            &["red_sandstone_top"],
            &["chiseled_red_sandstone"],
        ),
        CHISELED_QUARTZ_BLOCK => column!("chiseled_quartz_block"),
        CHISELED_TUFF => column!("chiseled_tuff"),
        CHISELED_TUFF_BRICKS => column!("chiseled_tuff_bricks"),
        PURPUR_PILLAR => column!("purpur_pillar"),
        STRIPPED_OAK_LOG => column!("stripped_oak_log"),
        STRIPPED_SPRUCE_LOG => column!("stripped_spruce_log"),
        STRIPPED_BIRCH_LOG => column!("stripped_birch_log"),
        STRIPPED_JUNGLE_LOG => column!("stripped_jungle_log"),
        STRIPPED_ACACIA_LOG => column!("stripped_acacia_log"),
        STRIPPED_DARK_OAK_LOG => column!("stripped_dark_oak_log"),
        STRIPPED_CHERRY_LOG => column!("stripped_cherry_log"),
        STRIPPED_MANGROVE_LOG => column!("stripped_mangrove_log"),
        BAMBOO_BLOCK => column!("bamboo_block"),
        CRIMSON_STEM => column!("crimson_stem"),
        WARPED_STEM => column!("warped_stem"),
        STRIPPED_CRIMSON_STEM => column!("stripped_crimson_stem"),
        STRIPPED_WARPED_STEM => column!("stripped_warped_stem"),
        MAGMA_BLOCK => simple(&["magma", "magma_block"]),
        CHISELED_BOOKSHELF => fronted(
            &["chiseled_bookshelf_top"],
            &["chiseled_bookshelf_top"],
            &["chiseled_bookshelf_side"],
            &["chiseled_bookshelf_empty", "chiseled_bookshelf_side"],
        ),
        HAY_BLOCK => layered(&["hay_block_top"], &["hay_block_top"], &["hay_block_side"]),
        DRIED_KELP_BLOCK => layered(
            &["dried_kelp_top"],
            &["dried_kelp_bottom"],
            &["dried_kelp_side"],
        ),
        VERDANT_FROGLIGHT => layered(
            &["verdant_froglight_top"],
            &["verdant_froglight_top"],
            &["verdant_froglight_side"],
        ),
        PEARLESCENT_FROGLIGHT => layered(
            &["pearlescent_froglight_top"],
            &["pearlescent_froglight_top"],
            &["pearlescent_froglight_side"],
        ),
        _ => material(block).map_or(none, |m| simple(m.filenames)),
    }
}
