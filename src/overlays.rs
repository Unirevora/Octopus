use crate::block::{def, palette_base, palette_block, PAGE_NAMES, PALETTE_PAGES};
use crate::screens::{
    draw_panel_shell, draw_rule, C_AQUA, C_CORAL, C_CREAM, C_DIM, C_GOLD, C_INK, C_MINT, C_MUTED,
    C_PANEL, C_PANEL_HI, C_PANEL_ROW, C_RULE,
};
use crate::texture;
use crate::ui::{char_width, draw_spans, spans_width, Canvas, Rgb, Style};
use std::cell::RefCell;
use std::collections::HashMap;

const INVENTORY_PANEL_H: i32 = 17;
const INVENTORY_PANEL_MIN_W: usize = 76;
const INVENTORY_PANEL_MAX_W: usize = 92;
const INVENTORY_WIDE_W: usize = 106;
const INVENTORY_WIDE_THRESHOLD: usize = 116;
const SLOTS_PER_PAGE: usize = 9;
const SLOT_COUNT: usize = 18;
const SLOT_W: i32 = 8;
const SLOT_H: i32 = 4;
const SLOT_STRIDE: i32 = SLOT_W;
const SLOT_GRID_W: i32 = 9 * SLOT_STRIDE;
const SLOT_ROW_OFFSETS: [i32; 2] = [4, 9];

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

fn draw_spans_clipped(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    max_w: i32,
    spans: &[(&str, Style)],
) -> i32 {
    let mut cx = x;
    let limit = x.saturating_add(max_w.max(0));
    for (text, style) in spans {
        for ch in text.chars() {
            if ch == '\n' || ch == '\r' {
                break;
            }
            let width = char_width(ch) as i32;
            if width == 0 {
                continue;
            }
            if cx.saturating_add(width) > limit {
                return cx;
            }
            let mut buf = [0u8; 4];
            let encoded: &str = ch.encode_utf8(&mut buf);
            cx = canvas.put_text(cx, y, encoded, *style);
        }
    }
    cx
}

fn draw_spans_centered_in(
    canvas: &mut Canvas,
    x0: i32,
    y: i32,
    max_w: i32,
    spans: &[(&str, Style)],
) -> i32 {
    let max_w = max_w.max(0);
    let total = spans_width(spans);
    let shown = total.min(max_w);
    let x = x0 + (max_w - shown) / 2;
    draw_spans_clipped(canvas, x, y, shown, spans)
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

fn block_icon(block: u8, size: usize) -> [[Rgb; 8]; 8] {
    let tile = texture::preview_tile(block);
    let mut out = [[C_INK; 8]; 8];
    for (row, out_row) in out.iter_mut().enumerate().take(size) {
        let pick_y = (((row as f32 + 0.5) * 16.0 / size as f32) as usize).min(15);
        for (col, out_pixel) in out_row.iter_mut().enumerate().take(size) {
            let pick_x = (((col as f32 + 0.5) * 16.0 / size as f32) as usize).min(15);
            let v = tile[pick_y][pick_x];
            *out_pixel = [
                (v.x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                (v.y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                (v.z.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            ];
        }
    }
    out
}

#[derive(Clone, Copy)]
struct CachedHalfBlock {
    top: Rgb,
    bottom: Rgb,
}

thread_local! {
    static BLOCK_ICON_CACHE: RefCell<HashMap<u32, [CachedHalfBlock; 32]>> =
        RefCell::new(HashMap::new());
}

fn draw_block_icon(canvas: &mut Canvas, x: i32, y: i32, block: u8, size: usize) {
    let key = ((block as u32) << 8) | size as u32;
    let halves = BLOCK_ICON_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(&halves) = cache.get(&key) {
            return halves;
        }
        let icon = block_icon(block, size);
        let mut halves = [CachedHalfBlock {
            top: C_INK,
            bottom: C_INK,
        }; 32];
        for row in 0..(size / 2).min(4) {
            for col in 0..size.min(8) {
                halves[row * 8 + col] = CachedHalfBlock {
                    top: icon[row * 2][col],
                    bottom: icon[row * 2 + 1][col],
                };
            }
        }
        cache.insert(key, halves);
        halves
    });
    for row in 0..(size / 2).min(4) {
        for col in 0..size.min(8) {
            let half = halves[row * 8 + col];
            canvas.put_halfblock(x + col as i32, y + row as i32, half.top, half.bottom);
        }
    }
}

fn sanitize_input_char(ch: char) -> char {
    match ch {
        '\n' | '\r' | '\t' => ' ',
        _ => ch,
    }
}

pub fn inventory_panel_rect(cols: usize, rows: usize) -> Rect {
    let panel_w = if cols >= INVENTORY_WIDE_THRESHOLD {
        INVENTORY_WIDE_W
    } else {
        cols.saturating_sub(4)
            .clamp(INVENTORY_PANEL_MIN_W, INVENTORY_PANEL_MAX_W)
    } as i32;
    let panel_h = INVENTORY_PANEL_H;
    let x = (cols as i32 - panel_w) / 2;
    let y = (rows as i32 - panel_h) / 2;
    Rect {
        x,
        y,
        w: panel_w,
        h: panel_h,
    }
}

pub fn inventory_slot_rects(cols: usize, rows: usize) -> [Rect; 18] {
    let panel = inventory_panel_rect(cols, rows);
    let wide = cols >= INVENTORY_WIDE_THRESHOLD;
    let slots_x0 = if wide {
        panel.x + 4
    } else {
        panel.x + (panel.w - SLOT_GRID_W) / 2
    };
    let mut rects = [Rect {
        x: 0,
        y: 0,
        w: SLOT_W,
        h: SLOT_H,
    }; SLOT_COUNT];
    for page in 0..2usize {
        let y = panel.y + SLOT_ROW_OFFSETS[page];
        for slot in 0..SLOTS_PER_PAGE {
            let x = slots_x0 + slot as i32 * SLOT_STRIDE;
            rects[page * SLOTS_PER_PAGE + slot] = Rect {
                x,
                y,
                w: SLOT_W,
                h: SLOT_H,
            };
        }
    }
    rects
}

pub fn draw_inventory(
    canvas: &mut Canvas,
    hover: Option<usize>,
    selected_block: u8,
    page: usize,
    slot: usize,
) {
    let cols = canvas.width;
    let rows = canvas.height;
    let w = cols as i32;
    let h = rows as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.46, C_INK, 0.56);

    let panel = inventory_panel_rect(cols, rows);
    let slots = inventory_slot_rects(cols, rows);
    let px = panel.x;
    let py = panel.y;
    let slots_x0 = slots[0].x;
    let grid_right = slots_x0 + SLOT_GRID_W;
    let page = page.min(PALETTE_PAGES - 1);
    let base = palette_base(page);
    let wide = cols >= INVENTORY_WIDE_THRESHOLD;
    draw_panel_shell(canvas, px, py, panel.w, panel.h);

    canvas.put_text(px + 5, py + 1, "物品栏", Style::fg_bold(C_CREAM));
    let page_indicator = format!("↑ {}–{} / {} ↓", base + 1, base + 2, PALETTE_PAGES);
    let page_w = Canvas::text_width(&page_indicator) as i32;
    canvas.put_text(
        px + panel.w - 5 - page_w,
        py + 1,
        &page_indicator,
        Style::fg(C_DIM),
    );
    draw_rule(canvas, px + 3, py + 2, panel.w - 6, Style::fg(C_RULE));

    for (band, label_y) in [py + 3, py + 8].into_iter().enumerate() {
        let label = PAGE_NAMES[base + band];
        canvas.put_text(slots_x0, label_y, label, Style::fg_bold(C_GOLD));
        let label_w = Canvas::text_width(label) as i32;
        let line_x = slots_x0 + label_w + 1;
        if grid_right - line_x > 1 {
            draw_rule(
                canvas,
                line_x,
                label_y,
                grid_right - line_x,
                Style::fg(C_RULE),
            );
        }
    }

    for (i, rect) in slots.iter().enumerate() {
        let slot_page = i / SLOTS_PER_PAGE;
        let slot_idx = i % SLOTS_PER_PAGE;
        let actual_page = base + slot_page;
        let hovered = hover == Some(i);
        let x = rect.x;
        let y = rect.y;
        let Some(block) = palette_block(actual_page, slot_idx) else {
            if hovered {
                canvas.fill_rect(x, y, SLOT_W, SLOT_H, C_PANEL_HI);
            }
            continue;
        };
        let equipped = page == actual_page && slot.min(8) == slot_idx && block == selected_block;

        if hovered {
            canvas.fill_rect(x, y, SLOT_W, SLOT_H, C_CREAM);
        } else if equipped {
            canvas.fill_rect(x, y, SLOT_W, SLOT_H, C_PANEL_HI);
            canvas.fill_rect(x, y, 1, 3, C_CORAL);
            canvas.fill_rect(x + SLOT_W - 1, y, 1, 3, C_CORAL);
        }
        draw_block_icon(canvas, x + 1, y, block, 6);

        let digit = (slot_idx + 1).to_string();
        let digit_style = if hovered {
            Style::fg_bold(C_INK).with_bg(C_CREAM)
        } else if equipped {
            Style::fg_bold(C_CREAM).with_bg(C_PANEL_HI)
        } else {
            Style::fg_bold(C_GOLD).with_bg(C_PANEL)
        };
        canvas.put_text(x + 3, y + 3, &digit, digit_style);
    }

    let hovered_slot = hover.filter(|&idx| idx < SLOT_COUNT);
    let hovered_slot = hovered_slot
        .filter(|&idx| palette_block(base + idx / SLOTS_PER_PAGE, idx % SLOTS_PER_PAGE).is_some());
    let (target_block, target_page, target_slot) = if let Some(idx) = hovered_slot {
        let target_page = base + idx / SLOTS_PER_PAGE;
        let target_slot = idx % SLOTS_PER_PAGE;
        (
            palette_block(target_page, target_slot).unwrap_or(selected_block),
            target_page,
            target_slot,
        )
    } else {
        (selected_block, page, slot.min(8))
    };
    let info = def(target_block);
    let is_equipped =
        target_page == page && target_slot == slot.min(8) && target_block == selected_block;

    if wide {
        let sx = grid_right + 4;
        for row in (py + 4)..(py + 13) {
            canvas.set_cell(sx - 2, row, '│', Style::fg(C_RULE));
        }
        canvas.fill_rect(sx, py + 4, 10, 6, C_PANEL_HI);
        canvas.set_cell(sx, py + 4, '╭', Style::fg(C_RULE).with_bg(C_PANEL_HI));
        canvas.set_cell(sx + 9, py + 4, '╮', Style::fg(C_RULE).with_bg(C_PANEL_HI));
        canvas.set_cell(sx, py + 9, '╰', Style::fg(C_RULE).with_bg(C_PANEL_HI));
        canvas.set_cell(sx + 9, py + 9, '╯', Style::fg(C_RULE).with_bg(C_PANEL_HI));
        for row in (py + 5)..(py + 9) {
            canvas.set_cell(sx, row, '│', Style::fg(C_RULE).with_bg(C_PANEL_HI));
            canvas.set_cell(sx + 9, row, '│', Style::fg(C_RULE).with_bg(C_PANEL_HI));
        }
        draw_block_icon(canvas, sx + 1, py + 5, target_block, 8);

        let tx = sx + 12;
        canvas.put_text(tx, py + 4, info.name_zh, Style::fg_bold(C_CREAM));
        draw_text_fitted(
            canvas,
            tx,
            py + 5,
            10,
            info.name_en,
            Style::fg(C_MUTED),
            true,
        );
        draw_spans(
            canvas,
            tx,
            py + 7,
            &[
                ("分组 ", Style::fg(C_DIM)),
                (PAGE_NAMES[target_page], Style::fg_bold(C_GOLD)),
            ],
        );
        if is_equipped {
            canvas.put_text(tx, py + 8, "已装备", Style::fg_bold(C_CORAL));
        } else {
            canvas.put_text(tx, py + 8, "点击选取", Style::fg_bold(C_AQUA));
        }
        let slot_label = format!("{:02} / 09", target_slot + 1);
        canvas.put_text(tx, py + 10, &slot_label, Style::fg(C_DIM));
    } else {
        let info_y = py + 14;
        canvas.fill_rect(slots_x0, info_y, SLOT_GRID_W, 1, C_PANEL_ROW);
        draw_spans_centered_in(
            canvas,
            slots_x0,
            info_y,
            SLOT_GRID_W,
            &[
                (info.name_zh, Style::fg_bold(C_CREAM)),
                ("  ·  ", Style::fg(C_DIM)),
                (PAGE_NAMES[target_page], Style::fg_bold(C_GOLD)),
            ],
        );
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
