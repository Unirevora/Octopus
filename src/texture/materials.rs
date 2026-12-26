//! Procedural 16×16 building materials. Features use texel coordinates so a
//! brick course, end-grain ring or oxidation seam reads at terminal scale.
use super::*;

#[path = "materials/building.rs"]
mod building;

#[inline]
fn tint(base: Vec3, factor: f32) -> Vec3 {
    // Shade toward ink; lift toward paper instead of clipping pale stones.
    if factor <= 1. {
        base * factor.max(0.)
    } else {
        base.lerp(Vec3::splat(1.), ((factor - 1.) * 0.85).min(1.))
    }
}

pub(super) fn sample_material(
    id: BlockId,
    face: FaceInfo,
    x: usize,
    y: usize,
    seed: u32,
    pos: (i32, i32, i32),
) -> Texel {
    use Finish::*;
    let m = &MATERIALS[usize::from(id - EXPANSION_START)];
    let mut base = hex(m.base_rgb);
    let grain = tile_unit(seed, x, y, 0x75c1);
    let grain = (grain * 7.).floor() / 7. - 0.5;
    let patch = |cell| patch_unit(seed, x, y, cell, 0x7ef2) - 0.5;
    let top = face.axis == 1;
    let edge = x.min(15 - x).min(y.min(15 - y));
    let relief = match m.finish {
        Granular => 1. + patch(2) * 0.37 + grain * 0.42,
        Polished => {
            let rim = if x == 0 || y == 0 {
                0.13
            } else if x == 15 || y == 15 {
                -0.18
            } else {
                0.
            };
            1. + rim + patch(4) * 0.10 + grain * 0.10
        }
        Veined | Marble => {
            let diagonal = (x + 2 * y / 3 + (seed as usize & 7) + y / 5) % 13;
            1. + if diagonal <= 1 { -0.18 } else { 0.02 } + patch(4) * 0.11 + grain * 0.07
        }
        Crag => {
            // Irregular fractured outlines rather than a rectilinear floor grid.
            let band = (y + ((x / 4 + seed as usize % 3) & 1)) / 4;
            let stagger = (band * 3 + y / 3) & 7;
            let joint = (x + stagger).is_multiple_of(7) || (y + x / 5).is_multiple_of(6);
            1. + if joint { -0.31 } else { 0. } + patch(3) * 0.31 + grain * 0.22
        }
        Strata => {
            let band = (y + ((x / 6 + y / 7) & 1)) % 5;
            1. + [-0.23, 0.10, 0.01, 0.04, -0.07][band] + patch(4) * 0.16 + grain * 0.13
        }
        Bricks | Tiles => {
            let (w, h) = if matches!(m.finish, Tiles) {
                (4, 4)
            } else {
                (8, 4)
            };
            let sx = (x + (y / h % 2) * (w / 2)) % w;
            let sy = y % h;
            let joint = if sx == 0 || sy == 0 {
                -0.32
            } else if sy == 1 {
                0.10
            } else {
                0.
            };
            1. + joint + patch(3) * 0.11 + grain * 0.09
        }
        Chisel => {
            let d = x.abs_diff(7) + y.abs_diff(7);
            1. + if edge == 1 || (5..=6).contains(&d) {
                -0.34
            } else if edge == 2 || d == 4 {
                0.17
            } else {
                0.
            } + grain * 0.07
        }
        Pillar | Basalt => {
            let groove = if top {
                if edge.is_multiple_of(4) {
                    -0.23
                } else if edge % 4 == 1 {
                    0.10
                } else {
                    0.
                }
            } else {
                let row = if matches!(m.finish, Basalt) {
                    (x + y / 8) % 5
                } else {
                    x % 4
                };
                match row {
                    0 => -0.26,
                    1 => 0.15,
                    _ => 0.,
                }
            };
            1. + groove + grain * 0.10
        }
        Shards | Crystal => {
            let diagonal = (x + (y / 2) + ((y / 4) & 1) * 2) % 6;
            let facet = match diagonal {
                0 => -0.30,
                1 => 0.18,
                2 => 0.08,
                _ => -0.03,
            };
            1. + facet + patch(3) * 0.27 + grain * 0.12
        }
        Pores => {
            let pore = patch(2) < -0.32 && (x.is_multiple_of(2) || y.is_multiple_of(2));
            1. + if pore { -0.32 } else { 0.02 } + patch(4) * 0.10 + grain * 0.11
        }
        Copper | CutCopper => {
            let size = if matches!(m.finish, CutCopper) { 8 } else { 16 };
            let (sx, sy) = (x % size, y % size);
            let seam = if sx == 0 || sy == 0 {
                -0.27
            } else if sx == 1 || sy == 1 {
                0.11
            } else {
                0.
            };
            let speck = patch(3);
            let patina = match id {
                EXPOSED_COPPER | EXPOSED_CUT_COPPER if speck > 0.13 => Some(hex(0x638e76)),
                WEATHERED_COPPER | WEATHERED_CUT_COPPER if speck > 0.14 => Some(hex(0x9f745c)),
                _ => None,
            };
            if let Some(color) = patina {
                base = base.lerp(color, 0.68);
            }
            1. + seam + speck * 0.12 + grain * 0.065
        }
        Planks => {
            let joint = y.is_multiple_of(4) || (x + (y / 4 % 2) * 5).is_multiple_of(14);
            let streak = patch_unit(seed, x / 3, y, 1, 0x5b17) - 0.5;
            1. + if joint { -0.32 } else { 0.02 } + streak * 0.24 + grain * 0.07
        }
        Bamboo | Mosaic => {
            let rotated = matches!(m.finish, Mosaic) && ((x / 8 + y / 8) & 1) == 0;
            let (along, across) = if rotated { (y, x) } else { (x, y) };
            let node = (along + across / 3 * 5).is_multiple_of(13);
            1. + if across.is_multiple_of(3) {
                -0.20
            } else if node {
                -0.35
            } else {
                0.04
            } + patch(2) * 0.10
                + grain * 0.08
        }
        CherryLog | MangroveLog => {
            if top {
                base = if matches!(m.finish, CherryLog) {
                    hex(0xdfb4ad)
                } else {
                    hex(0x925241)
                };
                let dx = x.abs_diff(7);
                let dy = y.abs_diff(8);
                let ring = dx.max(dy) + dx.min(dy) / 3;
                1. + if edge == 0 {
                    -0.45
                } else if ring.is_multiple_of(3) {
                    -0.22
                } else {
                    0.05
                } + grain * 0.09
            } else {
                let fissure = (x + (y / 5 + seed as usize % 3) / 2) % 5;
                1. + if fissure == 0 {
                    -0.32
                } else if fissure == 1 {
                    0.14
                } else {
                    0.
                } + patch(2) * 0.16
                    + grain * 0.12
            }
        }
        Clay => 1. + patch(4) * 0.27 + grain * 0.16,
        Fissure => {
            let vein = (x + (y / 3) * 2 + (y / 6 % 2) * 3 + seed as usize % 5) % 14;
            if vein <= 1 {
                base = hex(if vein == 0 { 0x8957b7 } else { 0x623b8b });
            }
            1. + patch(3) * 0.24 + grain * 0.16
        }
        Cells => {
            let sx = (x + (y / 4 % 2) * 3) % 6;
            let sy = y % 5;
            if sx < 2 || sy == 0 {
                base = hex(0xb46435);
            }
            1. + patch(3) * 0.20 + grain * 0.18
        }
        Lantern => {
            let lane = if top { edge } else { (x + y / 8) % 6 };
            1. + if lane == 0 {
                -0.19
            } else if lane == 1 {
                0.15
            } else {
                0.
            } + patch(3) * 0.075
                + grain * 0.045
        }
        Concrete => 1. + grain * 0.055,
        FiredClay => 1. + patch(5) * 0.10 + grain * 0.048,
        Detail(finish) => return building::sample_detail(m, finish, face, (x, y), seed, grain),
        Beam { source, axis } => {
            let (u, v) = if rotate_grain(axis, face.axis) {
                (y, 15 - x)
            } else {
                (x, y)
            };
            let normal = if face.axis == axis {
                1
            } else if face.axis == 1 {
                axis
            } else {
                face.axis
            };
            return texel(
                source,
                FaceInfo {
                    axis: normal,
                    neg: face.neg,
                },
                u,
                v,
                pos,
            );
        }
    };
    // Match the hand-authored blocks' indexed-palette look. Reserve ramps for
    // patina patches, crystal veins and lantern cells; keep concrete grain subtle.
    let (step, low, high) = match m.finish {
        Concrete => (0.009, -3., 3.),
        FiredClay => (0.012, -6., 6.),
        Fissure => (0.080, -2., 2.),
        Copper | CutCopper | Cells => (0.060, -5., 3.),
        _ => (0.050, -10., 6.),
    };
    let shade = ((relief - 1.) / step).round().clamp(low, high);
    opaque(tint(base, 1. + shade * step))
}
