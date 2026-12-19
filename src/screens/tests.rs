use super::*;
use crate::math::Rng;
use crate::world::World;

fn test_canvas(w: usize, h: usize) -> Canvas {
    let mut canvas = Canvas::new(w, h);
    for y in 0..h {
        for x in 0..w {
            canvas.put_halfblock(x as i32, y as i32, [70, 120, 160], [30, 70, 100]);
        }
    }
    canvas
}

#[test]
fn all_overlays_draw_without_panicking_at_minimum_size() {
    for (w, h) in [(80, 24), (96, 28), (120, 36), (170, 48)] {
        let world = World::generate(20_261_215);
        let spawn = world.find_spawn();
        let player = Player::new(spawn.pos, spawn.yaw);
        let mut canvas = test_canvas(w, h);
        let items = TITLE_ITEMS_FRESH;
        let _ = items;
        draw_title(
            &mut canvas,
            &TitleModel {
                selection: 0,
                can_continue: true,
                note: "上次停步 · 第 1 日 17:24",
                time: 1.0,
            },
        );
        canvas = test_canvas(w, h);
        let target = RayHit {
            block: crate::block::GRASS,
            x: 1,
            y: 2,
            z: 3,
            normal: Vec3::UP,
            dist: 2.4,
        };
        draw_hud(
            &mut canvas,
            &HudModel {
                octant: false,
                idle: 0.0,
                world: &world,
                player: &player,
                target: Some(target),
                hour: 17.4,
                frozen: false,
                page: 1,
                slot: 4,
                toast: Some(ToastModel {
                    text: "世界已保存",
                    tone: ToastTone::Success,
                    alpha: 1.0,
                }),
            },
        );
        let ansi = canvas.to_ansi(true);
        assert!(ansi.contains(";38;2;"));
        assert!(ansi.contains('▀'));
        canvas = test_canvas(w, h);
        draw_pause(
            &mut canvas,
            &PauseModel {
                selection: 3,
                seed: 20_261_215,
                hour: 17.4,
                mined: 12,
                placed: 7,
                save_name: "world.octo",
                status: Some("已保存 · 世界仍然安静"),
            },
        );
        canvas = test_canvas(w, h);
        draw_confirm_new(
            &mut canvas,
            &ConfirmModel {
                selection: 0,
                seed: 123_456_789,
                backup_note: "旧世界将备份为 world.backup.octo",
            },
        );
        canvas = test_canvas(w, h);
        draw_help(&mut canvas, "返回");
        let mut rng = Rng::new(1);
        let _ = rng.next_u32();
    }
}

#[test]
fn octant_oklab_keeps_neutrals_and_separates_colours() {
    assert!(oklab([0; 3]).length() < 0.0001);
    assert!((oklab([255; 3]) - Vec3::new(1.0, 0.0, 0.0)).length() < 0.0001);
    let red = oklab([255, 0, 0]);
    assert!((red - Vec3::new(0.62796, 0.22486, 0.12585)).length() < 0.0001);
    let (mask, _, _) = best_mask_and_colors(
        [
            [255, 0, 0],
            [0, 0, 240],
            [253, 1, 0],
            [0, 0, 245],
            [248, 0, 0],
            [0, 0, 255],
            [250, 3, 1],
            [1, 0, 253],
        ],
        false,
    );
    assert!(matches!(mask, 0x55 | 0xaa));
}

#[test]
fn quadrant_two_colour_fast_path_matches_full_scoring() {
    fn slow(pixels: [Rgb; 4]) -> (char, Rgb, Rgb) {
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
    for (a, b) in [
        ([0, 0, 0], [255, 255, 255]),
        ([70, 120, 160], [30, 70, 100]),
        ([12, 40, 200], [13, 41, 201]),
        ([255, 0, 0], [0, 255, 0]),
    ] {
        for pattern in 1u8..15 {
            let pixels = std::array::from_fn(|i| if (pattern >> i) & 1 == 1 { a } else { b });
            assert_eq!(
                best_quadrant(pixels),
                slow(pixels),
                "pattern {pattern:#06x} colors {a:?} {b:?}"
            );
        }
    }
    for color in [[0, 0, 0], [70, 120, 160], [255, 255, 255]] {
        assert_eq!(best_quadrant([color; 4]), ('▀', color, color));
    }
}

#[test]
fn octant_table_recovers_every_supported_pattern_exactly() {
    let chars = &*OCTANT_CHARS;
    assert_eq!(OCTANT_GLYPHS.chars().count(), 256);
    let fg = [238, 122, 54];
    let bg = [18, 62, 142];
    let mut checked = 0;
    for mask in 0..256usize {
        let mut pixels = [bg; 8];
        for (i, pixel) in pixels.iter_mut().enumerate() {
            if (mask >> i) & 1 == 1 {
                *pixel = fg;
            }
        }
        let (ch, got_fg, got_bg) = best_octant(pixels);
        if mask == 0 {
            assert_eq!(got_fg, bg);
            assert_eq!(got_bg, bg);
        } else if mask == 255 {
            assert_eq!(got_fg, fg);
            assert_eq!(got_bg, fg);
        } else {
            let actual_mask = chars
                .iter()
                .position(|candidate| *candidate == ch)
                .expect("glyph must exist in the table");
            let complement = actual_mask == (0xff ^ mask);
            assert!(
                actual_mask == mask || complement,
                "mask {mask:#06x} decoded as {actual_mask:#06x} via {ch:?}"
            );
            let (want_fg, want_bg) = if complement { (bg, fg) } else { (fg, bg) };
            assert_eq!(got_fg, want_fg, "fg for mask {mask:#06x}");
            assert_eq!(got_bg, want_bg, "bg for mask {mask:#06x}");
        }
        checked += 1;
    }
    assert_eq!(checked, 256);
}

#[test]
fn octant_buffer_produces_shadeable_square_pixel_cells() {
    let mut canvas = Canvas::new(1, 1);
    let top = [210, 140, 70];
    let bottom = [30, 80, 150];
    let mut pixels = Vec::new();
    for _ in 0..2 {
        pixels.extend_from_slice(&[top, top]);
    }
    for _ in 0..2 {
        pixels.extend_from_slice(&[bottom, bottom]);
    }
    octant_pixels_to_canvas(&mut canvas, &pixels, 2, 4);
    let cell = canvas.cells[0];
    assert_eq!(cell.ch, '▀');
    assert_eq!(cell.fg, top);
    assert_eq!(cell.bg, bottom);
    canvas.shade_rect_pixels(0, 0, 1, 1, 0.5, [0, 0, 0], 0.0);
    assert_ne!(canvas.cells[0].fg, top);
    assert_ne!(canvas.cells[0].bg, bottom);
}

#[test]
fn parallel_octant_conversion_matches_serial_residuals() {
    let pool = WorkerPool::new(4);
    for (cols, rows) in [(40usize, 20usize), (37, 14), (53, 11), (39, 15)] {
        let width_px = cols * 2;
        let height_px = rows * 4;
        let mut pixels = Vec::with_capacity(width_px * height_px);
        for y in 0..height_px {
            for x in 0..width_px {
                let hash =
                    (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
                pixels.push([
                    ((x * 5 + y * 2 + (hash & 31) as usize) % 256) as u8,
                    ((x * 3 + y * 7 + ((hash >> 5) & 63) as usize) % 256) as u8,
                    ((x + y * 11 + ((hash >> 11) & 127) as usize) % 256) as u8,
                ]);
            }
        }
        let mut serial = Canvas::new(cols, rows);
        octant_pixels_to_canvas(&mut serial, &pixels, width_px, height_px);
        let mut parallel = Canvas::new(cols, rows);
        octant_pixels_to_canvas_parallel(&mut parallel, &pixels, width_px, height_px, &pool);
        assert_eq!(parallel.cells, serial.cells, "octant {cols}x{rows}");
    }
}

fn gradient_pixels(width_px: usize, height_px: usize) -> Vec<Rgb> {
    let mut pixels = Vec::with_capacity(width_px * height_px);
    for y in 0..height_px {
        for x in 0..width_px {
            let hash = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
            pixels.push([
                ((x * 5 + y * 2 + (hash & 31) as usize) % 256) as u8,
                ((x * 3 + y * 7 + ((hash >> 5) & 63) as usize) % 256) as u8,
                ((x + y * 11 + ((hash >> 11) & 127) as usize) % 256) as u8,
            ]);
        }
    }
    pixels
}

#[test]
fn parallel_glyph_modes_match_serial_conversion() {
    let pool = WorkerPool::new(4);
    for (cols, rows) in [(64usize, 65usize), (67, 41), (96, 33)] {
        let pixels = gradient_pixels(cols * 2, rows * 4);

        let mut serial = Canvas::new(cols, rows);
        pixels_to_canvas(&mut serial, &pixels, cols * 2, rows * 4);
        let mut parallel = Canvas::new(cols, rows);
        pixels_to_canvas_parallel(&mut parallel, &pixels, cols * 2, rows * 4, &pool);
        assert_eq!(parallel.cells, serial.cells, "half {cols}x{rows}");

        let mut serial = Canvas::new(cols, rows);
        quadrant_pixels_to_canvas(&mut serial, &pixels, cols * 2, rows * 4);
        let mut parallel = Canvas::new(cols, rows);
        quadrant_pixels_to_canvas_parallel(&mut parallel, &pixels, cols * 2, rows * 4, &pool);
        assert_eq!(parallel.cells, serial.cells, "quad {cols}x{rows}");

        let mut serial = Canvas::new(cols, rows);
        braille_pixels_to_canvas(&mut serial, &pixels, cols * 2, rows * 4);
        let mut parallel = Canvas::new(cols, rows);
        braille_pixels_to_canvas_parallel(&mut parallel, &pixels, cols * 2, rows * 4, &pool);
        assert_eq!(parallel.cells, serial.cells, "braille {cols}x{rows}");
    }
}

#[test]
fn polish_menu_focus_markers_stay_aligned_on_minimum_and_normal_windows() {
    for (w, h) in [(MIN_COLS, MIN_ROWS), (120, 40)] {
        let focus = 1;
        let mut title = test_canvas(w, h);
        draw_title(
            &mut title,
            &TitleModel {
                selection: focus,
                can_continue: true,
                note: "山河如故",
                time: 0.0,
            },
        );
        let title_hit = title_layout(w, h, true).item_rect(focus);
        let mut pause = test_canvas(w, h);
        draw_pause(
            &mut pause,
            &PauseModel {
                selection: focus,
                seed: 493,
                hour: 18.2,
                mined: 14,
                placed: 17,
                save_name: "local.octo",
                status: None,
            },
        );
        let pause_hit = pause_layout(w, h).item_rect(focus);
        let mut confirm = test_canvas(w, h);
        draw_confirm_new(
            &mut confirm,
            &ConfirmModel {
                selection: focus,
                seed: 493,
                backup_note: "保留备份",
            },
        );
        let confirm_hit = confirm_item_rect(w, h, focus);
        for (canvas, rect) in [
            (&title, title_hit),
            (&pause, pause_hit),
            (&confirm, confirm_hit),
        ] {
            let cell = canvas.cells[rect.y as usize * w + (rect.x + 1) as usize];
            assert_eq!(cell.ch, '▸', "marker aligned to selection at {w}x{h}");
            assert_eq!(cell.fg, C_CORAL, "selected markers share the coral accent");
            assert_ne!(cell.bg, C_CREAM, "focus should not flash a cream stripe");
        }
    }
}

#[test]
fn polish_hud_renders_the_full_last_hotbar_page_number_on_minimum_window() {
    let world = World::generate(493);
    let spawn = world.find_spawn();
    let player = Player::new(spawn.pos, spawn.yaw);
    let mut canvas = test_canvas(MIN_COLS, MIN_ROWS);
    let page = PALETTE_PAGES - 1;
    let slot = (0..9)
        .rev()
        .find(|&slot| palette_block(page, slot).is_some())
        .unwrap();
    let block = palette_block(page, slot).unwrap();
    draw_hud(
        &mut canvas,
        &HudModel {
            octant: false,
            idle: 0.0,
            world: &world,
            player: &player,
            target: None,
            hour: 18.2,
            frozen: false,
            page,
            slot,
            toast: None,
        },
    );
    let plain = canvas.to_ansi(false);
    assert!(plain.contains(def(block).name_zh));
    assert!(plain.contains(&format!("{}/{}", PALETTE_PAGES, PALETTE_PAGES)));
}
