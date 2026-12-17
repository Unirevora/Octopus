use super::*;
use crate::block::HOTBARS;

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
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let inv_panel = inventory_panel_rect(cols, rows);
        let wide = cols >= INVENTORY_WIDE_THRESHOLD;
        let inv_w = if wide {
            INVENTORY_WIDE_W
        } else {
            (cols - 4).clamp(76, 92)
        } as i32;
        let inv_x = (cols as i32 - inv_w) / 2;
        let inv_y = (rows as i32 - 17) / 2;
        assert_eq!(
            inv_panel,
            Rect {
                x: inv_x,
                y: inv_y,
                w: inv_w,
                h: 17
            }
        );
        let slots = inventory_slot_rects(cols, rows);
        assert_rects_inside(&slots, inv_panel);
        let slots_x0 = if wide {
            inv_x + 4
        } else {
            inv_x + (inv_w - 72) / 2
        };
        for (i, rect) in slots.iter().enumerate() {
            let page = i / 9;
            let slot = i % 9;
            assert_eq!(rect.w, 8);
            assert_eq!(rect.h, 4);
            assert_eq!(rect.x, slots_x0 + slot as i32 * 8);
            assert_eq!(rect.y, inv_y + if page == 0 { 4 } else { 9 });
        }
        assert_eq!(slots[0].x, slots[9].x);
        assert_eq!(slots[0].y + 5, slots[9].y);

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
        assert!((76..=106).contains(&inv_panel.w));
        assert_eq!(inv_panel.h, 17);
        let slots = inventory_slot_rects(cols, rows);
        assert_eq!(slots.len(), 18);
        let cmd_panel = command_panel_rect(cols, rows);
        assert!((76..=100).contains(&cmd_panel.w));
        assert_eq!(cmd_panel.h, 22);
        assert_eq!(command_suggestion_rects(cols, rows, 20).len(), 18);

        let mut canvas = Canvas::new(cols, rows);
        draw_inventory(&mut canvas, Some(17), HOTBARS[1][8], 1, 8);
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
fn inventory_draws_labels_icons_and_info_for_every_hover() {
    for (cols, rows) in [(80usize, 24usize), (160, 45)] {
        let hover_cases: Vec<Option<usize>> = std::iter::once(None)
            .chain((0..18).map(Some))
            .chain([Some(18), Some(99)])
            .collect();
        for hover in hover_cases {
            let mut canvas = test_canvas(cols, rows);
            draw_inventory(&mut canvas, hover, HOTBARS[1][4], 1, 4);
            let ansi = canvas.to_ansi(false);
            assert!(ansi.contains("物品栏"));
            assert!(ansi.contains(PAGE_NAMES[0]));
            assert!(ansi.contains(PAGE_NAMES[1]));
            assert!(ansi.contains('▀'));
            assert!(!ansi.contains("INVENTORY"));
            assert!(!ansi.contains("E / Esc"));
            assert_eq!(ansi.matches("\r\n").count(), rows - 1);
            assert_wide_invariants(&canvas);

            match hover.filter(|&idx| idx < 18) {
                Some(idx) => {
                    let info = def(HOTBARS[idx / 9][idx % 9]);
                    assert!(
                        ansi.contains(info.name_zh),
                        "missing zh name {} for hover {idx}",
                        info.name_zh
                    );
                    assert!(ansi.contains(PAGE_NAMES[idx / 9]));
                }
                None => {
                    let info = def(HOTBARS[1][4]);
                    assert!(ansi.contains(info.name_zh));
                    assert!(ansi.contains(PAGE_NAMES[1]));
                }
            }

            let panel = inventory_panel_rect(cols, rows);
            let slots = inventory_slot_rects(cols, rows);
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
fn inventory_marks_equipped_and_hovered_slots() {
    let slots = inventory_slot_rects(80, 24);
    let mut canvas = test_canvas(80, 24);
    draw_inventory(&mut canvas, Some(2), HOTBARS[0][0], 0, 0);

    let equipped = slots[0];
    assert_eq!(cell_at(&canvas, equipped.x, equipped.y).bg, C_CORAL);
    assert_eq!(cell_at(&canvas, equipped.x + 7, equipped.y + 2).bg, C_CORAL);
    assert_eq!(
        cell_at(&canvas, equipped.x + 3, equipped.y + 3).bg,
        C_PANEL_HI
    );
    assert_eq!(cell_at(&canvas, equipped.x + 3, equipped.y + 3).fg, C_CREAM);

    let hovered = slots[2];
    assert_eq!(cell_at(&canvas, hovered.x, hovered.y).bg, C_CREAM);
    assert_eq!(cell_at(&canvas, hovered.x + 7, hovered.y + 2).bg, C_CREAM);
    assert_eq!(cell_at(&canvas, hovered.x + 3, hovered.y + 3).bg, C_CREAM);
    assert_eq!(cell_at(&canvas, hovered.x + 3, hovered.y + 3).fg, C_INK);

    let normal = slots[1];
    assert_eq!(cell_at(&canvas, normal.x + 3, normal.y + 3).bg, C_PANEL);
    assert_eq!(cell_at(&canvas, normal.x + 3, normal.y + 3).fg, C_GOLD);
    assert_eq!(cell_at(&canvas, normal.x + 1, normal.y).ch, '▀');

    let mut icon_cells = 0;
    for y in equipped.y..equipped.y + 3 {
        for x in equipped.x + 1..equipped.x + 7 {
            if cell_at(&canvas, x, y).ch == '▀' {
                icon_cells += 1;
            }
        }
    }
    assert_eq!(icon_cells, 18);

    let mut both = test_canvas(80, 24);
    draw_inventory(&mut both, Some(0), HOTBARS[0][0], 0, 0);
    assert_eq!(cell_at(&both, equipped.x, equipped.y).bg, C_CREAM);
    assert_eq!(cell_at(&both, equipped.x + 7, equipped.y).bg, C_CREAM);
    assert_eq!(cell_at(&both, equipped.x + 3, equipped.y + 3).bg, C_CREAM);
}

#[test]
fn inventory_renders_every_block_icon() {
    let mut canvas = test_canvas(80, 24);
    draw_inventory(&mut canvas, None, HOTBARS[0][0], 0, 0);
    let slots = inventory_slot_rects(80, 24);
    for rect in &slots {
        let mut icon_cells = 0;
        for y in rect.y..rect.y + 3 {
            for x in rect.x + 1..rect.x + 7 {
                if cell_at(&canvas, x, y).ch == '▀' {
                    icon_cells += 1;
                }
            }
        }
        assert_eq!(icon_cells, 18);
    }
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
            assert_eq!(cell.bg, C_CREAM, "hovered row bg mismatch at x={x}");
        }
        let second = rects[1];
        let mut second_cream = 0;
        for x in second.x..second.x + second.w {
            if cell_at(&canvas, x, second.y).bg == C_CREAM {
                second_cream += 1;
            }
        }
        assert_eq!(second_cream, 0);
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
            assert_eq!(cell_at(&first_canvas, x, first.y).bg, C_CREAM);
        }
        assert!(first.contains(first.x, first.y));
    }
}

#[test]
fn inventory_hit_rects_match_drawn_hover_slot() {
    let slots = inventory_slot_rects(80, 24);
    let rect = slots[13];
    let center_x = rect.x + rect.w / 2;
    let center_y = rect.y + rect.h / 2;
    assert!(rect.contains(center_x, center_y));
    assert!(!rect.contains(rect.x - 1, center_y));
    assert!(!rect.contains(rect.x, rect.y + rect.h));

    let mut canvas = test_canvas(80, 24);
    draw_inventory(&mut canvas, Some(13), HOTBARS[0][0], 0, 0);
    assert_eq!(cell_at(&canvas, rect.x, rect.y).bg, C_CREAM);
    assert_eq!(cell_at(&canvas, rect.x + 7, rect.y + 2).bg, C_CREAM);
    assert_eq!(cell_at(&canvas, rect.x + 3, rect.y + 3).bg, C_CREAM);
    let info = def(HOTBARS[1][4]);
    let ansi = canvas.to_ansi(false);
    assert!(ansi.contains(info.name_zh));
    assert!(ansi.contains(PAGE_NAMES[1]));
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
