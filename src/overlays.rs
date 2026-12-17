use crate::block::{
    def, inventory_tab_items, is_environment_plant, INVENTORY_TAB_COUNT, INVENTORY_TAB_NAMES,
};
use crate::screens::{
    best_octant, cube_pixels, draw_panel_shell, draw_rule, plant_pixels, C_AQUA, C_CORAL, C_CREAM,
    C_DIM, C_GOLD, C_INK, C_MINT, C_MUTED, C_PANEL, C_PANEL_HI, C_PANEL_ROW, C_RULE, C_SLOT_BOTTOM,
    C_SLOT_TOP,
};
use crate::ui::{char_width, draw_spans, Canvas, Rgb, Style};
use std::cell::RefCell;
use std::collections::HashMap;

const INVENTORY_PANEL_MIN_W: usize = 76;
const INVENTORY_PANEL_MAX_W: usize = 128;
const INVENTORY_TAB_H: i32 = 2;
const INVENTORY_TAB_MIN_W: i32 = 12;
const INVENTORY_TAB_MAX_W: i32 = 18;
const GRID_COLS: usize = 9;
const GRID_ROWS_WIDE: usize = 5;
const GRID_ROWS_SHORT: usize = 3;
const SLOT_H_LARGE: i32 = 5;
const SLOT_H_COMPACT: i32 = 4;
const DETAIL_H_LARGE: i32 = 6;
const DETAIL_H_COMPACT: i32 = 4;

const COMMAND_PANEL_H: i32 = 22;
const COMMAND_PANEL_MIN_W: usize = 76;
const COMMAND_PANEL_MAX_W: usize = 100;
const COMMAND_MAX_SUGGESTIONS: usize = 18;
const COMMAND_INNER_PAD: i32 = 4;
const COMMAND_INPUT_ROW_OFFSET: i32 = 19;
const COMMAND_FEEDBACK_ROW_OFFSET: i32 = 20;

pub const SETTINGS_ROWS: usize = 5;
const SETTINGS_PANEL_H: i32 = 18;

const C_INPUT_BG: Rgb = [13, 29, 45];
const C_INK_SOFT: Rgb = [70, 86, 96];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

pub struct CommandSuggestion<'a> {
    pub usage: &'a str,
    pub summary: &'a str,
}

pub struct CommandViewModel<'a> {
    pub input: &'a str,
    pub cursor_chars: usize,
    pub suggestions: &'a [CommandSuggestion<'a>],
    pub hover: Option<usize>,
    pub feedback: Option<&'a str>,
}

pub struct SettingsViewModel<'a> {
    pub selection: usize,
    pub view_distance: f32,
    pub quality: &'a str,
    pub sound_on: bool,
    pub volume: u8,
    pub pack: &'a str,
    pub status: Option<&'a str>,
}

fn prefix_by_width(text: &str, max_w: i32) -> (&str, i32) {
    if max_w <= 0 {
        return ("", 0);
    }
    let mut used = 0i32;
    let mut end = 0usize;
    for (idx, ch) in text.char_indices() {
        if ch == '\n' || ch == '\r' {
            break;
        }
        let width = char_width(ch) as i32;
        if width == 0 {
            end = idx + ch.len_utf8();
            continue;
        }
        if used + width > max_w {
            break;
        }
        used += width;
        end = idx + ch.len_utf8();
    }
    (&text[..end], used)
}

fn draw_text_fitted(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    max_w: i32,
    text: &str,
    style: Style,
    ellipsis: bool,
) -> i32 {
    let (prefix, width) = prefix_by_width(text, max_w);
    if prefix.len() >= text.len() {
        canvas.put_text(x, y, prefix, style);
        return width;
    }
    if max_w <= 0 {
        return 0;
    }
    if !ellipsis {
        canvas.put_text(x, y, prefix, style);
        return width;
    }
    let (short, short_w) = prefix_by_width(text, max_w - 1);
    canvas.put_text(x, y, short, style);
    canvas.put_text(x + short_w, y, "…", style);
    short_w + 1
}

#[derive(Clone, Copy)]
struct CachedGlyph {
    ch: char,
    fg: Rgb,
    bg: Rgb,
}

thread_local! {
    static BLOCK_ART_CACHE: RefCell<HashMap<u64, Vec<CachedGlyph>>> =
        RefCell::new(HashMap::new());
}

fn block_art_key(block: u8, bg: Rgb, cols: usize, rows: usize, octant: bool) -> u64 {
    (block as u64)
        | ((bg[0] as u64) << 8)
        | ((bg[1] as u64) << 16)
        | ((bg[2] as u64) << 24)
        | ((cols as u64) << 32)
        | ((rows as u64) << 40)
        | ((octant as u64) << 48)
}

fn build_block_art(block: u8, bg: Rgb, cols: usize, rows: usize, octant: bool) -> Vec<CachedGlyph> {
    let width_px = cols * 2;
    let height_px = rows * 4;
    let pixels = if is_environment_plant(block) {
        plant_pixels(block, bg, width_px, height_px)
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

#[allow(clippy::too_many_arguments)]
fn draw_block_art(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    block: u8,
    bg: Rgb,
    cols: usize,
    rows: usize,
    octant: bool,
) {
    let key = block_art_key(block, bg, cols, rows, octant);
    let glyphs = BLOCK_ART_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache
            .entry(key)
            .or_insert_with(|| build_block_art(block, bg, cols, rows, octant))
            .clone()
    });
    for row in 0..rows {
        for col in 0..cols {
            let glyph = glyphs[row * cols + col];
            canvas.set_cell(
                x + col as i32,
                y + row as i32,
                glyph.ch,
                Style::fg(glyph.fg).with_bg(glyph.bg),
            );
        }
    }
}

fn sanitize_input_char(ch: char) -> char {
    match ch {
        '\n' | '\r' | '\t' => ' ',
        _ => ch,
    }
}

#[derive(Clone, Copy)]
struct InventoryMetrics {
    panel: Rect,
    body_y: i32,
    body_h: i32,
    slot_w: i32,
    step: i32,
    slot_h: i32,
    visible_rows: usize,
    grid_x0: i32,
    grid_y0: i32,
    divider_y: i32,
    detail_y: i32,
    detail_h: i32,
}

pub fn inventory_visible_rows(rows: usize) -> usize {
    if rows >= 32 {
        GRID_ROWS_WIDE
    } else {
        GRID_ROWS_SHORT
    }
}

pub fn inventory_scroll_limit(rows: usize, item_count: usize) -> usize {
    item_count
        .div_ceil(GRID_COLS)
        .saturating_sub(inventory_visible_rows(rows))
}

fn inventory_metrics(cols: usize, rows: usize) -> InventoryMetrics {
    let panel_w = cols
        .saturating_sub(8)
        .clamp(INVENTORY_PANEL_MIN_W, INVENTORY_PANEL_MAX_W) as i32;
    let visible_rows = inventory_visible_rows(rows);
    let large = rows >= 39;
    let slot_h = if large { SLOT_H_LARGE } else { SLOT_H_COMPACT };
    let detail_h = if large {
        DETAIL_H_LARGE
    } else {
        DETAIL_H_COMPACT
    };
    let grid_h = slot_h * visible_rows as i32;
    let body_h = 5 + grid_h + detail_h;
    let panel_h = INVENTORY_TAB_H + body_h;
    let x = (cols as i32 - panel_w) / 2;
    let y = (rows as i32 - panel_h) / 2;
    let body_y = y + INVENTORY_TAB_H;
    let inner_w = (panel_w - 8).max(0);
    let step = ((inner_w + 1) / GRID_COLS as i32).clamp(7, 13);
    let slot_w = step - 1;
    let grid_w = step * GRID_COLS as i32 - 1;
    let grid_x0 = x + (panel_w - grid_w) / 2;
    let grid_y0 = body_y + 3;
    let divider_y = grid_y0 + grid_h;
    InventoryMetrics {
        panel: Rect {
            x,
            y,
            w: panel_w,
            h: panel_h,
        },
        body_y,
        body_h,
        slot_w,
        step,
        slot_h,
        visible_rows,
        grid_x0,
        grid_y0,
        divider_y,
        detail_y: divider_y + 1,
        detail_h,
    }
}

pub fn inventory_panel_rect(cols: usize, rows: usize) -> Rect {
    inventory_metrics(cols, rows).panel
}

pub fn inventory_tab_rects(cols: usize, rows: usize) -> [Rect; INVENTORY_TAB_COUNT] {
    let metrics = inventory_metrics(cols, rows);
    let panel = metrics.panel;
    let inner_w = (panel.w - 8).max(0);
    let gaps = INVENTORY_TAB_COUNT as i32 - 1;
    let gap = i32::from(inner_w >= INVENTORY_TAB_COUNT as i32 * INVENTORY_TAB_MIN_W + gaps);
    let tab_w = ((inner_w - gap * gaps) / INVENTORY_TAB_COUNT as i32)
        .clamp(INVENTORY_TAB_MIN_W, INVENTORY_TAB_MAX_W);
    let total = tab_w * INVENTORY_TAB_COUNT as i32 + gap * gaps;
    let start_x = panel.x + (panel.w - total) / 2;
    std::array::from_fn(|index| Rect {
        x: start_x + index as i32 * (tab_w + gap),
        y: panel.y,
        w: tab_w,
        h: INVENTORY_TAB_H + 1,
    })
}

pub fn inventory_slot_rects(cols: usize, rows: usize) -> Vec<Rect> {
    let metrics = inventory_metrics(cols, rows);
    let mut rects = Vec::with_capacity(metrics.visible_rows * GRID_COLS);
    for row in 0..metrics.visible_rows {
        for col in 0..GRID_COLS {
            rects.push(Rect {
                x: metrics.grid_x0 + col as i32 * metrics.step,
                y: metrics.grid_y0 + row as i32 * metrics.slot_h,
                w: metrics.slot_w,
                h: metrics.slot_h,
            });
        }
    }
    rects
}

pub fn inventory_tab_at(cols: usize, rows: usize, x: i32, y: i32) -> Option<usize> {
    inventory_tab_rects(cols, rows)
        .iter()
        .position(|rect| rect.contains(x, y))
}

pub fn inventory_slot_at(cols: usize, rows: usize, x: i32, y: i32) -> Option<usize> {
    inventory_slot_rects(cols, rows)
        .iter()
        .position(|rect| rect.contains(x, y))
}

fn draw_inventory_tab(
    canvas: &mut Canvas,
    tab: Rect,
    label: &str,
    active: bool,
    hovered: bool,
    body_y: i32,
) {
    let top = if active { tab.y } else { tab.y + 1 };
    let bg = if active {
        C_PANEL
    } else if hovered {
        C_PANEL_HI
    } else {
        C_PANEL_ROW
    };
    for dx in 0..tab.w {
        let ch = if dx == 0 {
            '╭'
        } else if dx == tab.w - 1 {
            '╮'
        } else {
            '─'
        };
        let fg = if active && (1..=2).contains(&dx) {
            C_CORAL
        } else if hovered {
            C_GOLD
        } else {
            C_RULE
        };
        canvas.set_cell(tab.x + dx, top, ch, Style::fg(fg).with_bg(bg));
    }
    let label_y = top + 1;
    canvas.fill_rect(tab.x + 1, label_y, tab.w - 2, 1, bg);
    canvas.set_cell(tab.x, label_y, '│', Style::fg(C_RULE).with_bg(bg));
    canvas.set_cell(
        tab.x + tab.w - 1,
        label_y,
        '│',
        Style::fg(C_RULE).with_bg(bg),
    );
    let label_w = Canvas::text_width(label) as i32;
    let label_x = tab.x + (tab.w - label_w) / 2;
    let label_style = if active {
        Style::fg_bold(C_CREAM).with_bg(bg)
    } else if hovered {
        Style::fg_bold(C_GOLD).with_bg(bg)
    } else {
        Style::fg(C_MUTED).with_bg(bg)
    };
    canvas.put_text(label_x, label_y, label, label_style);
    if active {
        for dx in 1..tab.w - 1 {
            canvas.set_cell(tab.x + dx, body_y, ' ', Style::fg(C_RULE).with_bg(C_PANEL));
        }
        canvas.set_cell(tab.x, body_y, '│', Style::fg(C_RULE).with_bg(C_PANEL));
        canvas.set_cell(
            tab.x + tab.w - 1,
            body_y,
            '│',
            Style::fg(C_RULE).with_bg(C_PANEL),
        );
    }
}

#[derive(Clone, Copy)]
pub struct InventoryView {
    pub hover: Option<usize>,
    pub hover_tab: Option<usize>,
    pub selected_block: u8,
    pub tab: usize,
    pub cursor: usize,
    pub scroll_row: usize,
    pub octant: bool,
}

fn slot_icon_dims(block: u8, slot_w: i32, slot_h: i32) -> (usize, usize) {
    let plant = is_environment_plant(block);
    if slot_w >= 10 && slot_h >= 5 {
        if plant {
            (8, 4)
        } else {
            (7, 4)
        }
    } else if plant && slot_h >= 5 {
        (6, 4)
    } else if plant {
        (6, 3)
    } else {
        (5, 3)
    }
}

fn preview_icon_dims(block: u8, large: bool) -> (usize, usize) {
    let plant = is_environment_plant(block);
    if large {
        if plant {
            (12, 6)
        } else {
            (10, 6)
        }
    } else if plant {
        (6, 3)
    } else {
        (5, 3)
    }
}

pub fn draw_inventory(canvas: &mut Canvas, view: &InventoryView) {
    let cols = canvas.width;
    let rows = canvas.height;
    let w = cols as i32;
    let h = rows as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.46, C_INK, 0.56);

    let metrics = inventory_metrics(cols, rows);
    let panel = metrics.panel;
    let tabs = inventory_tab_rects(cols, rows);
    let slots = inventory_slot_rects(cols, rows);
    let px = panel.x;
    let body_y = metrics.body_y;
    let tab = view.tab.min(INVENTORY_TAB_COUNT - 1);
    let items = inventory_tab_items(tab);
    let tab_name = INVENTORY_TAB_NAMES[tab];
    let max_scroll = inventory_scroll_limit(rows, items.len());
    let scroll_row = view.scroll_row.min(max_scroll);
    draw_panel_shell(canvas, px, body_y, panel.w, metrics.body_h);

    canvas.put_text(px + 5, body_y + 1, "物品栏", Style::fg_bold(C_CREAM));
    let total_rows = items.len().div_ceil(GRID_COLS);
    let indicator = if items.is_empty() {
        format!("{tab_name}  0 件")
    } else if total_rows > metrics.visible_rows {
        format!(
            "{tab_name}  {}-{} / {} 行",
            scroll_row + 1,
            (scroll_row + metrics.visible_rows).min(total_rows),
            total_rows
        )
    } else {
        format!("{tab_name}  {} 件", items.len())
    };
    let indicator_w = Canvas::text_width(&indicator) as i32;
    canvas.put_text(
        px + panel.w - 5 - indicator_w,
        body_y + 1,
        &indicator,
        Style::fg(C_DIM),
    );
    draw_rule(canvas, px + 3, body_y + 2, panel.w - 6, Style::fg(C_RULE));

    for (index, tab_rect) in tabs.iter().enumerate() {
        draw_inventory_tab(
            canvas,
            *tab_rect,
            INVENTORY_TAB_NAMES[index],
            index == tab,
            view.hover_tab == Some(index),
            body_y,
        );
    }

    let focus = view.hover.or(Some(view.cursor));
    for (cell, rect) in slots.iter().enumerate() {
        let col = cell % GRID_COLS;
        let row = cell / GRID_COLS;
        let item_index = (scroll_row + row) * GRID_COLS + col;
        let x = rect.x;
        let y = rect.y;
        let slot_w = rect.w;
        let slot_h = rect.h;
        let Some(&block) = items.get(item_index) else {
            canvas.fill_rect(x, y, slot_w, slot_h, C_SLOT_BOTTOM);
            canvas.fill_rect(x, y, slot_w, 1, C_SLOT_TOP);
            continue;
        };
        let hovered = focus == Some(item_index);
        let equipped = block == view.selected_block;
        let bg = if hovered {
            C_CREAM
        } else if equipped {
            C_PANEL_HI
        } else {
            C_SLOT_BOTTOM
        };
        canvas.fill_rect(x, y, slot_w, slot_h, bg);
        if equipped && !hovered {
            canvas.fill_rect(x, y, 1, slot_h, C_CORAL);
            canvas.fill_rect(x + slot_w - 1, y, 1, slot_h, C_CORAL);
        } else if !hovered {
            canvas.fill_rect(x, y, slot_w, 1, C_SLOT_TOP);
        }
        let (icon_cols, icon_rows) = slot_icon_dims(block, slot_w, slot_h);
        let icon_x = x + (slot_w - icon_cols as i32) / 2;
        let icon_y = y + 1;
        draw_block_art(
            canvas,
            icon_x,
            icon_y,
            block,
            bg,
            icon_cols,
            icon_rows,
            view.octant,
        );
        let digit = (col + 1).to_string();
        let digit_style = if hovered {
            Style::fg_bold(C_INK).with_bg(bg)
        } else if equipped {
            Style::fg_bold(C_CREAM).with_bg(bg)
        } else {
            Style::fg_bold(C_GOLD).with_bg(bg)
        };
        canvas.put_text(x + 1, y, &digit, digit_style);
    }

    draw_rule(
        canvas,
        px + 3,
        metrics.divider_y,
        panel.w - 6,
        Style::fg(C_RULE),
    );
    if items.is_empty() {
        let message = format!("{tab_name}暂无方块");
        let message_w = Canvas::text_width(&message) as i32;
        let message_x = px + (panel.w - message_w) / 2;
        let message_y = metrics.grid_y0 + (metrics.slot_h * metrics.visible_rows as i32) / 2;
        canvas.fill_rect(message_x - 2, message_y, message_w + 4, 1, C_PANEL_ROW);
        canvas.put_text(
            message_x,
            message_y,
            &message,
            Style::fg(C_MUTED).with_bg(C_PANEL_ROW),
        );
        return;
    }

    let target_index = focus
        .filter(|&index| index < items.len())
        .or_else(|| items.iter().position(|&block| block == view.selected_block))
        .unwrap_or(0);
    let target_block = items[target_index];
    let info = def(target_block);
    let large = metrics.detail_h >= DETAIL_H_LARGE;
    let preview_w = if large { 14 } else { 8 };
    let preview_x = px + 5;
    let preview_y = metrics.detail_y;
    canvas.fill_rect(
        preview_x,
        preview_y,
        preview_w,
        metrics.detail_h,
        C_PANEL_HI,
    );
    let (preview_cols, preview_rows) = preview_icon_dims(target_block, large);
    draw_block_art(
        canvas,
        preview_x + (preview_w - preview_cols as i32) / 2,
        preview_y + (metrics.detail_h - preview_rows as i32) / 2,
        target_block,
        C_PANEL_HI,
        preview_cols,
        preview_rows,
        view.octant,
    );

    let tx = preview_x + preview_w + 3;
    let right_x = px + panel.w - 6;
    let equipped = target_block == view.selected_block;
    let status = if equipped {
        "已装备"
    } else {
        "点击选取"
    };
    let status_style = if equipped {
        Style::fg_bold(C_CORAL)
    } else {
        Style::fg_bold(C_AQUA)
    };
    let status_w = Canvas::text_width(status) as i32;
    canvas.put_text(right_x - status_w, preview_y, status, status_style);
    let zh_w = Canvas::text_width(info.name_zh) as i32;
    canvas.put_text(tx, preview_y, info.name_zh, Style::fg_bold(C_CREAM));
    let en_max = (right_x - status_w - 3 - tx - zh_w - 2).max(6);
    draw_text_fitted(
        canvas,
        tx + zh_w + 2,
        preview_y,
        en_max,
        info.name_en,
        Style::fg(C_MUTED),
        true,
    );
    let index_label = format!("第 {:02} / {:02} 件", target_index + 1, items.len());
    let index_w = Canvas::text_width(&index_label) as i32;
    canvas.put_text(
        right_x - index_w,
        preview_y + 1,
        &index_label,
        Style::fg(C_DIM),
    );
    draw_spans(
        canvas,
        tx,
        preview_y + 1,
        &[
            ("分组 ", Style::fg(C_DIM)),
            (tab_name, Style::fg_bold(C_GOLD)),
        ],
    );
    let count_label = format!("本分类 {} 种材料", items.len());
    canvas.put_text(tx, preview_y + 2, &count_label, Style::fg(C_DIM));
    if large {
        let hint = if max_scroll > 0 {
            "Tab / 点击切换标签 · 滚轮或 PgUp/PgDn 翻行"
        } else {
            "Tab / 点击切换标签 · 方向键选格 · 1–9 选取当前行"
        };
        canvas.put_text(tx, preview_y + 4, hint, Style::fg(C_DIM));
    }
}

pub fn settings_panel_rect(cols: usize, rows: usize) -> Rect {
    let panel_w = cols.saturating_sub(8).clamp(58, 74) as i32;
    let x = (cols as i32 - panel_w) / 2;
    let y = (rows as i32 - SETTINGS_PANEL_H) / 2;
    Rect {
        x,
        y,
        w: panel_w,
        h: SETTINGS_PANEL_H,
    }
}

pub fn settings_item_rects(cols: usize, rows: usize) -> [Rect; SETTINGS_ROWS] {
    let panel = settings_panel_rect(cols, rows);
    std::array::from_fn(|index| Rect {
        x: panel.x + 4,
        y: panel.y + 4 + index as i32 * 2,
        w: panel.w - 8,
        h: 1,
    })
}

pub fn draw_settings(canvas: &mut Canvas, model: &SettingsViewModel) {
    let cols = canvas.width;
    let rows = canvas.height;
    let w = cols as i32;
    let h = rows as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.58, C_INK, 0.48);

    let panel = settings_panel_rect(cols, rows);
    let rects = settings_item_rects(cols, rows);
    draw_panel_shell(canvas, panel.x, panel.y, panel.w, panel.h);
    draw_spans(
        canvas,
        panel.x + 7,
        panel.y,
        &[("设置", Style::fg_bold(C_CREAM))],
    );
    let auto_label = "自动保存";
    let auto_x = panel.x + panel.w - 5 - Canvas::text_width(auto_label) as i32;
    canvas.put_text(auto_x, panel.y + 2, auto_label, Style::fg(C_DIM));
    draw_rule(
        canvas,
        panel.x + 4,
        panel.y + 3,
        panel.w - 8,
        Style::fg(C_RULE),
    );

    let view_value = format!("‹ {:.0} 格 ›", model.view_distance.clamp(48.0, 160.0));
    let quality_value = format!("‹ {} ›", model.quality);
    let sound_value = if model.sound_on {
        "‹ 开启 ›".to_string()
    } else {
        "‹ 关闭 ›".to_string()
    };
    let filled = ((model.volume.min(100) as usize) * 12 / 100).min(12);
    let volume_value = format!(
        "‹ {}{} {:>3}% ›",
        "█".repeat(filled),
        "░".repeat(12 - filled),
        model.volume.min(100)
    );
    let pack_value = format!("‹ {} ›", model.pack);
    let labels = ["视距", "渲染精度", "声音", "音量", "本地材质"];
    let values = [
        view_value.as_str(),
        quality_value.as_str(),
        sound_value.as_str(),
        volume_value.as_str(),
        pack_value.as_str(),
    ];
    let value_style = Style::fg_bold(C_GOLD);
    let selected_value_style = Style::fg_bold(C_INK).with_bg(C_CREAM);
    let label_style = Style::fg([213, 224, 229]);
    let selected_label_style = Style::fg_bold(C_INK).with_bg(C_CREAM);
    for index in 0..SETTINGS_ROWS {
        let rect = rects[index];
        let selected = index == model.selection;
        if selected {
            canvas.fill_rect(rect.x, rect.y, rect.w, 1, C_CREAM);
            canvas.put_text(
                rect.x + 2,
                rect.y,
                &format!("▸  {}", labels[index]),
                selected_label_style,
            );
        } else {
            canvas.put_text(rect.x + 5, rect.y, labels[index], label_style);
        }
        let value_style = if selected {
            selected_value_style
        } else {
            value_style
        };
        let value_w = Canvas::text_width(values[index]) as i32;
        let value_x = rect.x + rect.w - 3 - value_w;
        draw_text_fitted(
            canvas,
            value_x,
            rect.y,
            rect.w - 16,
            values[index],
            value_style,
            false,
        );
    }

    draw_rule(
        canvas,
        panel.x + 4,
        panel.y + 14,
        panel.w - 8,
        Style::fg(C_RULE),
    );
    canvas.put_centered(
        panel.y + 15,
        "↑↓ 选择  ·  ←→ 调整  ·  Esc 返回  ·  材质包重启生效",
        Style::fg(C_MUTED),
    );
    if let Some(status) = model.status {
        canvas.put_centered(panel.y + 16, status, Style::fg_bold(C_MINT));
    }
}

pub fn command_panel_rect(cols: usize, rows: usize) -> Rect {
    let panel_w = cols
        .saturating_sub(4)
        .clamp(COMMAND_PANEL_MIN_W, COMMAND_PANEL_MAX_W) as i32;
    let panel_h = COMMAND_PANEL_H;
    let x = (cols as i32 - panel_w) / 2;
    let y = rows as i32 - panel_h - 1;
    Rect {
        x,
        y,
        w: panel_w,
        h: panel_h,
    }
}

pub fn command_suggestion_rects(cols: usize, rows: usize, count: usize) -> Vec<Rect> {
    let panel = command_panel_rect(cols, rows);
    let inner_x = panel.x + COMMAND_INNER_PAD;
    let inner_w = (panel.w - COMMAND_INNER_PAD * 2).max(0);
    let shown = count.min(COMMAND_MAX_SUGGESTIONS);
    let mut rects = Vec::with_capacity(shown);
    for i in 0..shown {
        rects.push(Rect {
            x: inner_x,
            y: panel.y + 1 + i as i32,
            w: inner_w,
            h: 1,
        });
    }
    rects
}

pub fn draw_command(canvas: &mut Canvas, model: &CommandViewModel) {
    let cols = canvas.width;
    let rows = canvas.height;
    let w = cols as i32;
    let h = rows as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.50, C_INK, 0.42);

    let panel = command_panel_rect(cols, rows);
    let shown = model.suggestions.len().min(COMMAND_MAX_SUGGESTIONS);
    let suggestion_rects = command_suggestion_rects(cols, rows, shown);
    let px = panel.x;
    let py = panel.y;
    let inner_x = px + COMMAND_INNER_PAD;
    let inner_w = (panel.w - COMMAND_INNER_PAD * 2).max(0);

    draw_panel_shell(canvas, px, py, panel.w, panel.h);

    draw_spans(canvas, px + 7, py, &[("指令", Style::fg_bold(C_CREAM))]);

    if shown == 0 {
        let empty_y = py + 1;
        canvas.fill_rect(inner_x, empty_y, inner_w, 1, C_PANEL_ROW);
        canvas.put_text(inner_x + 2, empty_y, "没有匹配的指令", Style::fg(C_DIM));
    } else {
        let text_x = inner_x + 2;
        let text_max_w = (inner_w - 4).max(0);
        for i in 0..shown {
            let rect = suggestion_rects[i];
            let y = rect.y;
            let hovered = model.hover == Some(i);
            let row_bg = if hovered {
                C_CREAM
            } else if i % 2 == 0 {
                C_PANEL_ROW
            } else {
                C_PANEL
            };
            canvas.fill_rect(rect.x, y, rect.w, rect.h, row_bg);

            let suggestion = &model.suggestions[i];
            let usage_style = if hovered {
                Style::fg_bold(C_INK).with_bg(C_CREAM)
            } else {
                Style::fg_bold(C_GOLD)
            };
            let summary_style = if hovered {
                Style::fg(C_INK_SOFT).with_bg(C_CREAM)
            } else {
                Style::fg(C_MUTED)
            };

            let usage_w = Canvas::text_width(suggestion.usage) as i32;
            if usage_w > text_max_w {
                draw_text_fitted(
                    canvas,
                    text_x,
                    y,
                    text_max_w,
                    suggestion.usage,
                    usage_style,
                    true,
                );
                continue;
            }
            canvas.put_text(text_x, y, suggestion.usage, usage_style);

            let gap = 2;
            let remain = text_max_w - usage_w - gap;
            if remain >= 2 && !suggestion.summary.is_empty() {
                let summary_w = Canvas::text_width(suggestion.summary) as i32;
                let show_w = summary_w.min(remain);
                let summary_x = text_x + text_max_w - show_w;
                draw_text_fitted(
                    canvas,
                    summary_x,
                    y,
                    show_w,
                    suggestion.summary,
                    summary_style,
                    true,
                );
            }
        }
    }

    let input_y = py + COMMAND_INPUT_ROW_OFFSET;
    let input_x = inner_x - 1;
    let input_w = inner_w + 2;
    canvas.fill_rect(input_x, input_y, input_w, 1, C_INPUT_BG);
    canvas.fill_rect(input_x, input_y, 1, 1, C_AQUA);
    canvas.put_text(
        inner_x,
        input_y,
        "> ",
        Style::fg_bold(C_AQUA).with_bg(C_INPUT_BG),
    );

    let text_x0 = inner_x + 2;
    let usable_w = (inner_w - 3).max(1);
    let input_style = Style::fg(C_CREAM).with_bg(C_INPUT_BG);
    let cursor_style = Style::fg(C_CREAM).with_bg(C_CREAM);
    let chars: Vec<char> = model.input.chars().map(sanitize_input_char).collect();
    let cursor = model.cursor_chars.min(chars.len());

    if chars.is_empty() {
        canvas.set_cell(text_x0, input_y, '█', cursor_style);
        if usable_w > 1 {
            draw_text_fitted(
                canvas,
                text_x0 + 1,
                input_y,
                usable_w - 1,
                "输入指令，例如 /time set 18",
                Style::fg(C_DIM).with_bg(C_INPUT_BG),
                false,
            );
        }
    } else {
        let usable = usable_w as usize;
        let mut head_w: usize = chars[..cursor].iter().map(|&ch| char_width(ch)).sum();
        let mut start = 0usize;
        while start < cursor && head_w + 1 > usable {
            head_w = head_w.saturating_sub(char_width(chars[start]));
            start += 1;
        }
        let cursor_off = head_w.min(usable.saturating_sub(1));
        if start < cursor {
            let head: String = chars[start..cursor].iter().collect();
            canvas.put_text(text_x0, input_y, &head, input_style);
        }
        canvas.set_cell(text_x0 + cursor_off as i32, input_y, '█', cursor_style);

        let tail_budget = usable.saturating_sub(cursor_off + 1);
        if tail_budget > 0 && cursor < chars.len() {
            let mut tail = String::new();
            let mut used = 0usize;
            for &ch in &chars[cursor..] {
                let width = char_width(ch);
                if used + width > tail_budget {
                    break;
                }
                tail.push(ch);
                used += width;
            }
            if !tail.is_empty() {
                canvas.put_text(text_x0 + cursor_off as i32 + 1, input_y, &tail, input_style);
            }
        }
    }

    let feedback_y = py + COMMAND_FEEDBACK_ROW_OFFSET;
    let feedback_x = inner_x + 2;
    let feedback_max_w = (inner_w - 4).max(0);
    if let Some(feedback) = model.feedback {
        draw_text_fitted(
            canvas,
            feedback_x,
            feedback_y,
            feedback_max_w,
            feedback,
            Style::fg_bold(C_CORAL),
            true,
        );
    }
}

#[cfg(test)]
mod tests;
