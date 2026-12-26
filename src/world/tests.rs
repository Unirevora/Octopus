use std::fs;
use std::io::{self, Write};

use super::save::{decode_save_blocks, encode_save_blocks, fnv1a32, replace_file};
use super::*;

#[test]
fn world_generation_is_deterministic_and_has_a_good_spawn() {
    // Exercise an independent serial pass, bypassing the test-only seed cache.
    let a = World::generate_uncached(DEFAULT_SEED, 1);
    let first_hash = fnv1a32(&a.blocks);
    drop(a);
    let world = World::generate(DEFAULT_SEED);
    assert_eq!(fnv1a32(&world.blocks), first_hash);
    assert_eq!(world.get(80, 0, 80), BEDROCK);
    assert_eq!(world.voxel_ray(-5, 10, 20), WATER);
    assert_eq!(world.voxel_ray(-5, SEA_LEVEL + 1, 20), AIR);
    let spawn = world.find_spawn();
    assert!(spawn.pos.y >= SEA_SURFACE + 1.0);
    let fx = spawn.pos.x.floor() as i32;
    let fy = spawn.pos.y.floor() as i32;
    let fz = spawn.pos.z.floor() as i32;
    assert_eq!(world.get(fx, fy, fz), AIR);
    assert_eq!(world.get(fx, fy + 1, fz), AIR);
    assert!(is_solid(world.get(fx, fy - 1, fz)));
    assert!(matches!(
        world.biome_at(spawn.pos.x, spawn.pos.z).id,
        BIOME_MEADOWS
            | BIOME_FOREST
            | BIOME_BIRCH_FOREST
            | BIOME_BADLANDS
            | BIOME_MANGROVE
            | BIOME_BEACH
            | BIOME_SNOWLANDS
            | BIOME_DESERT
            | BIOME_HIGHLANDS
            | BIOME_SAVANNA
            | BIOME_JUNGLE
            | BIOME_SWAMP
            | BIOME_TAIGA
    ));
}

#[test]
fn raycast_hits_placed_block() {
    let mut world = World::generate(77);
    let x = 10;
    let y = 45;
    let z = 10;
    for dx in 0..5 {
        for dy in 0..5 {
            for dz in 0..5 {
                world.set(x + dx, y + dy, z + dz, AIR);
            }
        }
    }
    world.set(x + 2, y + 1, z, BRICK);
    let hit = world
        .raycast(
            Vec3::new(x as f32 + 0.5, y as f32 + 1.5, z as f32 + 0.5),
            Vec3::new(1.0, 0.0, 0.0),
            10.0,
        )
        .expect("ray should hit brick");
    assert_eq!(hit.block, BRICK);
    assert_eq!((hit.x, hit.y, hit.z), (x + 2, y + 1, z));
    assert_eq!(hit.normal, Vec3::new(-1.0, 0.0, 0.0));
    assert!((hit.dist - 1.5).abs() < 1e-4);
}

#[test]
fn failed_replace_preserves_original_and_cleans_up_partial_write() {
    let dir = std::env::temp_dir().join(format!("octopus-replace-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("world.octo");
    fs::write(&path, b"original").unwrap();
    let result = replace_file(&path, |file| {
        file.write_all(b"partial")?;
        Err(io::Error::other("simulated write failure"))
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), b"original");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn save_and_load_round_trip_and_detect_corruption() {
    let mut world = World::from_parts(555, vec![0; WORLD_X * WORLD_Y * WORLD_Z]).unwrap();
    world.set(80, 0, 80, BEDROCK);
    world.set(80, 50, 80, PLANKS);
    world.set(81, 50, 80, BRICK);
    world.set(82, 50, 80, LAST_BLOCK_ID);
    world.set(83, 50, 80, 255);
    world.set(84, 50, 80, ICE);
    world.set(84, 51, 80, ICE);
    world.set(84, 52, 80, SNOW);
    world.set(85, 50, 80, WATER);
    world.set(85, 51, 80, ICE);
    world.rain_shadow = vec![0.25; SHADOW_CELLS];
    world.rivers[80 * WORLD_X + 86] = 0.81;
    let revision = world.revision();
    assert!(!world.set(83, 50, 80, EMPTY_SLOT));
    assert!(world.set(83, 50, 80, 255));
    assert_eq!(world.revision(), revision);
    let meta = SaveMeta {
        player_pos: Vec3::new(80.25, 51.0, 81.5),
        yaw: 1.25,
        pitch: -0.2,
        flying: true,
        hour: 18.5,
        time_frozen: true,
        hotbar: [
            Some(PLANKS),
            None,
            Some(255),
            None,
            Some(LAST_BLOCK_ID),
            None,
            None,
            None,
            None,
        ],
        slot: 4,
        mined: 12,
        placed: 7,
        play_seconds: 42.5,
    };
    let mut path = std::env::temp_dir();
    path.push(format!("octopus-test-{}.octo", std::process::id()));
    save_world(&path, &world, &meta).unwrap();
    let saved_size = fs::metadata(&path).unwrap().len() as usize;
    assert!(
        saved_size * 4 < world.blocks.len(),
        "RLE save should be compact: {saved_size} bytes for {} blocks",
        world.blocks.len()
    );
    let (loaded, loaded_meta) = load_world(&path).unwrap();
    assert_eq!(loaded.blocks_raw(), world.blocks_raw());
    assert_eq!(loaded.seed, world.seed);
    assert_eq!(loaded.get(80, 50, 80), PLANKS);
    assert_eq!(loaded.get(81, 50, 80), BRICK);
    assert_eq!(loaded.get(82, 50, 80), LAST_BLOCK_ID);
    assert_eq!(loaded.get(83, 50, 80), 255);
    assert_eq!(loaded.rivers[80 * WORLD_X + 84], 0.0);
    assert_eq!(
        loaded.rivers[80 * WORLD_X + 85],
        0.0,
        "player water does not change climate"
    );
    assert_eq!(loaded.rivers[80 * WORLD_X + 86], 1.0);
    assert_eq!(loaded.rain_shadow, world.rain_shadow);
    assert_eq!(loaded_meta.hotbar, meta.hotbar);
    assert_eq!(loaded_meta.slot, meta.slot);
    assert_eq!(loaded_meta.player_pos, meta.player_pos);
    assert_eq!(loaded_meta.hour, meta.hour);
    assert_eq!(loaded_meta.mined, 12);
    assert_eq!(loaded_meta.placed, 7);

    let mut raw = fs::read(&path).unwrap();
    let mut extra = raw[..raw.len() - 4].to_vec();
    extra.push(1);
    extra.extend_from_slice(&fnv1a32(&extra).to_le_bytes());
    let corrupt = path.with_extension("corrupt");
    fs::write(&corrupt, extra).unwrap();
    assert!(load_world(&corrupt).is_err());
    // A valid checksum must not make technical or unknown hotbar entries legal.
    let first_slot = raw.len() - 4 - 24 - 1 - 18;
    for id in [AIR, WATER, BEDROCK, BLOCK_COUNT] {
        let mut invalid = raw[..raw.len() - 4].to_vec();
        invalid[first_slot..first_slot + 2].copy_from_slice(&id.to_le_bytes());
        invalid.extend_from_slice(&fnv1a32(&invalid).to_le_bytes());
        fs::write(&corrupt, invalid).unwrap();
        assert!(load_world(&corrupt).is_err());
    }
    let mid = raw.len() / 2;
    raw[mid] ^= 0x40;
    fs::write(&corrupt, raw).unwrap();
    assert!(load_world(&corrupt).is_err());
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&corrupt);
}

#[test]
fn expanded_world_has_ores_and_wood_variants() {
    assert_eq!(
        (WORLD_X, WORLD_Y, WORLD_Z),
        (2048, 128, 2048),
        "the terrain generator should use the 2048x2048 world"
    );
    let world = World::generate(100);
    let mut counts = vec![0usize; BLOCK_COUNT as usize];
    let mut elevated_water = false;
    let mut tallest = 0;
    for (cell, &id) in world.blocks.iter().enumerate() {
        let id = id as BlockId;
        counts[id as usize] += 1;
        let y = cell >> Y_STRIDE_SHIFT;
        if (id == WATER || id == ICE) && y > SEA_LEVEL as usize {
            elevated_water = true;
        }
        if id != AIR && id != WATER && y as i32 > tallest {
            tallest = y as i32;
        }
    }
    assert!(
        elevated_water,
        "rivers should carry water above sea level instead of carving every channel to y=21"
    );
    for ore in [
        COAL_ORE,
        IRON_ORE,
        GOLD_ORE,
        DIAMOND_ORE,
        EMERALD_ORE,
        LAPIS_ORE,
    ] {
        assert!(
            counts[ore as usize] > 200,
            "ore {ore} count {}",
            counts[ore as usize]
        );
    }
    for block in [
        DEEPSLATE,
        GRANITE,
        TUFF,
        ANDESITE,
        DIORITE,
        CALCITE,
        BASALT,
        PACKED_MUD,
        PODZOL,
        GRAVEL,
        CLAY,
        SPRUCE_LOG,
        BIRCH_LOG,
        BIRCH_LEAVES,
        RED_SAND,
        TERRACOTTA,
        SANDSTONE,
        RED_SANDSTONE,
        JUNGLE_LOG,
        JUNGLE_LEAVES,
        ACACIA_LOG,
        ACACIA_LEAVES,
        DARK_OAK_LOG,
        DARK_OAK_LEAVES,
        MANGROVE_LOG,
        BLACKSTONE,
        SMOOTH_BASALT,
        AMETHYST_BLOCK,
        GLOWSTONE,
        SHORT_GRASS,
        FERN,
        POPPY,
        DANDELION,
        CORNFLOWER,
        OXEYE_DAISY,
        RED_MUSHROOM,
        BROWN_MUSHROOM,
        DEAD_BUSH,
    ] {
        assert!(
            counts[block as usize] > 0,
            "block {block} should generate naturally"
        );
    }
    let mut biome_counts = [0usize; 16];
    for z in (32..WORLD_Z - 32).step_by(16) {
        for x in (32..WORLD_X - 32).step_by(16) {
            let biome = world.biome_at(x as f32 + 0.5, z as f32 + 0.5).id;
            biome_counts[biome as usize] += 1;
        }
    }
    assert!(
        biome_counts.iter().all(|&n| n > 0),
        "default seed biome counts {biome_counts:?}"
    );
}

#[test]
fn full_world_water_drains_to_the_ocean_and_cover_is_rooted() {
    let world = World::generate(DEFAULT_SEED);
    let mut levels = vec![0u8; WORLD_X * WORLD_Z];
    let blocks = world.blocks_raw();
    let area = WORLD_X * WORLD_Z;
    for (y, plane) in blocks
        .as_chunks::<{ WORLD_X * WORLD_Z }>()
        .0
        .iter()
        .enumerate()
    {
        for (i, &raw) in plane.iter().enumerate() {
            let id = raw as BlockId;
            if id == WATER
                || (id == ICE && !matches!(blocks[(y + 1) * area + i] as BlockId, ICE | SNOW))
            {
                levels[i] = y as u8;
            } else if is_environment_plant(id) {
                assert!(
                    is_solid(blocks[(y - 1) * area + i] as BlockId),
                    "unsupported cover at {i},{y}"
                );
            }
        }
    }
    let mut queue = std::collections::VecDeque::from([0usize]);
    let mut seen = vec![false; area];
    seen[0] = true;
    while let Some(i) = queue.pop_front() {
        let x = i % WORLD_X;
        for j in [
            i.wrapping_sub(WORLD_X),
            i + WORLD_X,
            i.wrapping_sub(1),
            i + 1,
        ] {
            if j >= area
                || (j % WORLD_X).abs_diff(x) > 1
                || levels[j] == 0
                || seen[j]
                || levels[j] < levels[i]
            {
                continue;
            }
            seen[j] = true;
            queue.push_back(j);
        }
    }
    let count = levels.iter().filter(|&&l| l > SEA_LEVEL as u8).count();
    assert!(count > 10_000);
    for (i, &level) in levels.iter().enumerate() {
        if level > SEA_LEVEL as u8 {
            assert!(seen[i], "isolated at {},{}", i % WORLD_X, i / WORLD_X);
        }
    }
}

#[test]
fn loaded_world_restores_river_biome_from_elevated_water() {
    let world = World::generate(100);
    let index = (0..WORLD_X * WORLD_Z)
        .find(|&index| {
            if world.rivers[index] < RIVER_BIOME_THRESHOLD {
                return false;
            }
            let x = (index % WORLD_X) as i32;
            let z = (index / WORLD_X) as i32;
            (SEA_LEVEL + 1..WORLD_Y as i32).any(|y| matches!(world.get(x, y, z), WATER | ICE))
        })
        .expect("seed 100 should contain an elevated river");
    let x = index % WORLD_X;
    let z = index / WORLD_X;
    assert!(world.rivers[index] >= RIVER_BIOME_THRESHOLD);
    let before = world.biome_at(x as f32 + 0.5, z as f32 + 0.5).id;
    assert_eq!(before, BIOME_RIVER);
    let seed = world.seed;
    let blocks = world.blocks.to_vec();
    drop(world);
    let loaded = World::from_parts(seed, blocks).unwrap();
    assert!(loaded.rivers[index] > 0.55);
    assert_eq!(loaded.biome_at(x as f32 + 0.5, z as f32 + 0.5).id, before);
}

#[test]
fn old_save_versions_and_sizes_are_rejected() {
    let write_and_load = |tag: &str, version: u16, dims: [usize; 3]| -> io::Error {
        let mut data = Vec::new();
        data.extend_from_slice(SAVE_MAGIC);
        data.extend_from_slice(&version.to_le_bytes());
        data.extend_from_slice(&555u64.to_le_bytes());
        for size in dims {
            data.extend_from_slice(&(size as u32).to_le_bytes());
        }
        let block_len = dims[0] * dims[1] * dims[2];
        data.extend_from_slice(&(block_len as u32).to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.push(0);
        let checksum = fnv1a32(&data);
        data.extend_from_slice(&checksum.to_le_bytes());
        let mut path = std::env::temp_dir();
        path.push(format!("octopus-old-{tag}-{}.octo", std::process::id()));
        fs::write(&path, &data).unwrap();
        let error = match load_world(&path) {
            Ok(_) => panic!("old save should be rejected"),
            Err(error) => error,
        };
        let _ = fs::remove_file(&path);
        error
    };
    let old_version = write_and_load("v3", 3, [512, 128, 512]);
    assert!(old_version.to_string().contains("旧版"));
    let old_size = write_and_load("size", SAVE_VERSION, [512, 128, 512]);
    assert!(old_size.to_string().contains("旧版存档尺寸"));
}

#[test]
fn save_block_helpers_roundtrip_and_build_exact_file() {
    let mut blocks = vec![AIR as u8; 4096];
    blocks[17] = STONE as u8;
    blocks[18] = BRICK as u8;
    blocks[19] = BRICK as u8;
    blocks[2048] = WATER as u8;
    let (encoding, payload) = encode_save_blocks(&blocks);
    assert_eq!(encoding, 1);
    assert!(payload.len() < blocks.len());
    assert_eq!(
        decode_save_blocks(encoding, &payload, blocks.len()).unwrap(),
        blocks
    );

    let noisy: Vec<u8> = (0..255).map(|i| ((i * 37 + 11) % 251) as u8).collect();
    let (raw_encoding, raw_payload) = encode_save_blocks(&noisy);
    assert_eq!(raw_encoding, 0);
    assert_eq!(raw_payload, noisy);
    assert_eq!(
        decode_save_blocks(raw_encoding, &raw_payload, noisy.len()).unwrap(),
        noisy
    );
    assert!(decode_save_blocks(2, b"x", 1).is_err());
    assert!(decode_save_blocks(0, b"xx", 1).is_err());
    assert!(decode_save_blocks(1, b"abc", 2).is_err());

    let meta = SaveMeta {
        player_pos: Vec3::new(12.5, 41.0, 8.25),
        mined: 9,
        ..Default::default()
    };
    let world = World::generate(DEFAULT_SEED);
    let sections =
        SaveSections::new(&world.blocks, &world.extended, world.encode_climate()).unwrap();
    let file = build_save_file(4242, &sections, &meta);
    assert_eq!(&file[0..4], SAVE_MAGIC);
    let payload_len = file.len() - 4;
    let stored = u32::from_le_bytes(file[payload_len..].try_into().unwrap());
    assert_eq!(fnv1a32(&file[..payload_len]), stored);

    let mut path = std::env::temp_dir();
    path.push(format!("octopus-helper-{}.octo", std::process::id()));
    write_save_file_atomic(&path, &file).unwrap();
    assert_eq!(fs::read(&path).unwrap(), file);
    let _ = fs::remove_file(&path);
}

#[test]
fn fixed_seed_block_hash_stays_stable() {
    let world = World::generate(2026);
    let hash = fnv1a32(&world.blocks);
    // Review the full terrain QA comparison when the watershed model changes.
    assert_eq!(hash, 0xd194_e65c);
}

#[test]
fn noisy_blocks_use_raw_encoding_and_runs_roundtrip() {
    for (blocks, expected) in [(vec![1, 2, 1, 2, 1, 2], 0), (vec![1; 65537], 1)] {
        let (encoding, payload) = encode_save_blocks(&blocks);
        assert_eq!(encoding, expected);
        assert_eq!(
            decode_save_blocks(encoding, &payload, blocks.len()).unwrap(),
            blocks
        );
    }
}

#[test]
fn legacy_v4_keeps_blocks_and_player_but_does_not_preload_the_catalogue() {
    let mut file = b"OCTO\x04\x00".to_vec();
    file.extend_from_slice(&1234u64.to_le_bytes());
    let area = WORLD_X * WORLD_Z;
    for n in [WORLD_X, WORLD_Y, WORLD_Z, area * WORLD_Y] {
        file.extend_from_slice(&(n as u32).to_le_bytes());
    }
    let mut payload = Vec::new();
    let mut run = |value: BlockId, mut len: usize| {
        while len != 0 {
            let batch = len.min(u16::MAX as usize);
            payload.push(value as u8);
            payload.extend_from_slice(&(batch as u16).to_le_bytes());
            len -= batch;
        }
    };
    run(254, 1);
    run(AIR, area * 25 - 1);
    run(ICE, 1);
    run(WATER, 1);
    run(AIR, area - 2);
    run(SNOW, 1);
    run(AIR, area * (WORLD_Y - 26) - 1);
    file.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    file.push(1);
    file.extend(payload);
    for n in [4.5f32, 27.0, 7.5, 1.75, -0.125] {
        file.extend_from_slice(&n.to_le_bytes());
    }
    file.push(1);
    file.extend_from_slice(&8.25f32.to_le_bytes());
    file.extend([1, 29, 7]);
    file.extend_from_slice(&17u64.to_le_bytes());
    file.extend_from_slice(&23u64.to_le_bytes());
    file.extend_from_slice(&44.5f64.to_le_bytes());
    file.extend_from_slice(&fnv1a32(&file).to_le_bytes());
    let path = std::env::temp_dir().join(format!("octopus-v4-{}.octo", std::process::id()));
    fs::write(&path, &file).unwrap();
    let (world, meta, version) = load_world_versioned(&path).unwrap();
    assert_eq!((version, world.seed, world.get(0, 0, 0)), (4, 1234, 254));
    assert_eq!(world.rivers[..2], [0.0, 1.0]);
    assert_eq!(meta.hotbar, [None; 9]);
    assert_eq!(meta.slot, 7);
    assert!(meta.time_frozen && meta.flying);
    assert_eq!(
        (meta.hour, meta.mined, meta.placed, meta.play_seconds),
        (8.25, 17, 23, 44.5)
    );
    assert_eq!(fs::read(&path).unwrap(), file);
    fs::remove_file(&path).unwrap();
}

#[test]
fn natural_landmarks_are_walkable_and_built_from_their_local_strata() {
    let w = World::generate(DEFAULT_SEED);
    for (x, y, z, ground) in [
        (1104, 29, 366, SMOOTH_BASALT),
        (1678, 31, 345, SNOW),
        (1864, 29, 1421, RED_SAND),
        (898, 3, 1133, AMETHYST_BLOCK),
    ] {
        assert_eq!(w.get(x, y - 1, z), ground);
        assert_eq!(w.get(x, y, z), AIR);
        assert_eq!(w.get(x, y + 1, z), AIR);
    }
    assert!((23..28).all(|y| w.get(1104, y, 366) == BASALT));
    assert!((25..30).all(|y| w.get(1678, y, 345) == ICE));
    assert!((1418..=1424).all(|z| w.get(1864, 30, z) == AIR));
    assert_eq!(w.get(1864, 34, 1421), RED_SANDSTONE);
    assert_eq!(w.get(898, 15, 1133), AMETHYST_BLOCK);
    assert_eq!(w.get(898, 16, 1133), CALCITE);
}

#[test]
fn spawning_faces_a_clear_near_field_and_a_safe_walk_out() {
    let w = World::generate(DEFAULT_SEED);
    let p = w.find_spawn();
    let (x, y, z) = (p.pos.x as i32, p.pos.y as i32, p.pos.z as i32);
    for dx in -1..=1 {
        for dz in -1..=1 {
            assert!(w
                .footing(x + dx, z + dz)
                .is_some_and(|ground| (ground + 1 - y).abs() <= 1));
        }
    }
    let (dx, dz) = p.yaw.sin_cos();
    for distance in 1..=9 {
        let xx = x + (dx * distance as f32).round() as i32;
        let zz = z - (dz * distance as f32).round() as i32;
        assert!(
            !is_solid(w.get(xx, y + 1, zz)),
            "obstructed view at {xx},{zz}"
        );
    }
}
