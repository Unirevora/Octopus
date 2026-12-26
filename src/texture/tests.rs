use super::procedural::{CACTUS_SPINE, CACTUS_SPINE_BASE, CACTUS_SPINE_BRIGHT, ICE_CRACK};
use super::*;

const SIDE_Z: FaceInfo = FaceInfo {
    axis: 2,
    neg: false,
};
const SIDE_X: FaceInfo = FaceInfo { axis: 0, neg: true };
const TOP: FaceInfo = FaceInfo {
    axis: 1,
    neg: false,
};
const BOTTOM: FaceInfo = FaceInfo { axis: 1, neg: true };

fn luma(c: Vec3) -> f32 {
    (c.x + c.y + c.z) / 3.0
}

fn mean_color(colors: &[Vec3]) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for &c in colors {
        sum += c;
    }
    sum / colors.len() as f32
}

fn grid_texels(block: BlockId, face: FaceInfo, bx: i32, by: i32, bz: i32) -> Vec<Texel> {
    let mut out = Vec::with_capacity(256);
    for ty in 0..16 {
        for tx in 0..16 {
            let u = (tx as f32 + 0.5) / 16.0;
            let v = if face.axis == 1 {
                (ty as f32 + 0.5) / 16.0
            } else {
                1.0 - (ty as f32 + 0.5) / 16.0
            };
            out.push(sample(block, face, u, v, bx, by, bz));
        }
    }
    out
}

fn grid_colors(block: BlockId, face: FaceInfo, bx: i32, by: i32, bz: i32) -> Vec<Vec3> {
    grid_texels(block, face, bx, by, bz)
        .into_iter()
        .map(|t| t.color)
        .collect()
}

fn unique_colors(colors: &[Vec3]) -> usize {
    let mut keys: Vec<(u16, u16, u16)> = Vec::new();
    for &c in colors {
        let key = (
            (c.x * 255.0).round() as u16,
            (c.y * 255.0).round() as u16,
            (c.z * 255.0).round() as u16,
        );
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys.len()
}

fn assert_finite_in_range(c: Vec3) {
    assert!(c.x.is_finite() && (0.0..=1.0).contains(&c.x));
    assert!(c.y.is_finite() && (0.0..=1.0).contains(&c.y));
    assert!(c.z.is_finite() && (0.0..=1.0).contains(&c.z));
}

fn assert_grayscale(c: Vec3) {
    assert!((c.x - c.y).abs() < 1e-5, "not grayscale: {c:?}");
    assert!((c.y - c.z).abs() < 1e-5, "not grayscale: {c:?}");
}

fn is_moss_pixel(c: Vec3) -> bool {
    c.y > c.x + 0.035 && c.y > c.z + 0.035
}

#[test]
fn filtering_keeps_near_texels_and_converges_to_coverage_at_distance() {
    for block in 1..COUNT {
        let raw = sample(block, SIDE_Z, 0.23, 0.48, 3, 5, 7);
        let near = filtered(block, SIDE_Z, (0.23, 0.48), (3, 5, 7), 0.9);
        assert_eq!(raw.color, near.color);
        assert_eq!(raw.alpha, near.alpha);
        let far = filtered(block, SIDE_Z, (0.1, 0.1), (3, 5, 7), 15.0);
        let far_other = filtered(block, SIDE_Z, (0.9, 0.9), (4, 5, 8), 20.0);
        assert_finite_in_range(far.color);
        assert_finite_in_range(far_other.color);
        if matches!(block, LEAVES | BIRCH_LEAVES | PINE_LEAVES) {
            assert!(far.alpha > 0.0 && far.alpha < 1.0);
        }
        for f in [1.1, 2.5, 4.0, 9.9] {
            let t = filtered(block, SIDE_Z, (0.0, 1.0), (3, 5, 7), f);
            assert_finite_in_range(t.color);
            assert!((0.0..=1.0).contains(&t.alpha));
        }
    }
}

#[test]
fn sample_is_deterministic_and_seed_bound() {
    for block in 1..COUNT {
        let a = sample(block, SIDE_Z, 0.37, 0.61, 4, -7, 9);
        let b = sample(block, SIDE_Z, 0.37, 0.61, 4, -7, 9);
        assert_eq!(a.color, b.color);
        assert_eq!(a.alpha.to_bits(), b.alpha.to_bits());
    }
    let cobble_a = grid_colors(COBBLE, SIDE_Z, 0, 0, 0);
    let cobble_b = grid_colors(COBBLE, SIDE_Z, 1, 0, 0);
    assert_ne!(cobble_a, cobble_b);
    let side = sample(LOG, SIDE_Z, 0.31, 0.72, 2, 3, 4);
    let top = sample(LOG, TOP, 0.31, 0.72, 2, 3, 4);
    assert_ne!(side.color, top.color);
    let grass_side = sample(GRASS, SIDE_Z, 0.31, 0.9, 2, 3, 4);
    let grass_top = sample(GRASS, TOP, 0.31, 0.72, 2, 3, 4);
    assert_ne!(grass_side.color, grass_top.color);
}

#[test]
fn boundaries_and_invalid_inputs_are_safe() {
    for block in [
        AIR,
        GRASS,
        COBBLE,
        LEAVES,
        GLASS,
        ICE,
        CACTUS,
        LAST_BLOCK_ID,
        EMPTY_SLOT,
    ] {
        for face in [SIDE_Z, SIDE_X, TOP, BOTTOM, FaceInfo { axis: 9, neg: true }] {
            for (u, v) in [
                (0.0, 0.0),
                (1.0, 1.0),
                (-3.0, 4.0),
                (f32::NAN, 0.5),
                (0.5, f32::INFINITY),
                (f32::NEG_INFINITY, f32::NAN),
            ] {
                let texel = sample(block, face, u, v, -2, 7, 11);
                assert_finite_in_range(texel.color);
                assert!(texel.alpha.is_finite() && (0.0..=1.0).contains(&texel.alpha));
            }
        }
    }

    let edge_a = sample(STONE, SIDE_Z, 1.0, 1.0, 0, 0, 0);
    let edge_b = sample(STONE, SIDE_Z, 0.9999, 0.9999, 0, 0, 0);
    assert_eq!(edge_a.color, edge_b.color);
    let low_a = sample(STONE, SIDE_Z, 0.0, 0.0, 0, 0, 0);
    let low_b = sample(STONE, SIDE_Z, -1.0, -1.0, 0, 0, 0);
    assert_eq!(low_a.color, low_b.color);
    let top_a = sample(LOG, TOP, 1.0, 1.0, 0, 0, 0);
    let top_b = sample(LOG, TOP, 0.9999, 0.9999, 0, 0, 0);
    assert_eq!(top_a.color, top_b.color);

    assert_eq!(sample(AIR, SIDE_Z, 0.5, 0.5, 0, 0, 0).alpha, 0.0);
    let unknown = sample(EMPTY_SLOT, SIDE_Z, 0.5, 0.5, 0, 0, 0);
    assert_eq!(unknown.color, Vec3::new(1.0, 0.0, 1.0));
    assert_eq!(unknown.alpha, 1.0);
}

#[test]
fn grass_has_fresh_top_and_ragged_fringe() {
    let mut all_heights = Vec::new();
    for &(bx, by, bz) in &[(0, 0, 0), (5, -3, 8), (-9, 2, 1)] {
        let top = grid_colors(GRASS, TOP, bx, by, bz);
        for &c in &top {
            assert!(c.y > c.x + 0.12);
            assert!(c.y > c.z + 0.20);
        }
        let mean = mean_color(&top);
        assert!(mean.y > 0.58, "grass top is not bright enough: {mean:?}");
        assert!(mean.y > mean.x + 0.18);
        assert!(mean.y > mean.z + 0.30);
        assert!(unique_colors(&top) >= 4);

        for tx in 0..16 {
            let u = (tx as f32 + 0.5) / 16.0;
            let first = sample(GRASS, SIDE_Z, u, 1.0, bx, by, bz).color;
            assert!(first.y > first.x + 0.05 && first.y > first.z + 0.05);

            let mut height = 0usize;
            for ty in 0..16 {
                let v = 1.0 - (ty as f32 + 0.5) / 16.0;
                let c = sample(GRASS, SIDE_Z, u, v, bx, by, bz).color;
                if c.y > c.x + 0.03 && c.y > c.z + 0.03 {
                    assert_eq!(ty, height);
                    height += 1;
                } else {
                    break;
                }
            }
            assert!((3..=5).contains(&height), "fringe height {height}");
            all_heights.push(height);
        }

        let bottom = grid_colors(GRASS, BOTTOM, bx, by, bz);
        let dirt = grid_colors(DIRT, BOTTOM, bx, by, bz);
        assert_eq!(bottom, dirt);
    }
    assert!(all_heights.contains(&3));
    assert!(all_heights.contains(&4));
    assert!(all_heights.contains(&5));

    for ty in 5..16usize {
        let v = 1.0 - (ty as f32 + 0.5) / 16.0;
        for tx in 0..16 {
            let u = (tx as f32 + 0.5) / 16.0;
            let g = sample(GRASS, SIDE_Z, u, v, 2, 3, 4);
            let d = sample(DIRT, SIDE_Z, u, v, 2, 3, 4);
            assert_eq!(g.color, d.color);
        }
    }
}

#[test]
fn dirt_sand_and_snow_are_clean_and_warm_cool_correct() {
    let dirt = grid_colors(DIRT, SIDE_Z, 0, 0, 0);
    let dm = mean_color(&dirt);
    assert!(dm.x > dm.y && dm.y > dm.z);
    assert!(dm.x - dm.z > 0.18);
    assert!((0.32..=0.46).contains(&luma(dm)));
    assert!((4..=20).contains(&unique_colors(&dirt)));

    let sand = grid_colors(SAND, SIDE_Z, 0, 0, 0);
    let sm = mean_color(&sand);
    assert!(sm.x > sm.y && sm.y > sm.z);
    assert!(luma(sm) > 0.72);
    assert!(sm.x - sm.z > 0.18 && sm.x - sm.z < 0.36);
    assert!((4..=10).contains(&unique_colors(&sand)));

    let snow = grid_colors(SNOW, SIDE_Z, 0, 0, 0);
    let nm = mean_color(&snow);
    assert!(luma(nm) > 0.88);
    assert!((4..=10).contains(&unique_colors(&snow)));
    for &c in &snow {
        assert!(luma(c) > 0.78);
        assert!(c.z + 1e-4 >= c.x);
        assert_finite_in_range(c);
    }
}

#[test]
fn stone_is_neutral_gray_with_subtle_clouds_and_veins() {
    let stone = grid_colors(STONE, SIDE_Z, 0, 0, 0);
    for &c in &stone {
        assert_grayscale(c);
    }
    let mean = mean_color(&stone);
    assert!((0.45..=0.56).contains(&luma(mean)));
    let dark = stone.iter().filter(|c| luma(**c) < 0.46).count();
    assert!((4..=60).contains(&dark), "short veins count {dark}");
    assert!((4..=6).contains(&unique_colors(&stone)));
}

#[test]
fn cobble_has_chunky_seams_highlights_and_shadows() {
    let cobble = grid_colors(COBBLE, SIDE_Z, 0, 0, 0);
    for &c in &cobble {
        assert_grayscale(c);
    }
    let mean = mean_color(&cobble);
    assert!((0.38..=0.48).contains(&luma(mean)), "cobble mean {mean:?}");
    let seams = cobble.iter().filter(|c| luma(**c) < 0.37).count();
    let shadows = cobble.iter().filter(|c| luma(**c) < 0.45).count();
    let highlights = cobble.iter().filter(|c| luma(**c) > 0.54).count();
    let peak = cobble.iter().map(|c| luma(*c)).fold(0.0f32, f32::max);
    assert!((40..=100).contains(&seams), "seam count {seams}");
    assert!(shadows >= 120, "shadow count {shadows}");
    assert!(highlights >= 25, "highlight count {highlights}");
    assert!(peak > 0.60, "highlight peak {peak}");
    assert!((6..=12).contains(&unique_colors(&cobble)));
}

#[test]
fn mossy_cobble_has_soft_patches_but_keeps_its_seams() {
    let mut total = 0usize;
    let mut moss_total = 0usize;
    for bx in -1..2 {
        for by in -1..2 {
            for bz in -1..2 {
                for face in [SIDE_Z, TOP] {
                    let grid = grid_colors(MOSSY_COBBLE, face, bx, by, bz);
                    let moss = grid.iter().filter(|c| is_moss_pixel(**c)).count();
                    let frac = moss as f32 / 256.0;
                    assert!((0.35..=0.45).contains(&frac), "moss coverage {frac}");
                    moss_total += moss;
                    total += 256;
                }
            }
        }
    }
    let aggregate = moss_total as f32 / total as f32;
    assert!((0.35..=0.45).contains(&aggregate));

    let preview = grid_colors(MOSSY_COBBLE, SIDE_Z, 0, 0, 0);
    let moss = preview.iter().filter(|c| is_moss_pixel(**c)).count();
    assert!((0.35..=0.45).contains(&(moss as f32 / 256.0)));
    let dark_seams = preview
        .iter()
        .filter(|c| !is_moss_pixel(**c) && luma(**c) < 0.38)
        .count();
    assert!(dark_seams >= 18, "visible seams under moss: {dark_seams}");
}

#[test]
fn planks_have_horizontal_boards_and_staggered_joints() {
    let planks = grid_colors(PLANKS, SIDE_Z, 0, 0, 0);
    let mut joints = Vec::new();
    for band in 0..4 {
        let row = band * 4;
        let cols: Vec<usize> = (0..16)
            .filter(|&tx| luma(planks[row * 16 + tx]) < 0.375)
            .collect();
        assert_eq!(cols.len(), 1, "band {band} joints {cols:?}");
        joints.push(cols[0]);
        let seam_row_luma: f32 = (0..16)
            .map(|tx| luma(planks[(row + 3) * 16 + tx]))
            .sum::<f32>()
            / 16.0;
        let wood_row_luma: f32 = (0..16)
            .map(|tx| luma(planks[(row + 1) * 16 + tx]))
            .sum::<f32>()
            / 16.0;
        assert!(seam_row_luma < 0.36);
        assert!(wood_row_luma > 0.40);
        assert!(wood_row_luma > seam_row_luma + 0.08);
        let mut row_colors = Vec::new();
        for tx in 0..16 {
            row_colors.push(planks[(row + 1) * 16 + tx]);
        }
        assert!(unique_colors(&row_colors) >= 2);
    }
    joints.sort_unstable();
    joints.dedup();
    assert_eq!(joints.len(), 4);
    assert!((5..=12).contains(&unique_colors(&planks)));
}

#[test]
fn brick_has_running_bond_mortar_and_bevel() {
    let brick = grid_colors(BRICK, SIDE_Z, 0, 0, 0);
    let mut mortar = 0usize;
    let mut red = 0usize;
    for &c in &brick {
        if c.x - c.y > 0.15 {
            red += 1;
        } else if c.x > 0.50 && c.x - c.y < 0.12 {
            mortar += 1;
        } else {
            panic!("unclassified brick color: {c:?}");
        }
    }
    assert_eq!(mortar + red, 256);
    assert!((80..=110).contains(&mortar));
    assert!((140..=176).contains(&red));

    let brick_px = |tx: usize, ty: usize| brick[ty * 16 + tx];
    assert!(brick_px(0, 1).x - brick_px(0, 1).y < 0.12);
    assert!(brick_px(8, 1).x - brick_px(8, 1).y < 0.12);
    assert!(brick_px(5, 3).x - brick_px(5, 3).y < 0.12);
    assert!(brick_px(3, 1).x - brick_px(3, 1).y > 0.15);
    assert!(brick_px(4, 1).x - brick_px(4, 1).y > 0.15);
    assert!(brick_px(4, 5).x - brick_px(4, 5).y < 0.12);
    assert!(brick_px(8, 5).x - brick_px(8, 5).y > 0.15);

    let top_row: f32 = (2..=6).map(|tx| luma(brick_px(tx, 0))).sum::<f32>() / 5.0;
    let bottom_row: f32 = (2..=6).map(|tx| luma(brick_px(tx, 2))).sum::<f32>() / 5.0;
    assert!(top_row > bottom_row + 0.03);
    assert!((6..=14).contains(&unique_colors(&brick)));
}

#[test]
fn stone_bricks_have_two_staggered_courses_and_bevels() {
    let bricks = grid_colors(STONE_BRICKS, SIDE_Z, 0, 0, 0);
    let px = |tx: usize, ty: usize| bricks[ty * 16 + tx];
    for &c in &bricks {
        let spread = (c.x - c.y).abs().max((c.y - c.z).abs());
        assert!(spread < 0.035, "stone brick should be near-neutral: {c:?}");
    }
    assert!((0.40..=0.50).contains(&luma(mean_color(&bricks))));
    assert!(luma(px(8, 4)) < 0.40);
    assert!(luma(px(6, 4)) > 0.43);
    assert!(luma(px(4, 4)) > 0.43);
    assert!(luma(px(4, 12)) < 0.40);
    assert!(luma(px(8, 4)) < luma(px(6, 4)) - 0.04);

    let top_row: f32 = (2..=6).map(|tx| luma(px(tx, 1))).sum::<f32>() / 5.0;
    let bottom_row: f32 = (2..=6).map(|tx| luma(px(tx, 7))).sum::<f32>() / 5.0;
    assert!(top_row > bottom_row + 0.035);
    let left_col: f32 = (1..=7).map(|ty| luma(px(1, ty))).sum::<f32>() / 7.0;
    let right_col: f32 = (1..=7).map(|ty| luma(px(7, ty))).sum::<f32>() / 7.0;
    assert!(left_col > right_col + 0.02);
    assert!((5..=14).contains(&unique_colors(&bricks)));
}

#[test]
fn log_has_square_rings_bark_frame_and_vertical_stripes() {
    for face in [TOP, BOTTOM] {
        let cross = grid_colors(LOG, face, 0, 0, 0);
        let px = |tx: usize, ty: usize| cross[ty * 16 + tx];
        let center = px(8, 8);
        let corner = px(0, 0);
        assert!(center.x > center.y && center.y > center.z);
        assert!(center.x > 0.65);
        assert!(corner.x > corner.y && corner.y > corner.z);
        assert!(luma(center) > luma(corner) + 0.15);
        assert!(luma(corner) < 0.36);

        let mut scan = Vec::new();
        for tx in 2..=8 {
            scan.push(px(tx, 8));
        }
        assert!(unique_colors(&scan) >= 3);
        let scan_lumas: Vec<f32> = scan.iter().map(|c| luma(*c)).collect();
        let max_ring = scan_lumas.iter().fold(0.0f32, |a, &b| a.max(b));
        let min_ring = scan_lumas.iter().fold(1.0f32, |a, &b| a.min(b));
        assert!(max_ring > 0.58);
        assert!(min_ring < 0.47);
        assert!((5..=12).contains(&unique_colors(&cross)));
    }

    let side = grid_colors(LOG, SIDE_Z, 0, 0, 0);
    assert!((0.22..=0.36).contains(&luma(mean_color(&side))));
    for &c in &side {
        assert!(c.x > c.y && c.y > c.z);
    }
    let mut col_means = Vec::new();
    for tx in 0..16 {
        let sum: f32 = (0..16).map(|ty| luma(side[ty * 16 + tx])).sum();
        col_means.push(sum / 16.0);
    }
    let hi = col_means.iter().fold(0.0f32, |a, &b| a.max(b));
    let lo = col_means.iter().fold(1.0f32, |a, &b| a.min(b));
    assert!(hi - lo > 0.05);
    assert!((4..=8).contains(&unique_colors(&side)));
}

#[test]
fn leaves_have_clustered_translucent_holes_and_distinct_palettes() {
    let mut visible_means = Vec::new();
    for block in [LEAVES, PINE_LEAVES] {
        let mut visible = Vec::new();
        for face in [SIDE_Z, SIDE_X] {
            for &(bx, by, bz) in &[(0, 0, 0), (3, -5, 2), (-8, 4, 11), (17, 1, -6)] {
                let grid = grid_texels(block, face, bx, by, bz);
                let mut holes = 0usize;
                let mut hole_mask = [[false; 16]; 16];
                for ty in 0..16 {
                    for tx in 0..16 {
                        let t = grid[ty * 16 + tx];
                        assert!(t.alpha == 0.0 || t.alpha == 1.0);
                        assert_finite_in_range(t.color);
                        if t.alpha == 0.0 {
                            holes += 1;
                            hole_mask[ty][tx] = true;
                            assert!(t.color.y >= t.color.x && t.color.y >= t.color.z);
                        } else {
                            assert!(t.color.y > t.color.x + 0.04);
                            assert!(t.color.y > t.color.z + 0.04);
                            if bx == 0 && by == 0 && bz == 0 && face == SIDE_Z {
                                visible.push(t.color);
                            }
                        }
                    }
                }
                assert!((31..=46).contains(&holes), "hole count {holes}");

                let mut neighborless = 0usize;
                for ty in 0..16 {
                    for tx in 0..16 {
                        if !hole_mask[ty][tx] {
                            continue;
                        }
                        let mut has_neighbor = false;
                        for oy in -1i32..=1 {
                            for ox in -1i32..=1 {
                                if ox == 0 && oy == 0 {
                                    continue;
                                }
                                let nx = tx as i32 + ox;
                                let ny = ty as i32 + oy;
                                if (0..16).contains(&nx)
                                    && (0..16).contains(&ny)
                                    && hole_mask[ny as usize][nx as usize]
                                {
                                    has_neighbor = true;
                                }
                            }
                        }
                        if !has_neighbor {
                            neighborless += 1;
                        }
                    }
                }
                assert_eq!(neighborless, 0);

                let mut seen = [[false; 16]; 16];
                let mut components = 0usize;
                for sy in 0..16 {
                    for sx in 0..16 {
                        if !hole_mask[sy][sx] || seen[sy][sx] {
                            continue;
                        }
                        components += 1;
                        let mut stack = vec![(sx, sy)];
                        seen[sy][sx] = true;
                        while let Some((x, y)) = stack.pop() {
                            for (ox, oy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                                let nx = x as i32 + ox;
                                let ny = y as i32 + oy;
                                if (0..16).contains(&nx) && (0..16).contains(&ny) {
                                    let (nx, ny) = (nx as usize, ny as usize);
                                    if hole_mask[ny][nx] && !seen[ny][nx] {
                                        seen[ny][nx] = true;
                                        stack.push((nx, ny));
                                    }
                                }
                            }
                        }
                    }
                }
                assert!((1..=4).contains(&components), "components {components}");
            }
        }
        visible_means.push(mean_color(&visible));
    }
    let broad = visible_means[0];
    let pine = visible_means[1];
    assert!(
        broad.y > pine.y + 0.05,
        "broadleaf should be brighter green"
    );
    assert!(pine.z > broad.z + 0.07, "pine should be cooler and deeper");
}

#[test]
fn new_trees_and_plants_have_distinct_cutout_materials() {
    for block in [JUNGLE_LOG, ACACIA_LOG, DARK_OAK_LOG] {
        let side = grid_colors(block, SIDE_Z, 0, 0, 0);
        let top = grid_colors(block, TOP, 0, 0, 0);
        assert_ne!(side, top, "log {block} should separate bark and rings");
        assert!(side.iter().all(|c| c.x >= c.z && c.y >= c.z));
    }
    let mut leaf_means = Vec::new();
    for block in [JUNGLE_LEAVES, ACACIA_LEAVES, DARK_OAK_LEAVES] {
        let grid = grid_texels(block, SIDE_Z, 0, 0, 0);
        let holes = grid.iter().filter(|t| t.alpha == 0.0).count();
        assert!(holes > 4 && holes < 252, "leaf {block} holes {holes}");
        let visible: Vec<Vec3> = grid
            .iter()
            .filter(|t| t.alpha > 0.5)
            .map(|t| t.color)
            .collect();
        leaf_means.push(mean_color(&visible));
    }
    for mean in &leaf_means {
        assert!(mean.y > mean.x && mean.y > mean.z);
    }
    assert_ne!(leaf_means[0], leaf_means[1]);
    assert_ne!(leaf_means[1], leaf_means[2]);

    for block in [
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
        let grid = grid_texels(block, SIDE_Z, 0, 0, 0);
        let holes = grid.iter().filter(|t| t.alpha == 0.0).count();
        assert!(holes > 20 && holes < 252, "plant {block} holes {holes}");
        let visible = grid.iter().filter(|t| t.alpha > 0.5).count();
        assert!(
            visible >= 12,
            "plant {block} has only {visible} visible pixels"
        );
        for texel in grid {
            assert!(texel.alpha == 0.0 || texel.alpha == 1.0);
            assert_finite_in_range(texel.color);
        }
    }
}

#[test]
fn glass_ice_and_water_respect_alpha_contracts() {
    for &(bx, by, bz) in &[(0, 0, 0), (2, 5, -3), (-7, 1, 4)] {
        for face in [SIDE_Z, TOP] {
            let mut body = 0usize;
            let mut frame_or_glint = 0usize;
            for t in grid_texels(GLASS, face, bx, by, bz) {
                if (0.05..=0.10).contains(&t.alpha) {
                    body += 1;
                } else if (0.45..=0.65).contains(&t.alpha) {
                    frame_or_glint += 1;
                } else {
                    panic!("glass alpha out of bands: {}", t.alpha);
                }
            }
            assert!(body >= 180, "glass body count {body}");
            assert!(
                frame_or_glint >= 65,
                "glass frame/glint count {frame_or_glint}"
            );

            for t in grid_texels(ICE, face, bx, by, bz) {
                assert!((0.58..=0.72).contains(&t.alpha));
                assert_finite_in_range(t.color);
            }
            for t in grid_texels(WATER, face, bx, by, bz) {
                assert!((t.alpha - 0.85).abs() < 1e-6);
                assert_finite_in_range(t.color);
            }
        }
    }

    let center = sample(GLASS, SIDE_Z, 8.5 / 16.0, 1.0 - 8.5 / 16.0, 0, 0, 0);
    assert!((0.05..=0.10).contains(&center.alpha));
    let border = sample(GLASS, SIDE_Z, 0.5 / 16.0, 1.0 - 8.5 / 16.0, 0, 0, 0);
    assert!((0.53..=0.58).contains(&border.alpha));
    let glint = sample(GLASS, SIDE_Z, 8.5 / 16.0, 1.0 - 6.5 / 16.0, 0, 0, 0);
    assert!((0.50..=0.65).contains(&glint.alpha));

    let ice = grid_texels(ICE, SIDE_Z, 0, 0, 0);
    let mut outer_sum = 0.0;
    let mut outer_count = 0.0;
    for i in 0..16 {
        for (tx, ty) in [(i, 0usize), (i, 15), (0, i), (15, i)] {
            outer_sum += luma(ice[ty * 16 + tx].color);
            outer_count += 1.0;
        }
    }
    let mut inner_sum = 0.0;
    let mut inner_count = 0.0;
    for ty in 2..14 {
        for tx in 2..14 {
            inner_sum += luma(ice[ty * 16 + tx].color);
            inner_count += 1.0;
        }
    }
    assert!(outer_sum / outer_count + 0.08 < inner_sum / inner_count);
    let cracks = ice.iter().filter(|t| t.color == ICE_CRACK).count();
    assert!(cracks >= 5, "ice crack pixels {cracks}");
}

#[test]
fn colored_wools_and_stained_glass_cover_all_dye_colors() {
    let wools = [
        WHITE_WOOL,
        ORANGE_WOOL,
        MAGENTA_WOOL,
        LIGHT_BLUE_WOOL,
        YELLOW_WOOL,
        LIME_WOOL,
        PINK_WOOL,
        GRAY_WOOL,
        LIGHT_GRAY_WOOL,
        CYAN_WOOL,
        PURPLE_WOOL,
        BLUE_WOOL,
        BROWN_WOOL,
        GREEN_WOOL,
        RED_WOOL,
        BLACK_WOOL,
    ];
    let glass = [
        WHITE_STAINED_GLASS,
        ORANGE_STAINED_GLASS,
        MAGENTA_STAINED_GLASS,
        LIGHT_BLUE_STAINED_GLASS,
        YELLOW_STAINED_GLASS,
        LIME_STAINED_GLASS,
        PINK_STAINED_GLASS,
        GRAY_STAINED_GLASS,
        LIGHT_GRAY_STAINED_GLASS,
        CYAN_STAINED_GLASS,
        PURPLE_STAINED_GLASS,
        BLUE_STAINED_GLASS,
        BROWN_STAINED_GLASS,
        GREEN_STAINED_GLASS,
        RED_STAINED_GLASS,
        BLACK_STAINED_GLASS,
    ];
    let mut wool_means = Vec::new();
    for block in wools {
        let texels = grid_texels(block, SIDE_Z, 0, 0, 0);
        assert!(texels.iter().all(|t| t.alpha == 1.0));
        assert!(texels
            .iter()
            .all(|t| { t.color.x.is_finite() && t.color.y.is_finite() && t.color.z.is_finite() }));
        wool_means.push(mean_color(&grid_colors(block, SIDE_Z, 0, 0, 0)));
    }
    for (a, colors_a) in wool_means.iter().enumerate() {
        for colors_b in wool_means.iter().skip(a + 1) {
            let diff = ((colors_a.x - colors_b.x).abs()
                + (colors_a.y - colors_b.y).abs()
                + (colors_a.z - colors_b.z).abs())
                / 3.0;
            assert!(diff > 0.015, "wool colors are too similar: {diff}");
        }
    }

    let mut glass_means = Vec::new();
    for block in glass {
        let texels = grid_texels(block, SIDE_Z, 0, 0, 0);
        let body = texels
            .iter()
            .filter(|t| (0.22..=0.34).contains(&t.alpha))
            .count();
        let frame_or_glint = texels
            .iter()
            .filter(|t| (0.54..=0.77).contains(&t.alpha))
            .count();
        assert!(body >= 180, "stained glass {block} body count {body}");
        assert!(
            frame_or_glint >= 65,
            "stained glass {block} frame/glint count {frame_or_glint}"
        );
        assert_eq!(body + frame_or_glint, texels.len());
        glass_means.push(mean_color(&grid_colors(block, SIDE_Z, 0, 0, 0)));
    }
    for (a, colors_a) in glass_means.iter().enumerate() {
        for colors_b in glass_means.iter().skip(a + 1) {
            let diff = ((colors_a.x - colors_b.x).abs()
                + (colors_a.y - colors_b.y).abs()
                + (colors_a.z - colors_b.z).abs())
                / 3.0;
            assert!(diff > 0.015, "stained glass colors are too similar: {diff}");
        }
    }
}

#[test]
fn glowstone_water_and_sea_lantern_are_bright_and_recognizable() {
    let glow = grid_colors(GLOWSTONE, SIDE_Z, 0, 0, 0);
    for &c in &glow {
        assert!(c.x > c.y && c.y > c.z, "glowstone must stay golden: {c:?}");
        assert_finite_in_range(c);
    }
    let glow_mean = mean_color(&glow);
    assert!((0.58..=0.75).contains(&luma(glow_mean)));
    let cores = glow.iter().filter(|c| luma(**c) > 0.85).count();
    let browns = glow.iter().filter(|c| luma(**c) < 0.45).count();
    assert!(cores >= 12, "glowstone bright cores {cores}");
    assert!((8..=90).contains(&browns), "glowstone brown area {browns}");
    assert!((5..=8).contains(&unique_colors(&glow)));

    let water = grid_colors(WATER, SIDE_Z, 0, 0, 0);
    for &c in &water {
        assert!(c.z > c.y && c.y > c.x, "water must stay blue: {c:?}");
    }
    let wm = mean_color(&water);
    assert!((0.42..=0.62).contains(&luma(wm)));
    assert!(wm.z - wm.x > 0.22);
    let avg = average_color(WATER);
    assert!((wm.x - avg.x).abs() + (wm.y - avg.y).abs() + (wm.z - avg.z).abs() < 0.09);
    assert!((5..=8).contains(&unique_colors(&water)));

    let sea = grid_colors(SEA_LANTERN, SIDE_Z, 0, 0, 0);
    let px = |tx: usize, ty: usize| sea[ty * 16 + tx];
    let center = px(8, 8);
    let corner = px(0, 0);
    let sea_mean = mean_color(&sea);
    assert!((0.65..=0.82).contains(&luma(sea_mean)));
    assert!(center.y > 0.88 && center.z > 0.86 && center.x > 0.65);
    assert!(luma(center) > luma(corner) + 0.15);
    assert!(corner.y > corner.x && corner.z > corner.x);
    assert!((7..=14).contains(&unique_colors(&sea)));
}

#[test]
fn obsidian_bedrock_and_cactus_have_distinct_looks() {
    let obsidian = grid_colors(OBSIDIAN, SIDE_Z, 0, 0, 0);
    for &c in &obsidian {
        assert!(c.z > c.x && c.x > c.y, "obsidian should stay purple: {c:?}");
    }
    let om = mean_color(&obsidian);
    assert!((0.08..=0.18).contains(&luma(om)));
    let glints = obsidian.iter().filter(|c| luma(**c) > 0.20).count();
    let max_o = obsidian.iter().map(|c| luma(*c)).fold(0.0f32, f32::max);
    assert!((1..=25).contains(&glints), "obsidian glints {glints}");
    assert!(max_o > 0.24);
    assert!((4..=8).contains(&unique_colors(&obsidian)));

    let bedrock = grid_colors(BEDROCK, SIDE_Z, 0, 0, 0);
    for &c in &bedrock {
        assert_grayscale(c);
    }
    let bm = mean_color(&bedrock);
    assert!((0.17..=0.28).contains(&luma(bm)));
    let dark = bedrock.iter().filter(|c| luma(**c) < 0.18).count();
    let light = bedrock.iter().filter(|c| luma(**c) > 0.32).count();
    let min_b = bedrock.iter().map(|c| luma(*c)).fold(1.0f32, f32::min);
    let max_b = bedrock.iter().map(|c| luma(*c)).fold(0.0f32, f32::max);
    assert!(dark >= 80, "bedrock dark pixels {dark}");
    assert!(light >= 10, "bedrock light pixels {light}");
    assert!(max_b - min_b > 0.24);
    assert!((4..=8).contains(&unique_colors(&bedrock)));

    let side = grid_colors(CACTUS, SIDE_Z, 0, 0, 0);
    let col_mean =
        |col: usize| -> f32 { (0..16).map(|ty| luma(side[ty * 16 + col])).sum::<f32>() / 16.0 };
    assert!(col_mean(2) > col_mean(0) + 0.08);
    assert!((0.32..=0.45).contains(&luma(mean_color(&side))));
    let spines = side
        .iter()
        .filter(|c| **c == CACTUS_SPINE || **c == CACTUS_SPINE_BRIGHT)
        .count();
    let spine_bases = side.iter().filter(|c| **c == CACTUS_SPINE_BASE).count();
    assert!((8..=40).contains(&spines), "cactus spines {spines}");
    assert_eq!(spines, spine_bases);
    assert!((5..=12).contains(&unique_colors(&side)));

    let top = grid_colors(CACTUS, TOP, 0, 0, 0);
    let center = top[8 * 16 + 8];
    assert!(center.y > 0.55 && luma(center) > 0.38);
    let top_spines = top
        .iter()
        .filter(|c| **c == CACTUS_SPINE || **c == CACTUS_SPINE_BRIGHT)
        .count();
    let dark_rim = top.iter().filter(|c| luma(**c) < 0.28).count();
    assert_eq!(top_spines, 8);
    assert!(dark_rim >= 12, "cactus top rim {dark_rim}");
    assert!((5..=12).contains(&unique_colors(&top)));
}

#[test]
fn ui_outputs_are_finite_consistent_and_palette_controlled() {
    let transparent = [
        GLASS,
        LEAVES,
        PINE_LEAVES,
        BIRCH_LEAVES,
        JUNGLE_LEAVES,
        ACACIA_LEAVES,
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
        WATER,
        ICE,
    ];
    for block in 1..COUNT {
        if !transparent.contains(&block)
            && !matches!(shape(block), Shape::Door | Shape::Trapdoor | Shape::Pane)
            && !is_stained_glass(block)
        {
            for t in grid_texels(block, SIDE_Z, 2, -1, 5) {
                assert_eq!(t.alpha, 1.0);
                assert_finite_in_range(t.color);
            }
        }

        let icon = icon_pixels(block);
        for c in icon {
            assert_finite_in_range(c);
        }
        for i in 0..4 {
            for j in (i + 1)..4 {
                assert_ne!(icon[i], icon[j], "block {block} icon repeats a color");
            }
        }

        let avg = average_color(block);
        assert_finite_in_range(avg);

        let preview = preview_tile(block);
        let mut colors = Vec::with_capacity(256);
        for row in preview {
            for c in row {
                assert_finite_in_range(c);
                colors.push(c);
            }
        }
        let count = unique_colors(&colors);
        assert!(
            (4..=18).contains(&count),
            "block {block} has {count} colors; palette should stay controlled"
        );
    }

    assert_eq!(average_color(AIR), Vec3::ZERO);
    assert_eq!(average_color(EMPTY_SLOT), Vec3::new(1.0, 0.0, 1.0));
    assert_eq!(icon_pixels(AIR), [Vec3::ZERO; 4]);
}

#[test]
fn preview_is_built_from_real_samples() {
    for block in 1..COUNT {
        let preview = preview_tile(block);
        for &(tx, ty) in &[(0usize, 0usize), (5, 9), (11, 3), (15, 15)] {
            let u = (tx as f32 + 0.5) / 16.0;
            let v = 1.0 - (ty as f32 + 0.5) / 16.0;
            let direct = sample(block, SIDE_Z, u, v, 0, 0, 0);
            assert_eq!(preview[ty][tx], direct.color);
        }
    }
}

#[test]
fn average_colors_track_preview_means() {
    for block in 1..COUNT {
        let mut sum = Vec3::ZERO;
        let mut count = 0.0;
        for ty in 0..16 {
            for tx in 0..16 {
                let u = (tx as f32 + 0.5) / 16.0;
                let v = 1.0 - (ty as f32 + 0.5) / 16.0;
                let t = sample(block, SIDE_Z, u, v, 0, 0, 0);
                if (block == LEAVES || block == PINE_LEAVES) && t.alpha == 0.0 {
                    continue;
                }
                sum += t.color;
                count += 1.0;
            }
        }
        let mean = sum / count;
        let avg = average_color(block);
        let diff = ((avg.x - mean.x).abs() + (avg.y - mean.y).abs() + (avg.z - mean.z).abs()) / 3.0;
        assert!(diff < 0.035, "block {block}: avg {avg:?} vs mean {mean:?}");
    }
}

fn fnv_mix(hash: &mut u64, value: f32) {
    for byte in value.to_bits().to_le_bytes() {
        *hash ^= byte as u64;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

#[test]
fn all_texture_pixels_match_pinned_fnv_hash() {
    let faces = [
        FaceInfo {
            axis: 0,
            neg: false,
        },
        FaceInfo { axis: 0, neg: true },
        FaceInfo {
            axis: 1,
            neg: false,
        },
        FaceInfo { axis: 1, neg: true },
        FaceInfo {
            axis: 2,
            neg: false,
        },
        FaceInfo { axis: 2, neg: true },
    ];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for block in 0..COUNT {
        if block == EXPANSION_START {
            assert_eq!(hash, 0x7f30_a2a0_c35a_02ef, "legacy pixels");
        }
        if block == SHAPE_START {
            assert_eq!(hash, 0xbd87_6ad4_bc3a_4b11, "first 509 IDs");
        }
        if block == OAK_WOOD {
            assert_eq!(hash, 0xd4cd_56ca_787d_f422, "first 322 IDs");
        }
        if block == COPPER_ORE {
            assert_eq!(hash, 0x24d9_a04a_02cf_7bf5, "first 255 IDs");
        }
        if block == POLISHED_TUFF {
            assert_eq!(hash, 0x1f39_c0fc_d894_9e7b, "first expansion pixels");
        }
        for face in faces {
            for ty in 0..16 {
                for tx in 0..16 {
                    let u = (tx as f32 + 0.5) / 16.0;
                    let v = if face.axis == 1 {
                        (ty as f32 + 0.5) / 16.0
                    } else {
                        1.0 - (ty as f32 + 0.5) / 16.0
                    };
                    let texel = sample(block, face, u, v, 3, 5, 7);
                    fnv_mix(&mut hash, texel.color.x);
                    fnv_mix(&mut hash, texel.color.y);
                    fnv_mix(&mut hash, texel.color.z);
                    fnv_mix(&mut hash, texel.alpha);
                }
            }
        }
        let average = average_color(block);
        fnv_mix(&mut hash, average.x);
        fnv_mix(&mut hash, average.y);
        fnv_mix(&mut hash, average.z);
        for pixel in icon_pixels(block) {
            fnv_mix(&mut hash, pixel.x);
            fnv_mix(&mut hash, pixel.y);
            fnv_mix(&mut hash, pixel.z);
        }
        for row in preview_tile(block) {
            for pixel in row {
                fnv_mix(&mut hash, pixel.x);
                fnv_mix(&mut hash, pixel.y);
                fnv_mix(&mut hash, pixel.z);
            }
        }
    }
    assert_eq!(hash, 0x81e8_51d1_d1eb_26b6, "extended atlas");
}

#[test]
fn expansion_has_textured_building_materials_and_directional_faces() {
    use std::collections::HashSet;
    let mut faces = HashSet::new();
    for block in EXPANSION_START..SHAPE_START {
        let texels = grid_texels(block, SIDE_Z, 0, 0, 0);
        let mut signature = 0xcbf2_9ce4_8422_2325u64;
        for t in &texels {
            assert_eq!(t.alpha, 1.0);
            assert_finite_in_range(t.color);
            assert_ne!(t.color, Vec3::new(1., 0., 1.), "fallback: {block}");
            for channel in [t.color.x, t.color.y, t.color.z] {
                fnv_mix(&mut signature, channel);
            }
        }
        assert!(faces.insert(signature), "duplicate side texture: {block}");
        assert!(unique_colors(&grid_colors(block, SIDE_Z, 0, 0, 0)) >= 3);
    }
    let column = grid_colors(QUARTZ_PILLAR, SIDE_Z, 0, 0, 0);
    let stripe = (0..16)
        .map(|x| (0..16).map(|y| luma(column[y * 16 + x])).sum::<f32>() / 16.)
        .collect::<Vec<_>>();
    let across = (stripe[1] - stripe[2])
        .abs()
        .max((stripe[0] - stripe[1]).abs());
    assert!(across > 0.025, "the pillar has no vertical fluting");
    assert_ne!(column, grid_colors(QUARTZ_PILLAR, TOP, 0, 0, 0));
    assert!(emissive(SHROOMLIGHT) > 0.8 && emissive(OCHRE_FROGLIGHT) > 0.8);
    assert_eq!(emissive(WHITE_CONCRETE), 0.);
}

#[test]
fn turned_panels_keep_handles_opposite_their_world_hinges() {
    for facing in 0..4 {
        let reverse = facing >= 2;
        let hinge = if reverse { 15 } else { 0 };
        let open_hinge = if matches!(facing, 1 | 2) { 15 } else { 0 };
        for right in [0, 16] {
            let shut = with_state(OAK_DOOR, facing | right);
            let open = with_state(shut, facing | right | 4);
            let shut_hinge = if right == 0 { hinge } else { 15 - hinge };
            assert_eq!(panel_uv(shut, SIDE_Z, shut_hinge, 6), (0, 6));
            assert_eq!(panel_uv(open, SIDE_Z, open_hinge, 6), (0, 6));
        }
        assert_eq!(
            panel_uv(with_state(OAK_TRAPDOOR, facing | 4), SIDE_Z, 6, 15).1,
            0
        );
        assert_eq!(
            panel_uv(with_state(OAK_TRAPDOOR, facing | 12), SIDE_Z, 6, 0).1,
            0
        );
    }
}

#[test]
fn all_placed_shape_states_sample_valid_texels_and_preserve_openings() {
    for id in SHAPE_START..COUNT {
        for mask in 0..32 {
            let placed = with_state(id, mask);
            if state(placed) != mask {
                continue;
            }
            for (axis, neg) in [(0, false), (1, true), (2, false)] {
                let face = FaceInfo { axis, neg };
                for distance in [0.5, 3., 13.] {
                    let texel = filtered(placed, face, (0.28, 0.31), (11, 17, 22), distance);
                    assert_finite_in_range(texel.color);
                    assert!((0.0..=1.).contains(&texel.alpha));
                    assert_ne!(
                        texel.color,
                        Vec3::new(1., 0., 1.),
                        "missing texture {id} flags {mask}"
                    );
                }
            }
        }
    }
    for (id, face) in [
        (with_state(OAK_DOOR, 8), SIDE_Z),
        (OAK_TRAPDOOR, TOP),
        (IRON_BARS, SIDE_Z),
    ] {
        let panel = grid_texels(id, face, 0, 0, 0);
        assert!(panel.iter().any(|texel| texel.alpha == 0.));
        assert!(panel.iter().any(|texel| texel.alpha == 1.));
    }
    for id in GLASS_PANE..=BLACK_STAINED_GLASS_PANE {
        let glass = grid_texels(with_state(id, 1), SIDE_Z, 0, 0, 0);
        assert!(glass
            .iter()
            .any(|texel| texel.alpha > 0. && texel.alpha < 1.));
    }
}

#[test]
fn shulkers_keep_their_dye_and_beams_keep_their_end_grain() {
    let mut pigments = std::collections::HashSet::new();
    for id in SHULKER_BOX..=BLACK_SHULKER_BOX {
        let tile = grid_colors(id, SIDE_Z, 0, 0, 0);
        let base = material(id).unwrap().base_rgb;
        assert!(pigments.insert(base), "duplicate shulker pigment {id}");
        let mean = mean_color(&tile);
        let rgb = Vec3::new(
            ((base >> 16) & 255) as f32,
            ((base >> 8) & 255) as f32,
            (base & 255) as f32,
        ) / 255.;
        assert!((mean - rgb).length_squared() < 0.035);
    }
    assert_eq!(pigments.len(), 17);
    for id in OAK_LOG_X..=HAY_BLOCK_Z {
        let (source, axis) = beam(id).unwrap();
        let end = FaceInfo { axis, neg: false };
        assert_eq!(
            grid_colors(id, end, 0, 0, 0),
            grid_colors(source, TOP, 0, 0, 0)
        );
    }
}

#[test]
fn building_expansion_has_end_grain_and_distinct_glaze_patterns() {
    // 205 is stripped oak. The exposed cross-section and vertical grain
    // must remain different even when no external resource pack is installed.
    assert!(
        grid_colors(205, TOP, 0, 0, 0) != grid_colors(205, SIDE_Z, 0, 0, 0),
        "stripped oak end grain is missing"
    );
    let mut motifs = std::collections::HashSet::new();
    for id in 239..=254 {
        let tile = grid_colors(id, SIDE_Z, 0, 0, 0);
        let palette_size = unique_colors(&tile);
        assert!(
            (6..=18).contains(&palette_size),
            "glazed tile {id}: {palette_size} tones"
        );
        let threshold = luma(mean_color(&tile));
        let mask: Vec<_> = tile.iter().map(|&c| luma(c) > threshold).collect();
        assert!(motifs.insert(mask), "glazed tile {id} repeats an ornament");
    }
}

#[test]
fn positional_procedural_mips_match_their_block_instance() {
    fn expected_mean(block: BlockId, face: FaceInfo, pos: (i32, i32, i32)) -> Texel {
        let mut color = Vec3::ZERO;
        let mut alpha = 0.0f32;
        for y in 0..16 {
            for x in 0..16 {
                let t = sample(
                    block,
                    face,
                    (x as f32 + 0.5) / 16.0,
                    (y as f32 + 0.5) / 16.0,
                    pos.0,
                    pos.1,
                    pos.2,
                );
                color += t.color * t.alpha;
                alpha += t.alpha;
            }
        }
        Texel {
            color: color / alpha.max(0.0001),
            alpha: alpha / 256.0,
        }
    }

    let face = SIDE_Z;
    let pos_a = (0, 0, 0);
    let pos_b = (17, 3, -9);
    let expected_a = expected_mean(COBBLE, face, pos_a);
    let expected_b = expected_mean(COBBLE, face, pos_b);
    assert_ne!(
        expected_a.color, expected_b.color,
        "fixture positions must have distinct procedural textures"
    );
    let actual_a = filtered(COBBLE, face, (0.23, 0.71), pos_a, 15.0);
    let actual_b = filtered(COBBLE, face, (0.23, 0.71), pos_b, 15.0);
    assert_eq!(actual_a.color, expected_a.color);
    assert_eq!(actual_a.alpha.to_bits(), expected_a.alpha.to_bits());
    assert_eq!(actual_b.color, expected_b.color);
    assert_eq!(actual_b.alpha.to_bits(), expected_b.alpha.to_bits());
}

/// Run this test alone in a fresh process. Each pass samples the same 4,096
/// distinct faces. Includes hash verification, no ray tracing or ANSI output.
#[test]
#[ignore = "manual release benchmark for procedural texture filtering"]
fn benchmark_procedural_mips() {
    use crate::math::hash2_i;
    use std::time::Instant;

    fn sweep() -> u64 {
        let ids = [GRASS, STONE, LOG, LEAVES, PLANKS, SAND, DIRT, WATER];
        let mut digest = 0_u64;
        for y in 0..64 {
            for x in 0..64 {
                let k = hash2_i(x, y, 100);
                let face = FaceInfo {
                    axis: (k % 3) as u8,
                    neg: k & 8 == 0,
                };
                let id = ids[(k >> 7 & 7) as usize];
                let uv = ((k & 255) as f32 / 255., (k >> 8 & 255) as f32 / 255.);
                let pos = (x + 1024, 20 + ((k >> 21) & 15) as i32, y + 1024);
                let t = filtered(id, face, uv, pos, (k >> 16 & 15) as f32 + 1.2);
                for channel in [t.color.x, t.color.y, t.color.z, t.alpha] {
                    digest = digest
                        .wrapping_mul(31)
                        .wrapping_add(channel.to_bits() as u64);
                }
            }
        }
        std::hint::black_box(digest)
    }

    // Recorded with the original eight-entry renderer and the same inputs.
    const EXPECTED: u64 = 0x03a1_1511_5ae7_daef;
    assert!(TEXTURE_PACK.get().is_none());
    let timed_pass = || {
        let start = Instant::now();
        let digest = sweep();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(digest, EXPECTED);
        ms
    };
    let cold = timed_pass();
    let mut warm = [0.0; 15];
    for ms in &mut warm {
        *ms = timed_pass();
    }
    warm.sort_unstable_by(f64::total_cmp);
    println!(
        "4096 procedural faces · cold {cold:.4} ms · 15 warm passes P50 {:.4} ms / P95 {:.4} ms · digest {EXPECTED:016x}",
        warm[7], warm[14]
    );
}
