pub(super) const MAGIC: &[u8] = b"OCTOPUS_PRIVATE_MINECRAFT_TEXTURES_V1\0";
pub(super) const MAX_PNG_BYTES: usize = 1024 * 1024;

/// Earlier Java clients use two older pillar filenames. For additions
/// missing entirely in those clients, allow only these named substitutes.
pub(super) fn legacy_equivalent(name: &str) -> Option<&'static str> {
    Some(match name {
        "quartz_pillar_side" => "quartz_pillar",
        "purpur_pillar_side" => "purpur_pillar",
        "poplar_door_top" => "oak_door_top",
        "poplar_door_bottom" => "oak_door_bottom",
        "poplar_trapdoor" => "oak_trapdoor",
        "copper_bars"
        | "exposed_copper_bars"
        | "weathered_copper_bars"
        | "oxidized_copper_bars" => "iron_bars",
        "poplar_log" => "oak_log",
        "poplar_log_top" => "oak_log_top",
        "stripped_poplar_log" => "stripped_oak_log",
        "stripped_poplar_log_top" => "stripped_oak_log_top",
        "poplar_planks" => "oak_planks",
        "cinnabar" => "granite",
        "polished_cinnabar" => "polished_granite",
        "cinnabar_bricks" => "bricks",
        "chiseled_cinnabar" => "chiseled_red_sandstone",
        "sulfur" => "yellow_concrete_powder",
        "polished_sulfur" => "yellow_terracotta",
        "sulfur_bricks" => "end_stone_bricks",
        "chiseled_sulfur" => "chiseled_sandstone",
        "potent_sulfur" => "sponge",
        "calcite_pillar_side" => "quartz_pillar",
        "calcite_pillar_top" => "quartz_pillar_top",
        "polished_calcite" => "polished_diorite",
        "polished_calcite_bricks" => "quartz_bricks",
        "snow_bricks" => "quartz_bricks",
        "packed_ice_bricks" => "packed_ice",
        "chiseled_packed_ice" => "blue_ice",
        "chiseled_soulshale" => "chiseled_polished_blackstone",
        "creaking_heart_awake" => "creaking_heart_active",
        "creaking_heart_top_awake" => "creaking_heart_top_active",
        "test_block_start" => "structure_block_save",
        "test_instance_block" => "structure_block_load",
        _ => return None,
    })
}
