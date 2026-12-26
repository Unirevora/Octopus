//! Shared, fixed-size item sprites for the HUD and creative inventory.
use super::glyphs::best_octant;
use super::*;
use crate::block::{is_environment_plant, is_glass, shape, with_state, Shape};
use crate::math::Vec3;
use crate::texture;
use std::cell::RefCell;
use std::collections::HashMap;

fn vec_to_rgb(v: Vec3) -> Rgb {
    [
        (v.x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (v.y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (v.z.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
    ]
}

/// Projects three textured faces onto an isometric cube silhouette of the
/// requested pixel size. UI callers render the result through 2×4 octants so
/// every source pixel stays crisp at 1:1 or integer/near-integer scale.
fn cube_pixels(block: BlockId, background: Rgb, width_px: usize, height_px: usize) -> Vec<Rgb> {
    let width_px = width_px.max(2);
    let height_px = height_px.max(3);
    let width = width_px as f32;
    let height = height_px as f32;
    let half_w = width * 0.5;
    let half_h = (width * 0.3).round().clamp(1.0, (height - 1.0) * 0.5);
    let side_h = (height - 2.0 * half_h).max(1.0);
    let slope = half_h / half_w;
    let mut out = Vec::with_capacity(width_px * height_px);
    for row in 0..height_px {
        for col in 0..width_px {
            let dx = col as f32 + 0.5 - half_w;
            let dy = row as f32 + 0.5;
            let ridge = 2.0 * half_h - dx.abs() * slope;
            if dy < dx.abs() * slope || dy > ridge + side_h {
                out.push(background);
                continue;
            }
            let (axis, u, v, shade) = if dy < ridge {
                let t = dy / (2.0 * half_h);
                (1, t + dx / width, t - dx / width, 1.15)
            } else if dx < 0.0 {
                (2, 1.0 + dx / half_w, 1.0 - (dy - ridge) / side_h, 0.98)
            } else {
                (0, dx / half_w, 1.0 - (dy - ridge) / side_h, 0.69)
            };
            let face = texture::FaceInfo { axis, neg: false };
            let t = texture::sample(block, face, u, v, 0, 0, 0);
            out.push(if t.alpha <= 0.003 {
                background
            } else {
                vec_to_rgb(t.color * shade)
            });
        }
    }
    out
}

// Shoot a tiny orthographic projection through the same model used in play.
// Thin panes face the camera and doors show both of their texture halves.
fn model_pixels(id: BlockId, background: Rgb, width: usize, height: usize) -> Vec<Rgb> {
    let boxes = crate::geometry::icon_boxes(id);
    let kind = shape(id);
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let v = 1.0 - (y as f32 + 0.5) / height as f32;
            let (block, face, uv, shade) = if kind == Shape::Door {
                let u = (u - 0.5) * 1.65 + 0.5;
                if !(0.0..1.0).contains(&u) {
                    out.push(background);
                    continue;
                }
                (
                    with_state(id, if v >= 0.5 { 8 } else { 0 }),
                    texture::FaceInfo {
                        axis: 2,
                        neg: false,
                    },
                    (u, (v * 2.0).fract()),
                    1.08,
                )
            } else {
                // The two projected horizontal axes meet at the front corner.
                let center_y = match kind {
                    Shape::Slab => 0.25,
                    Shape::Trapdoor => 0.094,
                    Shape::Gate => 0.65,
                    Shape::Wall => 0.41,
                    _ => 0.5,
                };
                let (p, dir) =
                    if matches!(kind, Shape::Pane | Shape::Fence | Shape::Gate | Shape::Wall) {
                        let h = if kind == Shape::Gate { 0.92 } else { 1.28 };
                        (
                            Vec3::new(0.5 + (u - 0.5) * 1.16, center_y + (v - 0.5) * h, 0.5),
                            Vec3::new(-0.42, -0.39, -1.0),
                        )
                    } else {
                        let h = if kind == Shape::Trapdoor {
                            1.0
                        } else if kind == Shape::Slab {
                            1.49
                        } else {
                            1.76
                        };
                        (
                            Vec3::new(u, center_y + (v - 0.5) * h, 1.0 - u),
                            Vec3::new(-1.0, -0.72, -1.0),
                        )
                    };
                let from = p - dir * 2.0;
                let Some(hit) = boxes.intersect(from, dir, 5.) else {
                    out.push(background);
                    continue;
                };
                let p = from + dir * hit.dist;
                let (uv, shade) = match hit.axis {
                    0 => ((p.z, p.y), 0.72),
                    1 => ((p.x, p.z), 1.17),
                    _ => ((p.x, p.y), 1.0),
                };
                (
                    id,
                    texture::FaceInfo {
                        axis: hit.axis,
                        neg: hit.sign > 0,
                    },
                    uv,
                    shade,
                )
            };
            let t = texture::sample(block, face, uv.0, uv.1, 0, 0, 0);
            out.push(if t.alpha <= 0.003 {
                background
            } else if is_glass(id) {
                let bg = Vec3::new(
                    background[0] as f32,
                    background[1] as f32,
                    background[2] as f32,
                ) / 255.0;
                vec_to_rgb(bg.lerp(t.color * shade, 0.42 + 0.58 * t.alpha))
            } else if t.alpha >= 0.5 {
                vec_to_rgb(t.color * shade)
            } else {
                background
            });
        }
    }
    out
}

/// Crisp front-face sprite for non-cube blocks (grass, ferns, flowers,
/// mushrooms and dead bushes), cut out against `background`.
fn plant_pixels(block: BlockId, background: Rgb, width_px: usize, height_px: usize) -> Vec<Rgb> {
    let width_px = width_px.max(1);
    let height_px = height_px.max(1);
    let face = texture::FaceInfo {
        axis: 2,
        neg: false,
    };
    let mut out = Vec::with_capacity(width_px * height_px);
    for row in 0..height_px {
        let ty = ((row * 16) / height_px).min(15);
        for col in 0..width_px {
            let tx = ((col * 16) / width_px).min(15);
            let u = (tx as f32 + 0.5) / 16.0;
            let v = 1.0 - (ty as f32 + 0.5) / 16.0;
            let texel = texture::sample(block, face, u, v, 0, 0, 0);
            out.push(if texel.alpha >= 0.5 {
                vec_to_rgb(texel.color)
            } else {
                background
            });
        }
    }
    out
}

#[derive(Clone, Copy)]
struct CachedGlyph {
    ch: char,
    fg: Rgb,
    bg: Rgb,
}

type IconKey = (BlockId, Rgb, usize, usize, bool);

thread_local! {
    static BLOCK_ART_CACHE: RefCell<HashMap<IconKey, Vec<CachedGlyph>>> =
        RefCell::new(HashMap::new());
}

fn build_block_art(
    block: BlockId,
    bg: Rgb,
    cols: usize,
    rows: usize,
    octant: bool,
) -> Vec<CachedGlyph> {
    let width_px = cols * 2;
    let height_px = rows * 4;
    let pixels = if is_environment_plant(block) {
        plant_pixels(block, bg, width_px, height_px)
    } else if shape(block) != Shape::Cube {
        model_pixels(block, bg, width_px, height_px)
    } else {
        cube_pixels(block, bg, width_px, height_px)
    };
    let mut glyphs = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            if octant {
                let cell =
                    std::array::from_fn(|i| pixels[(row * 4 + i / 2) * width_px + col * 2 + i % 2]);
                let (ch, fg, bg) = best_octant(cell);
                glyphs.push(CachedGlyph { ch, fg, bg });
            } else {
                let mut top = [0u32; 3];
                let mut bottom = [0u32; 3];
                for sub_row in 0..4 {
                    let target = if sub_row < 2 { &mut top } else { &mut bottom };
                    for sub_col in 0..2 {
                        let pixel = pixels[(row * 4 + sub_row) * width_px + col * 2 + sub_col];
                        target[0] += pixel[0] as u32;
                        target[1] += pixel[1] as u32;
                        target[2] += pixel[2] as u32;
                    }
                }
                let average = |sum: [u32; 3]| -> Rgb {
                    [
                        ((sum[0] + 2) / 4) as u8,
                        ((sum[1] + 2) / 4) as u8,
                        ((sum[2] + 2) / 4) as u8,
                    ]
                };
                glyphs.push(CachedGlyph {
                    ch: '▀',
                    fg: average(top),
                    bg: average(bottom),
                });
            }
        }
    }
    glyphs
}

pub(crate) fn draw_block_art(
    canvas: &mut Canvas,
    bounds: HitRect,
    block: BlockId,
    bg: Rgb,
    octant: bool,
) {
    let cols = bounds.w as usize;
    let rows = bounds.h as usize;
    BLOCK_ART_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let glyphs = cache
            .entry((block, bg, cols, rows, octant))
            .or_insert_with(|| build_block_art(block, bg, cols, rows, octant));
        for (index, glyph) in glyphs.iter().enumerate() {
            canvas.set_cell(
                bounds.x + (index % cols) as i32,
                bounds.y + (index / cols) as i32,
                glyph.ch,
                Style::fg(glyph.fg).with_bg(glyph.bg),
            );
        }
    });
}

pub(crate) fn draw_shortcut(
    canvas: &mut Canvas,
    rect: HitRect,
    index: usize,
    block: Option<BlockId>,
    selected: bool,
    hovered: bool,
    octant: bool,
) {
    let bg = if hovered {
        C_FOCUS
    } else if selected {
        [52, 46, 49]
    } else {
        C_PANEL_HI
    };
    let accent = if hovered {
        C_AQUA
    } else if selected {
        C_CORAL
    } else {
        C_MUTED
    };
    canvas.fill_rect(rect.x, rect.y, rect.w, rect.h, bg);
    if selected || hovered {
        canvas.fill_rect(rect.x, rect.y + 1, 1, rect.h - 1, accent);
    }
    if let Some(id) = block {
        let h = rect.h.min(4);
        let w = if h == 4 && rect.w >= 9 { 7 } else { 5 };
        let x = rect.x + 1 + (rect.w - 1 - w) / 2;
        draw_block_art(canvas, HitRect { x, y: rect.y, w, h }, id, bg, octant);
    } else {
        canvas.set_cell(
            rect.x + rect.w / 2,
            rect.y + rect.h / 2,
            '·',
            Style::fg(C_DIM),
        );
    }
    let digit = if selected || hovered {
        Style::fg_bold(C_INK).with_bg(accent)
    } else {
        Style::fg(accent).with_bg(bg)
    };
    canvas.set_cell(rect.x, rect.y, char::from(b'1' + index as u8), digit);
}
