//! Pixel-to-glyph conversion. Independent rows share one dispatcher, while
//! octants stream vertical residuals between workers for serial-equivalent output.
use crate::math::Vec3;
use crate::parallel::WorkerPool;
use crate::ui::{Canvas, Cell, Rgb, Style};
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};

fn parallel_rows(
    canvas: &mut Canvas,
    pool: &WorkerPool,
    glyph: impl Fn(usize, usize) -> (char, Rgb, Rgb) + Sync,
) {
    let cols = canvas.width;
    let rows = canvas.height;
    assert_eq!(canvas.cells.len(), cols * rows);
    let cells = canvas.cells.as_mut_ptr() as usize;
    let next = AtomicUsize::new(0);
    pool.execute(|_| loop {
        let y = next.fetch_add(1, Ordering::Relaxed);
        if y >= rows {
            break;
        }
        // SAFETY: each worker claims a distinct, in-bounds row. The pool
        // joins before the canvas is used or its backing allocation can move.
        let row =
            unsafe { std::slice::from_raw_parts_mut((cells as *mut Cell).add(y * cols), cols) };
        for (x, cell) in row.iter_mut().enumerate() {
            let (ch, fg, bg) = glyph(x, y);
            *cell = Cell {
                ch,
                fg,
                bg,
                cont: false,
                wide: false,
                bold: false,
            };
        }
    });
}

pub fn pixels_to_canvas(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
) {
    let cols = canvas.width.min(width_px);
    let rows = canvas.height.min(height_px / 2);
    if cols == canvas.width && rows == canvas.height {
        for y in 0..rows {
            let top_row = (y * 2) * width_px;
            let bottom_row = top_row + width_px;
            let row = &mut canvas.cells[y * cols..(y + 1) * cols];
            for x in 0..cols {
                row[x] = Cell {
                    ch: '▀',
                    fg: pixels[top_row + x],
                    bg: pixels[bottom_row + x],
                    cont: false,
                    wide: false,
                    bold: false,
                };
            }
        }
        return;
    }
    for y in 0..rows {
        let top_row = (y * 2) * width_px;
        let bottom_row = (y * 2 + 1) * width_px;
        for x in 0..cols {
            canvas.put_halfblock(
                x as i32,
                y as i32,
                pixels[top_row + x],
                pixels[bottom_row + x],
            );
        }
    }
}

pub fn pixels_to_canvas_parallel(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
    pool: &WorkerPool,
) {
    let cols = canvas.width.min(width_px);
    let rows = canvas.height.min(height_px / 2);
    if cols != canvas.width || rows != canvas.height || cols * rows < 4096 {
        pixels_to_canvas(canvas, pixels, width_px, height_px);
        return;
    }
    parallel_rows(canvas, pool, |x, y| {
        let top = 2 * y * width_px + x;
        ('▀', pixels[top], pixels[top + width_px])
    });
}

const QUAD_GLYPHS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

fn mean_rgb(pixels: &[Rgb], mask: u8, want_set: bool) -> (Rgb, u32) {
    let mut sums = [0u32; 3];
    let mut count = 0u32;
    for (i, pixel) in pixels.iter().enumerate() {
        if ((mask >> i) & 1 == 1) == want_set {
            sums[0] += pixel[0] as u32;
            sums[1] += pixel[1] as u32;
            sums[2] += pixel[2] as u32;
            count += 1;
        }
    }
    if count == 0 {
        return ([0, 0, 0], 0);
    }
    (
        [
            ((sums[0] + count / 2) / count) as u8,
            ((sums[1] + count / 2) / count) as u8,
            ((sums[2] + count / 2) / count) as u8,
        ],
        count,
    )
}

/// Chooses the best two-colour quadrant glyph for four pixels in `[UL, UR, LL, LR]` order.
pub fn best_quadrant(pixels: [Rgb; 4]) -> (char, Rgb, Rgb) {
    let first = pixels[0];
    let mut second = first;
    let mut second_seen = false;
    let mut multiple = false;
    let mut first_mask = 1usize;
    for (i, &pixel) in pixels.iter().enumerate().skip(1) {
        if pixel == first {
            first_mask |= 1 << i;
        } else if !second_seen {
            second = pixel;
            second_seen = true;
        } else if pixel != second {
            multiple = true;
            break;
        }
    }
    if !second_seen {
        return ('▀', first, first);
    }
    if !multiple {
        let other_mask = 15 ^ first_mask;
        let (mask, fg, bg) = if first_mask < other_mask {
            (first_mask, first, second)
        } else {
            (other_mask, second, first)
        };
        return (QUAD_GLYPHS[mask], fg, bg);
    }
    let all_mean = mean_rgb(&pixels, 0x0f, true).0;
    let mut best_mask = 15u8;
    let mut best_fg = all_mean;
    let mut best_bg = all_mean;
    let mut best_score = u64::MAX;
    for mask in 0u8..16 {
        let (fg_raw, n_on) = mean_rgb(&pixels, mask, true);
        let (bg_raw, n_off) = mean_rgb(&pixels, mask, false);
        let fg = if n_on == 0 { bg_raw } else { fg_raw };
        let bg = if n_off == 0 { fg } else { bg_raw };
        let mut error = 0u64;
        for (i, pixel) in pixels.iter().enumerate() {
            let chosen = if (mask >> i) & 1 == 1 { fg } else { bg };
            for channel in 0..3 {
                let diff = pixel[channel] as i32 - chosen[channel] as i32;
                error += (diff * diff) as u64;
            }
        }
        let balance = if n_on == 2 {
            0u64
        } else if n_on == 1 || n_on == 3 {
            2
        } else {
            4
        };
        let regularity = match mask {
            0 | 3 | 5 | 6 | 9 | 10 | 12 | 15 => 0u64,
            _ => 1,
        };
        let score = error * 64 + balance * 4 + regularity;
        if score < best_score {
            best_score = score;
            best_mask = mask;
            best_fg = fg;
            best_bg = bg;
        }
    }
    (QUAD_GLYPHS[best_mask as usize], best_fg, best_bg)
}

/// Converts a pixel buffer of `(2 * cols) × (2 * rows)` into crisp 2×2 quadrant terminal cells.
pub fn quadrant_pixels_to_canvas(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
) {
    let cols = canvas.width.min(width_px / 2);
    let rows = canvas.height.min(height_px / 2);
    if cols == canvas.width && rows == canvas.height {
        for y in 0..rows {
            let top = (y * 2) * width_px;
            let bottom = (y * 2 + 1) * width_px;
            let row = &mut canvas.cells[y * cols..(y + 1) * cols];
            for x in 0..cols {
                let quad = [
                    pixels[top + x * 2],
                    pixels[top + x * 2 + 1],
                    pixels[bottom + x * 2],
                    pixels[bottom + x * 2 + 1],
                ];
                let (ch, fg, bg) = best_quadrant(quad);
                row[x] = Cell {
                    ch,
                    fg,
                    bg,
                    cont: false,
                    wide: false,
                    bold: false,
                };
            }
        }
        return;
    }
    for y in 0..rows {
        let top = (y * 2) * width_px;
        let bottom = (y * 2 + 1) * width_px;
        for x in 0..cols {
            let quad = [
                pixels[top + x * 2],
                pixels[top + x * 2 + 1],
                pixels[bottom + x * 2],
                pixels[bottom + x * 2 + 1],
            ];
            let (ch, fg, bg) = best_quadrant(quad);
            canvas.set_cell(x as i32, y as i32, ch, Style::fg(fg).with_bg(bg));
        }
    }
}

pub fn quadrant_pixels_to_canvas_parallel(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
    pool: &WorkerPool,
) {
    let cols = canvas.width.min(width_px / 2);
    let rows = canvas.height.min(height_px / 2);
    if cols != canvas.width || rows != canvas.height || cols * rows < 2048 {
        quadrant_pixels_to_canvas(canvas, pixels, width_px, height_px);
        return;
    }
    parallel_rows(canvas, pool, |x, y| {
        let top = 2 * y * width_px + 2 * x;
        let bottom = top + width_px;
        best_quadrant([
            pixels[top],
            pixels[top + 1],
            pixels[bottom],
            pixels[bottom + 1],
        ])
    });
}

// Two-column by four-row block patterns indexed by bitmask: bit = row * 2 + col.
// The four unsupported masks (0x03, 0x14, 0x28, 0x3F) hold safe fallback glyphs and are never chosen.
pub const OCTANT_GLYPHS: &str = " \u{1CEA8}\u{1CEAB}\u{1CEA8}\u{1CD00}\u{2598}\u{1CD01}\u{1CD02}\u{1CD03}\u{1CD04}\u{259D}\u{1CD05}\u{1CD06}\u{1CD07}\u{1CD08}\u{2580}\u{1CD09}\u{1CD0A}\u{1CD0B}\u{1CD0C}\u{1CD00}\u{1CD0D}\u{1CD0E}\u{1CD0F}\u{1CD10}\u{1CD11}\u{1CD12}\u{1CD13}\u{1CD14}\u{1CD15}\u{1CD16}\u{1CD17}\u{1CD18}\u{1CD19}\u{1CD1A}\u{1CD1B}\u{1CD1C}\u{1CD1D}\u{1CD1E}\u{1CD1F}\u{1CD03}\u{1CD20}\u{1CD21}\u{1CD22}\u{1CD23}\u{1CD24}\u{1CD25}\u{1CD26}\u{1CD27}\u{1CD28}\u{1CD29}\u{1CD2A}\u{1CD2B}\u{1CD2C}\u{1CD2D}\u{1CD2E}\u{1CD2F}\u{1CD30}\u{1CD31}\u{1CD32}\u{1CD33}\u{1CD34}\u{1CD35}\u{1CD17}\u{1CEA3}\u{1CD36}\u{1CD37}\u{1CD38}\u{1CD39}\u{1CD3A}\u{1CD3B}\u{1CD3C}\u{1CD3D}\u{1CD3E}\u{1CD3F}\u{1CD40}\u{1CD41}\u{1CD42}\u{1CD43}\u{1CD44}\u{2596}\u{1CD45}\u{1CD46}\u{1CD47}\u{1CD48}\u{258C}\u{1CD49}\u{1CD4A}\u{1CD4B}\u{1CD4C}\u{259E}\u{1CD4D}\u{1CD4E}\u{1CD4F}\u{1CD50}\u{259B}\u{1CD51}\u{1CD52}\u{1CD53}\u{1CD54}\u{1CD55}\u{1CD56}\u{1CD57}\u{1CD58}\u{1CD59}\u{1CD5A}\u{1CD5B}\u{1CD5C}\u{1CD5D}\u{1CD5E}\u{1CD5F}\u{1CD60}\u{1CD61}\u{1CD62}\u{1CD63}\u{1CD64}\u{1CD65}\u{1CD66}\u{1CD67}\u{1CD68}\u{1CD69}\u{1CD6A}\u{1CD6B}\u{1CD6C}\u{1CD6D}\u{1CD6E}\u{1CD6F}\u{1CD70}\u{1CEA0}\u{1CD71}\u{1CD72}\u{1CD73}\u{1CD74}\u{1CD75}\u{1CD76}\u{1CD77}\u{1CD78}\u{1CD79}\u{1CD7A}\u{1CD7B}\u{1CD7C}\u{1CD7D}\u{1CD7E}\u{1CD7F}\u{1CD80}\u{1CD81}\u{1CD82}\u{1CD83}\u{1CD84}\u{1CD85}\u{1CD86}\u{1CD87}\u{1CD88}\u{1CD89}\u{1CD8A}\u{1CD8B}\u{1CD8C}\u{1CD8D}\u{1CD8E}\u{1CD8F}\u{2597}\u{1CD90}\u{1CD91}\u{1CD92}\u{1CD93}\u{259A}\u{1CD94}\u{1CD95}\u{1CD96}\u{1CD97}\u{2590}\u{1CD98}\u{1CD99}\u{1CD9A}\u{1CD9B}\u{259C}\u{1CD9C}\u{1CD9D}\u{1CD9E}\u{1CD9F}\u{1CDA0}\u{1CDA1}\u{1CDA2}\u{1CDA3}\u{1CDA4}\u{1CDA5}\u{1CDA6}\u{1CDA7}\u{1CDA8}\u{1CDA9}\u{1CDAA}\u{1CDAB}\u{2582}\u{1CDAC}\u{1CDAD}\u{1CDAE}\u{1CDAF}\u{1CDB0}\u{1CDB1}\u{1CDB2}\u{1CDB3}\u{1CDB4}\u{1CDB5}\u{1CDB6}\u{1CDB7}\u{1CDB8}\u{1CDB9}\u{1CDBA}\u{1CDBB}\u{1CDBC}\u{1CDBD}\u{1CDBE}\u{1CDBF}\u{1CDC0}\u{1CDC1}\u{1CDC2}\u{1CDC3}\u{1CDC4}\u{1CDC5}\u{1CDC6}\u{1CDC7}\u{1CDC8}\u{1CDC9}\u{1CDCA}\u{1CDCB}\u{1CDCC}\u{1CDCD}\u{1CDCE}\u{1CDCF}\u{1CDD0}\u{1CDD1}\u{1CDD2}\u{1CDD3}\u{1CDD4}\u{1CDD5}\u{1CDD6}\u{1CDD7}\u{1CDD8}\u{1CDD9}\u{1CDDA}\u{2584}\u{1CDDB}\u{1CDDC}\u{1CDDD}\u{1CDDE}\u{2599}\u{1CDDF}\u{1CDE0}\u{1CDE1}\u{1CDE2}\u{259F}\u{1CDE3}\u{2586}\u{1CDE4}\u{1CDE5}\u{2588}";

static OCTANT_CHARS: std::sync::LazyLock<[char; 256]> = std::sync::LazyLock::new(|| {
    let mut chars = OCTANT_GLYPHS.chars();
    std::array::from_fn(|_| chars.next().expect("incomplete octant table"))
});

const fn octant_supported(mask: usize) -> bool {
    !matches!(mask, 0x03 | 0x14 | 0x28 | 0x3f)
}

static OKLAB_LINEAR: std::sync::LazyLock<[f32; 256]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let x = i as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    })
});

static OKLAB_ROOT: std::sync::LazyLock<[f32; 2049]> =
    std::sync::LazyLock::new(|| std::array::from_fn(|i| (i as f32 / 2048.0).powi(2).cbrt()));

// Convert sRGB to OKLab once per sample. Keep the original sRGB values for
// terminal output so a two-colour cell can be reconstructed byte for byte.
#[inline(always)]
fn oklab_with(rgb: Rgb, linear: &[f32; 256], roots: &[f32; 2049]) -> Vec3 {
    let root = |x: f32| {
        let f = x.sqrt() * 2048.0;
        let i = (f as usize).min(2047);
        let low = unsafe { *roots.get_unchecked(i) };
        let high = unsafe { *roots.get_unchecked(i + 1) };
        low + (high - low) * (f - i as f32)
    };
    let [r, g, b] = rgb.map(|v| linear[v as usize]);
    let l = root(0.41222146 * r + 0.53633255 * g + 0.05144599 * b);
    let m = root(0.2119035 * r + 0.6806995 * g + 0.10739696 * b);
    let s = root(0.08830246 * r + 0.28171885 * g + 0.6299787 * b);
    Vec3::new(
        0.21045426 * l + 0.7936178 * m - 0.00407205 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.02590404 * l + 0.78277177 * m - 0.80867577 * s,
    )
}

#[cfg(test)]
#[inline]
fn oklab(rgb: Rgb) -> Vec3 {
    oklab_with(rgb, &OKLAB_LINEAR, &OKLAB_ROOT)
}

fn best_mask_and_colors(pixels: [Rgb; 8], allow_all_masks: bool) -> (usize, Rgb, Rgb) {
    let finish = |mask: usize, fg, bg| {
        if allow_all_masks || octant_supported(mask) {
            (mask, fg, bg)
        } else {
            (mask ^ 255, bg, fg)
        }
    };
    let first = pixels[0];
    let mut second = first;
    let mut second_seen = false;
    let mut multiple = false;
    let mut mask = 1usize;
    for (i, &pixel) in pixels.iter().enumerate().skip(1) {
        if pixel == first {
            mask |= 1 << i;
        } else if !second_seen {
            second = pixel;
            second_seen = true;
        } else if pixel != second {
            multiple = true;
            break;
        }
    }
    if !second_seen {
        return (255, first, first);
    }
    if !multiple {
        return finish(mask, first, second);
    }
    let linear = &*OKLAB_LINEAR;
    let roots = &*OKLAB_ROOT;
    let mut lab = [Vec3::ZERO; 8];
    for i in 0..8 {
        let pixel = pixels[i];
        let mut reused = None;
        for j in 0..i {
            if pixels[j] == pixel {
                reused = Some(lab[j]);
                break;
            }
        }
        lab[i] = reused.unwrap_or_else(|| oklab_with(pixel, linear, roots));
    }
    let mut centers = [lab[0], lab[1]];
    let mut spread = 0.0;
    for i in 0..8 {
        let left = lab[i];
        for &right in lab.iter().skip(i + 1) {
            let d = (left - right).length_squared();
            if d > spread {
                spread = d;
                centers = [left, right];
            }
        }
    }
    let mut mask = 0;
    for _ in 0..4 {
        let mut next = 0;
        let mut sums = [Vec3::ZERO; 2];
        let mut counts = [0; 2];
        for (i, &p) in lab.iter().enumerate() {
            let side =
                ((p - centers[0]).length_squared() > (p - centers[1]).length_squared()) as usize;
            next |= side << i;
            sums[side] += p;
            counts[side] += 1;
        }
        if next == mask || next == 0 || next == 255 {
            break;
        }
        mask = next;
        centers = std::array::from_fn(|i| sums[i] / counts[i] as f32);
    }
    let mut fg_sums = [0u32; 3];
    let mut bg_sums = [0u32; 3];
    let mut fg_count = 0u32;
    let mut bg_count = 0u32;
    for (i, pixel) in pixels.iter().enumerate() {
        let sums = if (mask >> i) & 1 != 0 {
            fg_count += 1;
            &mut fg_sums
        } else {
            bg_count += 1;
            &mut bg_sums
        };
        sums[0] += pixel[0] as u32;
        sums[1] += pixel[1] as u32;
        sums[2] += pixel[2] as u32;
    }
    let rounded = |sums: [u32; 3], count: u32| -> Rgb {
        let Some(count) = std::num::NonZeroU32::new(count) else {
            return [0, 0, 0];
        };
        let count = count.get();
        [
            ((sums[0] + count / 2) / count) as u8,
            ((sums[1] + count / 2) / count) as u8,
            ((sums[2] + count / 2) / count) as u8,
        ]
    };
    let fg = rounded(fg_sums, fg_count);
    let bg = rounded(bg_sums, bg_count);
    finish(mask, fg, bg)
}

/// Chooses the best two-colour 2×4 octant glyph for eight pixels in row-major order.
pub fn best_octant(pixels: [Rgb; 8]) -> (char, Rgb, Rgb) {
    let (mask, fg, bg) = best_mask_and_colors(pixels, false);
    (OCTANT_CHARS[mask], fg, bg)
}

/// Converts a row-major 2×4 mask into its Braille pattern (dots: 1,4 / 2,5 / 3,6 / 7,8).
pub fn braille_char(mask: usize) -> char {
    const GRID_TO_DOT: [u8; 8] = [0, 3, 1, 4, 2, 5, 6, 7];
    let mut dots = 0u32;
    for (grid_index, dot_index) in GRID_TO_DOT.iter().enumerate() {
        if (mask >> grid_index) & 1 == 1 {
            dots |= 1 << dot_index;
        }
    }
    char::from_u32(0x2800 + dots).unwrap_or('\u{2800}')
}

/// Chooses the best two-colour 2×4 Braille glyph for eight pixels in row-major order.
pub fn best_braille(pixels: [Rgb; 8]) -> (char, Rgb, Rgb) {
    let (mask, fg, bg) = best_mask_and_colors(pixels, true);
    (braille_char(mask), fg, bg)
}

fn block_pixels_to_canvas(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
    octant: bool,
) {
    let cols = canvas.width.min(width_px / 2);
    let rows = canvas.height.min(height_px / 4);
    if cols == 0 || rows == 0 {
        return;
    }
    assert!(
        width_px
            .checked_mul(rows * 4)
            .is_some_and(|needed| pixels.len() >= needed),
        "pixel buffer is smaller than declared dimensions"
    );
    let full_canvas = cols == canvas.width && rows == canvas.height;
    // Propagate residuals per boundary subpixel. Whole-cell average errors
    // nearly cancel, so pooling them would lose fine gradients.
    let mut below = vec![[0i16; 3]; cols * 2];
    for y in 0..rows {
        let mut right = [[0i16; 3]; 4];
        for x in 0..cols {
            let base_col = x * 2;
            let (ch, fg, bg) = if octant {
                let above = [below[base_col], below[base_col + 1]];
                let mut next_below = [[0i16; 3]; 2];
                let cell =
                    solve_octant_cell(pixels, width_px, x, y, &mut right, above, &mut next_below);
                below[base_col] = next_below[0];
                below[base_col + 1] = next_below[1];
                cell
            } else {
                let mut block = [[0u8; 3]; 8];
                for sub_row in 0..4 {
                    let row_base = (y * 4 + sub_row) * width_px + base_col;
                    block[sub_row * 2] = pixels[row_base];
                    block[sub_row * 2 + 1] = pixels[row_base + 1];
                }
                best_braille(block)
            };
            if full_canvas {
                canvas.cells[y * canvas.width + x] = Cell {
                    ch,
                    fg,
                    bg,
                    cont: false,
                    wide: false,
                    bold: false,
                };
            } else {
                canvas.set_cell(x as i32, y as i32, ch, Style::fg(fg).with_bg(bg));
            }
        }
    }
}

#[inline]
fn solve_octant_cell(
    pixels: &[Rgb],
    width_px: usize,
    x: usize,
    y: usize,
    right: &mut [[i16; 3]; 4],
    above: [[i16; 3]; 2],
    below: &mut [[i16; 3]; 2],
) -> (char, Rgb, Rgb) {
    #[inline(always)]
    fn apply_residual(pixel: Rgb, dx: [i16; 3], dy: [i16; 3]) -> Rgb {
        [
            (pixel[0] as i16 + dx[0] + dy[0]).clamp(0, 255) as u8,
            (pixel[1] as i16 + dx[1] + dy[1]).clamp(0, 255) as u8,
            (pixel[2] as i16 + dx[2] + dy[2]).clamp(0, 255) as u8,
        ]
    }

    let base_col = x * 2;
    let row0 = y * 4 * width_px + base_col;
    let row1 = row0 + width_px;
    let row2 = row1 + width_px;
    let row3 = row2 + width_px;
    let zero = [0i16; 3];
    // SAFETY: both converters validate the final row against pixels.len()
    // before dispatch, and each cell spans exactly 2 columns by 4 rows.
    let load = |index: usize| unsafe { *pixels.get_unchecked(index) };
    let block = [
        apply_residual(load(row0), right[0], above[0]),
        apply_residual(load(row0 + 1), zero, above[1]),
        apply_residual(load(row1), right[1], zero),
        load(row1 + 1),
        apply_residual(load(row2), right[2], zero),
        load(row2 + 1),
        apply_residual(load(row3), right[3], zero),
        load(row3 + 1),
    ];
    let (mask, fg, bg) = best_mask_and_colors(block, false);
    let error = |i: usize, pixel: Rgb| -> [i16; 3] {
        let mapped = if mask & (1 << i) != 0 { fg } else { bg };
        [
            (pixel[0] as i16 - mapped[0] as i16).clamp(-15, 15) / 3,
            (pixel[1] as i16 - mapped[1] as i16).clamp(-15, 15) / 3,
            (pixel[2] as i16 - mapped[2] as i16).clamp(-15, 15) / 3,
        ]
    };
    right[0] = error(1, block[1]);
    right[1] = error(3, block[3]);
    right[2] = error(5, block[5]);
    right[3] = error(7, block[7]);
    below[0] = error(6, block[6]);
    below[1] = right[3];
    (OCTANT_CHARS[mask], fg, bg)
}

const OCTANT_BLOCK_COLS: usize = 4;
const OCTANT_MAX_WORKERS: usize = 20;

#[repr(align(64))]
struct OctantProgress(AtomicUsize);

#[derive(Default)]
struct OctantScratch {
    residuals: Vec<[[i16; 3]; 2]>,
    progress: Vec<OctantProgress>,
}

thread_local! {
    static OCTANT_SCRATCH: RefCell<OctantScratch> = RefCell::new(OctantScratch::default());
}

pub fn octant_pixels_to_canvas_parallel(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
    pool: &WorkerPool,
) {
    let cols = canvas.width.min(width_px / 2);
    let rows = canvas.height.min(height_px / 4);
    if cols == 0 || rows == 0 {
        return;
    }
    assert!(
        width_px
            .checked_mul(rows * 4)
            .is_some_and(|needed| pixels.len() >= needed),
        "pixel buffer is smaller than declared dimensions"
    );
    if cols != canvas.width || rows != canvas.height || cols * rows < 512 {
        octant_pixels_to_canvas(canvas, pixels, width_px, height_px);
        return;
    }
    assert_eq!(canvas.cells.len(), rows * cols);
    let cells_ptr = canvas.cells.as_mut_ptr() as usize;
    OCTANT_SCRATCH.with(|scratch_cell| {
        let mut scratch = scratch_cell.borrow_mut();
        let cells_count = rows * cols;
        if scratch.residuals.len() < cells_count {
            scratch.residuals.resize(cells_count, [[0i16; 3]; 2]);
        }
        if scratch.progress.len() < rows {
            scratch
                .progress
                .resize_with(rows, || OctantProgress(AtomicUsize::new(0)));
        }
        for slot in &scratch.progress[..rows] {
            slot.0.store(0, Ordering::Relaxed);
        }
        let residuals_ptr = scratch.residuals.as_mut_ptr() as usize;
        let progress = &scratch.progress[..rows];
        let next_row = AtomicUsize::new(0);
        pool.execute_with_workers(OCTANT_MAX_WORKERS, |_| {
            let residuals = residuals_ptr as *mut [[i16; 3]; 2];
            loop {
                let y = next_row.fetch_add(1, Ordering::Relaxed);
                if y >= rows {
                    break;
                }
                let mut right = [[0i16; 3]; 4];
                let mut above_ready = 0usize;
                let mut x = 0usize;
                while x < cols {
                    let block_end = (x + OCTANT_BLOCK_COLS).min(cols);
                    if y > 0 && block_end > above_ready {
                        let above_slot = &progress[y - 1];
                        let mut spins = 0u32;
                        loop {
                            above_ready = above_slot.0.load(Ordering::Acquire);
                            if above_ready >= block_end {
                                break;
                            }
                            if spins < 256 {
                                std::hint::spin_loop();
                                spins += 1;
                            } else {
                                std::thread::yield_now();
                            }
                        }
                    }
                    while x < block_end {
                        let above = if y > 0 {
                            // SAFETY: the acquire above observed this block's release.
                            // The preceding row never rewrites published residuals.
                            unsafe { *residuals.add((y - 1) * cols + x) }
                        } else {
                            [[0i16; 3]; 2]
                        };
                        // SAFETY: each row belongs to one worker until publication.
                        // Both buffers have at least rows * cols elements.
                        let below = unsafe { &mut *residuals.add(y * cols + x) };
                        let (ch, fg, bg) =
                            solve_octant_cell(pixels, width_px, x, y, &mut right, above, below);
                        // SAFETY: this worker exclusively owns row y, as above.
                        unsafe {
                            *((cells_ptr as *mut Cell).add(y * cols + x)) = Cell {
                                ch,
                                fg,
                                bg,
                                cont: false,
                                wide: false,
                                bold: false,
                            };
                        }
                        x += 1;
                    }
                    progress[y].0.store(block_end, Ordering::Release);
                }
            }
        });
    });
}

/// Converts a `(2 * cols) × (4 * rows)` pixel buffer into square-pixel 2×4 octant terminal cells.
pub fn octant_pixels_to_canvas(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
) {
    block_pixels_to_canvas(canvas, pixels, width_px, height_px, true);
}

/// Converts a `(2 * cols) × (4 * rows)` pixel buffer into square-pixel 2×4 Braille terminal cells.
pub fn braille_pixels_to_canvas(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
) {
    block_pixels_to_canvas(canvas, pixels, width_px, height_px, false);
}

pub fn braille_pixels_to_canvas_parallel(
    canvas: &mut Canvas,
    pixels: &[[u8; 3]],
    width_px: usize,
    height_px: usize,
    pool: &WorkerPool,
) {
    let cols = canvas.width.min(width_px / 2);
    let rows = canvas.height.min(height_px / 4);
    if cols != canvas.width || rows != canvas.height || cols * rows < 2048 {
        braille_pixels_to_canvas(canvas, pixels, width_px, height_px);
        return;
    }
    parallel_rows(canvas, pool, |x, y| {
        let row0 = 4 * y * width_px + 2 * x;
        let row1 = row0 + width_px;
        let row2 = row1 + width_px;
        let row3 = row2 + width_px;
        best_braille([
            pixels[row0],
            pixels[row0 + 1],
            pixels[row1],
            pixels[row1 + 1],
            pixels[row2],
            pixels[row2 + 1],
            pixels[row3],
            pixels[row3 + 1],
        ])
    });
}

#[cfg(test)]
mod tests;
