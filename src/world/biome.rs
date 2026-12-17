pub const BIOME_OCEAN: u8 = 0;
pub const BIOME_FROZEN_OCEAN: u8 = 1;
pub const BIOME_BEACH: u8 = 2;
pub const BIOME_DESERT: u8 = 3;
pub const BIOME_MEADOWS: u8 = 4;
pub const BIOME_FOREST: u8 = 5;
pub const BIOME_SNOWLANDS: u8 = 6;
pub const BIOME_HIGHLANDS: u8 = 7;
pub const BIOME_RIVER: u8 = 8;
pub const BIOME_SAVANNA: u8 = 9;
pub const BIOME_JUNGLE: u8 = 10;
pub const BIOME_SWAMP: u8 = 11;
pub const BIOME_TAIGA: u8 = 12;

#[derive(Clone, Copy, Debug)]
pub struct BiomeInfo {
    #[allow(dead_code)]
    pub id: u8,
    pub zh: &'static str,
    #[allow(dead_code)]
    pub en: &'static str,
}

pub fn biome_info(id: u8) -> BiomeInfo {
    let (zh, en) = match id {
        BIOME_FROZEN_OCEAN => ("冰封海", "FROZEN SEA"),
        BIOME_BEACH => ("沙岸", "SHORELINE"),
        BIOME_DESERT => ("赤沙荒漠", "DUNES"),
        BIOME_MEADOWS => ("青野", "MEADOWS"),
        BIOME_FOREST => ("林海", "WOODLAND"),
        BIOME_SNOWLANDS => ("雪岭", "SNOWLANDS"),
        BIOME_HIGHLANDS => ("云峰", "HIGHLANDS"),
        BIOME_RIVER => ("河谷", "RIVER VALLEY"),
        BIOME_SAVANNA => ("稀树草原", "SAVANNA"),
        BIOME_JUNGLE => ("热带雨林", "JUNGLE"),
        BIOME_SWAMP => ("沼泽", "SWAMP"),
        BIOME_TAIGA => ("针叶林", "TAIGA"),
        _ => ("碧海", "OPEN OCEAN"),
    };
    BiomeInfo { id, zh, en }
}
