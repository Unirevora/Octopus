use super::*;

#[test]
fn loaded_biomes_follow_saved_ground_and_spawn_distinguishes_grass_from_cactus() {
    let mut blocks = vec![AIR; WORLD_X * WORLD_Y * WORLD_Z];
    let (x, z) = (1000, 1000);
    blocks[index(x, 81, z)] = STONE;
    blocks[index(x, 96, z)] = PINE_LEAVES;
    blocks[index(x + 1, 14, z)] = SAND;
    blocks[index(x + 1, SEA_LEVEL as usize, z)] = WATER;
    blocks[index(x + 2, 14, z)] = SAND;
    blocks[index(x + 2, SEA_LEVEL as usize, z)] = ICE;
    let (pad_x, pad_z) = (1060, 1060);
    for oz in pad_z - 11..=pad_z + 11 {
        for ox in pad_x - 11..=pad_x + 11 {
            blocks[index(ox, 32, oz)] = GRASS;
        }
    }
    let mut world = World::from_parts(100, blocks).expect("fixture has a full saved block map");
    let ids = [
        world.biome_at(x as f32 + 0.5, z as f32 + 0.5).id,
        world.biome_at(x as f32 + 1.5, z as f32 + 0.5).id,
        world.biome_at(x as f32 + 2.5, z as f32 + 0.5).id,
    ];
    let (pad_x, pad_z) = (pad_x as i32, pad_z as i32);
    let bare = world.spawn_candidate(pad_x, pad_z).map(|(_score, y)| y);
    assert!(world.set(pad_x, 33, pad_z, SHORT_GRASS));
    assert!(world.set(pad_x + 1, 33, pad_z, OXEYE_DAISY));
    let grass = world.spawn_candidate(pad_x, pad_z).map(|(_score, y)| y);
    assert!(world.set(pad_x, 33, pad_z, CACTUS));
    let cactus = world.spawn_candidate(pad_x, pad_z).map(|(_score, y)| y);
    assert_eq!(
        (ids, bare, grass, cactus),
        (
            [BIOME_HIGHLANDS, BIOME_OCEAN, BIOME_FROZEN_OCEAN],
            Some(33.0),
            Some(33.0),
            None
        ),
    );
}
