use super::*;
use crate::block::{COAL_ORE, GRASS, SNOW, STONE};

fn test_canvas(width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    for y in 0..height {
        for x in 0..width {
            canvas.put_halfblock(x as i32, y as i32, [70, 120, 160], [30, 70, 100]);
        }
    }
    canvas
}

fn cell_at(canvas: &Canvas, x: i32, y: i32) -> crate::ui::Cell {
    canvas.cells[y as usize * canvas.width + x as usize]
}

fn cells_to_text(canvas: &Canvas, y: i32, x0: i32, x1: i32) -> String {
    let mut out = String::new();
    for x in x0..x1 {
        let cell = cell_at(canvas, x, y);
        if cell.cont {
            continue;
        }
        out.push(cell.ch);
    }
    out
}

fn assert_wide_invariants(canvas: &Canvas) {
    for y in 0..canvas.height {
        for x in 0..canvas.width {
            let cell = canvas.cells[y * canvas.width + x];
            if cell.wide {
                assert_eq!(char_width(cell.ch), 2);
                assert!(!cell.cont);
                assert!(x + 1 < canvas.width);
                assert!(canvas.cells[y * canvas.width + x + 1].cont);
            }
            if cell.cont {
                assert!(x > 0);
                assert!(canvas.cells[y * canvas.width + x - 1].wide);
                assert_eq!(cell.ch, ' ');
            }
        }
    }
}

fn assert_rects_inside(rects: &[Rect], panel: Rect) {
    for (i, rect) in rects.iter().enumerate() {
        assert!(rect.w > 0 && rect.h > 0, "rect {i} is empty: {rect:?}");
        assert!(rect.x >= panel.x, "rect {i} starts left of panel");
        assert!(rect.y >= panel.y, "rect {i} starts above panel");
        assert!(
            rect.x + rect.w <= panel.x + panel.w,
            "rect {i} exceeds right edge"
        );
        assert!(
            rect.y + rect.h <= panel.y + panel.h,
            "rect {i} exceeds bottom edge"
        );
        assert!(panel.contains(rect.x, rect.y));
        assert!(panel.contains(rect.x + rect.w - 1, rect.y + rect.h - 1));
    }
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let a = rects[i];
            let b = rects[j];
            let overlap_x = a.x < b.x + b.w && b.x < a.x + a.w;
            let overlap_y = a.y < b.y + b.h && b.y < a.y + a.h;
            assert!(
                !(overlap_x && overlap_y),
                "rects {i} and {j} overlap: {a:?} {b:?}"
            );
        }
    }
}

fn sample_suggestions() -> Vec<CommandSuggestion<'static>> {
    vec![
        CommandSuggestion {
            usage: "/help",
            summary: "打开操作与指令说明",
        },
        CommandSuggestion {
            usage: "/time set <hour|day|noon|night>",
            summary: "设置世界时间，可使用 0-24、day、noon、night 等参数",
        },
        CommandSuggestion {
            usage: "/time add <hours>",
            summary: "快进或回退世界时间",
        },
        CommandSuggestion {
            usage: "/time freeze [on|off]",
            summary: "冻结或恢复时间流动",
        },
        CommandSuggestion {
            usage: "/tp <x> <y> <z>",
            summary: "传送到指定坐标",
        },
        CommandSuggestion {
            usage: "/tp spawn",
            summary: "返回出生点",
        },
        CommandSuggestion {
            usage: "/fly [on|off]",
            summary: "切换行走与飞行模式",
        },
        CommandSuggestion {
            usage: "/give <block> [count]",
            summary: "获得指定方块",
        },
        CommandSuggestion {
            usage: "/fill <x1> <y1> <z1> <x2> <y2> <z2> <block>",
            summary: "填充一个区域",
        },
    ]
}

#[test]
fn rect_contains_is_top_left_inclusive_and_bottom_right_exclusive() {
    let rect = Rect {
        x: 3,
        y: 4,
        w: 5,
        h: 2,
    };
    assert!(!rect.contains(2, 4));
    assert!(!rect.contains(3, 3));
    assert!(rect.contains(3, 4));
    assert!(rect.contains(7, 5));
    assert!(!rect.contains(8, 5));
    assert!(!rect.contains(7, 6));
}

#[test]
fn layout_rects_match_panels_and_do_not_overlap() {
    for (cols, rows) in [(80usize, 24usize), (120, 36), (140, 40), (160, 45)] {
        let inv_panel = inventory_panel_rect(cols, rows);
        let inv_w = cols
            .saturating_sub(8)
            .clamp(INVENTORY_PANEL_MIN_W, INVENTORY_PANEL_MAX_W) as i32;
        let (slot_h, detail_h, visible_rows) = if rows >= 39 {
            (SLOT_H_LARGE, DETAIL_H_LARGE, GRID_ROWS_WIDE)
        } else if rows >= 32 {
            (SLOT_H_COMPACT, DETAIL_H_COMPACT, GRID_ROWS_WIDE)
        } else {
            (SLOT_H_COMPACT, DETAIL_H_COMPACT, GRID_ROWS_SHORT)
        };
        let inv_h = INVENTORY_TAB_H + 5 + slot_h * visible_rows as i32 + detail_h;
        let inv_x = (cols as i32 - inv_w) / 2;
        let inv_y = (rows as i32 - inv_h) / 2;
        assert_eq!(
            inv_panel,
            Rect {
                x: inv_x,
                y: inv_y,
                w: inv_w,
                h: inv_h
            }
        );
        assert!(inv_panel.y >= 0 && inv_panel.y + inv_panel.h <= rows as i32);
        let tabs = inventory_tab_rects(cols, rows);
        assert_eq!(tabs.len(), INVENTORY_TAB_COUNT);
        assert_rects_inside(&tabs, inv_panel);
        for (index, tab) in tabs.iter().enumerate() {
            assert!((INVENTORY_TAB_MIN_W..=INVENTORY_TAB_MAX_W).contains(&tab.w));
            assert!(tab.w >= 2 + Canvas::text_width(INVENTORY_TAB_NAMES[index]) as i32);
            assert_eq!(tab.h, 3);
            if index > 0 {
                assert!(tabs[index - 1].x + tabs[index - 1].w <= tab.x);
            }
        }
        assert_eq!(
            inventory_tab_at(cols, rows, tabs[3].x, tabs[3].y + 2),
            Some(3)
        );
        let slots = inventory_slot_rects(cols, rows);
        assert_eq!(slots.len(), visible_rows * GRID_COLS);
        assert_rects_inside(&slots, inv_panel);
        let bar = inventory_hotbar_rects(cols, rows);
        assert_rects_inside(&bar, inv_panel);
        for rect in bar {
            assert!(rect.y > slots.last().unwrap().y + slot_h - 1);
            assert_eq!(inventory_slot_at(cols, rows, rect.x, rect.y), None);
        }
        let step = slots[1].x - slots[0].x;
        assert!((7..=13).contains(&step));
        for row in 0..visible_rows {
            for col in 0..GRID_COLS {
                let rect = slots[row * GRID_COLS + col];
                assert_eq!(rect.w, step - 1);
                assert_eq!(rect.h, slot_h);
                assert_eq!(rect.x, slots[0].x + col as i32 * step);
                assert_eq!(rect.y, inv_y + INVENTORY_TAB_H + 3 + row as i32 * slot_h);
                for tab in &tabs {
                    let overlap_x = tab.x < rect.x + rect.w && rect.x < tab.x + tab.w;
                    let overlap_y = tab.y < rect.y + rect.h && rect.y < tab.y + tab.h;
                    assert!(!(overlap_x && overlap_y));
                }
            }
        }
        assert_eq!(
            inventory_slot_at(cols, rows, slots[10].x + 1, slots[10].y + 1),
            Some(10)
        );
        if cols >= 140 {
            assert_eq!(inv_panel.w, 128);
            assert_eq!(slots[0].w, 12);
        }
        if cols == 80 {
            assert_eq!(inv_panel.w, 76);
            assert_eq!(slots[0].w, 6);
            assert_eq!(slots.len(), 27);
        }
        if rows >= 39 {
            assert_eq!(slots.len(), 45);
            assert_eq!(slot_h, 5);
            assert_eq!(inv_panel.h, 38);
        }
        if rows == 36 {
            assert_eq!(slots.len(), 45);
            assert_eq!(slot_h, 4);
            assert_eq!(inv_panel.h, 31);
        }

        let cmd_panel = command_panel_rect(cols, rows);
        let cmd_w = (cols - 4).clamp(76, 100) as i32;
        let cmd_x = (cols as i32 - cmd_w) / 2;
        let cmd_y = rows as i32 - 23;
        assert_eq!(
            cmd_panel,
            Rect {
                x: cmd_x,
                y: cmd_y,
                w: cmd_w,
                h: 22
            }
        );
        assert!(cmd_panel.y + cmd_panel.h <= rows as i32);
        let inner_x = cmd_x + 4;
        let inner_w = cmd_w - 8;
        for count in [0usize, 1, 5, 9, 12, 17, 20] {
            let rects = command_suggestion_rects(cols, rows, count);
            assert_eq!(rects.len(), count.min(18));
            assert_rects_inside(&rects, cmd_panel);
            for (i, rect) in rects.iter().enumerate() {
                assert_eq!(
                    *rect,
                    Rect {
                        x: inner_x,
                        y: cmd_y + 1 + i as i32,
                        w: inner_w,
                        h: 1
                    }
                );
            }
        }
    }
}

#[test]
fn tiny_and_odd_sizes_are_stable_without_panicking() {
    for (cols, rows) in [
        (0usize, 0usize),
        (1, 1),
        (20, 5),
        (79, 23),
        (81, 25),
        (200, 60),
    ] {
        let inv_panel = inventory_panel_rect(cols, rows);
        assert!((76..=128).contains(&inv_panel.w));
        assert!([23, 31, 38].contains(&inv_panel.h));
        assert_eq!(inventory_tab_rects(cols, rows).len(), INVENTORY_TAB_COUNT);
        let slots = inventory_slot_rects(cols, rows);
        assert_eq!(slots.len(), inventory_visible_rows(rows) * GRID_COLS);
        let cmd_panel = command_panel_rect(cols, rows);
        assert!((76..=100).contains(&cmd_panel.w));
        assert_eq!(cmd_panel.h, 22);
        assert_eq!(command_suggestion_rects(cols, rows, 20).len(), 18);

        let mut canvas = Canvas::new(cols, rows);
        for (tab, cursor, octant) in [(0, 1, true), (2, 12, false), (3, 0, true)] {
            draw_inventory(
                &mut canvas,
                &InventoryView {
                    search: None,
                    hover_slot: None,
                    carried: None,
                    hover_tab: Some(2),
                    hotbar: [Some(GRASS); 9],
                    slot: 0,
                    tab,
                    cursor,
                    scroll_row: 1,
                    octant,
                },
            );
        }
        draw_command(
            &mut canvas,
            &CommandViewModel {
                input: "/时间 黄昏",
                cursor_chars: 3,
                suggestions: &sample_suggestions(),
                hover: Some(0),
                feedback: Some("未知指令"),
            },
        );
    }
}

#[test]
fn inventory_draws_all_tabs_labels_and_info_for_every_hover() {
    let items = inventory_tab_items(2);
    let indicator_cases = [
        None,
        Some(0),
        Some(7),
        Some(10),
        Some(26),
        Some(44),
        Some(items.len()),
        Some(999),
    ];
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        for hover in indicator_cases {
            let mut canvas = test_canvas(cols, rows);
            draw_inventory(
                &mut canvas,
                &InventoryView {
                    search: None,
                    hover_slot: None,
                    carried: None,
                    hover_tab: Some(3),
                    hotbar: [Some(GRASS); 9],
                    slot: 0,
                    tab: 2,
                    cursor: hover.unwrap_or(0),
                    scroll_row: 0,
                    octant: true,
                },
            );
            let ansi = canvas.to_ansi(false);
            assert!(ansi.contains("物品栏"));
            for tab_name in INVENTORY_TAB_NAMES {
                assert!(
                    ansi.contains(tab_name),
                    "missing tab label {tab_name} at {cols}x{rows}"
                );
            }
            assert!(ansi.contains('▀') || ansi.contains('█'));
            assert!(!ansi.contains("INVENTORY"));
            assert!(!ansi.contains("E / Esc"));
            assert_eq!(ansi.matches("\r\n").count(), rows - 1);
            assert_wide_invariants(&canvas);

            let expected_block = hover
                .and_then(|index| items.get(index).copied())
                .unwrap_or(GRASS);
            let info = def(expected_block);
            assert!(
                ansi.contains(info.name_zh),
                "missing zh name {} for hover {hover:?}",
                info.name_zh
            );
            assert!(ansi.contains(INVENTORY_TAB_NAMES[2]));

            let panel = inventory_panel_rect(cols, rows);
            let tabs = inventory_tab_rects(cols, rows);
            let slots = inventory_slot_rects(cols, rows);
            assert_rects_inside(&tabs, panel);
            assert_rects_inside(&slots, panel);
            for y in 0..rows as i32 {
                for x in 0..cols as i32 {
                    if !panel.contains(x, y) {
                        assert_eq!(
                            cell_at(&canvas, x, y).ch,
                            '▀',
                            "inventory drew outside panel at {x},{y}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn inventory_marks_equipped_hovered_and_hovered_tab() {
    let cols = 160;
    let rows = 45;
    let items = inventory_tab_items(2);
    let grass_index = items.iter().position(|&block| block == GRASS).unwrap();
    let stone_index = items.iter().position(|&block| block == STONE).unwrap();
    let coal_ore_index = items.iter().position(|&block| block == COAL_ORE).unwrap();
    let snow_index = items.iter().position(|&block| block == SNOW).unwrap();
    let slots = inventory_slot_rects(cols, rows);
    let tabs = inventory_tab_rects(cols, rows);
    let panel = inventory_panel_rect(cols, rows);
    let mut canvas = test_canvas(cols, rows);
    draw_inventory(
        &mut canvas,
        &InventoryView {
            search: None,
            hover_slot: None,
            carried: None,
            hover_tab: Some(1),
            hotbar: [Some(GRASS); 9],
            slot: 0,
            tab: 2,
            cursor: coal_ore_index,
            scroll_row: 0,
            octant: true,
        },
    );

    let equipped = slots[grass_index];
    let equipped_indicator = cell_at(&canvas, equipped.x + equipped.w - 1, equipped.y);
    assert_eq!(equipped_indicator.ch, '●');
    assert_eq!(equipped_indicator.fg, C_CORAL);
    assert_eq!(equipped_indicator.bg, C_PANEL_HI);
    assert_eq!(cell_at(&canvas, equipped.x + 1, equipped.y).ch, ' ');

    let hovered = slots[coal_ore_index];
    let focus_indicator = cell_at(&canvas, hovered.x, hovered.y);
    assert_eq!(focus_indicator.ch, '▸');
    assert_eq!(focus_indicator.fg, C_AQUA);
    assert_eq!(focus_indicator.bg, C_FOCUS);
    assert_eq!(cell_at(&canvas, hovered.x + 1, hovered.y).fg, C_AQUA);

    let normal = slots[stone_index];
    assert_eq!(cell_at(&canvas, normal.x, normal.y).bg, C_SLOT_TOP);
    assert_eq!(
        cell_at(&canvas, normal.x + normal.w - 2, normal.y + 2).bg,
        C_SLOT_BOTTOM
    );
    // 第二行确实有独立槽位与物品（雪块位于 Natural 第 2 行首格）。
    let second_row = slots[9];
    assert_eq!(second_row.y, slots[0].y + SLOT_H_LARGE);
    assert_eq!(snow_index, 9);
    // Only the actual hotbar carries number bindings.
    assert_eq!(cell_at(&canvas, second_row.x + 1, second_row.y).ch, ' ');
    let bar = inventory_hotbar_rects(cols, rows);
    for (index, rect) in bar.into_iter().enumerate() {
        assert_eq!(
            cell_at(&canvas, rect.x, rect.y).ch,
            char::from(b'1' + index as u8)
        );
        assert_eq!(inventory_hotbar_at(cols, rows, rect.x, rect.y), Some(index));
    }
    let second_icon_x = second_row.x + (second_row.w - 7) / 2;
    assert!((second_row.y + 1..second_row.y + 5)
        .any(|y| { (second_icon_x..second_icon_x + 7).any(|x| cell_at(&canvas, x, y).ch != ' ') }));

    // Active tab merges into the panel; hovered tab gets a bright fill.
    let active = tabs[2];
    assert!(cell_at(&canvas, active.x + 1, active.y).fg == C_CORAL);
    assert_eq!(cell_at(&canvas, active.x + 1, active.y + 2).bg, C_PANEL);
    let hover_tab = tabs[1];
    let hover_top = cell_at(&canvas, hover_tab.x + 1, hover_tab.y + 1);
    assert_eq!(hover_top.bg, C_PANEL_HI);
    assert_eq!(hover_top.fg, C_GOLD);
    assert_eq!(hover_top.ch, '─');
    assert!(panel.contains(active.x, active.y));

    // Wide slots render crisp octant glyphs for the 3D cube instead of blurry halfblocks.
    let icon_x = equipped.x + (equipped.w - 7) / 2;
    let mut colored = 0;
    let mut non_halfblock = 0;
    for y in equipped.y + 1..equipped.y + 5 {
        for x in icon_x..icon_x + 7 {
            let glyph = cell_at(&canvas, x, y).ch;
            if glyph != ' ' {
                colored += 1;
            }
            if glyph != ' ' && glyph != '▀' && glyph != '█' {
                non_halfblock += 1;
            }
        }
    }
    assert!(
        colored >= 14,
        "cube icon should fill most of the 7x4 cell grid"
    );
    assert!(
        non_halfblock > 0,
        "cube icon should use crisp 2x4 octant glyphs"
    );

    let mut both = test_canvas(cols, rows);
    draw_inventory(
        &mut both,
        &InventoryView {
            search: None,
            hover_slot: None,
            carried: None,
            hover_tab: None,
            hotbar: [Some(GRASS); 9],
            slot: 0,
            tab: 2,
            cursor: grass_index,
            scroll_row: 0,
            octant: true,
        },
    );
    assert_eq!(cell_at(&both, equipped.x, equipped.y).ch, '▸');
    let both_equipped = cell_at(&both, equipped.x + equipped.w - 1, equipped.y);
    assert_eq!(both_equipped.ch, '●');
    assert_eq!(both_equipped.fg, C_CORAL);
    assert_eq!(both_equipped.bg, C_FOCUS);
}

#[test]
fn inventory_renders_every_block_icon_tab_and_glyph_mode() {
    for (cols, rows) in [(160usize, 45usize), (80, 24)] {
        let slots = inventory_slot_rects(cols, rows);
        let visible_rows = inventory_visible_rows(rows);
        let slot_w = slots[0].w;
        let slot_h = slots[0].h;
        for (tab, tab_name) in INVENTORY_TAB_NAMES.iter().enumerate() {
            let items = inventory_tab_items(tab);
            for (item_index, &block) in items.iter().enumerate() {
                let row = item_index / GRID_COLS;
                let col = item_index % GRID_COLS;
                let scroll_row = row.saturating_sub(visible_rows - 1);
                let rect = slots[(row - scroll_row) * GRID_COLS + col];
                let mut canvas = test_canvas(cols, rows);
                draw_inventory(
                    &mut canvas,
                    &InventoryView {
                        search: None,
                        hover_slot: None,
                        carried: None,
                        hover_tab: None,
                        hotbar: [Some(block); 9],
                        slot: 0,
                        tab,
                        cursor: item_index,
                        scroll_row,
                        octant: true,
                    },
                );
                let plant = is_environment_plant(block);
                let (icon_cols, icon_rows) = if slot_w >= 10 && slot_h >= 5 {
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
                };
                let icon_x = rect.x + (rect.w - icon_cols) / 2;
                let mut visible = 0;
                let mut crisp = 0;
                for y in rect.y + 1..rect.y + 1 + icon_rows {
                    for x in icon_x..icon_x + icon_cols {
                        let glyph = cell_at(&canvas, x, y).ch;
                        if glyph != ' ' {
                            visible += 1;
                        }
                        if glyph != ' ' && glyph != '▀' && glyph != '█' {
                            crisp += 1;
                        }
                    }
                }
                let min_visible = if slot_w >= 10 { 10 } else { 6 };
                assert!(
                    visible >= min_visible,
                    "block {block} in {tab_name} rendered too few icon cells: {visible}"
                );
                assert!(
                    crisp > 0,
                    "block {block} in {tab_name} should use crisp octant glyphs"
                );
                let ansi = canvas.to_ansi(false);
                assert!(ansi.contains(def(block).name_zh));
                assert!(ansi.contains(tab_name));
                assert_wide_invariants(&canvas);
            }
        }
    }

    let cols = 160;
    let rows = 45;
    let slots = inventory_slot_rects(cols, rows);
    let mut plain = test_canvas(cols, rows);
    draw_inventory(
        &mut plain,
        &InventoryView {
            search: None,
            hover_slot: None,
            carried: None,
            hover_tab: None,
            hotbar: [Some(GRASS); 9],
            slot: 0,
            tab: 2,
            cursor: 0,
            scroll_row: 0,
            octant: false,
        },
    );
    let rect = slots[0];
    for y in rect.y + 1..rect.y + 5 {
        for x in rect.x + 2..rect.x + 9 {
            let glyph = cell_at(&plain, x, y).ch;
            assert!(glyph == '▀' || glyph == ' ');
        }
    }
}

#[test]
fn inventory_compact_layout_scrolls_rows_and_reports_range() {
    let cols = 80;
    let rows = 24;
    let items = inventory_tab_items(2);
    let total_rows = items.len().div_ceil(9);
    assert!(total_rows > 5);
    assert_eq!(inventory_visible_rows(rows), 3);
    assert_eq!(inventory_scroll_limit(rows, items.len()), total_rows - 3);
    let cursor = 36;
    let mut canvas = test_canvas(cols, rows);
    draw_inventory(
        &mut canvas,
        &InventoryView {
            search: None,
            hover_slot: None,
            carried: None,
            hover_tab: None,
            hotbar: [Some(GRASS); 9],
            slot: 0,
            tab: 2,
            cursor,
            scroll_row: 2,
            octant: true,
        },
    );
    let ansi = canvas.to_ansi(false);
    assert!(ansi.contains(&format!("{} 件  ·  3-5 / {total_rows} 行", items.len(),)));
    assert!(ansi.contains(def(items[cursor]).name_zh));
    let slots = inventory_slot_rects(cols, rows);
    assert_eq!(slots.len(), 27);
    let first = slots[0];
    let mut rendered = false;
    let icon_x = first.x;
    for y in first.y + 1..first.y + 4 {
        for x in icon_x..icon_x + 5 {
            if cell_at(&canvas, x, y).ch != ' ' {
                rendered = true;
            }
        }
    }
    assert!(rendered, "scrolled first row should draw the visible item");
}

#[test]
fn command_draws_all_input_shapes_with_cursor_inside_input_row() {
    let suggestions = sample_suggestions();
    let long_zh: String = "时间设置".repeat(10);
    let long_input = format!("/{long_zh}");
    let long_len = long_input.chars().count();
    let cases: Vec<(String, usize)> = vec![
        (String::new(), 0),
        ("/".to_string(), 1),
        ("/time set 18".to_string(), 12),
        ("/time set 18".to_string(), 5),
        ("/时间 黄昏".to_string(), 0),
        ("/时间 黄昏".to_string(), 3),
        ("/时间 黄昏".to_string(), 6),
        ("/时间 黄昏 time 18".to_string(), 9),
        ("/全角ＡＢＣ１２３".to_string(), 4),
        ("/emoji 😀🚀 测试".to_string(), 9),
        (long_input.clone(), long_len),
        (long_input.clone(), long_len / 2),
        ("/混合 CJK 与 ASCII 指令 abc 中文".to_string(), 15),
    ];

    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let panel = command_panel_rect(cols, rows);
        let input_y = panel.y + 19;
        let inner_x = panel.x + 4;
        let inner_w = panel.w - 8;
        let slot_x0 = inner_x - 1;
        let slot_w = inner_w + 2;
        let text_x0 = inner_x + 2;
        let usable_w = inner_w - 3;
        for (input, cursor) in &cases {
            for count in [0usize, 1, 9] {
                let slice = &suggestions[..count];
                let hover = if count > 0 { Some(count - 1) } else { None };
                let mut canvas = test_canvas(cols, rows);
                let model = CommandViewModel {
                    input: input.as_str(),
                    cursor_chars: *cursor,
                    suggestions: slice,
                    hover,
                    feedback: None,
                };
                draw_command(&mut canvas, &model);
                let ansi = canvas.to_ansi(false);
                assert_eq!(ansi.matches("\r\n").count(), rows - 1);
                assert_wide_invariants(&canvas);
                assert!(ansi.contains('█'));
                if count == 0 {
                    assert!(ansi.contains("没有匹配的指令"));
                } else {
                    assert!(ansi.contains(slice[0].usage));
                }

                let mut cursor_x = None;
                for x in text_x0..text_x0 + usable_w {
                    let cell = cell_at(&canvas, x, input_y);
                    assert!(x < slot_x0 + slot_w, "input glyph overflowed slot");
                    if cell.ch == '█' && cell.fg == C_CREAM && cell.bg == C_CREAM {
                        assert!(cursor_x.is_none(), "multiple cursor cells for {input:?}");
                        cursor_x = Some(x);
                    }
                }
                let cursor_x = cursor_x.unwrap_or_else(|| panic!("no cursor for {input:?}"));
                assert!(cursor_x >= text_x0);
                assert!(cursor_x < text_x0 + usable_w);

                if input.is_empty() {
                    assert_eq!(cursor_x, text_x0);
                    assert_eq!(
                        cells_to_text(&canvas, input_y, text_x0 + 1, text_x0 + 1 + 27),
                        "输入指令，例如 /time set 18"
                    );
                } else if *cursor == input.chars().count() {
                    let chars: Vec<char> = input.chars().collect();
                    let widths: Vec<i32> = chars.iter().map(|&ch| char_width(ch) as i32).collect();
                    let mut head_w = widths.iter().sum::<i32>();
                    let mut start = 0usize;
                    while start < chars.len() && head_w + 1 > usable_w {
                        head_w -= widths[start];
                        start += 1;
                    }
                    assert_eq!(cursor_x, text_x0 + head_w);
                    let expected: String = chars[start..].iter().collect();
                    assert_eq!(cells_to_text(&canvas, input_y, text_x0, cursor_x), expected);
                    assert!(head_w < usable_w);
                }

                for x in panel.x + 1..slot_x0 {
                    let cell = cell_at(&canvas, x, input_y);
                    assert_eq!(cell.ch, ' ');
                    assert_eq!(cell.bg, C_PANEL);
                }
                for x in slot_x0 + slot_w..panel.x + panel.w - 1 {
                    let cell = cell_at(&canvas, x, input_y);
                    assert_eq!(cell.ch, ' ');
                    assert_eq!(cell.bg, C_PANEL);
                }
                for y in 0..rows as i32 {
                    for x in 0..cols as i32 {
                        if !panel.contains(x, y) {
                            assert_eq!(
                                cell_at(&canvas, x, y).ch,
                                '▀',
                                "command overlay drew outside panel at {x},{y}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn command_cursor_tracks_widths_for_cjk_and_mixed_text() {
    let suggestions = sample_suggestions();
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let panel = command_panel_rect(cols, rows);
        let input_y = panel.y + 19;
        let inner_x = panel.x + 4;
        let inner_w = panel.w - 8;
        let text_x0 = inner_x + 2;
        let usable_w = inner_w - 3;

        let input = "/时间 黄昏 time 18";
        let chars: Vec<char> = input.chars().collect();
        for cursor in 0..=chars.len() {
            let mut canvas = test_canvas(cols, rows);
            draw_command(
                &mut canvas,
                &CommandViewModel {
                    input,
                    cursor_chars: cursor,
                    suggestions: &suggestions,
                    hover: Some(1),
                    feedback: None,
                },
            );
            assert_wide_invariants(&canvas);
            let expected_off: i32 = chars[..cursor]
                .iter()
                .map(|&ch| char_width(ch) as i32)
                .sum();
            let cursor_x = text_x0 + expected_off;
            let cell = cell_at(&canvas, cursor_x, input_y);
            assert_eq!(cell.ch, '█', "cursor {cursor} missing at {cursor_x}");
            assert_eq!(cell.fg, C_CREAM);
            assert_eq!(cell.bg, C_CREAM);
            assert!(expected_off < usable_w);
            let head: String = chars[..cursor].iter().collect();
            assert_eq!(cells_to_text(&canvas, input_y, text_x0, cursor_x), head);
            let tail_expected: String = chars[cursor..].iter().collect();
            let tail_budget = usable_w - expected_off - 1;
            let tail_shown =
                cells_to_text(&canvas, input_y, cursor_x + 1, cursor_x + 1 + tail_budget);
            assert_eq!(tail_shown.trim_end_matches(' '), tail_expected);
        }
    }
}

#[test]
fn command_long_chinese_input_scrolls_to_show_cursor() {
    let input: String = format!("/{}", "潮汐与月光".repeat(14));
    let total_chars = input.chars().count();
    let chars: Vec<char> = input.chars().collect();
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let panel = command_panel_rect(cols, rows);
        let inner_x = panel.x + 4;
        let inner_w = panel.w - 8;
        let input_y = panel.y + 19;
        let text_x0 = inner_x + 2;
        let usable_w = (inner_w - 3) as usize;
        for cursor in [total_chars, total_chars / 2, total_chars - 1, 12, 1] {
            let mut canvas = test_canvas(cols, rows);
            draw_command(
                &mut canvas,
                &CommandViewModel {
                    input: &input,
                    cursor_chars: cursor,
                    suggestions: &[],
                    hover: None,
                    feedback: Some("指令过长"),
                },
            );
            assert_wide_invariants(&canvas);
            let mut cursor_x = None;
            for x in text_x0..text_x0 + usable_w as i32 {
                let cell = cell_at(&canvas, x, input_y);
                if cell.ch == '█' && cell.fg == C_CREAM && cell.bg == C_CREAM {
                    assert!(cursor_x.is_none());
                    cursor_x = Some(x);
                }
            }
            let cursor_x = cursor_x.expect("scrolled cursor must stay visible");
            assert!(cursor_x >= text_x0 && cursor_x < text_x0 + usable_w as i32);

            let head_w: usize = chars[..cursor].iter().map(|&ch| char_width(ch)).sum();
            let mut start = 0usize;
            let mut visible_head_w = head_w;
            while start < cursor && visible_head_w + 1 > usable_w {
                visible_head_w -= char_width(chars[start]);
                start += 1;
            }
            assert_eq!(cursor_x, text_x0 + visible_head_w as i32);
            let expected_head: String = chars[start..cursor].iter().collect();
            assert_eq!(
                cells_to_text(&canvas, input_y, text_x0, cursor_x),
                expected_head
            );
            assert!(visible_head_w < usable_w);
        }
    }
}

#[test]
fn command_handles_hover_feedback_and_clipping() {
    let suggestions = sample_suggestions();
    let long_feedback =
        "未知指令：请检查参数与用法，这条错误反馈故意写得很长以验证它会被安全裁剪而不会溢出面板、覆盖输入行或换行显示";
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let panel = command_panel_rect(cols, rows);
        for count in [0usize, 1, 3, 9] {
            let slice = &suggestions[..count];
            for hover in [None, Some(0), Some(1), Some(2), Some(8), Some(42)] {
                for feedback in [None, Some("未知指令，请检查用法"), Some(long_feedback)]
                {
                    let mut canvas = test_canvas(cols, rows);
                    draw_command(
                        &mut canvas,
                        &CommandViewModel {
                            input: "/give 苔石",
                            cursor_chars: 8,
                            suggestions: slice,
                            hover,
                            feedback,
                        },
                    );
                    let ansi = canvas.to_ansi(false);
                    assert_eq!(ansi.matches("\r\n").count(), rows - 1);
                    assert_wide_invariants(&canvas);
                    if let Some(text) = feedback {
                        if text.chars().count() <= 20 {
                            assert!(ansi.contains(text));
                        } else {
                            assert!(ansi.contains('…'));
                        }
                    } else {
                        assert!(!ansi.contains("Enter"));
                        assert!(!ansi.contains("Esc"));
                    }
                    for y in 0..rows as i32 {
                        for x in 0..cols as i32 {
                            if !panel.contains(x, y) {
                                assert_eq!(cell_at(&canvas, x, y).ch, '▀');
                            }
                        }
                    }
                    let rects = command_suggestion_rects(cols, rows, count);
                    for rect in &rects {
                        for x in panel.x + 1..rect.x {
                            let cell = cell_at(&canvas, x, rect.y);
                            assert_eq!(cell.ch, ' ');
                            assert_eq!(cell.bg, C_PANEL);
                        }
                        for x in rect.x + rect.w..panel.x + panel.w - 1 {
                            let cell = cell_at(&canvas, x, rect.y);
                            assert_eq!(cell.ch, ' ');
                            assert_eq!(cell.bg, C_PANEL);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn command_hover_row_and_hit_rects_match() {
    let suggestions = sample_suggestions();
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let panel = command_panel_rect(cols, rows);
        let rects = command_suggestion_rects(cols, rows, suggestions.len());
        assert_eq!(rects.len(), suggestions.len());

        let third = rects[2];
        let center_x = third.x + third.w / 2;
        let center_y = third.y;
        assert!(third.contains(center_x, center_y));
        assert!(panel.contains(center_x, center_y));
        assert!(!third.contains(third.x + third.w, third.y));
        assert!(!third.contains(third.x, third.y + 1));

        let mut canvas = test_canvas(cols, rows);
        draw_command(
            &mut canvas,
            &CommandViewModel {
                input: "/time",
                cursor_chars: 5,
                suggestions: &suggestions,
                hover: Some(2),
                feedback: None,
            },
        );
        for x in third.x..third.x + third.w {
            let cell = cell_at(&canvas, x, center_y);
            assert_eq!(cell.bg, C_FOCUS, "hovered row bg mismatch at x={x}");
        }
        let second = rects[1];
        assert_eq!(cell_at(&canvas, third.x + 1, third.y).ch, '▸');
        assert!(
            (second.x..second.x + second.w).all(|x| cell_at(&canvas, x, second.y).bg != C_FOCUS)
        );
        assert!(canvas.to_ansi(false).contains(suggestions[2].usage));

        let mut first_canvas = test_canvas(cols, rows);
        draw_command(
            &mut first_canvas,
            &CommandViewModel {
                input: "/help",
                cursor_chars: 5,
                suggestions: &suggestions,
                hover: Some(0),
                feedback: None,
            },
        );
        let first = rects[0];
        for x in first.x..first.x + first.w {
            assert_eq!(cell_at(&first_canvas, x, first.y).bg, C_FOCUS);
        }
        assert!(first.contains(first.x, first.y));
    }
}

#[test]
fn inventory_hit_rects_match_drawn_hover_slot_and_tab() {
    let cols = 160;
    let rows = 45;
    let slots = inventory_slot_rects(cols, rows);
    let cell = 10;
    let rect = slots[cell];
    let center_x = rect.x + rect.w / 2;
    let center_y = rect.y + rect.h / 2;
    assert!(rect.contains(center_x, center_y));
    assert!(!rect.contains(rect.x - 1, center_y));
    assert!(!rect.contains(rect.x, rect.y + rect.h));
    assert_eq!(
        inventory_slot_at(cols, rows, center_x, center_y),
        Some(cell)
    );
    let items = inventory_tab_items(2);
    let block = items[cell];

    let mut canvas = test_canvas(cols, rows);
    draw_inventory(
        &mut canvas,
        &InventoryView {
            search: None,
            hover_slot: None,
            carried: None,
            hover_tab: None,
            hotbar: [Some(GRASS); 9],
            slot: 0,
            tab: 2,
            cursor: cell,
            scroll_row: 0,
            octant: true,
        },
    );
    assert_eq!(cell_at(&canvas, rect.x, rect.y).ch, '▸');
    assert_eq!(cell_at(&canvas, rect.x, rect.y).bg, C_FOCUS);
    let info = def(block);
    let ansi = canvas.to_ansi(false);
    assert!(ansi.contains(info.name_zh));
    assert!(ansi.contains(INVENTORY_TAB_NAMES[2]));

    let tabs = inventory_tab_rects(cols, rows);
    let tab = tabs[3];
    assert_eq!(
        inventory_tab_at(cols, rows, tab.x + tab.w / 2, tab.y + 1),
        Some(3)
    );
    assert_eq!(
        inventory_tab_at(cols, rows, tab.x + tab.w / 2, tab.y + 5),
        None
    );
    let mut tab_canvas = test_canvas(cols, rows);
    draw_inventory(
        &mut tab_canvas,
        &InventoryView {
            search: None,
            hover_slot: None,
            carried: None,
            hover_tab: Some(2),
            hotbar: [Some(GRASS); 9],
            slot: 0,
            tab: 3,
            cursor: 0,
            scroll_row: 0,
            octant: true,
        },
    );
    let hovered_top = cell_at(&tab_canvas, tabs[2].x + 1, tabs[2].y + 1);
    assert_eq!(hovered_top.bg, C_PANEL_HI);
    assert_eq!(hovered_top.fg, C_GOLD);
    assert_eq!(hovered_top.ch, '─');
}

#[test]
fn settings_panel_rects_and_values_render_inside_bounds() {
    for (cols, rows) in [(80usize, 24usize), (120, 36), (160, 45)] {
        let panel = settings_panel_rect(cols, rows);
        assert!(panel.x >= 0 && panel.y >= 0);
        assert!(panel.x + panel.w <= cols as i32);
        assert!(panel.y + panel.h <= rows as i32);
        let rects = settings_item_rects(cols, rows);
        for (index, rect) in rects.iter().enumerate() {
            assert!(rect.contains(rect.x, rect.y));
            assert!(!rect.contains(rect.x + rect.w, rect.y));
            assert!(panel.contains(rect.x, rect.y));
            if index > 0 {
                assert!(rects[index - 1].y + rects[index - 1].h <= rect.y);
            }
        }
        let mut canvas = test_canvas(cols, rows);
        draw_settings(
            &mut canvas,
            &SettingsViewModel {
                selection: 4,
                view_distance: 104.0,
                quality: "高",
                sound_on: true,
                volume: 80,
                pack: "自动",
                status: Some("材质包将在下次启动生效"),
            },
        );
        assert_wide_invariants(&canvas);
        let ansi = canvas.to_ansi(false);
        for text in [
            "设置",
            "视距",
            "104 格",
            "渲染精度",
            "声音",
            "开启",
            "音量",
            "80%",
            "本地材质",
            "自动",
            "下次启动生效",
        ] {
            assert!(ansi.contains(text), "missing {text:?}");
        }
    }
}

#[test]
fn polish_long_material_pack_names_keep_labels_and_arrows_in_their_columns() {
    let pack = "远山暮雪的材质实验".repeat(10);
    for (cols, rows) in [(80, 24), (120, 40)] {
        let panel = settings_panel_rect(cols, rows);
        let item = settings_item_rects(cols, rows)[4];
        let mut canvas = test_canvas(cols, rows);
        draw_settings(
            &mut canvas,
            &SettingsViewModel {
                selection: 4,
                view_distance: 104.0,
                quality: "高",
                sound_on: true,
                volume: 80,
                pack: &pack,
                status: None,
            },
        );
        let label = cells_to_text(&canvas, item.y, item.x, item.x + 14);
        let value = cells_to_text(&canvas, item.y, item.x + 14, item.x + item.w);
        assert!(label.contains("本地材质"), "{cols}x{rows} label: {label:?}");
        assert!(value.trim_start().starts_with("‹ 远山暮雪"), "{value:?}");
        assert!(value.trim_end().ends_with("… ›"), "{value:?}");
        assert_eq!(cell_at(&canvas, panel.x, item.y).ch, '│');
        assert_eq!(cell_at(&canvas, panel.x - 1, item.y).ch, '▀');
        assert_wide_invariants(&canvas);
    }
}

#[test]
fn polish_inventory_last_page_keeps_scroll_hint_and_detail_at_minimum_size() {
    for (cols, rows) in [(80, 24), (120, 40)] {
        for (tab, tab_name) in INVENTORY_TAB_NAMES.iter().enumerate() {
            let items = inventory_tab_items(tab);
            let total_rows = items.len().div_ceil(GRID_COLS);
            if total_rows <= inventory_visible_rows(rows) {
                continue;
            }
            let cursor = items.len() - 1;
            let scroll_row = inventory_scroll_limit(rows, items.len());
            let mut canvas = test_canvas(cols, rows);
            draw_inventory(
                &mut canvas,
                &InventoryView {
                    search: None,
                    hover_slot: None,
                    carried: None,
                    hover_tab: None,
                    hotbar: [Some(items[cursor]); 9],
                    slot: 0,
                    tab,
                    cursor,
                    scroll_row,
                    octant: false,
                },
            );
            let ansi = canvas.to_ansi(false);
            let expected = format!(
                "{} 件  ·  {}-{total_rows} / {total_rows} 行",
                items.len(),
                scroll_row + 1
            );
            assert!(
                ansi.contains(&expected),
                "{cols}x{rows}, tab {tab}, missing {expected}"
            );
            assert!(ansi.contains(def(items[cursor]).name_zh));
            assert!(ansi.contains("已装备"));
            assert!(ansi.contains("PgUp/PgDn"));
            assert!(ansi.contains("/ 搜索"));
            assert!(ansi.contains("E 返回"));
            assert_eq!(ansi.matches(tab_name).count(), 1);
            let slots = inventory_slot_rects(cols, rows);
            let slot = slots[cursor - scroll_row * GRID_COLS];
            assert_eq!(
                inventory_slot_at(cols, rows, slot.x, slot.y),
                Some(cursor - scroll_row * GRID_COLS)
            );
            assert_wide_invariants(&canvas);
        }
    }
}

#[test]
fn inventory_search_keeps_query_cursor_and_shortcuts_visible() {
    for (cols, rows) in [(80, 24), (120, 36), (140, 40)] {
        let mut canvas = test_canvas(cols, rows);
        let query = "红色陶瓦".repeat(12);
        let view = InventoryView {
            search: Some((&query, &[])),
            hover_tab: None,
            hover_slot: None,
            carried: None,
            hotbar: [None; 9],
            slot: 0,
            tab: 2,
            cursor: 0,
            scroll_row: 0,
            octant: true,
        };
        draw_inventory(&mut canvas, &view);
        let text = canvas.to_ansi(false);
        let header = inventory_metrics(cols, rows).body_y + 1;
        let content = cells_to_text(&canvas, header, 0, cols as i32);
        assert!(content.contains("瓦▏"), "{content}");
        assert!(text.contains("没有匹配的方块"));
        assert!(text.contains("快捷栏") && text.contains("Esc 返回分类"));
        assert_wide_invariants(&canvas);
    }
}
