use super::*;

#[test]
fn loaded_biomes_follow_saved_ground_and_spawn_distinguishes_grass_from_cactus() {
    let mut blocks = vec![AIR as u8; WORLD_X * WORLD_Y * WORLD_Z];
    let (x, z) = (1000, 1000);
    blocks[index(x, 81, z)] = STONE as u8;
    blocks[index(x, 96, z)] = PINE_LEAVES as u8;
    blocks[index(x + 1, 14, z)] = SAND as u8;
    blocks[index(x + 1, SEA_LEVEL as usize, z)] = WATER as u8;
    blocks[index(x + 2, 14, z)] = SAND as u8;
    blocks[index(x + 2, SEA_LEVEL as usize, z)] = ICE as u8;
    let (pad_x, pad_z) = (1060, 1060);
    for oz in pad_z - 11..=pad_z + 11 {
        for ox in pad_x - 11..=pad_x + 11 {
            blocks[index(ox, 32, oz)] = GRASS as u8;
        }
    }
    let mut world = World::from_parts(100, blocks).expect("fixture has a full saved block map");
    let ids = [
        world.biome_at(x as f32 + 0.5, z as f32 + 0.5).id,
        world.biome_at(x as f32 + 1.5, z as f32 + 0.5).id,
        world.biome_at(x as f32 + 2.5, z as f32 + 0.5).id,
    ];
    let (pad_x, pad_z) = (pad_x as i32, pad_z as i32);
    let bare = world.footing(pad_x, pad_z);
    assert!(world.set(pad_x, 33, pad_z, SHORT_GRASS));
    assert!(world.set(pad_x + 1, 33, pad_z, OXEYE_DAISY));
    let grass = world.footing(pad_x, pad_z);
    assert!(world.set(pad_x, 33, pad_z, CACTUS));
    let cactus = world.footing(pad_x, pad_z);
    assert_eq!(
        (ids, bare, grass, cactus),
        (
            [BIOME_HIGHLANDS, BIOME_OCEAN, BIOME_FROZEN_OCEAN],
            Some(32),
            Some(32),
            None
        ),
    );
}
