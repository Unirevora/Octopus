use crate::art;
use crate::block::{def, palette_block, HOTBARS, PAGE_NAMES, PALETTE_PAGES};
use crate::math::Vec3;
use crate::parallel::WorkerPool;
use crate::player::Player;
use crate::texture;
use crate::ui::{draw_spans, spans_width, Canvas, Cell, Rgb, Style};
use crate::world::{RayHit, World};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const C_INK: Rgb = [6, 14, 24];
pub const C_PANEL: Rgb = [8, 19, 32];
pub const C_PANEL_TOP: Rgb = [13, 30, 47];
pub const C_PANEL_ROW: Rgb = [10, 24, 39];
pub const C_CREAM: Rgb = [248, 241, 225];
pub const C_MUTED: Rgb = [150, 171, 187];
pub const C_DIM: Rgb = [97, 122, 143];
pub const C_AQUA: Rgb = [102, 221, 208];
pub const C_CORAL: Rgb = [255, 139, 107];
pub const C_GOLD: Rgb = [255, 213, 143];
pub const C_MINT: Rgb = [148, 231, 183];
pub const C_SLOT_TOP: Rgb = [11, 25, 40];
pub const C_SLOT_BOTTOM: Rgb = [7, 18, 30];
pub const C_RULE: Rgb = [36, 59, 76];
pub const C_PANEL_HI: Rgb = [13, 31, 48];
pub const C_FOCUS: Rgb = [25, 51, 63];

pub const MIN_COLS: usize = 80;
pub const MIN_ROWS: usize = 24;

pub const PAUSE_ITEMS: [&str; 7] = [
    "继续探索",
    "保存世界",
    "操作说明",
    "设置",
    "新的世界",
    "返回标题",
    "保存并退出",
];

pub const CONFIRM_ITEMS: [&str; 2] = ["开始新世界", "返回"];

pub const TITLE_ITEMS_CONTINUE: [&str; 5] =
    ["继续旅程", "新的世界", "设置", "操作说明", "离开深野"];
pub const TITLE_ITEMS_FRESH: [&str; 5] = ["进入深野", "新的世界", "设置", "操作说明", "离开深野"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Info,
    Success,
    Warn,
}

pub struct ToastModel<'a> {
    pub text: &'a str,
    pub tone: ToastTone,
    pub alpha: f32,
}

pub struct TitleModel<'a> {
    pub selection: usize,
    pub can_continue: bool,
    pub note: &'a str,
    pub time: f32,
}

pub struct HudModel<'a> {
    pub octant: bool,
    pub idle: f32,
    pub world: &'a World,
    pub player: &'a Player,
    pub target: Option<RayHit>,
    pub hour: f32,
    pub frozen: bool,
    pub page: usize,
    pub slot: usize,
    pub toast: Option<ToastModel<'a>>,
}

pub struct PauseModel<'a> {
    pub selection: usize,
    pub seed: u64,
    pub hour: f32,
    pub mined: u64,
    pub placed: u64,
    pub save_name: &'a str,
    pub status: Option<&'a str>,
}

pub struct ConfirmModel<'a> {
    pub selection: usize,
    pub seed: u64,
    pub backup_note: &'a str,
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
    ]
}

pub fn draw_rule(canvas: &mut Canvas, x: i32, y: i32, width: i32, style: Style) {
    if width <= 0 {
        return;
    }
    let line = "─".repeat(width as usize);
    canvas.put_text(x, y, &line, style);
}

/// Shared framed surface used by menus and overlays. Keeps one visual language
/// without adding decorative labels: ink fill, thin blue rule, coral tab and a
/// small pixel shadow.
pub fn draw_panel_shell(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    if w < 4 || h < 3 {
        return;
    }
    canvas.shade_rect_pixels(x + 2, y + 1, w, h, 0.35, C_INK, 0.30);
    canvas.fill_rect(x, y, w, h, C_PANEL);
    canvas.fill_rect(x, y, w, 1, C_PANEL_TOP);
    draw_rule(canvas, x + 2, y, 3, Style::fg(C_CORAL));
    canvas.set_cell(x, y, '╭', Style::fg(C_RULE).with_bg(C_PANEL_TOP));
    canvas.set_cell(x + w - 1, y, '╮', Style::fg(C_RULE).with_bg(C_PANEL_TOP));
    for row in (y + 1)..(y + h - 1) {
        canvas.set_cell(x, row, '│', Style::fg(C_RULE));
        canvas.set_cell(x + w - 1, row, '│', Style::fg(C_RULE));
    }
    draw_rule(canvas, x + 1, y + h - 1, w - 2, Style::fg(C_RULE));
    canvas.set_cell(x, y + h - 1, '╰', Style::fg(C_RULE));
    canvas.set_cell(x + w - 1, y + h - 1, '╯', Style::fg(C_RULE));
}

pub fn draw_focus_row(canvas: &mut Canvas, x: i32, y: i32, w: i32) {
    canvas.fill_rect(x, y, w, 1, C_FOCUS);
    canvas.set_cell(x + 1, y, '▸', Style::fg_bold(C_CORAL));
}

fn draw_hud_label(canvas: &mut Canvas, center_x: i32, y: i32, spans: &[(&str, Style)]) {
    let total = spans_width(spans);
    let x = center_x - total / 2;
    canvas.shade_rect_pixels(x - 2, y, total + 4, 1, 0.40, C_INK, 0.62);
    draw_spans(canvas, x, y, spans);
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
    let cells_ptr = canvas.cells.as_mut_ptr() as usize;
    let next_row = AtomicUsize::new(0);
    pool.execute(|_| loop {
        let y = next_row.fetch_add(1, Ordering::Relaxed);
        if y >= rows {
            break;
        }
        let top_row = (y * 2) * width_px;
        let bottom_row = top_row + width_px;
        for x in 0..cols {
            unsafe {
                *((cells_ptr as *mut Cell).add(y * cols + x)) = Cell {
                    ch: '▀',
                    fg: pixels[top_row + x],
                    bg: pixels[bottom_row + x],
                    cont: false,
                    wide: false,
                    bold: false,
                };
            }
        }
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
    let cells_ptr = canvas.cells.as_mut_ptr() as usize;
    let next_row = AtomicUsize::new(0);
    pool.execute(|_| loop {
        let y = next_row.fetch_add(1, Ordering::Relaxed);
        if y >= rows {
            break;
        }
        let top = (y * 2) * width_px;
        let bottom = top + width_px;
        for x in 0..cols {
            let quad = [
                pixels[top + x * 2],
                pixels[top + x * 2 + 1],
                pixels[bottom + x * 2],
                pixels[bottom + x * 2 + 1],
            ];
            let (ch, fg, bg) = best_quadrant(quad);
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
        }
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
        let progress_ptr = scratch.progress.as_ptr() as usize;
        let next_row = AtomicUsize::new(0);
        pool.execute_with_workers(OCTANT_MAX_WORKERS, |_| {
            let residuals = residuals_ptr as *mut [[i16; 3]; 2];
            let progress = progress_ptr as *const OctantProgress;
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
                        let above_slot = unsafe { &*progress.add(y - 1) };
                        let mut spins = 0u32;
                        while above_slot.0.load(Ordering::Acquire) < block_end {
                            if spins < 256 {
                                std::hint::spin_loop();
                                spins += 1;
                            } else {
                                std::thread::yield_now();
                            }
                        }
                        above_ready = block_end;
                    }
                    while x < block_end {
                        let above = if y > 0 {
                            unsafe { *residuals.add((y - 1) * cols + x) }
                        } else {
                            [[0i16; 3]; 2]
                        };
                        let below = unsafe { &mut *residuals.add(y * cols + x) };
                        let (ch, fg, bg) =
                            solve_octant_cell(pixels, width_px, x, y, &mut right, above, below);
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
                    unsafe { &*progress.add(y) }
                        .0
                        .store(block_end, Ordering::Release);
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
    let cells_ptr = canvas.cells.as_mut_ptr() as usize;
    let next_row = AtomicUsize::new(0);
    pool.execute(|_| loop {
        let y = next_row.fetch_add(1, Ordering::Relaxed);
        if y >= rows {
            break;
        }
        for x in 0..cols {
            let base_col = x * 2;
            let row0 = (y * 4) * width_px + base_col;
            let row1 = row0 + width_px;
            let row2 = row1 + width_px;
            let row3 = row2 + width_px;
            let block = [
                pixels[row0],
                pixels[row0 + 1],
                pixels[row1],
                pixels[row1 + 1],
                pixels[row2],
                pixels[row2 + 1],
                pixels[row3],
                pixels[row3 + 1],
            ];
            let (ch, fg, bg) = best_braille(block);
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
        }
    });
}

pub fn draw_too_small(canvas: &mut Canvas, cols: usize, rows: usize) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    canvas.fill_rect(0, 0, w, h, C_PANEL);
    canvas.put_centered(h / 2 - 4, "O C T O P U S", Style::fg_bold(C_CORAL));
    canvas.put_centered(h / 2 - 1, "请把终端窗口再放大一点", Style::fg_bold(C_CREAM));
    canvas.put_centered(
        h / 2 + 1,
        &format!("当前 {cols}x{rows}   ·   至少需要 {MIN_COLS}x{MIN_ROWS}"),
        Style::fg(C_MUTED),
    );
    canvas.put_centered(h / 2 + 3, "放大后画面会自动恢复", Style::fg(C_DIM));
}

fn hour_minutes(hour: f32) -> (i32, i32) {
    let minutes = (hour.rem_euclid(24.0) * 60.0).round() as i32 % 1440;
    (minutes / 60, minutes % 60)
}

pub fn phase_zh(hour: f32) -> &'static str {
    let hour = hour.rem_euclid(24.0);
    if hour < 5.0 {
        "夜色"
    } else if hour < 7.0 {
        "晨光"
    } else if hour < 11.0 {
        "上午"
    } else if hour < 14.0 {
        "正午"
    } else if hour < 17.0 {
        "午后"
    } else if hour < 19.2 {
        "暮色"
    } else if hour < 21.5 {
        "入夜"
    } else {
        "夜色"
    }
}

pub fn format_hour(hour: f32) -> String {
    let (h, m) = hour_minutes(hour);
    format!("{h:02}:{m:02}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl HitRect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

pub struct TitleLayout {
    pub header_y: i32,
    pub logo_top: i32,
    pub sub_y: i32,
    pub note_y: Option<i32>,
    pub menu_start: i32,
    pub step: i32,
    pub menu_h: i32,
    pub pill_x: i32,
    pub pill_w: i32,
    pub footer_y: i32,
}

impl TitleLayout {
    pub fn item_rect(&self, index: usize) -> HitRect {
        HitRect {
            x: self.pill_x,
            y: self.menu_start + index as i32 * self.step,
            w: self.pill_w,
            h: 1,
        }
    }
}

pub fn title_layout(cols: usize, rows: usize, has_note: bool) -> TitleLayout {
    let w = cols as i32;
    let h = rows as i32;
    let compact = h < 29;
    let header_y = if compact { 1 } else { 2 };
    let logo_top = if compact {
        3
    } else if h >= 38 {
        6
    } else if h >= 33 {
        5
    } else {
        4
    };
    let sub_y = logo_top + 6;
    let note_y = if has_note && h >= 27 {
        Some(sub_y + 2)
    } else {
        None
    };
    let mut menu_start = note_y.map_or(sub_y + 3, |y| y + 3);
    if h >= 30 && menu_start < logo_top + 8 {
        menu_start = logo_top + 8;
    }
    let step = if h >= 31 { 2 } else { 1 };
    let footer_y = h - 2;
    let menu_h = (5 - 1) * step + 1;
    if menu_start + menu_h >= footer_y - 1 {
        menu_start = (footer_y - menu_h - 2).max(sub_y + 3);
    }
    let pill_w = 36.min(w.saturating_sub(8).max(1));
    TitleLayout {
        header_y,
        logo_top,
        sub_y,
        note_y,
        menu_start,
        step,
        menu_h,
        pill_x: w / 2 - pill_w / 2,
        pill_w,
        footer_y,
    }
}

pub struct PauseLayout {
    pub panel_x: i32,
    pub panel_y: i32,
    pub panel_w: i32,
    pub panel_h: i32,
    pub pill_x: i32,
    pub pill_w: i32,
}

impl PauseLayout {
    #[allow(dead_code)]
    pub fn panel_rect(&self) -> HitRect {
        HitRect {
            x: self.panel_x,
            y: self.panel_y,
            w: self.panel_w,
            h: self.panel_h,
        }
    }

    pub fn item_rect(&self, index: usize) -> HitRect {
        HitRect {
            x: self.pill_x,
            y: self.panel_y + 4 + index as i32 * 2,
            w: self.pill_w,
            h: 1,
        }
    }
}

pub fn pause_layout(cols: usize, rows: usize) -> PauseLayout {
    let w = cols as i32;
    let h = rows as i32;
    let panel_w = (w - 8).clamp(42, 48);
    let panel_h = 22;
    let panel_x = w / 2 - panel_w / 2;
    let panel_y = (h - panel_h) / 2;
    PauseLayout {
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        pill_x: panel_x + 6,
        pill_w: panel_w - 12,
    }
}

pub fn confirm_panel_rect(cols: usize, rows: usize) -> HitRect {
    let w = cols as i32;
    let h = rows as i32;
    let panel_w = (w - 8).clamp(54, 62);
    let panel_h = 13;
    HitRect {
        x: w / 2 - panel_w / 2,
        y: (h - panel_h) / 2,
        w: panel_w,
        h: panel_h,
    }
}

pub fn confirm_item_rect(cols: usize, rows: usize, index: usize) -> HitRect {
    let panel = confirm_panel_rect(cols, rows);
    let pill_w = 32.min(panel.w - 4).max(1);
    HitRect {
        x: cols as i32 / 2 - pill_w / 2,
        y: panel.y + 8 + index as i32 * 2,
        w: pill_w,
        h: 1,
    }
}

pub fn help_panel_rect(cols: usize, rows: usize) -> HitRect {
    let w = cols as i32;
    let h = rows as i32;
    let panel_w = (w - 4).clamp(72, 82);
    let panel_h = 17;
    HitRect {
        x: w / 2 - panel_w / 2,
        y: (h - panel_h) / 2,
        w: panel_w,
        h: panel_h,
    }
}

pub fn help_footer_rect(cols: usize, rows: usize, return_label: &str) -> HitRect {
    let panel = help_panel_rect(cols, rows);
    let footer_text = format!("Esc  {return_label}");
    let fw = Canvas::text_width(&footer_text) as i32;
    HitRect {
        x: cols as i32 / 2 - (fw + 6) / 2,
        y: panel.y + panel.h - 2,
        w: fw + 6,
        h: 1,
    }
}

pub fn draw_title(canvas: &mut Canvas, model: &TitleModel) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    if w < MIN_COLS as i32 || h < MIN_ROWS as i32 {
        draw_too_small(canvas, w as usize, h as usize);
        return;
    }
    let cx = w / 2;
    let layout = title_layout(canvas.width, canvas.height, !model.note.is_empty());

    canvas.shade_rect_pixels(0, 0, w, h, 0.63, C_INK, 0.40);
    let lower_start = (h * 3) / 5;
    canvas.shade_rect_pixels(0, lower_start, w, h - lower_start, 0.85, C_INK, 0.13);

    let header_y = layout.header_y;
    let logo_top = layout.logo_top;
    let scale_x = if w >= 104 { 2 } else { 1 };
    art::draw_logo(canvas, cx, logo_top, scale_x);

    let sub_y = layout.sub_y;
    canvas.put_centered(
        sub_y,
        "深野  ·  在终端里，造一方世界",
        Style::fg_bold(C_CREAM),
    );
    let menu_start = layout.menu_start;
    if let Some(note_y) = layout.note_y {
        canvas.put_centered(note_y, model.note, Style::fg(C_GOLD));
    }

    let items: &[&str] = if model.can_continue {
        &TITLE_ITEMS_CONTINUE
    } else {
        &TITLE_ITEMS_FRESH
    };
    let step = layout.step;
    let footer_y = layout.footer_y;
    let menu_h = layout.menu_h;

    draw_panel_shell(canvas, cx - 22, menu_start - 1, 44, menu_h + 2);

    let pill_w = layout.pill_w;
    let pill_x = layout.pill_x;
    for (i, item) in items.iter().enumerate() {
        let y = menu_start + i as i32 * step;
        let style = if i == model.selection {
            draw_focus_row(canvas, pill_x, y, pill_w);
            Style::fg_bold(C_CREAM)
        } else {
            Style::fg(C_MUTED)
        };
        canvas.put_centered(y, item, style);
    }

    draw_hud_label(
        canvas,
        cx,
        footer_y,
        &[
            ("↑↓", Style::fg_bold(C_CREAM)),
            (" 选择  ·  ", Style::fg(C_MUTED)),
            ("Enter", Style::fg_bold(C_CREAM)),
            (" 确认", Style::fg(C_MUTED)),
        ],
    );

    if w >= 106 && h >= 30 {
        let mascot_x = (cx - 50).max(4);
        let mascot_y = menu_start.min(footer_y - 12).max(header_y + 10);
        if mascot_y + 9 < footer_y && mascot_x + art::MASCOT_CELL_WIDTH + 2 < cx - 24 {
            draw_panel_shell(
                canvas,
                mascot_x - 2,
                mascot_y - 1,
                art::MASCOT_CELL_WIDTH + 4,
                art::MASCOT_CELL_HEIGHT + 3,
            );
            art::draw_mascot(canvas, mascot_x, mascot_y, model.time);
        }
    }
}

fn draw_compass(canvas: &mut Canvas, center_x: i32, y: i32, yaw: f32) {
    let labels = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let heading = yaw.to_degrees().rem_euclid(360.0);
    let span = 72.0f32;
    let half_w = 15.0f32;
    let x_for = |diff: f32| -> i32 { center_x + (diff / span * half_w).round() as i32 };
    let wrap = |deg: f32| -> f32 {
        let mut diff = (deg - heading).rem_euclid(360.0);
        if diff > 180.0 {
            diff -= 360.0;
        }
        diff
    };

    for tick in (0..360).step_by(15) {
        if tick % 45 == 0 {
            continue;
        }
        let diff = wrap(tick as f32);
        if diff.abs() <= span - 4.0 {
            canvas.set_cell(x_for(diff), y, '·', Style::fg(C_DIM));
        }
    }
    for (i, label) in labels.iter().enumerate() {
        let diff = wrap(i as f32 * 45.0);
        if diff.abs() > span - 6.0 {
            continue;
        }
        let x = x_for(diff) - (label.len() as i32 - 1) / 2;
        let style = if diff.abs() < 12.0 {
            Style::fg_bold(C_GOLD)
        } else if i % 2 == 0 {
            Style::fg(C_CREAM)
        } else {
            Style::fg(C_MUTED)
        };
        canvas.put_text(x, y, label, style);
    }
    canvas.put_text(center_x, y + 1, "▴", Style::fg_bold(C_CORAL));
}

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
pub fn cube_pixels(block: u8, background: Rgb, width_px: usize, height_px: usize) -> Vec<Rgb> {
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
            out.push(vec_to_rgb(t.color * shade));
        }
    }
    out
}

/// Crisp front-face sprite for non-cube blocks (grass, ferns, flowers,
/// mushrooms and dead bushes), cut out against `background`.
pub fn plant_pixels(block: u8, background: Rgb, width_px: usize, height_px: usize) -> Vec<Rgb> {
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

thread_local! {
    static CUBE_ICON_CACHE: RefCell<HashMap<u64, [CachedGlyph; 15]>> =
        RefCell::new(HashMap::new());
}

fn cube_icon_key(block: u8, bg: Rgb, octant: bool) -> u64 {
    (block as u64)
        | ((bg[0] as u64) << 8)
        | ((bg[1] as u64) << 16)
        | ((bg[2] as u64) << 24)
        | ((octant as u64) << 32)
}

fn draw_cube(canvas: &mut Canvas, x: i32, y: i32, block: u8, bg: Rgb, octant: bool) {
    let key = cube_icon_key(block, bg, octant);
    let glyphs = CUBE_ICON_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(&glyphs) = cache.get(&key) {
            return glyphs;
        }
        let tile = cube_pixels(block, bg, 10, 12);
        let mut glyphs = std::array::from_fn(|_| CachedGlyph {
            ch: ' ',
            fg: bg,
            bg,
        });
        for row in 0..3 {
            for col in 0..5 {
                let cell = std::array::from_fn(|i| tile[(row * 4 + i / 2) * 10 + col * 2 + i % 2]);
                glyphs[row * 5 + col] = if octant {
                    let (ch, fg, bg) = best_octant(cell);
                    CachedGlyph { ch, fg, bg }
                } else {
                    CachedGlyph {
                        ch: '▀',
                        fg: cell[2],
                        bg: cell[6],
                    }
                };
            }
        }
        cache.insert(key, glyphs);
        glyphs
    });
    for row in 0..3 {
        for col in 0..5 {
            let glyph = glyphs[row * 5 + col];
            canvas.set_cell(
                x + col as i32,
                y + row as i32,
                glyph.ch,
                Style::fg(glyph.fg).with_bg(glyph.bg),
            );
        }
    }
}

pub fn draw_hud(canvas: &mut Canvas, model: &HudModel) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    let player = model.player;
    let biome = model.world.biome_at(player.pos.x, player.pos.z);
    let mode = if player.flying {
        "飞行"
    } else if player.eye_in_water {
        "潜游"
    } else if player.in_water {
        "游泳"
    } else {
        "行走"
    };

    let fade = crate::math::smoothstep(3.0, 4.2, model.idle);
    let tint = |c| lerp_rgb(c, C_MUTED, fade * 0.55);
    let coords = format!(
        "X {}  Y {}  Z {}",
        player.pos.x.floor() as i32,
        player.pos.y.floor() as i32,
        player.pos.z.floor() as i32
    );
    let location = [
        (biome.zh, Style::fg_bold(tint(C_GOLD))),
        ("  ", Style::fg(C_DIM)),
        (mode, Style::fg(tint(C_AQUA))),
        ("  │  ", Style::fg(C_DIM)),
        (&coords, Style::fg(tint(C_CREAM))),
    ];
    let left_w = spans_width(&location) + 4;
    canvas.shade_rect_pixels(1, 1, left_w, 1, 0.40 + 0.25 * fade, C_INK, 0.56);
    canvas.fill_rect(1, 1, 1, 1, tint(C_CORAL));
    draw_spans(canvas, 3, 1, &location);

    // Top-right: clock and phase only.
    let clock = format_hour(model.hour);
    let phase = phase_zh(model.hour);
    let right1: Vec<(&str, Style)> = if model.frozen {
        vec![
            (&clock, Style::fg_bold(tint(C_CREAM))),
            ("  ·  ", Style::fg(C_DIM)),
            (phase, Style::fg_bold(tint(C_GOLD))),
            ("  ·  ", Style::fg(C_DIM)),
            ("定格", Style::fg_bold(C_CORAL)),
        ]
    } else {
        vec![
            (&clock, Style::fg_bold(tint(C_CREAM))),
            ("  ·  ", Style::fg(C_DIM)),
            (phase, Style::fg_bold(tint(C_GOLD))),
        ]
    };
    let right_w = spans_width(&right1) + 4;
    let right_x = w - 1 - right_w;
    canvas.shade_rect_pixels(right_x, 1, right_w, 1, 0.40 + 0.25 * fade, C_INK, 0.52);
    canvas.fill_rect(right_x + right_w - 1, 1, 1, 1, tint(C_AQUA));
    let r1_x = right_x + right_w - 2 - spans_width(&right1);
    draw_spans(canvas, r1_x.max(right_x + 1), 1, &right1);

    // Compass tape, only where there is comfortable breathing room.
    if w / 2 >= left_w + 21 {
        let cx = w / 2;
        canvas.shade_rect_pixels(cx - 17, 1, 35, 1, 0.42 + 0.25 * fade, C_INK, 0.42);
        canvas.shade_rect_pixels(cx, 2, 1, 1, 0.42 + 0.25 * fade, C_INK, 0.42);
        draw_compass(canvas, cx, 1, player.yaw);
        for x in cx - 17..=cx + 17 {
            let cell = &mut canvas.cells[(w + x) as usize];
            cell.fg = lerp_rgb(cell.fg, cell.bg, fade * 0.36);
        }
    }

    // Target name under the crosshair.
    if let Some(hit) = model.target {
        let info = def(hit.block);
        let dist = format!("{:.1} m", hit.dist);
        let target_spans = [
            (info.name_zh, Style::fg_bold(C_CREAM)),
            ("  ·  ", Style::fg(C_DIM)),
            (dist.as_str(), Style::fg_bold(C_GOLD)),
        ];
        let ty = h / 2 + 2;
        draw_hud_label(canvas, w / 2, ty, &target_spans);
    }

    let slot_w = if w >= 96 { 9 } else { 8 };
    let bar_x = (w - 9 * slot_w) / 2;
    let bar_y = h - 4;
    let page = model.page.min(PALETTE_PAGES - 1);
    for i in 0..9usize {
        let Some(block) = palette_block(page, i) else {
            let x = bar_x + i as i32 * slot_w;
            canvas.fill_rect(x, bar_y, slot_w, 3, C_SLOT_BOTTOM);
            canvas.fill_rect(x, bar_y, 1, 3, C_SLOT_TOP);
            canvas.put_text(
                x + 1,
                bar_y,
                &(i + 1).to_string(),
                Style::fg(C_DIM).with_bg(C_SLOT_BOTTOM),
            );
            continue;
        };
        let x = bar_x + i as i32 * slot_w;
        let selected = i == model.slot;
        let bg = if selected {
            [45, 49, 58]
        } else {
            C_SLOT_BOTTOM
        };
        canvas.fill_rect(x, bar_y, slot_w, 3, bg);
        if selected {
            canvas.fill_rect(x, bar_y, 1, 3, C_CORAL);
        } else {
            canvas.fill_rect(x, bar_y, 1, 3, C_SLOT_TOP);
        }
        let digit = if selected {
            Style::fg_bold(C_INK).with_bg(C_CORAL)
        } else {
            Style::fg(C_MUTED).with_bg(bg)
        };
        canvas.put_text(x + 1, bar_y, &(i + 1).to_string(), digit);
        draw_cube(canvas, x + slot_w - 6, bar_y, block, bg, model.octant);
        if selected {
            for dx in 0..slot_w {
                canvas.set_cell(
                    x + dx,
                    bar_y + 3,
                    '▀',
                    Style::fg(C_CORAL).with_bg(canvas.cell_color(x + dx, bar_y + 3)),
                );
            }
        }
    }
    let label_y = bar_y - 1;
    let page_label = format!("{}  {}/{}", PAGE_NAMES[page], page + 1, PALETTE_PAGES);
    let selected_block = palette_block(page, model.slot.min(8)).unwrap_or(HOTBARS[0][0]);
    let label_spans = [
        (def(selected_block).name_zh, Style::fg_bold(C_CREAM)),
        ("  │  ", Style::fg(C_DIM)),
        (page_label.as_str(), Style::fg(C_GOLD)),
    ];
    draw_hud_label(canvas, w / 2, label_y, &label_spans);

    // Toast floats above the label.
    if let Some(toast) = &model.toast {
        if !toast.text.is_empty() {
            let base = match toast.tone {
                ToastTone::Info => C_CREAM,
                ToastTone::Success => C_MINT,
                ToastTone::Warn => C_CORAL,
            };
            let fg = lerp_rgb(C_INK, base, toast.alpha);
            let ty = label_y - 1;
            if ty > 3 {
                let tw = Canvas::text_width(toast.text) as i32;
                let tx = (w - tw) / 2;
                canvas.shade_rect_pixels(
                    tx - 3,
                    ty,
                    tw + 6,
                    1,
                    0.34 + 0.10 * toast.alpha,
                    C_INK,
                    0.55,
                );
                canvas.put_text(tx, ty, toast.text, Style::fg_bold(fg));
            }
        }
    }
}

pub fn draw_pause(canvas: &mut Canvas, model: &PauseModel) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.42, C_INK, 0.56);

    let layout = pause_layout(canvas.width, canvas.height);
    let panel_w = layout.panel_w;
    let panel_h = layout.panel_h;
    let px = layout.panel_x;
    let py = layout.panel_y;
    draw_panel_shell(canvas, px, py, panel_w, panel_h);

    let clock = format_hour(model.hour);
    draw_spans(canvas, px + 5, py + 2, &[("暂停", Style::fg_bold(C_CREAM))]);
    let save_text = format!("{}  ·  {}", model.save_name, clock);
    let save_x = px + panel_w - 5 - Canvas::text_width(&save_text) as i32;
    if save_x > px + 20 {
        canvas.put_text(save_x, py + 2, &save_text, Style::fg(C_DIM));
    }

    for (i, item) in PAUSE_ITEMS.iter().enumerate() {
        let rect = layout.item_rect(i);
        let pill_w = rect.w;
        let pill_x = rect.x;
        let y = rect.y;
        let style = if i == model.selection {
            draw_focus_row(canvas, pill_x, y, pill_w);
            Style::fg_bold(C_CREAM)
        } else {
            Style::fg(C_MUTED)
        };
        canvas.put_text(pill_x + 6, y, item, style);
    }

    let stats = format!(
        "种子 {}   ·   采掘 {}   放置 {}",
        model.seed, model.mined, model.placed
    );
    draw_rule(canvas, px + 4, py + 18, panel_w - 8, Style::fg(C_RULE));
    canvas.put_centered(py + 19, &stats, Style::fg(C_MUTED));
    if let Some(status) = model.status {
        canvas.put_centered(py + 20, status, Style::fg_bold(C_MINT));
    }
}

pub fn draw_toast_overlay(canvas: &mut Canvas, toast: &ToastModel) {
    if toast.text.is_empty() {
        return;
    }
    let w = canvas.width as i32;
    let y = 1;
    let base = match toast.tone {
        ToastTone::Info => C_CREAM,
        ToastTone::Success => C_MINT,
        ToastTone::Warn => C_CORAL,
    };
    let fg = lerp_rgb(C_INK, base, toast.alpha);
    let tw = Canvas::text_width(toast.text) as i32;
    let tx = (w - tw) / 2;
    canvas.shade_rect_pixels(tx - 4, y, tw + 8, 1, 0.48 + 0.10 * toast.alpha, C_INK, 0.58);
    canvas.put_text(tx, y, toast.text, Style::fg_bold(fg));
}

pub fn draw_confirm_new(canvas: &mut Canvas, model: &ConfirmModel) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.42, C_INK, 0.56);

    let panel = confirm_panel_rect(canvas.width, canvas.height);
    let panel_w = panel.w;
    let panel_h = panel.h;
    let px = panel.x;
    let py = panel.y;
    draw_panel_shell(canvas, px, py, panel_w, panel_h);

    canvas.put_centered(py + 2, "启程前往新的世界？", Style::fg_bold(C_CREAM));
    canvas.put_centered(
        py + 4,
        "当前进度会保留备份，再生成一片新的大陆。",
        Style::fg([202, 216, 223]),
    );
    canvas.put_centered(py + 5, model.backup_note, Style::fg(C_DIM));
    canvas.put_centered(
        py + 6,
        &format!("新世界种子  {}", model.seed),
        Style::fg_bold(C_GOLD),
    );

    for (i, item) in CONFIRM_ITEMS.iter().enumerate() {
        let rect = confirm_item_rect(canvas.width, canvas.height, i);
        let pill_w = rect.w;
        let pill_x = rect.x;
        let y = rect.y;
        let style = if i == model.selection {
            draw_focus_row(canvas, pill_x, y, pill_w);
            Style::fg_bold(C_CREAM)
        } else {
            Style::fg(C_MUTED)
        };
        canvas.put_centered(y, item, style);
    }
}

const HELP_ROWS: [(&str, &str); 9] = [
    ("移动", "W A S D  ·  Shift 疾跑 / 飞行下降"),
    ("视角", "移动鼠标  ·  方向键"),
    ("飞行", "双击 Space  ·  Space 升 / Shift 降"),
    ("跳跃 / 上浮", "Space"),
    ("采掘 / 放置", "鼠标左键采掘  ·  右键放置（可按住）"),
    ("选择方块", "1–9  ·  滚轮  ·  Tab 切换页"),
    ("物品栏 / 指令", "E 物品栏（Tab 切标签）  ·  / 指令"),
    ("时间 / 保存", "N 快进  ·  T 冻结  ·  F5 保存"),
    ("菜单 / 设置", "Esc 暂停  ·  F2 音效  ·  F3 界面"),
];

pub fn draw_help(canvas: &mut Canvas, return_label: &str) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.42, C_INK, 0.56);

    let panel = help_panel_rect(canvas.width, canvas.height);
    let panel_w = panel.w;
    let panel_h = panel.h;
    let px = panel.x;
    let py = panel.y;
    draw_panel_shell(canvas, px, py, panel_w, panel_h);

    let inner_x = px + 5;
    let inner_w = panel_w - 10;
    draw_spans(
        canvas,
        inner_x,
        py + 2,
        &[("操作指南", Style::fg_bold(C_CREAM))],
    );

    let rows_y = py + 4;
    let key_col = inner_x + 19;
    for (i, (label, keys)) in HELP_ROWS.iter().enumerate() {
        let y = rows_y + i as i32;
        if i % 2 == 0 {
            canvas.fill_rect(inner_x, y, inner_w, 1, C_PANEL_ROW);
        }
        canvas.put_text(inner_x + 2, y, label, Style::fg([202, 218, 228]));
        canvas.put_text(key_col, y, keys, Style::fg_bold(C_GOLD));
    }
    let footer_rect = help_footer_rect(canvas.width, canvas.height, return_label);
    canvas.fill_rect(footer_rect.x, footer_rect.y, footer_rect.w, 1, C_FOCUS);
    draw_spans(
        canvas,
        footer_rect.x + 3,
        footer_rect.y,
        &[
            ("Esc", Style::fg_bold(C_GOLD)),
            ("  ", Style::fg(C_MUTED)),
            (return_label, Style::fg_bold(C_CREAM)),
        ],
    );
}

#[cfg(test)]
mod tests;
