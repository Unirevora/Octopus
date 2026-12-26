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

macro_rules! door {
    ($name:literal) => {
        layered(
            &[concat!($name, "_top")],
            &[concat!($name, "_bottom")],
            &[concat!($name, "_bottom")],
        )
    };
}

macro_rules! pane {
    ($name:literal) => {
        layered(
            &[concat!($name, "_pane_top"), $name],
            &[concat!($name, "_pane_top"), $name],
            &[$name],
        )
    };
}

fn shape_spec(id: BlockId) -> FaceSpec {
    match canonical(id) {
        OAK_DOOR => door!("oak_door"),
        OAK_TRAPDOOR => simple(&["oak_trapdoor"]),
        SPRUCE_DOOR => door!("spruce_door"),
        SPRUCE_TRAPDOOR => simple(&["spruce_trapdoor"]),
        BIRCH_DOOR => door!("birch_door"),
        BIRCH_TRAPDOOR => simple(&["birch_trapdoor"]),
        JUNGLE_DOOR => door!("jungle_door"),
        JUNGLE_TRAPDOOR => simple(&["jungle_trapdoor"]),
        ACACIA_DOOR => door!("acacia_door"),
        ACACIA_TRAPDOOR => simple(&["acacia_trapdoor"]),
        DARK_OAK_DOOR => door!("dark_oak_door"),
        DARK_OAK_TRAPDOOR => simple(&["dark_oak_trapdoor"]),
        MANGROVE_DOOR => door!("mangrove_door"),
        MANGROVE_TRAPDOOR => simple(&["mangrove_trapdoor"]),
        CHERRY_DOOR => door!("cherry_door"),
        CHERRY_TRAPDOOR => simple(&["cherry_trapdoor"]),
        PALE_OAK_DOOR => door!("pale_oak_door"),
        PALE_OAK_TRAPDOOR => simple(&["pale_oak_trapdoor"]),
        POPLAR_DOOR => door!("poplar_door"),
        POPLAR_TRAPDOOR => simple(&["poplar_trapdoor"]),
        BAMBOO_DOOR => door!("bamboo_door"),
        BAMBOO_TRAPDOOR => simple(&["bamboo_trapdoor"]),
        CRIMSON_DOOR => door!("crimson_door"),
        CRIMSON_TRAPDOOR => simple(&["crimson_trapdoor"]),
        WARPED_DOOR => door!("warped_door"),
        WARPED_TRAPDOOR => simple(&["warped_trapdoor"]),
        IRON_DOOR => door!("iron_door"),
        IRON_TRAPDOOR => simple(&["iron_trapdoor"]),
        COPPER_DOOR => door!("copper_door"),
        COPPER_TRAPDOOR => simple(&["copper_trapdoor"]),
        EXPOSED_COPPER_DOOR => door!("exposed_copper_door"),
        EXPOSED_COPPER_TRAPDOOR => simple(&["exposed_copper_trapdoor"]),
        WEATHERED_COPPER_DOOR => door!("weathered_copper_door"),
        WEATHERED_COPPER_TRAPDOOR => simple(&["weathered_copper_trapdoor"]),
        OXIDIZED_COPPER_DOOR => door!("oxidized_copper_door"),
        OXIDIZED_COPPER_TRAPDOOR => simple(&["oxidized_copper_trapdoor"]),
        GLASS_PANE => pane!("glass"),
        WHITE_STAINED_GLASS_PANE => pane!("white_stained_glass"),
        ORANGE_STAINED_GLASS_PANE => pane!("orange_stained_glass"),
        MAGENTA_STAINED_GLASS_PANE => pane!("magenta_stained_glass"),
        LIGHT_BLUE_STAINED_GLASS_PANE => pane!("light_blue_stained_glass"),
        YELLOW_STAINED_GLASS_PANE => pane!("yellow_stained_glass"),
        LIME_STAINED_GLASS_PANE => pane!("lime_stained_glass"),
        PINK_STAINED_GLASS_PANE => pane!("pink_stained_glass"),
        GRAY_STAINED_GLASS_PANE => pane!("gray_stained_glass"),
        LIGHT_GRAY_STAINED_GLASS_PANE => pane!("light_gray_stained_glass"),
        CYAN_STAINED_GLASS_PANE => pane!("cyan_stained_glass"),
        PURPLE_STAINED_GLASS_PANE => pane!("purple_stained_glass"),
        BLUE_STAINED_GLASS_PANE => pane!("blue_stained_glass"),
        BROWN_STAINED_GLASS_PANE => pane!("brown_stained_glass"),
        GREEN_STAINED_GLASS_PANE => pane!("green_stained_glass"),
        RED_STAINED_GLASS_PANE => pane!("red_stained_glass"),
        BLACK_STAINED_GLASS_PANE => pane!("black_stained_glass"),
        IRON_BARS => simple(&["iron_bars"]),
        COPPER_BARS => simple(&["copper_bars"]),
        EXPOSED_COPPER_BARS => simple(&["exposed_copper_bars"]),
        WEATHERED_COPPER_BARS => simple(&["weathered_copper_bars"]),
        OXIDIZED_COPPER_BARS => simple(&["oxidized_copper_bars"]),
        _ => block_spec(base_material(id)),
    }
}

pub(super) fn block_spec(block: BlockId) -> FaceSpec {
    if shape(block) != Shape::Cube {
        return shape_spec(block);
    }
    if let Some((source, axis)) = beam(block) {
        // Vertical columns carry end grain on ±Y. Horizontal beams reuse the
        // same two textures on ±X or ±Z, rotating side UVs during pack binding.
        let upright = block_spec(source);
        let mut spec = simple(upright.side);
        if axis == 0 {
            spec.side = upright.top;
            spec.west = upright.bottom;
            spec.front = upright.side;
            spec.north = upright.side;
        } else {
            spec.front = upright.top;
            spec.north = upright.bottom;
        }
        return spec;
    }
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
            &["quartz_pillar_side", "quartz_pillar"],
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
        PURPUR_PILLAR => layered(
            &["purpur_pillar_top"],
            &["purpur_pillar_top"],
            &["purpur_pillar_side", "purpur_pillar"],
        ),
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
        ANCIENT_DEBRIS => layered(
            &["ancient_debris_top"],
            &["ancient_debris_top"],
            &["ancient_debris_side"],
        ),
        BONE_BLOCK => layered(
            &["bone_block_top"],
            &["bone_block_top"],
            &["bone_block_side"],
        ),
        PALE_OAK_LOG => column!("pale_oak_log"),
        STRIPPED_PALE_OAK_LOG => column!("stripped_pale_oak_log"),
        MELON => layered(&["melon_top"], &["melon_top"], &["melon_side"]),
        TARGET => layered(&["target_top"], &["target_top"], &["target_side"]),
        BARREL => layered(&["barrel_top"], &["barrel_bottom"], &["barrel_side"]),
        BEEHIVE => fronted(
            &["beehive_end"],
            &["beehive_end"],
            &["beehive_side"],
            &["beehive_front"],
        ),
        JUKEBOX => layered(&["jukebox_top"], &["jukebox_side"], &["jukebox_side"]),
        LODESTONE => layered(&["lodestone_top"], &["lodestone_top"], &["lodestone_side"]),
        REDSTONE_LAMP => simple(&["redstone_lamp_on", "redstone_lamp"]),
        JACK_O_LANTERN => fronted(
            N_PUMPKIN_TOP,
            N_PUMPKIN_TOP,
            &["pumpkin_side"],
            &["jack_o_lantern"],
        ),
        COPPER_BULB => simple(&["copper_bulb_lit", "copper_bulb"]),
        EXPOSED_COPPER_BULB => simple(&["exposed_copper_bulb_lit", "exposed_copper_bulb"]),
        WEATHERED_COPPER_BULB => simple(&["weathered_copper_bulb_lit", "weathered_copper_bulb"]),
        OXIDIZED_COPPER_BULB => simple(&["oxidized_copper_bulb_lit", "oxidized_copper_bulb"]),
        OAK_WOOD => simple(&["oak_log"]),
        STRIPPED_OAK_WOOD => simple(&["stripped_oak_log"]),
        SPRUCE_WOOD => simple(&["spruce_log"]),
        STRIPPED_SPRUCE_WOOD => simple(&["stripped_spruce_log"]),
        BIRCH_WOOD => simple(&["birch_log"]),
        STRIPPED_BIRCH_WOOD => simple(&["stripped_birch_log"]),
        JUNGLE_WOOD => simple(&["jungle_log"]),
        STRIPPED_JUNGLE_WOOD => simple(&["stripped_jungle_log"]),
        ACACIA_WOOD => simple(&["acacia_log"]),
        STRIPPED_ACACIA_WOOD => simple(&["stripped_acacia_log"]),
        DARK_OAK_WOOD => simple(&["dark_oak_log"]),
        STRIPPED_DARK_OAK_WOOD => simple(&["stripped_dark_oak_log"]),
        MANGROVE_WOOD => simple(&["mangrove_log"]),
        STRIPPED_MANGROVE_WOOD => simple(&["stripped_mangrove_log"]),
        CHERRY_WOOD => simple(&["cherry_log"]),
        STRIPPED_CHERRY_WOOD => simple(&["stripped_cherry_log"]),
        PALE_OAK_WOOD => simple(&["pale_oak_log"]),
        STRIPPED_PALE_OAK_WOOD => simple(&["stripped_pale_oak_log"]),
        POPLAR_WOOD => simple(&["poplar_log"]),
        STRIPPED_POPLAR_WOOD => simple(&["stripped_poplar_log"]),
        CRIMSON_HYPHAE => simple(&["crimson_stem"]),
        STRIPPED_CRIMSON_HYPHAE => simple(&["stripped_crimson_stem"]),
        WARPED_HYPHAE => simple(&["warped_stem"]),
        STRIPPED_WARPED_HYPHAE => simple(&["stripped_warped_stem"]),
        STRIPPED_BAMBOO_BLOCK => column!("stripped_bamboo_block"),
        POPLAR_LOG => column!("poplar_log"),
        STRIPPED_POPLAR_LOG => column!("stripped_poplar_log"),
        MYCELIUM => layered(&["mycelium_top"], N_DIRT, &["mycelium_side"]),
        MUDDY_MANGROVE_ROOTS => layered(
            &["muddy_mangrove_roots_top"],
            &["muddy_mangrove_roots_top"],
            &["muddy_mangrove_roots_side"],
        ),
        BEE_NEST => fronted(
            &["bee_nest_top"],
            &["bee_nest_bottom"],
            &["bee_nest_side"],
            &["bee_nest_front"],
        ),
        FULL_BEE_NEST => fronted(
            &["bee_nest_top"],
            &["bee_nest_bottom"],
            &["bee_nest_side"],
            &["bee_nest_front_honey"],
        ),
        FULL_BEEHIVE => fronted(
            &["beehive_end"],
            &["beehive_end"],
            &["beehive_side"],
            &["beehive_front_honey"],
        ),
        CRIMSON_NYLIUM => layered(
            &["crimson_nylium"],
            &["netherrack"],
            &["crimson_nylium_side"],
        ),
        WARPED_NYLIUM => layered(&["warped_nylium"], &["netherrack"], &["warped_nylium_side"]),
        SCULK_CATALYST => layered(
            &["sculk_catalyst_top"],
            &["sculk_catalyst_bottom"],
            &["sculk_catalyst_side"],
        ),
        BLOOMING_SCULK_CATALYST => layered(
            &["sculk_catalyst_top_bloom"],
            &["sculk_catalyst_bottom"],
            &["sculk_catalyst_side_bloom"],
        ),
        SUSPICIOUS_SAND => simple(&["suspicious_sand_0"]),
        SUSPICIOUS_GRAVEL => simple(&["suspicious_gravel_0"]),
        REINFORCED_DEEPSLATE => layered(
            &["reinforced_deepslate_top"],
            &["reinforced_deepslate_bottom"],
            &["reinforced_deepslate_side"],
        ),
        CARVED_PUMPKIN => fronted(
            N_PUMPKIN_TOP,
            N_PUMPKIN_TOP,
            &["pumpkin_side"],
            &["carved_pumpkin"],
        ),
        CREAKING_HEART => column!("creaking_heart"),
        AWAKE_CREAKING_HEART => layered(
            &["creaking_heart_top_awake"],
            &["creaking_heart_top_awake"],
            &["creaking_heart_awake"],
        ),
        CALCITE_PILLAR => layered(
            &["calcite_pillar_top"],
            &["calcite_pillar_top"],
            &["calcite_pillar_side"],
        ),
        CARTOGRAPHY_TABLE => FaceSpec {
            west: &["cartography_table_side2"],
            north: &["cartography_table_side3"],
            ..layered(
                &["cartography_table_top"],
                &["dark_oak_planks"],
                &["cartography_table_side1"],
            )
        },
        FLETCHING_TABLE => fronted(
            &["fletching_table_top"],
            &["birch_planks"],
            &["fletching_table_side"],
            &["fletching_table_front"],
        ),
        SMITHING_TABLE => fronted(
            &["smithing_table_top"],
            &["smithing_table_bottom"],
            &["smithing_table_side"],
            &["smithing_table_front"],
        ),
        LOOM => fronted(
            &["loom_top"],
            &["loom_bottom"],
            &["loom_side"],
            &["loom_front"],
        ),
        BLAST_FURNACE => fronted(
            &["blast_furnace_top"],
            &["blast_furnace_top"],
            &["blast_furnace_side"],
            &["blast_furnace_front"],
        ),
        LIT_BLAST_FURNACE => fronted(
            &["blast_furnace_top"],
            &["blast_furnace_top"],
            &["blast_furnace_side"],
            &["blast_furnace_front_on"],
        ),
        SMOKER => fronted(
            &["smoker_top"],
            &["smoker_bottom"],
            &["smoker_side"],
            &["smoker_front"],
        ),
        LIT_SMOKER => fronted(
            &["smoker_top"],
            &["smoker_bottom"],
            &["smoker_side"],
            &["smoker_front_on"],
        ),
        LIT_FURNACE => fronted(
            N_FURNACE_TOP,
            N_FURNACE_TOP,
            N_FURNACE_SIDE,
            &["furnace_front_on"],
        ),
        DISPENSER => fronted(
            N_FURNACE_TOP,
            N_FURNACE_TOP,
            N_FURNACE_SIDE,
            &["dispenser_front"],
        ),
        DROPPER => fronted(
            N_FURNACE_TOP,
            N_FURNACE_TOP,
            N_FURNACE_SIDE,
            &["dropper_front"],
        ),
        PISTON => layered(&["piston_top"], &["piston_bottom"], &["piston_side"]),
        STICKY_PISTON => layered(&["piston_top_sticky"], &["piston_bottom"], &["piston_side"]),
        OBSERVER => FaceSpec {
            north: &["observer_back"],
            ..fronted(
                &["observer_top"],
                &["observer_top"],
                &["observer_side"],
                &["observer_front"],
            )
        },
        CRAFTER => FaceSpec {
            west: &["crafter_west"],
            north: &["crafter_south"],
            ..fronted(
                &["crafter_top"],
                &["crafter_bottom"],
                &["crafter_east"],
                &["crafter_north"],
            )
        },
        TNT => layered(&["tnt_top"], &["tnt_bottom"], &["tnt_side"]),
        RESPAWN_ANCHOR => layered(
            &["respawn_anchor_top_off"],
            &["respawn_anchor_bottom"],
            &["respawn_anchor_side0"],
        ),
        CHARGED_RESPAWN_ANCHOR => layered(
            &["respawn_anchor_top"],
            &["respawn_anchor_bottom"],
            &["respawn_anchor_side4"],
        ),
        JIGSAW => layered(&["jigsaw_top"], &["jigsaw_bottom"], &["jigsaw_side"]),
        TEST_BLOCK => simple(&["test_block_start"]),
        FULL_CHISELED_BOOKSHELF => fronted(
            &["chiseled_bookshelf_top"],
            &["chiseled_bookshelf_top"],
            &["chiseled_bookshelf_side"],
            &["chiseled_bookshelf_occupied"],
        ),
        UNLIT_REDSTONE_LAMP => simple(&["redstone_lamp"]),
        UNLIT_COPPER_BULB => simple(&["copper_bulb"]),
        UNLIT_EXPOSED_COPPER_BULB => simple(&["exposed_copper_bulb"]),
        UNLIT_WEATHERED_COPPER_BULB => simple(&["weathered_copper_bulb"]),
        UNLIT_OXIDIZED_COPPER_BULB => simple(&["oxidized_copper_bulb"]),
        SNOWY_GRASS_BLOCK | SNOWY_PODZOL | SNOWY_MYCELIUM => {
            layered(&["snow"], N_DIRT, &["grass_block_snow"])
        }
        OPEN_BARREL => layered(&["barrel_top_open"], &["barrel_bottom"], &["barrel_side"]),
        COMMAND_BLOCK => FaceSpec {
            front: &["command_block_front"],
            north: &["command_block_back"],
            ..simple(&["command_block_side"])
        },
        CHAIN_COMMAND_BLOCK => FaceSpec {
            front: &["chain_command_block_front"],
            north: &["chain_command_block_back"],
            ..simple(&["chain_command_block_side"])
        },
        REPEATING_COMMAND_BLOCK => FaceSpec {
            front: &["repeating_command_block_front"],
            north: &["repeating_command_block_back"],
            ..simple(&["repeating_command_block_side"])
        },
        _ => material(block).map_or(none, |m| simple(m.filenames)),
    }
}
