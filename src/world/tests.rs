use std::fs;
use std::io::{self, Write};

use super::save::{fnv1a32, replace_file};
use super::*;

#[test]
fn world_generation_is_deterministic_and_has_a_good_spawn() {
    let a = World::generate(DEFAULT_SEED);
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
    let mut blocks = vec![AIR; WORLD_X * WORLD_Y * WORLD_Z];
    blocks[index(80, 0, 80)] = BEDROCK;
    blocks[index(80, 50, 80)] = PLANKS;
    blocks[index(81, 50, 80)] = BRICK;
    let world = World {
        seed: 555,
        blocks,
        revision: 0,
        noises: NoiseSet::new(555),
        rivers: vec![0.0; WORLD_X * WORLD_Z],
        rain_shadow: Vec::new(),
        edits: Vec::new(),
        edit_floor: 0,
    };
    let meta = SaveMeta {
        player_pos: Vec3::new(80.25, 51.0, 81.5),
        yaw: 1.25,
        pitch: -0.2,
        flying: true,
        hour: 18.5,
        time_frozen: true,
        page: 1,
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
    assert_eq!(loaded.blocks, world.blocks);
    assert_eq!(loaded.seed, world.seed);
    assert_eq!(loaded.get(80, 50, 80), PLANKS);
    assert_eq!(loaded.get(81, 50, 80), BRICK);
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
    let mut river_samples = 0;
    let mut highlands = 0;
    let mut river_merges = 0;
    let mut highland_samples = 0;
    let mut biome_counts = [0usize; 16];
    for z in (32..WORLD_Z - 32).step_by(32) {
        for x in (32..WORLD_X - 32).step_by(32) {
            let sample = world.noises.terrain(x as f32 + 0.5, z as f32 + 0.5);
            if world.rivers[z * WORLD_X + x] > 0.35 {
                river_merges += 1;
            }
            if sample.height > 55.0 {
                highland_samples += 1;
            }
            let biome = world.biome_at(x as f32 + 0.5, z as f32 + 0.5).id;
            biome_counts[biome as usize] += 1;
            match biome {
                BIOME_RIVER => river_samples += 1,
                BIOME_HIGHLANDS => highlands += 1,
                _ => {}
            }
        }
    }
    assert!(
        river_samples > 0,
        "the world should contain river valleys (river={river_samples}, merged={river_merges})"
    );
    assert!(
            highlands > 0,
            "the world should contain high mountain terrain (biomes={highlands}, samples={highland_samples}, tallest={tallest})"
        );
    assert!(
        tallest > 62,
        "large mountain ranges should reach above the old height ceiling, got {tallest}"
    );
    let land_biomes = [
        BIOME_BEACH,
        BIOME_DESERT,
        BIOME_MEADOWS,
        BIOME_FOREST,
        BIOME_SNOWLANDS,
        BIOME_HIGHLANDS,
        BIOME_SAVANNA,
        BIOME_JUNGLE,
        BIOME_SWAMP,
        BIOME_TAIGA,
    ]
    .iter()
    .filter(|&&biome| biome_counts[biome as usize] > 0)
    .count();
    assert!(
        land_biomes >= 5,
        "the 2048 world should contain several distinct biomes, got {biome_counts:?}"
    );
    let spawn = world.find_spawn();
    assert!(spawn.pos.x > 16.0 && spawn.pos.x < WORLD_X as f32 - 16.0);
    assert!(spawn.pos.z > 16.0 && spawn.pos.z < WORLD_Z as f32 - 16.0);
}

#[test]
fn river_network_drains_to_sea_and_has_level_channel_beds() {
    let mut heights = vec![0i32; WORLD_X * WORLD_Z];
    let half = (WORLD_X as f32 - 1.0) * 0.5;
    for z in 0..WORLD_Z {
        for x in 0..WORLD_X {
            let fx = x as f32;
            let fz = z as f32;
            let nx = (fx - half) / half;
            let nz = (fz - half) / half;
            let radial = (nx * nx + nz * nz).sqrt();
            let edge = x < 48 || z < 48 || x >= WORLD_X - 48 || z >= WORLD_Z - 48;
            heights[z * WORLD_X + x] = if edge || radial > 0.84 {
                15
            } else {
                let waves = (fx * 0.011 + (fz * 0.006).sin() * 4.0).sin() * 4.5
                    + (fz * 0.013 - (fx * 0.004).cos() * 3.0).sin() * 3.5;
                (23.5 + (0.84 - radial) * 64.0 + waves)
                    .round()
                    .clamp(22.0, 90.0) as i32
            };
        }
    }
    let network = build_river_network(&mut heights);
    let mut channel = vec![false; WORLD_X * WORLD_Z];
    let mut reachable = vec![false; WORLD_X * WORLD_Z];
    let mut queue = std::collections::VecDeque::new();
    let mut channel_count = 0usize;
    for z in 0..WORLD_Z {
        for x in 0..WORLD_X {
            let index = z * WORLD_X + x;
            if network.water_levels[index] == 0 {
                continue;
            }
            channel[index] = true;
            channel_count += 1;
            assert!(network.strength[index] >= RIVER_CHANNEL);
            assert!(
                heights[index] < network.water_levels[index] as i32,
                "river bed must sit below its local water surface"
            );
            let touches_sea = (-1i32..=1).any(|dz| {
                (-1i32..=1).any(|dx| {
                    if dx == 0 && dz == 0 {
                        return false;
                    }
                    let nx = x as i32 + dx;
                    let nz = z as i32 + dz;
                    nx >= 0 && nz >= 0 && nx < WORLD_X as i32 && nz < WORLD_Z as i32 && {
                        let neighbor = nz as usize * WORLD_X + nx as usize;
                        network.water_levels[neighbor] == 0 && heights[neighbor] <= SEA_LEVEL
                    }
                })
            });
            if touches_sea {
                reachable[index] = true;
                queue.push_back(index);
            }
        }
    }
    assert!(channel_count > 0, "seed 100 should generate rivers");
    while let Some(index) = queue.pop_front() {
        let x = index % WORLD_X;
        let z = index / WORLD_X;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= WORLD_X as i32 || nz >= WORLD_Z as i32 {
                    continue;
                }
                let neighbor = nz as usize * WORLD_X + nx as usize;
                if channel[neighbor] && !reachable[neighbor] {
                    reachable[neighbor] = true;
                    queue.push_back(neighbor);
                }
            }
        }
    }
    let reached = reachable.iter().filter(|&&seen| seen).count();
    assert_eq!(
            reached, channel_count,
            "every river cell should connect downstream to the sea; {reached}/{channel_count} reachable"
        );
}

#[test]
fn terrain_ceiling_stays_smooth_without_flat_peaks() {
    let heights = [60.0, 72.0, 80.0, 100.0, 140.0, 220.0];
    let scaled: Vec<f32> = heights.iter().map(|&h| soft_height_ceiling(h)).collect();
    assert_eq!(scaled[0], 60.0);
    assert_eq!(scaled[1], 72.0);
    for pair in scaled.windows(2) {
        assert!(
            pair[1] > pair[0],
            "soft ceiling should remain strictly increasing"
        );
    }
    assert!(*scaled.last().unwrap() < 100.0);
    let noises = NoiseSet::new(100);
    let mut max_height = 0.0f32;
    for z in (0..WORLD_Z).step_by(16) {
        for x in (0..WORLD_X).step_by(16) {
            max_height = max_height.max(noises.terrain(x as f32 + 0.5, z as f32 + 0.5).height);
        }
    }
    assert!(
        max_height < 99.5,
        "soft ceiling should avoid the old y~102 plateau, got {max_height}"
    );
}

#[test]
fn continent_shaping_varies_seeds_without_radial_ring_bias() {
    let mut center_land = 0usize;
    let mut center_total = 0usize;
    let mut mountain_samples = 0usize;
    let extent = (WORLD_X as f32 - 1.0) * 0.5;
    for seed in [100u64, 42, 2026, 777, 12345] {
        let noises = NoiseSet::new(seed);
        let mut land = 0usize;
        let mut above_shore = 0usize;
        let mut total = 0usize;
        for pz in 0..32 {
            for px in 0..32 {
                let x = px as f32 / 32.0 * WORLD_X as f32 + 0.5;
                let z = pz as f32 / 32.0 * WORLD_Z as f32 + 0.5;
                let sample = noises.terrain(x, z);
                total += 1;
                // fill_column floods strictly below sea level. A gentle dry
                // shore counts as land, even when its relief is only 0–2 blocks.
                let dry_land = sample.height >= SEA_LEVEL as f32;
                if dry_land {
                    land += 1;
                }
                if sample.height > SEA_LEVEL as f32 + 2.0 {
                    above_shore += 1;
                }
                if sample.height >= 60.0 {
                    mountain_samples += 1;
                }
                let nx = (x - extent) / extent;
                let nz = (z - extent) / extent;
                if nx * nx + nz * nz < 0.38 * 0.38 {
                    center_total += 1;
                    if dry_land {
                        center_land += 1;
                    }
                }
            }
        }
        let land_ratio = land as f32 / total as f32;
        assert!(
            (0.25..=0.72).contains(&land_ratio),
            "seed {seed} land ratio {land_ratio:.2} should stay ocean-and-continent balanced"
        );
        assert!(
            above_shore * 2 >= land,
            "seed {seed} should retain inland relief, not just a sea-level shelf: {above_shore}/{land}"
        );
    }
    assert!(
            center_land * 100 >= center_total * 18,
            "continents should not leave every seed hollow at the map center: {center_land}/{center_total}"
        );
    assert!(
        mountain_samples > 20,
        "folded mountain belts should produce substantial high relief, got {mountain_samples}"
    );
}

#[test]
fn explicit_inland_lake_can_fill_above_sea_level_without_flooding_dry_land() {
    let sea = SEA_LEVEL;
    let mut blocks = vec![AIR; WORLD_X * WORLD_Z * (sea as usize + 8)];
    let noise = NoiseSet::new(100);
    for (label, x, height, requested, expected_water) in [
        ("ordinary ocean", 1, sea - 2, 0, sea),
        ("dry coast at sea level", 2, sea, 0, sea),
        ("ordinary land", 3, sea + 2, 0, sea + 2),
        ("low inland lake", 4, sea - 2, sea + 6, sea + 6),
    ] {
        let col = Column {
            height,
            kind: KIND_SAND,
            temp: 0.4,
            humid: 0.1,
            river: if requested > 0 { RIVER_CHANNEL } else { 0.0 },
            water_level: requested,
            surface: SAND,
        };
        fill_column(blocks.as_mut_ptr(), &noise, 100, x, 2, &col);
        assert!(
            is_solid(blocks[index(x, height as usize, 2)]),
            "{label} must keep its bed"
        );
        for y in height + 1..=expected_water {
            assert_eq!(blocks[index(x, y as usize, 2)], WATER, "{label} y={y}");
        }
        assert_eq!(
            blocks[index(x, (expected_water + 1) as usize, 2)],
            AIR,
            "{label} must stop at its own surface"
        );
    }
}

#[test]
fn loaded_world_restores_river_biome_from_elevated_water() {
    let world = World::generate(100);
    let index = (0..WORLD_X * WORLD_Z)
        .find(|&index| {
            if world.rivers[index] < RIVER_CHANNEL {
                return false;
            }
            let x = (index % WORLD_X) as i32;
            let z = (index / WORLD_X) as i32;
            (SEA_LEVEL + 1..WORLD_Y as i32).any(|y| matches!(world.get(x, y, z), WATER | ICE))
        })
        .expect("seed 100 should contain an elevated river");
    let x = index % WORLD_X;
    let z = index / WORLD_X;
    assert!(world.rivers[index] >= RIVER_CHANNEL);
    let before = world.biome_at(x as f32 + 0.5, z as f32 + 0.5).id;
    assert_eq!(before, BIOME_RIVER);
    let seed = world.seed;
    let blocks = world.blocks.clone();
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
    let mut blocks = vec![AIR; 4096];
    blocks[17] = STONE;
    blocks[18] = BRICK;
    blocks[19] = BRICK;
    blocks[2048] = WATER;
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
    let file = build_save_file(4242, blocks.len(), encoding, &payload, &meta);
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
    // 035916b (9547462a) supplies the elevation baseline. Climate, connected
    // channels, sediment and vegetation intentionally alter the final blocks.
    // See tools/terrain_qa.py for the full-world comparison.
    assert_eq!(hash, 0x8727_8ecf);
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
