use crate::world::biome::{climate_biome, is_cold, is_dry, BIOME_DESERT, BIOME_JUNGLE};
use crate::world::WORLD_Z;

use super::*;

#[test]
fn restore_recognizable_summits_and_foothills_from_the_original_landscape() {
    // Fractions from 035916b captured with the actual Perlin generator, not
    // a later smoothed terrain. These include lower slopes and narrow ridges.
    let fixtures = [
        (0, 1520, 1328, 94.46255),
        (0, 1528, 1328, 92.30534),
        (0, 1000, 1000, 44.75003),
        (7, 440, 664, 94.71182),
        (7, 440, 672, 91.42738),
        (42, 1288, 1856, 94.42702),
        (42, 1296, 1856, 92.13448),
        (42, 1000, 1000, 25.88304),
        (100, 448, 1752, 93.71099),
        (100, 456, 1752, 89.856_1),
        (493, 1120, 1816, 93.97184),
        (493, 1120, 1824, 87.762_6),
        (20_261_219, 1248, 416, 90.61499),
        (20_261_219, 1248, 424, 82.33538),
    ];
    for (seed, x, z, old_height) in fixtures {
        let height = NoiseSet::new(seed)
            .terrain(x as f32 + 0.5, z as f32 + 0.5)
            .height;
        assert!(
            (height - old_height).abs() < 0.001,
            "seed {seed} at {x},{z}: original height {old_height}, actual {height}"
        );
    }
}

#[test]
fn shore_adjustment_does_not_move_the_shoreline_or_clip_shoreward_hills() {
    let terrain = NoiseSet::new(100);
    let shore = terrain.terrain(1000.5, 1000.5).height;
    let sea = SEA_LEVEL as f32;
    let old_shore = 24.006536;
    assert!(shore > sea);
    assert!(
        (0.10..=0.37).contains(&(old_shore - shore)),
        "local shore correction exceeded its narrow allowance: {shore}"
    );
    // A steep higher skirt above the narrow sea-level seam is not averaged down.
    let h = terrain.terrain(600.5, 1960.5).height;
    assert!((h - 55.896973).abs() < 0.001);
}

#[test]
fn lowland_heat_and_snow_have_a_transition_where_the_old_shapes_used_to_collide() {
    for seed in [0, 42, 100, 493] {
        let noises = NoiseSet::new(seed);
        let class = |x, z| {
            let sample = noises.terrain(x, z);
            let cold = is_cold(sample.temp);
            let dry = is_dry(sample.temp, sample.humid, sample.height);
            if sample.height < SEA_LEVEL as f32 {
                0
            } else if cold {
                1
            } else if dry
                || matches!(
                    climate_biome(sample.height, sample.temp, sample.humid, 0.0),
                    BIOME_DESERT | BIOME_JUNGLE
                )
            {
                2
            } else {
                3
            }
        };
        let mut immediate = 0;
        let mut within_eight = 0;
        let mut land_zones = [0usize; 4];
        for z in (8..WORLD_Z - 9).step_by(8) {
            for x in (8..WORLD_X - 9).step_by(8) {
                let (x, z) = (x as f32 + 0.5, z as f32 + 0.5);
                let here = class(x, z);
                land_zones[here] += 1;
                if !matches!(here, 1 | 2) {
                    continue;
                }
                let clash = |c| usize::from(matches!((here, c), (1, 2) | (2, 1)));
                immediate += clash(class(x + 1.0, z)) + clash(class(x, z + 1.0));
                within_eight += clash(class(x + 8.0, z)) + clash(class(x, z + 8.0));
            }
        }
        assert_eq!(immediate, 0, "seed {seed}: snow and hot ground touch");
        assert!(
            within_eight <= 4,
            "seed {seed}: {within_eight} nearby hot/cold pairs without a broad transition"
        );
        assert!(
            land_zones[1] > 300 && land_zones[2] > 350,
            "seed {seed}: the transition must not be created by removing heat or snow ({land_zones:?})"
        );
    }
}
