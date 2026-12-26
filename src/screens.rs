use crate::art;
use crate::block::{def, shape, state, BlockId, Shape};
use crate::player::Player;
use crate::ui::{draw_spans, spans_width, Canvas, Rgb, Style};
use crate::world::{RayHit, World};

mod glyphs;
#[cfg(target_os = "windows")]
pub(crate) use glyphs::OCTANT_GLYPHS;
pub(crate) use glyphs::{
    braille_pixels_to_canvas_parallel, octant_pixels_to_canvas_parallel, pixels_to_canvas_parallel,
    quadrant_pixels_to_canvas_parallel,
};
mod icons;
pub(crate) use icons::{draw_block_art, draw_shortcut};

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
    pub hotbar: [Option<BlockId>; 9],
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
    for dx in 0..width {
        canvas.set_cell(x + dx, y, '─', style);
    }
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
    draw_rule(canvas, x + 1, y, w - 2, Style::fg(C_RULE));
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

fn draw_menu_item(canvas: &mut Canvas, rect: HitRect, label: &str, focused: bool) {
    let style = if focused {
        draw_focus_row(canvas, rect.x, rect.y, rect.w);
        canvas.set_cell(rect.x + rect.w - 2, rect.y, '◂', Style::fg(C_AQUA));
        Style::fg_bold(C_CREAM)
    } else {
        Style::fg(C_MUTED)
    };
    canvas.put_text(
        rect.x + (rect.w - Canvas::text_width(label) as i32) / 2,
        rect.y,
        label,
        style,
    );
}

fn draw_hud_label(canvas: &mut Canvas, center_x: i32, y: i32, spans: &[(&str, Style)]) {
    let total = spans_width(spans);
    let x = center_x - total / 2;
    canvas.shade_rect_pixels(x - 2, y, total + 4, 1, 0.40, C_INK, 0.62);
    draw_spans(canvas, x, y, spans);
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
    panel: HitRect,
    mascot: bool,
    pub logo_top: i32,
    pub sub_y: i32,
    pub note_y: Option<i32>,
    pub menu_start: i32,
    pub step: i32,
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
    let mascot = h >= 31 && w >= 80;
    let logo_top = if h >= 31 { 4 + (h - 31) / 3 } else { 3 };
    let sub_y = logo_top + 6;
    let note_y = (has_note && h >= 27).then_some(sub_y + 2);
    let menu_start = note_y.unwrap_or(sub_y) + 3 + i32::from(mascot);
    let step = if mascot { 2 } else { 1 };
    let menu_h = (TITLE_ITEMS_FRESH.len() as i32 - 1) * step + 1;
    let panel_w = if mascot { 70 } else { 44 };
    let pad_y = if mascot { 2 } else { 1 };
    let panel = HitRect {
        x: (w - panel_w) / 2,
        y: menu_start - pad_y,
        w: panel_w,
        h: menu_h + 2 * pad_y,
    };
    let pill_w = 36;
    TitleLayout {
        panel,
        mascot,
        logo_top,
        sub_y,
        note_y,
        menu_start,
        step,
        pill_x: panel.x + panel.w - 4 - pill_w,
        pill_w,
        footer_y: (h - 2).min(panel.y + panel.h + 3),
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
    let panel_w = (w - 8).clamp(42, 56);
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
    let panel_h = HELP_ROWS.len() as i32 + 8;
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

    let logo_top = layout.logo_top;
    let scale_x = if w >= 104 { 2 } else { 1 };
    art::draw_logo(canvas, cx, logo_top, scale_x);

    let sub_y = layout.sub_y;
    canvas.put_centered(
        sub_y,
        "深野  ·  在终端里，造一方世界",
        Style::fg_bold(C_CREAM),
    );
    if let Some(note_y) = layout.note_y {
        canvas.put_centered(note_y, model.note, Style::fg(C_GOLD));
    }

    let items: &[&str] = if model.can_continue {
        &TITLE_ITEMS_CONTINUE
    } else {
        &TITLE_ITEMS_FRESH
    };
    let panel = layout.panel;
    draw_panel_shell(canvas, panel.x, panel.y, panel.w, panel.h);
    if layout.mascot {
        let divider = layout.pill_x - 3;
        for y in layout.menu_start..layout.menu_start + art::MASCOT_CELL_HEIGHT + 1 {
            canvas.set_cell(divider, y, '│', Style::fg(C_RULE));
        }
        let mascot_x = panel.x + (divider - panel.x - art::MASCOT_CELL_WIDTH) / 2 + 1;
        art::draw_mascot(canvas, mascot_x, layout.menu_start, model.time);
    }
    for (i, item) in items.iter().enumerate() {
        draw_menu_item(canvas, layout.item_rect(i), item, i == model.selection);
    }
    let footer_y = layout.footer_y;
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
    let right1 = [
        (clock.as_str(), Style::fg_bold(tint(C_CREAM))),
        ("  ·  ", Style::fg(C_DIM)),
        (phase, Style::fg_bold(tint(C_GOLD))),
        (
            if model.frozen { "  ·  定格" } else { "" },
            Style::fg_bold(C_CORAL),
        ),
    ];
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
        let bits = state(hit.block);
        let hint = match shape(hit.block) {
            Shape::Door | Shape::Gate | Shape::Trapdoor if bits & 4 != 0 => "  右键关门",
            Shape::Door | Shape::Gate | Shape::Trapdoor => "  右键开门",
            Shape::Slab if bits & 1 != 0 => "  上半",
            Shape::Slab => "  下半",
            Shape::Stairs if bits & 4 != 0 => "  倒置",
            _ => "",
        };
        let target_spans = [
            (info.name_zh, Style::fg_bold(C_CREAM)),
            ("  ·  ", Style::fg(C_DIM)),
            (dist.as_str(), Style::fg_bold(C_GOLD)),
            (hint, Style::fg(C_AQUA)),
        ];
        let ty = h / 2 + 2;
        draw_hud_label(canvas, w / 2, ty, &target_spans);
    }

    let step = if w >= 96 { 9 } else { 8 };
    let bar_x = (w - 9 * step + 1) / 2;
    let bar_y = h - 4;
    let selected = model.slot.min(8);
    canvas.fill_rect(bar_x - 1, bar_y, step * 9 + 1, 3, C_INK);
    for (index, &block) in model.hotbar.iter().enumerate() {
        let x = bar_x + index as i32 * step;
        let bounds = HitRect {
            x,
            y: bar_y,
            w: step - 1,
            h: 3,
        };
        draw_shortcut(
            canvas,
            bounds,
            index,
            block,
            index == selected,
            false,
            model.octant,
        );
        if index == selected {
            for dx in 0..bounds.w {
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
    let label = model.hotbar[selected].map_or("空手", |id| def(id).name_zh);
    let label_spans = [
        (label, Style::fg_bold(C_CREAM)),
        ("  │  ", Style::fg(C_DIM)),
        ("E", Style::fg_bold(C_AQUA)),
        (" 物品栏", Style::fg(C_MUTED)),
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
    draw_rule(canvas, px + 4, py + 3, panel_w - 8, Style::fg(C_RULE));
    let save_x = px + panel_w - 5 - Canvas::text_width(&save_text) as i32;
    if save_x > px + 20 {
        canvas.put_text(save_x, py + 2, &save_text, Style::fg(C_DIM));
    } else {
        canvas.put_text(px + panel_w - 10, py + 2, &clock, Style::fg(C_AQUA));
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
        canvas.put_text(pill_x + 5, y, item, style);
        let shortcut = match i {
            0 => "Esc",
            1 => "F5",
            2 => "H",
            _ => "",
        };
        canvas.put_text(
            pill_x + pill_w - 4 - shortcut.len() as i32,
            y,
            shortcut,
            Style::fg(C_DIM),
        );
    }

    let stats = format!(
        "种子 {}   ·   采掘 {}   放置 {}",
        model.seed, model.mined, model.placed
    );
    draw_rule(canvas, px + 4, py + 18, panel_w - 8, Style::fg(C_RULE));
    if Canvas::text_width(&stats) as i32 <= panel_w - 4 {
        canvas.put_centered(py + 19, &stats, Style::fg(C_MUTED));
    } else {
        canvas.put_centered(py + 19, &format!("种子 {}", model.seed), Style::fg(C_MUTED));
    }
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
        draw_menu_item(canvas, rect, item, i == model.selection);
    }
}

const HELP_ROWS: [(&str, &str); 14] = [
    ("移动", "W A S D  ·  Shift 疾跑 / 飞行下降"),
    ("视角", "移动鼠标  ·  方向键"),
    ("飞行", "双击 Space  ·  Space 升 / Shift 降"),
    ("跳跃 / 上浮", "Space"),
    ("采掘 / 放置", "鼠标左键采掘  ·  右键放置（可按住）"),
    ("开关门", "右键开关  ·  Shift + 右键在门旁搭建"),
    ("楼梯 / 台阶", "点上半侧面倒置  ·  同材台阶可叠合"),
    ("快捷栏", "1–9 / 滚轮 切槽  ·  中键拾取  ·  Q 清空"),
    ("物品栏", "E 开关  ·  Tab 切类  ·  / 搜索  ·  拖动"),
    ("分配方块", "1–9 放入指定槽  ·  Enter 装备并返回"),
    ("快速填入", "按住 Shift 点左键或按 Enter  ·  首个空槽"),
    ("清空 / 指令", "右键清空快捷格  ·  / 输入指令"),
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
