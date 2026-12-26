use crate::block::{
    def, inventory_tab_items, is_environment_plant, BlockId, INVENTORY_TAB_COUNT,
    INVENTORY_TAB_NAMES,
};
pub use crate::screens::HitRect as Rect;
use crate::screens::{
    draw_block_art, draw_focus_row, draw_panel_shell, draw_rule, draw_shortcut, C_AQUA, C_CORAL,
    C_CREAM, C_DIM, C_FOCUS, C_GOLD, C_INK, C_MINT, C_MUTED, C_PANEL, C_PANEL_HI, C_PANEL_ROW,
    C_RULE, C_SLOT_BOTTOM, C_SLOT_TOP,
};
use crate::ui::{char_width, draw_spans, Canvas, Rgb, Style};

const INVENTORY_PANEL_MIN_W: usize = 76;
const INVENTORY_PANEL_MAX_W: usize = 128;
const INVENTORY_TAB_H: i32 = 2;
const INVENTORY_TAB_MIN_W: i32 = 10;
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

fn fitted_prefix(text: &str, max_w: i32, ellipsis: bool) -> (&str, i32, bool) {
    let (prefix, width) = prefix_by_width(text, max_w);
    if ellipsis && max_w > 0 && prefix.len() < text.len() {
        let (short, width) = prefix_by_width(text, max_w - 1);
        (short, width + 1, true)
    } else {
        (prefix, width, false)
    }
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
    let (prefix, width, truncated) = fitted_prefix(text, max_w, ellipsis);
    canvas.put_text(x, y, prefix, style);
    if truncated {
        canvas.set_cell(x + width - 1, y, '…', style);
    }
    width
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

impl InventoryMetrics {
    fn slots(self) -> impl ExactSizeIterator<Item = Rect> {
        (0..self.visible_rows * GRID_COLS).map(move |cell| Rect {
            x: self.grid_x0 + (cell % GRID_COLS) as i32 * self.step,
            y: self.grid_y0 + (cell / GRID_COLS) as i32 * self.slot_h,
            w: self.slot_w,
            h: self.slot_h,
        })
    }

    fn hotbar(self) -> [Rect; GRID_COLS] {
        let large = self.detail_h == DETAIL_H_LARGE;
        std::array::from_fn(|index| Rect {
            x: self.grid_x0 + index as i32 * self.step,
            y: self.detail_y + i32::from(large),
            w: self.slot_w,
            h: if large { 4 } else { 3 },
        })
    }
}

#[cfg(test)]
pub fn inventory_slot_rects(cols: usize, rows: usize) -> Vec<Rect> {
    inventory_metrics(cols, rows).slots().collect()
}

pub fn inventory_hotbar_rects(cols: usize, rows: usize) -> [Rect; GRID_COLS] {
    inventory_metrics(cols, rows).hotbar()
}

pub fn inventory_hotbar_at(cols: usize, rows: usize, x: i32, y: i32) -> Option<usize> {
    inventory_hotbar_rects(cols, rows)
        .iter()
        .position(|rect| rect.contains(x, y))
}

pub fn inventory_tab_at(cols: usize, rows: usize, x: i32, y: i32) -> Option<usize> {
    inventory_tab_rects(cols, rows)
        .iter()
        .position(|rect| rect.contains(x, y))
}

pub fn inventory_slot_at(cols: usize, rows: usize, x: i32, y: i32) -> Option<usize> {
    inventory_metrics(cols, rows)
        .slots()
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
pub struct InventoryView<'a> {
    pub search: Option<(&'a str, &'a [BlockId])>,
    pub hover_tab: Option<usize>,
    pub hover_slot: Option<usize>,
    pub carried: Option<BlockId>,
    pub hotbar: [Option<BlockId>; 9],
    pub slot: usize,
    pub tab: usize,
    pub cursor: usize,
    pub scroll_row: usize,
    pub octant: bool,
}

fn slot_icon_dims(block: BlockId, slot_w: i32, slot_h: i32) -> (i32, i32) {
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

pub fn draw_inventory(canvas: &mut Canvas, view: &InventoryView) {
    let cols = canvas.width;
    let rows = canvas.height;
    let w = cols as i32;
    let h = rows as i32;
    canvas.shade_rect_pixels(0, 0, w, h, 0.46, C_INK, 0.56);

    let metrics = inventory_metrics(cols, rows);
    let panel = metrics.panel;
    let tabs = inventory_tab_rects(cols, rows);
    let px = panel.x;
    let body_y = metrics.body_y;
    let tab = view.tab.min(INVENTORY_TAB_COUNT - 1);
    let items = view
        .search
        .map_or_else(|| inventory_tab_items(tab), |(_, items)| items);
    let max_scroll = inventory_scroll_limit(rows, items.len());
    let scroll_row = view.scroll_row.min(max_scroll);
    draw_panel_shell(canvas, px, body_y, panel.w, metrics.body_h);

    let heading = if view.search.is_some() {
        "搜索"
    } else {
        "物品栏"
    };
    canvas.put_text(px + 5, body_y + 1, heading, Style::fg_bold(C_CREAM));
    let total_rows = items.len().div_ceil(GRID_COLS);
    let indicator = if max_scroll > 0 {
        format!(
            "{} 件  ·  {}-{} / {total_rows} 行",
            items.len(),
            scroll_row + 1,
            (scroll_row + metrics.visible_rows).min(total_rows),
        )
    } else {
        format!("{} 件", items.len())
    };
    let indicator_w = Canvas::text_width(&indicator) as i32;
    canvas.put_text(
        px + panel.w - 5 - indicator_w,
        body_y + 1,
        &indicator,
        Style::fg(C_MUTED),
    );
    draw_rule(canvas, px + 3, body_y + 2, panel.w - 6, Style::fg(C_RULE));

    for (index, tab_rect) in tabs.iter().enumerate() {
        draw_inventory_tab(
            canvas,
            *tab_rect,
            INVENTORY_TAB_NAMES[index],
            view.search.is_none() && index == tab,
            view.hover_tab == Some(index),
            body_y,
        );
    }

    let hover_slot = view.hover_slot.filter(|&slot| slot < GRID_COLS);
    let preview = match hover_slot {
        Some(slot) => view.hotbar[slot],
        None => items.get(view.cursor).or_else(|| items.first()).copied(),
    };
    let tx = px + 15;
    let header_w = panel.w - indicator_w - 22;
    if let Some((query, _)) = view.search {
        let field_x = tx - 4;
        let field_w = header_w + 4;
        canvas.fill_rect(field_x, body_y + 1, field_w, 1, C_INPUT_BG);
        let mut tail = query;
        while Canvas::text_width(tail) as i32 > field_w - 3 {
            tail = &tail[tail.chars().next().unwrap().len_utf8()..];
        }
        if tail.is_empty() {
            canvas.put_text(
                field_x + 3,
                body_y + 1,
                "输入中文或英文名称",
                Style::fg(C_DIM),
            );
        } else {
            canvas.put_text(field_x + 1, body_y + 1, tail, Style::fg_bold(C_CREAM));
        }
        canvas.set_cell(
            field_x + 1 + Canvas::text_width(tail) as i32,
            body_y + 1,
            '▏',
            Style::fg(C_AQUA),
        );
    } else if let Some(id) = preview {
        let info = def(id);
        let name_w = draw_text_fitted(
            canvas,
            tx,
            body_y + 1,
            header_w,
            info.name_zh,
            Style::fg_bold(C_GOLD),
            true,
        );
        if header_w - name_w > 8 {
            draw_text_fitted(
                canvas,
                tx + name_w + 2,
                body_y + 1,
                header_w - name_w - 2,
                info.name_en,
                Style::fg(C_DIM),
                true,
            );
        }
    } else if hover_slot.is_some() {
        canvas.put_text(tx, body_y + 1, "空槽", Style::fg(C_DIM));
    }

    for (cell, rect) in metrics.slots().enumerate() {
        let index = scroll_row * GRID_COLS + cell;
        let Some(&id) = items.get(index) else {
            canvas.fill_rect(rect.x, rect.y, rect.w, rect.h, C_SLOT_BOTTOM);
            continue;
        };
        let focused = hover_slot.is_none() && view.cursor == index;
        let equipped = view.hotbar.contains(&Some(id));
        let bg = if focused {
            C_FOCUS
        } else if equipped {
            C_PANEL_HI
        } else {
            C_SLOT_BOTTOM
        };
        canvas.fill_rect(rect.x, rect.y, rect.w, rect.h, bg);
        if !focused && !equipped {
            canvas.fill_rect(rect.x, rect.y, rect.w, 1, C_SLOT_TOP);
        }
        if focused {
            draw_rule(canvas, rect.x + 1, rect.y, rect.w - 2, Style::fg(C_AQUA));
            canvas.set_cell(rect.x, rect.y, '▸', Style::fg_bold(C_AQUA));
        }
        if equipped {
            canvas.set_cell(rect.x + rect.w - 1, rect.y, '●', Style::fg(C_CORAL));
        }
        let (w, h) = slot_icon_dims(id, rect.w, rect.h);
        let bounds = Rect {
            x: rect.x + (rect.w - w) / 2,
            y: rect.y + 1,
            w,
            h,
        };
        draw_block_art(canvas, bounds, id, bg, view.octant);
    }
    if items.is_empty() {
        canvas.put_centered(
            (metrics.grid_y0 + metrics.divider_y) / 2,
            "  没有匹配的方块  ",
            Style::fg(C_MUTED).with_bg(C_PANEL_HI),
        );
    } else if max_scroll != 0 {
        let height = metrics.divider_y - metrics.grid_y0;
        let thumb = (height * metrics.visible_rows as i32 / total_rows as i32).max(1);
        let start = (height - thumb) * scroll_row as i32 / max_scroll as i32;
        for offset in 0..height {
            let color = if (start..start + thumb).contains(&offset) {
                C_AQUA
            } else {
                C_RULE
            };
            canvas.set_cell(
                px + panel.w - 3,
                metrics.grid_y0 + offset,
                '│',
                Style::fg(color),
            );
        }
    }

    let shortcuts = metrics.hotbar();
    let label_y = shortcuts[0].y - 1;
    let left = metrics.grid_x0;
    let last = shortcuts[GRID_COLS - 1];
    let right = last.x + last.w;
    if label_y != metrics.divider_y {
        draw_rule(
            canvas,
            px + 3,
            metrics.divider_y,
            panel.w - 6,
            Style::fg(C_RULE),
        );
    }
    canvas.put_text(left, label_y, "快捷栏", Style::fg_bold(C_CREAM));
    let action = if view.carried.is_some() {
        "点击槽位放入"
    } else if hover_slot.is_some() {
        "点击交换  ·  右键清空"
    } else if view.hotbar.iter().all(Option::is_some) {
        "快捷栏已满  ·  右键清空"
    } else {
        "1–9 指定槽  ·  Enter 装备"
    };
    let action_x = right - Canvas::text_width(action) as i32;
    canvas.put_text(action_x, label_y, action, Style::fg(C_AQUA));
    if let Some(id) = view.carried {
        let held = format!("已拾取  {}", def(id).name_zh);
        draw_text_fitted(
            canvas,
            left + 9,
            label_y,
            action_x - left - 11,
            &held,
            Style::fg_bold(C_GOLD),
            true,
        );
    } else if let (Some(_), Some(id)) = (view.search, preview) {
        draw_text_fitted(
            canvas,
            left + 9,
            label_y,
            action_x - left - 11,
            def(id).name_zh,
            Style::fg_bold(C_GOLD),
            true,
        );
    } else if preview.is_some_and(|id| view.hotbar.contains(&Some(id))) {
        canvas.put_text(left + 9, label_y, "已装备", Style::fg_bold(C_CORAL));
    }
    for (index, rect) in shortcuts.into_iter().enumerate() {
        draw_shortcut(
            canvas,
            rect,
            index,
            view.hotbar[index],
            view.slot == index,
            hover_slot == Some(index),
            view.octant,
        );
    }
    let hint = if view.search.is_some() {
        "方向键选格  ·  滚轮翻行  ·  右键清空  ·  Esc 返回分类"
    } else if right - left >= 88 {
        "/ 搜索 · Tab 切类 · 滚轮/PgUp/PgDn 翻行 · 点击取放 · Shift+左键填空 · 右键清空 · E 返回"
    } else {
        "/ 搜索 · Tab 切类 · PgUp/PgDn · 点击取放 · 右键清空 · E 返回"
    };
    draw_text_fitted(
        canvas,
        left,
        last.y + last.h,
        right - left,
        hint,
        Style::fg(C_MUTED),
        false,
    );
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

    let view_value = format!("{:.0} 格", model.view_distance.clamp(48.0, 160.0));
    let sound_value = if model.sound_on { "开启" } else { "关闭" };
    let filled = ((model.volume.min(100) as usize) * 12 / 100).min(12);
    let volume_value = format!(
        "{}{} {:>3}%",
        "━".repeat(filled),
        "─".repeat(12 - filled),
        model.volume.min(100)
    );
    let labels = ["视距", "渲染精度", "声音", "音量", "本地材质"];
    let values = [
        view_value.as_str(),
        model.quality,
        sound_value,
        volume_value.as_str(),
        model.pack,
    ];
    for (index, rect) in rects.into_iter().enumerate() {
        let selected = index == model.selection;
        let label_style = if selected {
            draw_focus_row(canvas, rect.x, rect.y, rect.w);
            Style::fg_bold(C_CREAM)
        } else {
            Style::fg(C_MUTED)
        };
        canvas.put_text(rect.x + 5, rect.y, labels[index], label_style);

        // Fit before right-aligning, and keep both arrows outside the fitted value
        // so even a long CJK material-pack name stays inside its own column.
        let value_right = rect.x + rect.w - 3;
        let (value, value_w, truncated) = fitted_prefix(values[index], rect.w - 22, true);
        let value_x = value_right - value_w - 2;
        let value_style = Style::fg_bold(C_GOLD);
        canvas.put_text(value_x - 2, rect.y, "‹ ", value_style);
        canvas.put_text(value_x, rect.y, value, value_style);
        if truncated {
            canvas.set_cell(value_right - 3, rect.y, '…', value_style);
        }
        canvas.put_text(value_right - 2, rect.y, " ›", value_style);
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
    let hint = "Tab 补全  ·  ↑↓ 历史";
    let hint_x = px + panel.w - COMMAND_INNER_PAD - Canvas::text_width(hint) as i32;
    canvas.put_text(hint_x, py, hint, Style::fg(C_MUTED));

    if shown == 0 {
        let empty_y = py + 1;
        canvas.fill_rect(inner_x, empty_y, inner_w, 1, C_PANEL_ROW);
        canvas.put_text(inner_x + 2, empty_y, "没有匹配的指令", Style::fg(C_DIM));
    } else {
        let text_x = inner_x + 3;
        let text_max_w = (inner_w - 5).max(0);
        for (i, (rect, suggestion)) in suggestion_rects.iter().zip(model.suggestions).enumerate() {
            let y = rect.y;
            let focused = model.hover == Some(i);
            let usage_style = if focused {
                draw_focus_row(canvas, rect.x, y, rect.w);
                Style::fg_bold(C_CREAM)
            } else {
                if i % 2 == 0 {
                    canvas.fill_rect(rect.x, y, rect.w, rect.h, C_PANEL_ROW);
                }
                Style::fg_bold(C_GOLD)
            };
            let summary_style = Style::fg(C_MUTED);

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
