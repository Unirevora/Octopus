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

// Temperature already includes the lapse with altitude. Applying a separate
// fixed-height snowline here would put snow beside warm lowland biomes.
#[inline]
pub(super) fn is_cold(temp: f32) -> bool {
    temp <= -0.32
}

#[inline]
pub(super) fn is_freezing(temp: f32) -> bool {
    temp <= -0.28
}

#[inline]
pub(super) fn is_dry(temp: f32, humid: f32, height: f32) -> bool {
    temp > 0.18 && humid < -0.087 && height < 62.0
}

pub(super) fn climate_biome(height: f32, temp: f32, humid: f32, river: f32) -> u8 {
    use super::SEA_LEVEL;
    if river > 0.55 {
        return BIOME_RIVER;
    }
    if height < SEA_LEVEL as f32 {
        return if is_freezing(temp) {
            BIOME_FROZEN_OCEAN
        } else {
            BIOME_OCEAN
        };
    }
    if height <= (SEA_LEVEL + 2) as f32 {
        if is_dry(temp, humid, height) {
            return BIOME_DESERT;
        }
        if is_cold(temp) {
            return BIOME_SNOWLANDS;
        }
        if temp > -0.05 && temp < 0.22 && humid > 0.16 {
            return BIOME_SWAMP;
        }
        return BIOME_BEACH;
    }
    if height >= 72.0 {
        return BIOME_HIGHLANDS;
    }
    if is_cold(temp) {
        return BIOME_SNOWLANDS;
    }
    if temp < -0.13 {
        return BIOME_TAIGA;
    }
    if is_dry(temp, humid, height) {
        return BIOME_DESERT;
    }
    if temp > 0.22 && humid >= 0.135 && height < 56.0 {
        return BIOME_JUNGLE;
    }
    if temp > 0.085 && humid < 0.055 {
        return BIOME_SAVANNA;
    }
    if temp > -0.075 && temp < 0.25 && humid > 0.153 && height < 43.0 {
        return BIOME_SWAMP;
    }
    if humid > 0.055 {
        BIOME_FOREST
    } else {
        BIOME_MEADOWS
    }
}
