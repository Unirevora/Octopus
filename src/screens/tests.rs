use super::*;
use crate::math::Vec3;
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
    let world = World::generate(100);
    for (w, h) in [(80, 24), (96, 28), (120, 36), (170, 48)] {
        let spawn = world.find_spawn();
        let player = Player::new(spawn.pos, spawn.yaw);
        let mut canvas = test_canvas(w, h);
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
                hotbar: [Some(crate::block::GRASS); 9],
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
fn hud_renders_high_id_in_last_slot_at_minimum_size() {
    let world = World::generate(493);
    let spawn = world.find_spawn();
    let player = Player::new(spawn.pos, spawn.yaw);
    let mut canvas = test_canvas(MIN_COLS, MIN_ROWS);
    let block = crate::block::LAST_BLOCK_ID;
    let slot = 8;
    let mut hotbar = [None; 9];
    hotbar[slot] = Some(block);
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
            hotbar,
            slot,
            toast: None,
        },
    );
    let plain = canvas.to_ansi(false);
    assert!(plain.contains(def(block).name_zh));
    assert!(plain.contains("物品栏"));
    assert!(plain.contains('9'));
}
