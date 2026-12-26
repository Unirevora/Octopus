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
pub const BIOME_BADLANDS: u8 = 13;
pub const BIOME_BIRCH_FOREST: u8 = 14;
pub const BIOME_MANGROVE: u8 = 15;

#[derive(Clone, Copy, Debug)]
pub struct BiomeInfo {
    #[cfg(test)]
    pub id: u8,
    pub zh: &'static str,
}

pub fn biome_info(id: u8) -> BiomeInfo {
    let zh = match id {
        BIOME_FROZEN_OCEAN => "冰封海",
        BIOME_BEACH => "沙岸",
        BIOME_DESERT => "赤沙荒漠",
        BIOME_MEADOWS => "青野",
        BIOME_FOREST => "林海",
        BIOME_SNOWLANDS => "雪岭",
        BIOME_HIGHLANDS => "云峰",
        BIOME_RIVER => "河谷",
        BIOME_SAVANNA => "稀树草原",
        BIOME_JUNGLE => "热带雨林",
        BIOME_SWAMP => "沼泽",
        BIOME_TAIGA => "针叶林",
        BIOME_BADLANDS => "赤陶台地",
        BIOME_BIRCH_FOREST => "白桦林",
        BIOME_MANGROVE => "红树林",
        _ => "碧海",
    };
    BiomeInfo {
        #[cfg(test)]
        id,
        zh,
    }
}

pub(super) const RIVER_BIOME_THRESHOLD: f32 = 0.55;

pub(super) fn region(y: i32, climate: super::weather::Climate, river: bool) -> u8 {
    use super::SEA_LEVEL;
    let super::weather::Climate { temp, humid } = climate;
    match () {
        _ if river => BIOME_RIVER,
        _ if y < SEA_LEVEL && temp < -0.34 => BIOME_FROZEN_OCEAN,
        _ if y < SEA_LEVEL => BIOME_OCEAN,
        _ if y >= 74 => BIOME_HIGHLANDS,
        _ if temp < -0.36 => BIOME_SNOWLANDS,
        _ if y <= SEA_LEVEL + 6 && humid > 0.21 && temp > 0.30 => BIOME_MANGROVE,
        _ if y <= SEA_LEVEL + 1 => BIOME_BEACH,
        _ if temp < -0.16 => BIOME_TAIGA,
        _ if temp > 0.21 && humid < -0.10 && y >= 30 => BIOME_BADLANDS,
        _ if temp > 0.21 && humid < -0.10 => BIOME_DESERT,
        _ if temp > 0.18 && humid < 0.038 => BIOME_SAVANNA,
        _ if temp > 0.33 && humid > 0.21 => BIOME_JUNGLE,
        _ if y <= SEA_LEVEL + 9 && temp > -0.05 && humid > 0.15 => BIOME_SWAMP,
        _ if humid > 0.085 && temp < 0.018 => BIOME_BIRCH_FOREST,
        _ if humid > 0.085 => BIOME_FOREST,
        _ => BIOME_MEADOWS,
    }
}
