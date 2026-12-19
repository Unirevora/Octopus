use super::*;
use crate::world::column::{index, KIND_STONE};

const PLOT: usize = 112;
const GROUND: i32 = 38;

fn soil() -> Column {
    Column {
        height: GROUND,
        kind: KIND_GRASS,
        temp: -0.03,
        humid: 0.028,
        river: 0.0,
        water_level: 0,
        surface: GRASS,
    }
}

#[derive(Default, Debug)]
struct Counts {
    plants: usize,
    short_grass: usize,
    ferns: usize,
    dry_bushes: usize,
    has_neighbor: usize,
    clear_pads: usize,
}

#[test]
fn ground_cover_forms_meadows_and_keeps_water_rock_and_building_pads_clear() {
    let seed = 100;
    let base = soil();
    let mut cols = vec![
        Column {
            kind: KIND_STONE,
            surface: STONE,
            ..base
        };
        WORLD_X * WORLD_Z
    ];
    let mut world = World {
        seed,
        blocks: vec![AIR; WORLD_X * WORLD_Y * WORLD_Z],
        revision: 0,
        noises: NoiseSet::new(seed),
        rivers: Vec::new(),
        rain_shadow: Vec::new(),
        edits: Vec::new(),
        edit_floor: 0,
    };
    let z0 = 384;
    let plots = [
        ("meadow", base, GRASS, AIR, false),
        (
            "riverbank",
            Column {
                humid: 0.28,
                river: 0.40,
                surface: CLAY,
                ..base
            },
            CLAY,
            AIR,
            false,
        ),
        (
            "shady forest",
            Column {
                humid: 0.34,
                ..base
            },
            GRASS,
            AIR,
            true,
        ),
        (
            "desert sand",
            Column {
                kind: KIND_SAND,
                temp: 0.46,
                humid: -0.46,
                surface: RED_SAND,
                ..base
            },
            RED_SAND,
            AIR,
            false,
        ),
        (
            "snow and rock",
            Column {
                kind: KIND_SNOW,
                temp: -0.50,
                surface: SNOW,
                ..base
            },
            SNOW,
            AIR,
            false,
        ),
        (
            "flooded soil",
            Column {
                river: 0.45,
                water_level: GROUND + 2,
                ..base
            },
            GRASS,
            WATER,
            false,
        ),
        ("missing surface", base, AIR, AIR, false),
        ("exposed rock", base, STONE, AIR, false),
    ];
    for (n, &(label, col, surface, liquid, shade)) in plots.iter().enumerate() {
        let west = (n + 1) * (PLOT + 15);
        for (row, z) in (z0..z0 + PLOT).enumerate() {
            for x in west..west + PLOT {
                let mut col = col;
                if label == "riverbank" && row < 3 {
                    col.water_level = GROUND + 1;
                    world.blocks[index(x, (GROUND + 1) as usize, z)] = WATER;
                } else {
                    world.blocks[index(x, (GROUND + 1) as usize, z)] = liquid;
                }
                cols[z * WORLD_X + x] = col;
                world.blocks[index(x, GROUND as usize, z)] = surface;
                if shade {
                    world.blocks[index(x, (GROUND + 6) as usize, z)] = LEAVES;
                }
            }
        }
    }
    let noises = world.noises.clone();
    world.place_ground_cover(&cols, &noises, seed as u32);

    let set_at = |x, z| world.blocks[index(x, (GROUND + 1) as usize, z)];
    let mut observations = Vec::new();
    for (n, &(label, ..)) in plots.iter().enumerate() {
        let mut stats = Counts::default();
        let west = (n + 1) * (PLOT + 15);
        for z in z0 + 4..z0 + PLOT - 4 {
            for x in west + 4..west + PLOT - 4 {
                let block = set_at(x, z);
                if is_environment_plant(block) {
                    stats.plants += 1;
                    stats.short_grass += usize::from(block == SHORT_GRASS);
                    stats.ferns += usize::from(block == FERN);
                    stats.dry_bushes += usize::from(block == DEAD_BUSH);
                    let neighbor = [
                        set_at(x - 1, z),
                        set_at(x + 1, z),
                        set_at(x, z - 1),
                        set_at(x, z + 1),
                    ];
                    stats.has_neighbor +=
                        usize::from(neighbor.into_iter().any(is_environment_plant));
                } else if x.is_multiple_of(6)
                    && z.is_multiple_of(6)
                    && (z - 2..=z + 2).all(|q| (x - 2..=x + 2).all(|p| set_at(p, q) == AIR))
                {
                    stats.clear_pads += 1;
                }
            }
        }
        println!("{label}: {stats:?}");
        observations.push(stats);
    }

    let meadow = &observations[0];
    let area = (PLOT - 8).pow(2);
    assert!(
        (area * 12 / 100..=area * 41 / 100).contains(&meadow.plants),
        "meadow should be visibly grassy without becoming a carpet: {meadow:?}"
    );
    assert!(
        meadow.short_grass * 100 >= meadow.plants * 72,
        "flowers should accent the grass, not replace it"
    );
    assert!(
        meadow.has_neighbor * 100 >= meadow.plants * 58,
        "cover should have adjoining tufts rather than a one-plant grid"
    );
    assert!(
        meadow.clear_pads >= 12,
        "retain connected 5x5 open places to build"
    );
    let bank = &observations[1];
    assert!(
        bank.plants > area * 9 / 100,
        "unflooded damp clay bank should support real vegetation"
    );
    let shade = &observations[2];
    assert!(
        shade.plants < meadow.plants && shade.ferns > shade.short_grass,
        "woodland shade should be sparser and fern-rich"
    );
    let desert = &observations[3];
    assert!(desert.plants < area * 3 / 100 && desert.dry_bushes == desert.plants);
    for (plot, stats) in plots.iter().zip(&observations).skip(4) {
        assert_eq!(stats.plants, 0, "{} must stay unplanted", plot.0);
    }
}
