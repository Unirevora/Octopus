"""Compare real generated worlds and check pre-change saves without running the game.

Usage: python -B tools/terrain_qa.py --reference 035916b
Requires only Git, Python, and a working Rust/Cargo toolchain. Output is always a new target/artifacts/qa/terrain-* folder.
"""
import argparse
from array import array
from base64 import b64encode
from collections import Counter
from html import escape
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib

from project_layout import QA, ROOT

PROBE = r"""
#![allow(dead_code, unused_imports)]
mod block;
mod math;
mod parallel;
mod world;

use block::*;
use std::collections::VecDeque;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;
use world::*;

type FieldId = __FIELD_ID__;

const STRIDE: usize = 4;
const AREA: usize = WORLD_X * WORLD_Z;

fn fingerprint(blocks: &[u8]) -> u32 {
    blocks.iter().fold(0x811c_9dc5, |hash, &b| (hash ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn neighbours(i: usize) -> impl Iterator<Item = usize> {
    let x = i % WORLD_X;
    let z = i / WORLD_X;
    [
        (x > 0).then(|| i - 1),
        (x + 1 < WORLD_X).then(|| i + 1),
        (z > 0).then(|| i - WORLD_X),
        (z + 1 < WORLD_Z).then(|| i + WORLD_X),
    ].into_iter().flatten()
}

fn non_ground(b: u8) -> bool {
    matches!(b as FieldId, AIR | WATER | ICE | LOG | LEAVES | PINE_LEAVES | CACTUS | SPRUCE_LOG
        | BIRCH_LOG | BIRCH_LEAVES | PUMPKIN | JUNGLE_LOG | JUNGLE_LEAVES
        | ACACIA_LOG | ACACIA_LEAVES | DARK_OAK_LOG | DARK_OAK_LEAVES | SHORT_GRASS
        | FERN | POPPY | DANDELION | CORNFLOWER | OXEYE_DAISY | RED_MUSHROOM
        | BROWN_MUSHROOM | DEAD_BUSH | CHERRY_LOG | MANGROVE_LOG)
}

fn largest_land(dry: &[bool]) -> usize {
    let mut seen = vec![false; AREA];
    let mut queue = VecDeque::new();
    let mut largest = 0;
    for i in 0..AREA {
        if !dry[i] || seen[i] { continue; }
        seen[i] = true;
        queue.push_back(i);
        let mut size = 0;
        while let Some(j) = queue.pop_front() {
            size += 1;
            for k in neighbours(j) {
                if dry[k] && !seen[k] {
                    seen[k] = true;
                    queue.push_back(k);
                }
            }
        }
        largest = largest.max(size);
    }
    largest
}

// Flood upstream from the boundary sea through real wet faces. The reversed
// walk never descends, so a marked column has a downhill-or-level coastal path.
fn coast_reachable(wet: &[u8]) -> Vec<bool> {
    let mut seen = vec![false; AREA];
    let mut queue = VecDeque::new();
    for (i, &water) in wet.iter().enumerate() {
        let x = i % WORLD_X;
        let z = i / WORLD_X;
        if water != 0 && (x == 0 || z == 0 || x + 1 == WORLD_X || z + 1 == WORLD_Z) {
            seen[i] = true;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i) {
            if !seen[j] && wet[j] >= wet[i] {
                seen[j] = true;
                queue.push_back(j);
            }
        }
    }
    seen
}


fn bed_kind(b: u8) -> u8 {
    match b as FieldId {
        SAND | RED_SAND => 1,
        GRAVEL => 2,
        CLAY => 3,
        STONE | COBBLE | MOSSY_COBBLE | SANDSTONE | RED_SANDSTONE
        | GRANITE | ANDESITE | DIORITE | DEEPSLATE | BASALT | SMOOTH_BASALT | CALCITE | TUFF => 4,
        MUD | PACKED_MUD => 5,
        _ => 6,
    }
}

fn herb(b: u8) -> bool {
    matches!(b as FieldId, SHORT_GRASS | FERN | POPPY | DANDELION | CORNFLOWER | OXEYE_DAISY)
}

fn climate_family(b: u8) -> i8 {
    match b {
        BIOME_SNOWLANDS | BIOME_TAIGA => -1,
        // IDs 13 and 15 are badlands and mangrove; v4 has no names for them.
        BIOME_DESERT | BIOME_SAVANNA | BIOME_JUNGLE | 13 | 15 => 1,
        _ => 0,
    }
}

#[derive(Default)]
struct Ecology {
    comparable_edges: usize,
    hard_climate_edges: usize,
    snow_hot_edges: usize,
    all_snow_hot_edges: usize,
    snow_sand_edges: usize,
    snow_front: [i32; 4],
    soil_sites: usize,
    short_grass: usize,
    herbs: usize,
    herbs_in_wet: usize,
    herbs_on_rock: usize,
    cover_by_biome: [[usize; 3]; 16],
    flat_sites: usize,
    empty_flat_sites: usize,
    elevated_beds: [usize; 7],
    marine_shallows: [usize; 7],
    marine_deep: [usize; 7],
    paired_sand_gravel: usize,
    same_sand_gravel: usize,
}

fn ecology(
    blocks: &[u8], cols: &[[u8; 2]], wet: &[u8], herb_y: &[u8]
) -> (Ecology, Vec<u8>, Vec<u8>) {
    let mut result = Ecology::default();
    let mut beds = vec![0u8; AREA];
    let mut grasses = vec![0u8; AREA];
    let floor: Vec<_> = cols.iter().enumerate().map(|(i, &[y, _])| blocks[y as usize * AREA + i]).collect();
    for i in 0..AREA {
        let [y, b] = cols[i];
        let herb_height = herb_y[i] as usize;
        if herb_height != 0 {
            let support = blocks[(herb_height - 1) * AREA + i];
            result.herbs_in_wet += usize::from(wet[i] != 0);
            result.herbs_on_rock += usize::from(bed_kind(support) == 4);
            grasses[i] = u8::from(blocks[herb_height * AREA + i] == SHORT_GRASS as u8);
        }
        if wet[i] != 0 {
            beds[i] = bed_kind(floor[i]);
            let grade = beds[i] as usize;
            if wet[i] > SEA_LEVEL as u8 {
                result.elevated_beds[grade] += 1;
            } else if wet[i].saturating_sub(y) <= 3 {
                result.marine_shallows[grade] += 1;
            } else {
                result.marine_deep[grade] += 1;
            }
        } else if y > SEA_LEVEL as u8 && y <= 55
            && matches!(floor[i] as FieldId, GRASS | DIRT | PODZOL | MOSS_BLOCK | MUD | PACKED_MUD | CLAY)
            && neighbours(i).all(|j| y.abs_diff(cols[j][0]) <= 2)
        {
            result.soil_sites += 1;
            let short = usize::from(grasses[i] != 0);
            let cover = usize::from(herb_height != 0);
            result.short_grass += short;
            result.herbs += cover;
            if let Some(stats) = result.cover_by_biome.get_mut(b as usize) {
                stats[0] += 1;
                stats[1] += short;
                stats[2] += cover;
            }
        }

        if wet[i] == 0 && y >= SEA_LEVEL as u8 {
            for j in neighbours(i).filter(|&j| j > i && wet[j] == 0) {
                let [ny, near] = cols[j];
                if ny < SEA_LEVEL as u8 { continue; }
                let snow_hot = (floor[i] == SNOW as u8 && climate_family(near) == 1)
                    || (floor[j] == SNOW as u8 && climate_family(b) == 1);
                if snow_hot {
                    if result.all_snow_hot_edges == 0 {
                        result.snow_front = [(i % WORLD_X) as i32, (i / WORLD_X) as i32,
                            (j % WORLD_X) as i32, (j / WORLD_X) as i32];
                    }
                    result.all_snow_hot_edges += 1;
                }
                if y <= 55 && ny <= 55 && y.abs_diff(ny) <= 2 {
                    let sand = |b| matches!(b as FieldId, SAND | RED_SAND | TERRACOTTA);
                    result.comparable_edges += 1;
                    result.hard_climate_edges += usize::from(climate_family(b) * climate_family(near) == -1);
                    result.snow_hot_edges += usize::from(snow_hot);
                    result.snow_sand_edges += usize::from((floor[i] == SNOW as u8 && sand(floor[j]))
                        || (floor[j] == SNOW as u8 && sand(floor[i])));
                }
            }
        }
    }
    for i in 0..AREA {
        if wet[i] <= SEA_LEVEL as u8 || !matches!(beds[i], 1 | 2) {
            continue;
        }
        for j in neighbours(i).filter(|&j| j > i && wet[j] > SEA_LEVEL as u8 && matches!(beds[j], 1 | 2)) {
            result.paired_sand_gravel += 1;
            result.same_sand_gravel += usize::from(beds[i] == beds[j]);
        }
    }
    for z in (0..WORLD_Z - 4).step_by(8) {
        for x in (0..WORLD_X - 4).step_by(8) {
            let (mut lo, mut hi, mut air) = (u8::MAX, 0, true);
            for i in (z..z+5).flat_map(|zz| (x..x+5).map(move |xx| zz * WORLD_X + xx)) {
                let h = cols[i][0];
                if wet[i] != 0 || h < SEA_LEVEL as u8 + 2 || h > 55 {
                    lo = 0;
                    hi = u8::MAX;
                    break;
                }
                lo = lo.min(h);
                hi = hi.max(h);
                air &= blocks[(h as usize + 1) * AREA + i] == AIR as u8
                    && blocks[(h as usize + 2) * AREA + i] == AIR as u8;
            }
            if hi - lo <= 1 {
                result.flat_sites += 1;
                result.empty_flat_sites += usize::from(air);
            }
        }
    }
    (result, beds, grasses)
}

fn fixture_meta() -> SaveMeta {
    SaveMeta {
        player_pos: math::Vec3::new(265.25, 108.0, 795.5),
        yaw: 1.25, pitch: -0.25, flying: true, hour: 5.5, time_frozen: true,
        __HOTBAR__ slot: 3, mined: 11, placed: 23, play_seconds: 61.25,
    }
}

fn fixture_cell() -> (i32, i32, i32) {
    (WORLD_X as i32 / 3, WORLD_Y as i32 - 2, WORLD_Z as i32 / 3)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "read-save" {
        let (world, meta) = load_world(Path::new(&args[2]))?;
        let (x, y, z) = fixture_cell();
        assert_eq!(world.get(x, y, z), BRICK);
        assert_eq!(format!("{meta:?}"), format!("{:?}", fixture_meta()));
        println!("{:08x} {}", fingerprint(world.blocks_raw()), world.seed);
        return Ok(());
    }

    let seed = args[1].parse()?;
    let start = Instant::now();
    let mut world = World::generate(seed);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let (white, columns) = qa_take_capture();
    let white_path = Path::new(&args[2]).with_extension("f32");
    let mut model = BufWriter::new(std::fs::File::create(white_path)?);
    for value in white {
        model.write_all(&value.to_le_bytes())?;
    }
    model.flush()?;
    let mut ground = vec![0u8; AREA];
    let mut wet = vec![0u8; AREA];
    let mut herb_y = vec![0u8; AREA];
    let mut occupied_top = 0;
    let (mut caps, mut ice_spires, mut crystals, mut unsupported) = (0usize,0usize,0usize,0usize);
    let natural = std::array::from_fn::<_, 256, _>(|b| !non_ground(b as u8));
    let is_herb = std::array::from_fn::<_, 256, _>(|b| herb(b as u8));
    for (y, layer) in world.blocks_raw().chunks_exact(AREA).enumerate() {
        for (i, &b) in layer.iter().enumerate() {
            if b != AIR as u8 { occupied_top = y; }
            if natural[b as usize] { ground[i] = y as u8; }
            if b == AMETHYST_BLOCK as u8 { crystals+=1; }
            if y>SEA_LEVEL as usize && matches!(b as FieldId, SMOOTH_BASALT | SNOW) {
                let below = world.blocks_raw()[(y-1)*AREA+i] as FieldId;
                caps+=usize::from(b == SMOOTH_BASALT as u8 && below == BASALT);
                ice_spires+=usize::from(b == SNOW as u8 && below == ICE);
            }
            if matches!(b as FieldId, SHORT_GRASS..=DEAD_BUSH) &&
                (y==0 || !is_solid(world.blocks_raw()[(y-1)*AREA+i] as FieldId)) {unsupported+=1;}
            let river_ice = b == ICE as u8 && (y + 1 == WORLD_Y ||
                !matches!(world.blocks_raw()[(y + 1) * AREA + i] as FieldId, ICE | SNOW));
            if b == WATER as u8 || river_ice { wet[i] = y as u8; }
            if is_herb[b as usize] { herb_y[i] = y as u8; }
        }
    }
    // Ignore snow-capped ice fields, but keep water below overhangs so
    // an overlying boulder does not falsely split an entire basin.
    let dry: Vec<_> = ground.iter().zip(&wet).map(|(&h, &w)| w == 0 && h >= SEA_LEVEL as u8).collect();
    let sea_connected = coast_reachable(&wet);
    let (eco, beds, grasses) = ecology(world.blocks_raw(), &columns, &wet, &herb_y);
    let mut surface = BufWriter::new(std::fs::File::create(Path::new(&args[2]).with_extension("surface"))?);
    for (i, &[bed, biome]) in columns.iter().enumerate() {
        let block = world.blocks_raw()[bed as usize * AREA + i];
        surface.write_all(&[bed, biome, u8::from(block == SNOW as u8), wet[i]])?;
    }
    surface.flush()?;
    let mut histogram = [0usize; WORLD_Y];
    let (mut dry_count, mut flat, mut fresh, mut fresh_connected, mut steep_wet_links) = (0, 0, 0, 0, 0);
    for i in 0..AREA {
        if dry[i] {
            dry_count += 1;
            histogram[ground[i] as usize] += 1;
            if neighbours(i).all(|j| dry[j] && ground[i].abs_diff(ground[j]) <= 1) { flat += 1; }
        }
        if wet[i] > SEA_LEVEL as u8 {
            fresh += 1;
            fresh_connected += usize::from(sea_connected[i]);
        }
        if wet[i] != 0 {
            steep_wet_links += neighbours(i).filter(|&j| j > i && wet[j] != 0 && wet[i].abs_diff(wet[j]) > 1).count();
        }
    }
    let mut heights_count = 0;
    let p90 = histogram.iter().position(|&n| {
        heights_count += n;
        heights_count * 10 >= dry_count * 9
    }).unwrap_or(0);
    let (width, height) = (WORLD_X / STRIDE, WORLD_Z / STRIDE);
    let mut samples = Vec::with_capacity(width * height * 6);
    let mut biomes = [0usize; 256];
    for z in (0..WORLD_Z).step_by(STRIDE) {
        for x in (0..WORLD_X).step_by(STRIDE) {
            let (cx, cz) = (x + STRIDE / 2, z + STRIDE / 2);
            let i = cz * WORLD_X + cx;
            let mut biome = columns[i][1];
            if biome == BIOME_OCEAN && wet[i] != 0 && world.blocks_raw()[wet[i] as usize * AREA + i] == ICE as u8 {
                biome = BIOME_FROZEN_OCEAN;
            }
            biomes[biome as usize] += 1;
            let (mut ocean, mut freshwater, mut grass) = (0u8, 0u8, 0u8);
            let (mut ocean_bed, mut river_bed) = ([0u8; 7], [0u8; 7]);
            for zz in z..z + STRIDE {
                for xx in x..x + STRIDE {
                    let i = zz * WORLD_X + xx;
                    let w = wet[i];
                    grass += grasses[i];
                    if w > SEA_LEVEL as u8 {
                        freshwater += 1;
                        river_bed[beds[i] as usize] += 1;
                    } else if w != 0 {
                        ocean += 1;
                        ocean_bed[beds[i] as usize] += 1;
                    }
                }
            }
            let group = if freshwater != 0 { river_bed } else { ocean_bed };
            let bed = group.iter().enumerate().filter(|(_, &n)| n != 0)
                .max_by_key(|&(index, n)| (*n, usize::MAX - index))
                .map_or(0, |(index, _)| index as u8);
            samples.extend([ground[i], ocean, freshwater, biome, grass, bed]);
        }
    }
    std::fs::write(&args[2], samples)?;
    let spawn = world.find_spawn().pos;
    let (x, y, z) = (spawn.x.floor() as i32, spawn.y.floor() as i32, spawn.z.floor() as i32);
    let passable = |dy| !is_solid(world.get(x, y + dy, z))
        && world.get(x, y + dy, z) != WATER;
    let safe_spawn = y > SEA_LEVEL + 1 && is_solid(world.get(x, y - 1, z)) && passable(0) && passable(1);
    let dry_neighbours = neighbours(z as usize * WORLD_X + x as usize)
        .filter(|&j| dry[j] && (ground[j] as i32 - (y - 1)).abs() <= 1).count();
    let fp = fingerprint(world.blocks_raw());
    let mut fixture_hash = 0;
    if let Some(path) = args.get(3) {
        let (x, y, z) = fixture_cell();
        assert_eq!(world.get(x, y, z), AIR, "fixture edit must change the reference terrain");
        assert!(world.set(x, y, z, BRICK));
        fixture_hash = fingerprint(world.blocks_raw());
        save_world(Path::new(path), &world, &fixture_meta())?;
    }
    println!(concat!(
        "{{\"seed\":{},\"generation_ms\":{:.2},\"fingerprint\":\"{:08x}\",\"fixture_hash\":\"{:08x}\",",
        "\"basalt_caps\":{},\"ice_spires\":{},\"crystals\":{},\"unsupported\":{},",
        "\"map_size\":[{},{}],\"columns\":{},\"land\":{},\"largest_land\":{},",
        "\"p90_land_y\":{},\"ground_peak\":{},\"occupied_peak\":{},\"flat_land\":{},",
        "\"elevated_wet\":{},\"elevated_wet_to_boundary\":{},\"steep_wet_links\":{},",
        "\"biomes\":{:?},\"spawn\":[{},{},{}],\"safe_spawn\":{},\"dry_spawn_exits\":{},",
        "\"comparable_edges\":{},\"hard_climate_edges\":{},\"snow_hot_edges\":{},",
        "\"all_snow_hot_edges\":{},\"snow_sand_edges\":{},\"snow_front\":{:?},",
        "\"soil_sites\":{},\"short_grass\":{},\"herbs\":{},\"herbs_in_wet\":{},\"herbs_on_rock\":{},",
        "\"flat_sites\":{},\"empty_flat_sites\":{},\"elevated_beds\":{:?},\"marine_shallows\":{:?},\"marine_deep\":{:?},",
        "\"paired_sand_gravel\":{},\"same_sand_gravel\":{},\"cover_by_biome\":{:?}}}"
    ), seed, ms, fp, fixture_hash, caps, ice_spires, crystals, unsupported, width, height, AREA, dry_count, largest_land(&dry),
        p90, ground.iter().max().unwrap_or(&0), occupied_top, flat, fresh, fresh_connected,
        steep_wet_links, &biomes[..16], x, y, z, safe_spawn, dry_neighbours,
        eco.comparable_edges, eco.hard_climate_edges, eco.snow_hot_edges,
        eco.all_snow_hot_edges, eco.snow_sand_edges, eco.snow_front, eco.soil_sites,
        eco.short_grass, eco.herbs, eco.herbs_in_wet, eco.herbs_on_rock, eco.flat_sites,
        eco.empty_flat_sites, eco.elevated_beds, eco.marine_shallows, eco.marine_deep,
        eco.paired_sand_gravel, eco.same_sand_gravel, &eco.cover_by_biome);
    Ok(())
}
"""

# The live biome overlay is what players see. The relief view derives from
# actual generated blocks instead of sampling the underlying noise function.
BIOMES = (
    ("碧海", "#182f47"), ("冰封海", "#85abbc"), ("沙岸", "#efd49a"),
    ("荒漠", "#d88750"), ("青野", "#9eaf63"), ("林海", "#3f775d"),
    ("雪岭", "#d6e4e6"), ("云峰", "#a58b78"), ("河谷", "#55c5c6"),
    ("稀树草原", "#c6ab55"), ("雨林", "#285b4a"), ("沼泽", "#708a65"),
    ("针叶林", "#526679"), ("赤陶台地", "#a34f38"),
    ("白桦林", "#87a962"), ("红树林", "#335952"),
)
RELIEF = ((22, (174, 174, 125)), (35, (100, 143, 101)), (58, (126, 147, 115)),
          (79, (155, 137, 111)), (93, (211, 198, 168)), (115, (244, 241, 230)))


def relevant(path):
    return (path in {"src/block.rs", "src/math.rs", "src/parallel.rs", "src/geometry.rs"}
            or (path.startswith(("src/world/", "src/block/", "src/geometry/")) and path.endswith(".rs")))


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


# Inject a passive observer only into the copied Rust modules. This captures
# the exact pre-erosion heights and the columns actually used by generation.
def instrument_generation(sources):
    name = "src/world/generation.rs"
    value = sources[name].decode()
    additions = (
        (
            "        let mut heights = vec![0i32; WORLD_X * WORLD_Z];",
            "        let mut heights = vec![0i32; WORLD_X * WORLD_Z];\n"
            "        let mut qa_white = vec![0.0f32; WORLD_X * WORLD_Z];\n"
            "        let qa_white_addr = qa_white.as_mut_ptr() as usize;",
        ),
        (
            "                        heights.add(at).write(height);",
            "                        heights.add(at).write(height);\n"
            "                        (qa_white_addr as *mut f32).add(at).write(sample.height);",
        ),
        (
            "        world.place_features(&columns);",
            "        world.place_features(&columns);\n"
            "        let qa_surfaces = columns.iter().map(|col| {\n"
            "            [col.height as u8, column_biome(col)]\n"
            "        }).collect();\n"
            "        let _ = QA_CAPTURE.with(|slot| slot.replace(Some((qa_white, qa_surfaces))));",
        ),
    )
    if "mod watershed;" in value:
        anchor = "let water = watershed::carve(seed, &mut bed, divide.swapped);"
        additions = (
            (anchor, "let qa_white = bed.clone();\n    " + anchor),
            ("-> (Vec<f32>, Vec<u8>) {", "-> (Vec<f32>, Vec<u8>, Vec<f32>) {"),
            ("(bed, water)\n", "(bed, water, qa_white)\n"),
            ("let (bed, water) = relief", "let (bed, water, qa_white) = relief"),
            ("woodland::grow(&mut blocks, &sites, seed, &pool);",
             "woodland::grow(&mut blocks, &sites, seed, &pool);\n"
             "        let qa_surfaces = sites.iter().map(|s| [s.y, s.region]).collect();\n"
             "        let _ = QA_CAPTURE.with(|slot| slot.replace(Some((qa_white, qa_surfaces))));"),
        )
    for anchor, replacement in additions:
        if value.count(anchor) != 1:
            raise RuntimeError(f"The generation probe hook needs updating: {anchor}")
        value = value.replace(anchor, replacement, 1)
    value += r"""
type QaSnapshot = (Vec<f32>, Vec<[u8; 2]>);
thread_local! {
    static QA_CAPTURE: std::cell::RefCell<Option<QaSnapshot>> = const {
        std::cell::RefCell::new(None)
    };
}
pub(crate) fn qa_take_capture() -> QaSnapshot {
    QA_CAPTURE.with(|slot| slot.borrow_mut().take().expect("generation probe capture"))
}
"""
    sources[name] = value.encode()
    sources["src/world/mod.rs"] += b"\npub(crate) use generation::qa_take_capture;\n"


def build(snapshot, commit):
    if commit:
        archive = zipfile.ZipFile(io.BytesIO(git("archive", "--format=zip", commit, "src")))
        with archive:
            sources = {name: archive.read(name) for name in archive.namelist() if relevant(name)}
    else:
        paths = git("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--",
                    "src/world", "src/block", "src/block.rs", "src/math.rs", "src/parallel.rs", "src/geometry", "src/geometry.rs")
        sources = {}
        for name in sorted(set(paths.decode().split("\0"))):
            path = ROOT / name
            if relevant(name) and path.is_file() and path.resolve().is_relative_to(ROOT / "src"):
                sources[name] = path.read_bytes()
    instrument_generation(sources)
    for name, body in sources.items():
        location = (snapshot / name).resolve()
        if not location.is_relative_to(snapshot):
            raise RuntimeError(f"Unexpected source path: {name}")
        location.parent.mkdir(exist_ok=True, parents=True)
        location.write_bytes(body)
    entry = snapshot / "src" / "main.rs"
    # v4 records a preset palette page. v5 migrates to a blank creative
    # hotbar, retaining the selected slot and the rest of the metadata.
    wide_ids = b"pub type BlockId" in sources["src/block.rs"]
    hotbar = b"pub hotbar:" in sources["src/world/mod.rs"]
    probe = PROBE.replace("__FIELD_ID__", "BlockId" if wide_ids else "u8")
    probe = probe.replace("__HOTBAR__", "hotbar: [None; 9]," if hotbar else "page: 2,")
    if "src/geometry.rs" in sources:
        probe = probe.replace("mod world;", "mod world;\nmod geometry;")
    entry.write_text(probe, encoding="utf-8")
    rust_temp = snapshot / "rust-temp"
    rust_temp.mkdir()
    env = {**os.environ, **dict.fromkeys(("TEMP", "TMP", "TMPDIR"), str(rust_temp))}
    # Use Cargo only as a local driver, so configured custom Windows linkers
    # work as usual. The standalone probe has no dependencies or shared build dir.
    (snapshot / "Cargo.toml").write_text(
        '[package]\nname = "octopus-terrain-probe"\nversion = "0.0.0"\nedition = "2021"\n'
        '[profile.release]\ncodegen-units = 1\nlto = "thin"\n',
        encoding="utf-8",
    )
    lines = subprocess.check_output(
        ["cargo", "build", "--offline", "--release", "--target-dir", str(snapshot / "build"),
         "--message-format=json-render-diagnostics"],
        cwd=snapshot, env=env, encoding="utf-8",
    ).splitlines()
    binaries = [Path(msg["executable"]).resolve() for msg in map(json.loads, lines)
                if msg.get("reason") == "compiler-artifact" and msg.get("executable")]
    if len(binaries) != 1 or not binaries[0].is_relative_to(snapshot):
        raise RuntimeError("Cargo must build the probe inside the isolated snapshot")
    return binaries[0]


def chunk(tag, content):
    return (struct.pack(">I", len(content)) + tag + content
            + struct.pack(">I", zlib.crc32(tag + content)))


def png(path, rows):
    width, height = len(rows[0]) // 3, len(rows)
    contents = struct.pack(">2I5B", width, height, 8, 2, 0, 0, 0)
    data = zlib.compress(b"".join(b"\x00" + row for row in rows), 6)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", contents)
                     + chunk(b"IDAT", data) + chunk(b"IEND", b""))


def interpolate(height):
    for (low, a), (high, b) in zip(RELIEF, RELIEF[1:]):
        if height <= high:
            t = max(0, (height - low) / (high - low))
            return [x + (y - x) * t for x, y in zip(a, b)]
    return RELIEF[-1][1]


BEDS = (
    ("无水", "#263744"), ("砂", "#dec895"), ("砾", "#a1a8c8"),
    ("黏土", "#8980be"), ("石床", "#6d8592"), ("软泥", "#a18465"), ("其他", "#747b70"),
)


def blend(a, b, t):
    return [int(x + (y - x) * t) for x, y in zip(a, b)]


def maps(path, width, height, prefix):
    data = path.read_bytes()
    if len(data) != width * height * 6:
        raise RuntimeError("Incorrect probe map length")
    relief, biomes, grasses, beds = [], [], [], []
    biome_colors = [bytes.fromhex(hexcolor[1:]) for _, hexcolor in BIOMES]
    bed_colors = [bytes.fromhex(hexcolor[1:]) for _, hexcolor in BEDS]
    biome_samples = Counter()
    for y in range(height):
        r, b, g, w = bytearray(), bytearray(), bytearray(), bytearray()
        for x in range(width):
            i = (y * width + x) * 6
            h, sea, fresh, biome, grass, bed = data[i:i + 6]
            biome_samples[biome] += 1
            if sea >= 8:
                depth = max(0, 22 - h)
                rgb = (max(17, 37 - depth), max(35, 82 - 2 * depth), max(54, 114 - 2 * depth))
            else:
                east = data[(y * width + min(x + 1, width - 1)) * 6]
                south = data[(min(y + 1, height - 1) * width + x) * 6]
                grade = int(max(-25, min(25, (east + south - 2 * h) * 2.4)))
                rgb = [max(0, min(255, int(v + grade))) for v in interpolate(h)]
            if fresh:
                t = min(1, 0.4 + fresh / 16)
                rgb = blend(rgb, (49, 174, 191), t)
            r.extend(rgb)
            b.extend(biome_colors[biome] if biome < len(biome_colors) else b"\xcc\x80\xcc")
            neutral = blend(rgb, (55, 65, 65), 0.55)
            g.extend(blend(neutral, (99, 208, 150), min(1, grass / 4)) if grass else neutral)
            if fresh and bed:
                w.extend(blend(neutral, bed_colors[bed], min(1, 0.72 + fresh / 24)))
            elif sea and bed:
                w.extend(blend(neutral, bed_colors[bed], (sea / 16) * 0.48))
            else:
                w.extend(neutral)
        relief.append(bytes(r))
        biomes.append(bytes(b))
        grasses.append(bytes(g))
        beds.append(bytes(w))
    for name, rows in (("relief", relief), ("biomes", biomes), ("grass", grasses), ("beds", beds)):
        png(prefix.with_name(f"{prefix.name}-{name}.png"), rows)
    return len(biome_samples)


def marine_coherence(path, width, height):
    # Visible continuity across the ocean, on the same 4x4 raster used by
    # the maps. Ignore coastal mix pixels and tiles dominated by a river.
    tiles = path.read_bytes()
    marine = [tiles[i + 5] if tiles[i + 1] >= 8 and not tiles[i + 2] else 0
              for i in range(0, len(tiles), 6)]
    same = pairs = same_sg = pairs_sg = 0
    for index, bed in enumerate(marine):
        if not bed:
            continue
        x, y = index % width, index // width
        for neighbour in (index + 1 if x + 1 < width else None,
                          index + width if y + 1 < height else None):
            if neighbour is not None and (other := marine[neighbour]):
                pairs += 1
                same += int(bed == other)
                if bed <= 2 and other <= 2:
                    pairs_sg += 1
                    same_sg += int(bed == other)
    return {"marine_same_bed": same, "marine_bed_edges": pairs,
            "marine_same_sand_gravel": same_sg, "marine_sand_gravel_edges": pairs_sg}


def run(exe, output, seeds, fixture=None):
    for i, seed in enumerate(seeds):
        print(f"{output.name}: seed {seed}", flush=True)
        prefix = output / str(seed)
        tiles = prefix.with_suffix(".tiles")
        args = [str(exe), str(seed), str(tiles)]
        if fixture and i == 0:
            args += [str(fixture)]
        stats = json.loads(subprocess.check_output(args, cwd=exe.parent, encoding="utf-8"))
        stats["biome_count"] = maps(tiles, *stats["map_size"], prefix)
        stats.update(marine_coherence(tiles, *stats["map_size"]))
        yield stats


def compare_heightfields(before, after):
    a = before.read_bytes()
    b = after.read_bytes()
    if len(a) != len(b) or len(a) % 4:
        raise RuntimeError("The raw heightfields use different dimensions")
    total = len(a) // 4
    if not total:
        raise RuntimeError("Empty raw heightfield")
    if a == b:
        return {"same_raw": total, "same_columns": total, "land_sea_changes": 0,
                "coastal_changes": 0, "max_delta": 0.0, "total": total}
    ar, br = (array("f"), array("f"))
    ar.frombytes(a)
    br.frombytes(b)
    if sys.byteorder != "little":
        ar.byteswap()
        br.byteswap()
    same_raw = same_columns = land_sea_changes = coastal_changes = 0
    max_delta = 0.0
    for former, latter in zip(ar, br):
        if former == latter:
            same_raw += 1
            same_columns += 1
        else:
            same_columns += int(int(former) == int(latter))
            land_sea_changes += int((former >= 22) != (latter >= 22))
            coastal_changes += int(abs(former - 22) <= 3 and abs(latter - 22) <= 3)
            max_delta = max(max_delta, abs(former - latter))
    return {"same_raw": same_raw, "same_columns": same_columns,
            "land_sea_changes": land_sea_changes, "coastal_changes": coastal_changes,
            "max_delta": max_delta, "total": total}


def attach_height_comparison(before, after, rows):
    for row in rows:
        name = f'{row["seed"]}.f32'
        row["heightfield"] = compare_heightfields(before / name, after / name)


def fine_percentage(n, d):
    return f"{100 * n / d:.3f}%" if d else "—"


def bed_contents(m):
    return "、".join(f"{BEDS[i][0]} {100 * n / m['elevated_wet']:.1f}%"
                    for i, n in enumerate(m["elevated_beds"]) if n) or "—"


def percentage(n, d):
    return f"{100 * n / d:.1f}%" if d else "—"


def snow_transect(output, metrics):
    # Always apply the old boundary's coordinates to both versions.
    # Region colors show generation labels; white marks actual snow blocks.
    seed = metrics["seed"]
    x0, z0, x1, z1 = metrics["snow_front"]
    dx, dz = x1 - x0, z1 - z0
    n = int(metrics["columns"] ** 0.5)
    sites = [(x0 + dx * t, z0 + dz * t) for t in range(-48, 49)
             if 0 <= x0 + dx * t < n and 0 <= z0 + dz * t < n]
    panels = []
    for stage in ("before", "after"):
        with (output / stage / f"{seed}.surface").open("rb") as handle:
            panel = []
            for x, z in sites:
                handle.seek((z * n + x) * 4)
                panel.append(tuple(handle.read(4)))
        panels.append(panel)
    altitude = [max(h, w) for panel in panels for h, _, _, w in panel]
    base, top = min(altitude) - 2, max(altitude) + 2
    index = sites.index((x0, z0))
    lines = [f'<p>同一剖面 · 基线雪/热交界（{x0}, {z0}）｜海拔{base}–{top}格，白线为实际雪面</p>',
             '<div class="maps">']
    for key, panel in zip(("基线", "新版"), panels):
        lines.append(f'<figure><figcaption>{key}</figcaption><svg role="img" aria-label="{key}地形剖面" '
                     f'viewBox="0 0 {len(panel)} 48" width="100%" style="background:#233847;border-radius:4px">')
        for i, (height, biome, snow, wet) in enumerate(panel):
            y = (top - height) / (top - base) * 48
            hue = BIOMES[biome][1] if biome < len(BIOMES) else "#777"
            lines.append(f'<rect x="{i}" y="{y:.2f}" width="1.04" height="{48-y:.2f}" fill="{hue}"/>')
            if snow:
                lines.append(f'<path d="M{i} {y:.2f}h1" stroke="#fff" stroke-width=".42"/>')
            if wet > height:
                water = (top - wet) / (top - base) * 48
                lines.append(f'<rect x="{i}" y="{water:.2f}" width="1.04" height="{y-water:.2f}" fill="#61aaba"/>')
        x = index + 1
        lines.append(f'<path d="M{x} 0v48" stroke="#f8eaaa" stroke-opacity=".65" '
                     'stroke-width=".32" stroke-dasharray="1.6 1.4"/></svg></figure>')
    return "".join(lines) + "</div>"


def make_html(output, reference, baseline, current, fixture_result):
    parts = ["""<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>OCTOPUS · 地形对照</title>
<style>
:root{color-scheme:dark;font-family:system-ui,sans-serif;background:#121c25;color:#f1e9d9}
body{max-width:1180px;margin:48px auto;padding:0 20px} h1,h2{font-family:serif}
p,figcaption{color:#c0cdd2;line-height:1.65} section{padding:20px 0;border-top:1px solid #42515c}
.maps{display:grid;grid-template-columns:repeat(2,1fr);gap:20px}
figure{margin:0} img{display:block;width:100%;margin-top:7px;border-radius:4px}
table{border-collapse:collapse;text-align:left;margin:12px 0}
th,td{padding:.35em .9em;border-bottom:1px solid #334350} .key{display:flex;flex-wrap:wrap;gap:.4em 1em}
.key span:before{content:'';display:inline-block;background:var(--color);width:1em;height:.7em;margin-right:.35em}
@media(max-width:640px){ .maps{grid-template-columns:1fr} body{margin-top:26px} }
</style><h1>OCTOPUS · 地形对照</h1>""",
        f"<p>基线 <code>{escape(reference[:12])}</code> · 当前工作树。"
        "图上方为北。地形取实际方块去掉植被，蓝绿色为高位水；群系取用于生成的地表列。"
        "草色越亮代表4×4格中短草越多，水床用自制色标（浅色海床、亮色内河）。"
        "白模按水文处理前4,194,304列逐一比对。相邻寒热只统计同海拔带旱地，排除高山积雪。"
        "建筑空地按固定8格网格抽查无遮挡且地差≤1的5×5地块。</p>",
        '<p class="key">' + "".join(f'<span style="--color:{color}">{name}</span>'
                                    for name, color in BIOMES) + "</p>",
        '<p class="key">床质 ' + "".join(f'<span style="--color:{color}">{name}</span>'
                                          for name, color in BEDS[1:]) + "</p>"
    ]
    nav = " · ".join(f'<a href="#seed-{row["seed"]}">{row["seed"]}</a>' for row in baseline)
    parts.append(f"<p>种子：{nav}</p>")
    if fixture_result:
        parts.append(f"<p>旧版测试存档（含玩家编辑和状态）：新版读取后指纹一致 <code>{escape(fixture_result)}</code>。</p>")
    rows = (
        ("生成耗时（含采样探针，毫秒）", lambda m: f"{m['generation_ms']:.1f}"),
        ("海面以上玄武岩柱顶 / 覆雪冰坡列", lambda m: f'{m["basalt_caps"]:,} / {m["ice_spires"]:,}'),
        ("紫水晶块 / 悬空地被", lambda m: f'{m["crystals"]:,} / {m["unsupported"]:,}'),
        ("旱地占比", lambda m: percentage(m["land"], m["columns"])),
        ("最大连续旱地 / 旱地", lambda m: percentage(m["largest_land"], m["land"])),
        ("近乎平坦 / 旱地", lambda m: percentage(m["flat_land"], m["land"])),
        ("旱地90分位 / 地形最高", lambda m: f'{m["p90_land_y"]} / {m["ground_peak"]}'),
        ("高位地表水格", lambda m: f'{m["elevated_wet"]:,}'),
        ("沿水面四邻下行到外海 / 高位水", lambda m: percentage(m["elevated_wet_to_boundary"], m["elevated_wet"])),
        ("相邻水面落差大于1格的边", lambda m: f'{m["steep_wet_links"]:,}'),
        ("近海拔寒热直连 / 可比旱地边", lambda m: fine_percentage(m["hard_climate_edges"], m["comparable_edges"])),
        ("近海拔雪面 / 裸砂相邻边", lambda m: f'{m["snow_sand_edges"]:,}'),
        ("各海拔雪面 / 热带或荒漠相邻边", lambda m: f'{m["all_snow_hot_edges"]:,}'),
        ("短草 / 合适旱地", lambda m: percentage(m["short_grass"], m["soil_sites"])),
        ("青野、林海、沼泽短草覆盖", lambda m: " / ".join(
            percentage(a[1], a[0]) for a in (m["cover_by_biome"][i] for i in (4, 5, 11)))
            if "cover_by_biome" in m else "—"),
        ("草、蕨、花错误出现在水列 / 岩石上", lambda m: f'{m["herbs_in_wet"]:,} / {m["herbs_on_rock"]:,}'),
        ("无遮挡的平坦5×5块 / 抽样平坦地", lambda m: f'{m["empty_flat_sites"]:,} / {m["flat_sites"]:,}'),
        ("高位水床构成", bed_contents),
        ("浅海细沉积 / 深海细沉积", lambda m: " / ".join(
            percentage(v[3] + v[5], sum(v)) for v in (m["marine_shallows"], m["marine_deep"]))),
        ("高位砂/砾边同床占比", lambda m: percentage(m["same_sand_gravel"], m["paired_sand_gravel"])),
        ("海床同类相邻比例（4格栅格）", lambda m: percentage(m["marine_same_bed"], m["marine_bed_edges"])),
        ("海床砂/砾边同床占比（4格栅格）", lambda m: percentage(m["marine_same_sand_gravel"], m["marine_sand_gravel_edges"])),
        ("群系种数（抽样）", lambda m: str(m["biome_count"])),
        ("出生点安全 / 可一步到达的旱地邻格", lambda m: f'{m["safe_spawn"]} / {m["dry_spawn_exits"]}'),
        ("体素指纹", lambda m: m["fingerprint"]),
    )
    for pre, post in zip(baseline, current or [None] * len(baseline)):
        seed = pre["seed"]
        parts.append(f'<section id="seed-{seed}"><h2>种子 {seed}</h2>')
        if post and (h := post.get("heightfield")):
            parts.append(f'<p>原始白模完全一致 {h["same_raw"]:,}/{h["total"]:,} 列'
                         f'（{fine_percentage(h["same_raw"], h["total"])}）；'
                         f'整数高程一致 {h["same_columns"]:,} 列，陆海归类改动 {h["land_sea_changes"]:,} 列，'
                         f'原始高度最大差值 {h["max_delta"]:.3f} 格。</p>')
        parts.append("<table><tr><th>指标</th><th>基线</th><th>新版</th></tr>")
        for label, value in rows:
            parts.append(f"<tr><th>{label}</th><td>{value(pre)}</td><td>{value(post) if post else '—'}</td></tr>")
        parts.append("</table>")
        if post and pre["all_snow_hot_edges"]:
            parts.append(snow_transect(output, pre))
        parts.append('<div class="maps">')
        for layer, label in (("relief", "地形"), ("biomes", "群系"), ("grass", "短草"), ("beds", "水床")):
            for stage, when in (("before", "基线"), ("after", "新版")):
                if stage == "before" or post:
                    name = f"{label} · {when}"
                    parts.append(f'<figure><figcaption>{name}</figcaption><img loading="lazy" '
                                 f'width="512" height="512" src="{stage}/{seed}-{layer}.png" alt="{name}"></figure>')
        parts.append("</div></section>")
    document = "\n".join(parts)
    (output / "index.html").write_text(document, encoding="utf-8")
    portable = document
    for stage in ("before", "after"):
        for path in sorted((output / stage).glob("*.png")):
            uri = b64encode(path.read_bytes()).decode("ascii")
            portable = portable.replace(f'src="{stage}/{path.name}"',
                                        f'src="data:image/png;base64,{uri}"')
    (output / "portable.html").write_text(portable, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", required=True, help="Git rev to use for the baseline")
    parser.add_argument("--reference-only", action="store_true", help="Capture just the baseline")
    parser.add_argument("--seeds", nargs="+", type=int, default=[100, 42, 2026, 777, 12345])
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or any(not 0 <= seed < 2**64 for seed in args.seeds):
        parser.error("Seeds must be unique unsigned 64-bit integers")
    reference = git("rev-parse", "--verify", "--end-of-options", f"{args.reference}^{{commit}}").decode().strip()
    base = QA
    if base.resolve() != base:
        raise ValueError("Refusing a redirected target/artifacts/qa output directory")
    base.mkdir(parents=True, exist_ok=True)
    output = Path(tempfile.mkdtemp(prefix="terrain-", dir=base))
    before, after = output / "before", output / "after"
    before.mkdir()
    after.mkdir()
    reference_exe = build(output / "reference-src", reference)
    fixture = output / "reference-test.octo"
    baseline = list(run(reference_exe, before, args.seeds, fixture))
    post, fixture_result = [], None
    if not args.reference_only:
        current_exe = build(output / "working-src", None)
        post = list(run(current_exe, after, args.seeds))
        attach_height_comparison(before, after, post)
        check = subprocess.check_output([str(current_exe), "read-save", str(fixture)],
                                        cwd=current_exe.parent, encoding="utf-8").split()
        expected = [baseline[0]["fixture_hash"], str(args.seeds[0])]
        if check != expected:
            raise RuntimeError(f"Reference fixture mismatch: expected {expected}, found {check}")
        fixture_result = check[0]
    make_html(output, reference, baseline, post, fixture_result)
    (output / "metrics.json").write_text(json.dumps({
        "reference": reference, "before": baseline, "after": post,
        "reference_save_fingerprint": fixture_result,
    }, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(output / "index.html", flush=True)


if __name__ == "__main__":
    main()
