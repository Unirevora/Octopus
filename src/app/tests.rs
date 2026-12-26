use super::*;
use crate::block::{inventory_tab_items, BRICK, PLANKS};
use crate::world::load_world;

fn test_app() -> App {
    test_app_with_world(World::generate(100), None)
}

fn test_app_with_world(world: World, loaded_meta: Option<SaveMeta>) -> App {
    App::new(AppOptions {
        world,
        loaded_meta,
        save_path: std::env::temp_dir().join("octopus-app-test.octo"),
        no_save: true,
        backup_pending: false,
        start_in_play: false,
        time_override: Some(16.8),
        threads: Some(2),
        glyphs: GlyphMode::Octant,
        settings: Settings::default(),
        settings_path: Some(std::env::temp_dir().join(format!(
            "octopus-app-test-settings-{}.json",
            std::process::id()
        ))),
        startup_note: None,
        initial_toast: None,
    })
}

#[test]
fn regression_saving_at_flight_ceiling_restores_the_same_position() {
    let path = std::env::temp_dir().join(format!(
        "octopus-flight-ceiling-{}.octo",
        std::process::id()
    ));
    let mut app = test_app();
    app.save_path = path.clone();
    app.no_save = false;
    app.player.flying = true;
    app.player.pos.y = WORLD_Y as f32 + 9.0;
    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    for _ in 0..16 {
        update_player(&mut app.player, &app.world, up, 0.08);
    }
    let expected = app.player.pos;
    assert!(expected.y > WORLD_Y as f32 + 10.0);
    assert!(app.save_current(false));
    drop(app);
    let (world, meta) = load_world(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    let restored = test_app_with_world(world, Some(meta));
    assert_eq!(restored.player.pos, expected);
    assert!(restored.player.flying);
}

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::empty(),
    }
}

#[test]
fn hud_toggle_keeps_warning_messages_and_resets_on_input() {
    let mut app = test_app();
    app.enter_playing();
    app.hud_idle = 5.0;
    let key = KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE);
    let text = |app: &mut App| {
        app.render_to_canvas(80, 24)
            .cells
            .iter()
            .map(|c| c.ch)
            .collect::<String>()
    };
    let hotkey = "E ";
    assert!(text(&mut app).contains(hotkey));
    app.handle_key(key);
    assert!(app.hud_hidden);
    assert_eq!(app.hud_idle, 0.0);
    assert!(!text(&mut app).contains(hotkey));
    app.toast("warning", ToastTone::Warn);
    assert!(text(&mut app).contains("warning"));
    app.handle_key(key);
    assert!(text(&mut app).contains(hotkey));
}

#[test]
fn mouse_look_is_always_active_and_has_edge_fallback() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.viewport_cols = 120;
    app.viewport_rows = 36;
    let yaw0 = app.player.yaw;
    let pitch0 = app.player.pitch;

    app.handle_mouse(mouse(MouseEventKind::Moved, 60, 18));
    assert_eq!(
        app.player.yaw, yaw0,
        "first movement only anchors the pointer"
    );
    app.handle_mouse(mouse(MouseEventKind::Moved, 64, 16));
    assert!((app.player.yaw - (yaw0 + 4.0 * 0.0105)).abs() < 1e-5);
    assert!((app.player.pitch - (pitch0 + 2.0 * 0.020)).abs() < 1e-5);

    let yaw_before_drag = app.player.yaw;
    app.handle_mouse(mouse(MouseEventKind::Down(MouseButton::Right), 60, 18));
    app.handle_mouse(mouse(MouseEventKind::Drag(MouseButton::Right), 63, 18));
    app.handle_mouse(mouse(MouseEventKind::Up(MouseButton::Right), 63, 18));
    assert!((app.player.yaw - (yaw_before_drag + 3.0 * 0.0105)).abs() < 1e-5);
    assert!(app.held_mouse.is_none(), "releasing stops held editing");

    // Without Win32 recentering (as in tests/non-Windows), reaching an edge steers continuously.
    app.handle_mouse(mouse(MouseEventKind::Moved, 119, 18));
    assert_eq!(app.edge_steer, Some((1.0, 0.0)));
    let yaw_at_edge = app.player.yaw;
    app.update(0.05);
    assert!(app.player.yaw > yaw_at_edge);
    app.handle_mouse(mouse(MouseEventKind::Moved, 60, 18));
    assert!(app.edge_steer.is_none());

    // Echoes around the viewport centre shortly after a pointer recenter are ignored.
    app.last_mouse = None;
    app.recenter_guard_until = Some(Instant::now() + Duration::from_secs(2));
    let guarded_yaw = app.player.yaw;
    app.handle_mouse(mouse(MouseEventKind::Moved, 60, 18));
    app.handle_mouse(mouse(MouseEventKind::Moved, 62, 19));
    assert_eq!(app.player.yaw, guarded_yaw);
}

#[test]
fn removed_legacy_shortcuts_are_inert_and_edits_use_mouse() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.viewport_cols = 120;
    app.viewport_rows = 36;

    app.last_mouse = Some((40, 10));
    let yaw_before = app.player.yaw;
    app.handle_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
    app.handle_mouse(mouse(MouseEventKind::Moved, 43, 10));
    assert!(app.player.yaw > yaw_before);

    assert!(!app.player.flying);
    app.handle_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE));
    assert!(!app.player.flying, "G no longer toggles flight");

    aim_at_edit_blocks(&mut app, &[(80, 56, 78), (80, 56, 79)]);
    let (mined, placed) = (app.mined, app.placed);
    app.handle_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
    assert_eq!(
        (app.mined, app.placed),
        (mined, placed),
        "F/R no longer edit blocks"
    );
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Left));
    assert_eq!(app.mined, mined + 1);
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Left));

    app.handle_key(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing, "F1 is no longer a help alias");
    app.handle_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE));
    assert!(matches!(app.mode, Mode::Help { .. }));
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);

    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Paused);
    app.handle_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
    assert_eq!(
        app.mode,
        Mode::Paused,
        "O no longer opens settings directly"
    );

    app.set_snapshot_view("title");
    let selection = app.title_selection;
    assert_eq!(
        app.handle_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)),
        AppSignal::Continue,
        "Q no longer quits from the title screen"
    );
    app.handle_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
    assert_eq!(
        app.title_selection, selection,
        "N no longer jumps to New World"
    );
}

#[test]
fn menu_flow_preserves_pause_selection_through_help() {
    let mut app = test_app();
    assert_eq!(
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        AppSignal::Continue
    );
    assert_eq!(app.mode, Mode::Playing);
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Paused);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.pause_selection, 2);
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        app.mode,
        Mode::Help {
            from: HelpFrom::Paused
        }
    );
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Paused);
    assert_eq!(app.pause_selection, 2);
}

#[test]
fn f2_toggles_sound_in_any_mode_and_restores_the_global_switch() {
    let mut app = test_app();
    let initial = app.sound_on;
    let signal = app.handle_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
    assert_eq!(signal, AppSignal::Continue);
    assert_eq!(app.sound_on, !initial);
    assert_eq!(audio::enabled(), !initial);
    assert!(app
        .toast
        .as_ref()
        .is_some_and(|toast| toast.text.contains("音效")));
    app.set_snapshot_view("command");
    let signal = app.handle_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
    assert_eq!(signal, AppSignal::Continue);
    assert_eq!(app.sound_on, initial);
    assert_eq!(audio::enabled(), initial);
}

#[test]
fn creating_new_world_saves_and_backs_up_current_progress() {
    let mut directory = std::env::temp_dir();
    directory.push(format!("octopus-app-backup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let save_path = directory.join("world.octo");
    let world = World::generate(100);
    let mut app = App::new(AppOptions {
        world,
        loaded_meta: None,
        save_path: save_path.clone(),
        no_save: false,
        backup_pending: false,
        start_in_play: true,
        time_override: Some(16.8),
        threads: Some(2),
        glyphs: GlyphMode::Braille,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    app.world.set(80, 50, 80, PLANKS);
    app.hotbar[5] = Some(crate::block::LAST_BLOCK_ID);
    app.slot = 5;
    app.mined = 3;
    assert!(app.save_current(false));
    app.world.set(81, 50, 80, BRICK);
    app.generate_new_world(42, ConfirmFrom::Paused);

    assert_eq!(app.seed(), 42);
    assert_eq!(app.mode, Mode::Playing);
    let backup = backup_path(&save_path);
    let (old_world, old_meta) = load_world(&backup).unwrap();
    assert_eq!(old_world.seed, 100);
    assert_eq!(old_world.get(81, 50, 80), BRICK);
    assert_eq!(old_meta.mined, 3);
    assert_eq!(old_meta.hotbar[5], Some(crate::block::LAST_BLOCK_ID));
    assert_eq!(old_meta.slot, 5);
    assert_eq!(app.hotbar, [None; 9]);
    assert_eq!(app.slot, 0);
    let (new_world, _) = load_world(&save_path).unwrap();
    assert_eq!(new_world.seed, 42);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn replacing_an_older_save_keeps_a_backup_copy() {
    let mut directory = std::env::temp_dir();
    directory.push(format!("octopus-app-pending-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let save_path = directory.join("world.octo");
    fs::write(&save_path, b"old-save-bytes").unwrap();
    let app_world = World::generate(100);
    let mut app = App::new(AppOptions {
        world: app_world,
        loaded_meta: None,
        save_path: save_path.clone(),
        no_save: false,
        backup_pending: true,
        start_in_play: true,
        time_override: Some(16.8),
        threads: Some(2),
        glyphs: GlyphMode::Braille,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    assert!(app.save_current(true));
    let backup = backup_path(&save_path);
    assert_eq!(fs::read(&backup).unwrap(), b"old-save-bytes");
    assert_eq!(load_world(&save_path).unwrap().0.seed, 100);
    let _ = fs::remove_dir_all(&directory);
}

fn click_at(app: &mut App, column: u16, row: u16) -> AppSignal {
    let down = app.handle_mouse(mouse(MouseEventKind::Down(MouseButton::Left), column, row));
    if down != AppSignal::Continue {
        return down;
    }
    app.handle_mouse(mouse(MouseEventKind::Up(MouseButton::Left), column, row))
}

#[test]
fn double_tap_space_toggles_flight_both_ways() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    let space = || KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE);
    app.handle_key(space());
    app.handle_key(KeyEvent::new_with_kind(
        KeyCode::Char(' '),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ));
    app.handle_key(space());
    assert!(
        app.player.flying,
        "two quick Space taps should start flight"
    );
    app.handle_key(KeyEvent::new_with_kind(
        KeyCode::Char(' '),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ));

    app.handle_key(space());
    app.handle_key(KeyEvent::new_with_kind(
        KeyCode::Char(' '),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ));
    app.handle_key(space());
    assert!(
        !app.player.flying,
        "a second double tap should leave flight mode"
    );
}

#[test]
fn holding_space_does_not_retrigger_double_tap_flight() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    let press = || KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE);
    let release = || {
        KeyEvent::new_with_kind(
            KeyCode::Char(' '),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        )
    };
    app.handle_key(press());
    app.handle_key(release());
    app.handle_key(press());
    assert!(app.player.flying);

    // Windows reports held-key auto-repeat as extra Press events.
    for _ in 0..40 {
        app.handle_key(press());
    }
    assert!(app.player.flying, "holding Space must stay in flight");
    app.handle_key(release());
    app.handle_key(press());
    app.handle_key(release());
    app.handle_key(press());
    assert!(!app.player.flying);
}

#[test]
fn physical_shift_state_overrides_stale_terminal_modifiers() {
    assert!(resolve_shift(Some(true), KeyModifiers::NONE));
    assert!(!resolve_shift(Some(false), KeyModifiers::SHIFT));
    assert!(resolve_shift(None, KeyModifiers::SHIFT));
    assert!(!resolve_shift(None, KeyModifiers::NONE));
}

#[test]
fn releasing_a_modified_movement_key_clears_shift_input() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.player.flying = true;
    app.player.pos = Vec3::new(128.5, 80.0, 128.5);
    app.player.vel = Vec3::ZERO;
    app.handle_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::SHIFT));
    app.update(0.05);
    assert!(app.player.vel.y < 0.0, "Shift must descend while flying");
    app.handle_key(KeyEvent::new_with_kind(
        KeyCode::Char('w'),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ));
    assert!(!app.modifiers.contains(KeyModifiers::SHIFT));
    let descending_speed = app.player.vel.y;
    app.update(0.05);
    assert!(app.player.vel.y > descending_speed);
}

fn aim_at_edit_blocks(app: &mut App, blocks: &[(i32, i32, i32)]) {
    app.player.flying = true;
    app.player.pos = Vec3::new(80.5, 55.0, 83.5);
    app.player.vel = Vec3::ZERO;
    app.player.yaw = 0.0;
    app.player.pitch = 0.0;
    for y in 54..60 {
        for z in 75..85 {
            for x in 79..82 {
                app.world.set(x, y, z, crate::block::AIR);
            }
        }
    }
    for &(x, y, z) in blocks {
        app.world.set(x, y, z, BRICK);
    }
    app.refresh_target();
}

fn tick_edit(app: &mut App, ticks: usize) {
    for _ in 0..ticks {
        app.update(0.07);
    }
}

#[test]
fn door_use_is_latched_until_release_and_middle_click_copies_only_the_item() {
    use crate::block::{with_state, OAK_DOOR};
    let mut app = test_app();
    app.enter_playing();
    aim_at_edit_blocks(&mut app, &[(80, 56, 77)]);
    app.world.set(80, 55, 78, with_state(OAK_DOOR, 16));
    app.world.set(80, 56, 78, with_state(OAK_DOOR, 24));
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Middle));
    assert_eq!(app.hotbar[0], Some(OAK_DOOR));
    app.hotbar[0] = Some(PLANKS);
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Right));
    assert_eq!(app.world.get(80, 56, 78), with_state(OAK_DOOR, 28));
    let revision = app.world.revision();
    tick_edit(&mut app, 9);
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Right));
    assert_eq!(
        app.world.revision(),
        revision,
        "holding use may not build through the door"
    );
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Right));
    app.hotbar[0] = None;
    app.player.pos = Vec3::new(78.5, 55., 78.5);
    app.player.yaw = std::f32::consts::FRAC_PI_2;
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Right));
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Right));
    assert_eq!(app.world.get(80, 55, 78), with_state(OAK_DOOR, 16));
    assert_eq!(app.placed, 0);
    app.player.pos = Vec3::new(80.5, 55., 83.5);
    app.player.yaw = 0.;
    app.hotbar[0] = Some(PLANKS);
    let mut click = mouse(MouseEventKind::Down(MouseButton::Right), 60, 20);
    click.modifiers = KeyModifiers::SHIFT;
    app.handle_mouse(click);
    assert_eq!(app.world.get(80, 56, 79), PLANKS);
    assert_eq!(app.world.get(80, 56, 78), with_state(OAK_DOOR, 24));
}

#[test]
fn commands_plan_complete_doors_and_reject_bad_regions_without_partial_writes() {
    use crate::block::{with_state, AIR, OAK_DOOR, OAK_SLAB, STONE};
    let mut app = test_app();
    app.enter_playing();
    aim_at_edit_blocks(&mut app, &[]);
    let set = |x, y, z, block| CommandAction::SetBlock { x, y, z, block };
    let fill = |y1, y2| CommandAction::Fill {
        x1: 79,
        x2: 81,
        y1,
        y2,
        z1: 78,
        z2: 78,
        block: OAK_DOOR,
    };
    assert!(app.apply_command(set(80, 55, 78, OAK_DOOR)).is_ok());
    assert_eq!(app.world.get(80, 55, 78), OAK_DOOR);
    assert_eq!(app.world.get(80, 56, 78), with_state(OAK_DOOR, 8));
    assert!(app.apply_command(set(80, 56, 78, STONE)).is_ok());
    assert_eq!(app.world.get(80, 55, 78), AIR);
    let revision = app.world.revision();
    assert!(app.apply_command(fill(55, 55)).is_err());
    assert!(app.apply_command(fill(55, 57)).is_err());
    assert!(app
        .apply_command(set(79, WORLD_Y as i32 - 1, 78, OAK_DOOR))
        .is_err());
    assert_eq!(app.world.revision(), revision);
    assert_eq!(app.world.get(79, 55, 78), AIR);
    assert!(app.apply_command(fill(58, 55)).is_ok());
    for x in 79..=81 {
        for y in [55, 57] {
            assert_eq!(app.world.get(x, y, 78), OAK_DOOR);
            assert_eq!(app.world.get(x, y + 1, 78), with_state(OAK_DOOR, 8));
        }
    }
    let remove = CommandAction::Fill {
        x1: 79,
        x2: 81,
        y1: 56,
        y2: 56,
        z1: 78,
        z2: 78,
        block: AIR,
    };
    assert!(app.apply_command(remove).is_ok());
    assert_eq!(app.world.get(79, 55, 78), AIR);
    assert_eq!(app.world.get(79, 56, 78), AIR);
    assert_eq!(app.world.get(79, 57, 78), OAK_DOOR);
    // The player's feet occupy the upper half of y=55. A lower slab fits.
    app.player.pos = Vec3::new(80.5, 55.5, 83.1);
    assert!(app.apply_command(set(80, 55, 83, OAK_SLAB)).is_ok());
    let revision = app.world.revision();
    assert!(app.apply_command(set(80, 55, 83, STONE)).is_err());
    assert_eq!(app.world.revision(), revision);
    assert!(app.apply_command(set(80, 55, 83, AIR)).is_ok());
    let revision = app.world.revision();
    assert!(app.apply_command(set(80, 54, 83, OAK_DOOR)).is_err());
    assert_eq!(app.world.revision(), revision);
    // In the middle of the same cell the door's thin north panel no longer
    // intersects the player. Repeating the command is idempotent.
    app.player.pos.z = 83.5;
    assert!(app.apply_command(set(80, 54, 83, OAK_DOOR)).is_ok());
    let revision = app.world.revision();
    assert!(app.apply_command(set(80, 54, 83, OAK_DOOR)).is_ok());
    assert_eq!(app.world.revision(), revision);
}

#[test]
fn holding_left_mouse_breaks_blocks_continuously() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    let blocks = [(80, 56, 80), (80, 56, 79), (80, 56, 78)];
    aim_at_edit_blocks(&mut app, &blocks);
    assert_eq!(app.target.map(|hit| hit.block), Some(BRICK));
    let mined = app.mined;
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Left));
    assert_eq!(app.mined, mined + 1, "first break happens on press");
    tick_edit(&mut app, 3);
    assert_eq!(app.mined, mined + 2);
    tick_edit(&mut app, 3);
    assert_eq!(app.mined, mined + 3);
    for &(x, y, z) in &blocks {
        assert_eq!(app.world.get(x, y, z), crate::block::AIR);
    }
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Left));
    tick_edit(&mut app, 5);
    assert_eq!(app.mined, mined + 3, "release stops continuous breaking");
}

#[test]
fn holding_right_mouse_places_blocks_continuously() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    aim_at_edit_blocks(&mut app, &[(80, 56, 78)]);
    assert_eq!(app.target.map(|hit| hit.block), Some(BRICK));
    let placed = app.placed;
    app.hotbar[0] = Some(PLANKS);
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Right));
    assert_eq!(app.placed, placed + 1, "first block places on press");
    tick_edit(&mut app, 3);
    assert_eq!(app.placed, placed + 2);
    tick_edit(&mut app, 3);
    assert_eq!(app.placed, placed + 3);
    let block = PLANKS;
    assert_eq!(app.world.get(80, 56, 79), block);
    assert_eq!(app.world.get(80, 56, 80), block);
    assert_eq!(app.world.get(80, 56, 81), block);
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Right));
    tick_edit(&mut app, 5);
    assert_eq!(app.placed, placed + 3, "release stops continuous placing");
}

#[test]
fn command_input_handles_chinese_ime_text_and_executes() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.handle_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    assert!(matches!(&app.mode, Mode::Command { input, .. } if input == "/"));

    for ch in ['时', '间', ' ', '黄'] {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        assert!(matches!(app.mode, Mode::Command { .. }));
    }
    app.handle_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    for ch in ['黄', '昏'] {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    let Mode::Command {
        input,
        cursor_chars,
        ..
    } = app.mode.clone()
    else {
        panic!("command mode should stay open");
    };
    assert_eq!(input, "/时间 黄昏");
    assert_eq!(cursor_chars, input.chars().count());
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);
    assert!((app.hour - 18.0).abs() < 1e-4);

    // Full-width ASCII arguments are normalized before parsing.
    app.handle_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    app.handle_paste("time set ６");
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);
    assert!((app.hour - 6.0).abs() < 1e-4);

    // Paste/full-width input is normalized by the command parser and keeps CJK intact.
    app.handle_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    app.handle_paste("give 草方块");
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);
    assert_eq!(app.slot, 0);
    assert_eq!(app.hotbar[0], Some(crate::block::GRASS));

    // A newly equipped high-ID block must be placeable through ordinary mouse input.
    app.execute_command("/give 黑色陶瓦".into(), 0, None, None);
    assert_eq!(app.hotbar[app.slot], Some(crate::block::BLACK_TERRACOTTA));
    aim_at_edit_blocks(&mut app, &[(80, 56, 78)]);
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Right));
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Right));
    assert_eq!(app.world.get(80, 56, 79), crate::block::BLACK_TERRACOTTA);
    app.execute_command("/fill 82 56 78 83 56 78 cut_copper".into(), 0, None, None);
    for x in 82..=83 {
        assert_eq!(app.world.get(x, 56, 78), crate::block::CUT_COPPER);
    }
    app.execute_command("/setblock 82 56 78 石英柱".into(), 0, None, None);
    assert_eq!(app.world.get(82, 56, 78), crate::block::QUARTZ_PILLAR);

    // Invalid commands keep the input open with inline feedback; Esc cancels.
    app.handle_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    app.handle_paste("unknown-command");
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(
        matches!(&app.mode, Mode::Command { feedback: Some(message), .. } if !message.is_empty())
    );
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);
}

#[test]
fn inventory_opens_with_e_and_mouse_click_selects_block() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.viewport_cols = 120;
    app.viewport_rows = 36;
    app.update(0.01);
    assert!(app.cursor_hidden, "gameplay hides the pointer cursor");
    app.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    assert!(matches!(app.mode, Mode::Inventory));
    assert_eq!(
        app.inventory.tab, 0,
        "empty hand starts with Building Blocks"
    );
    assert_eq!(app.inventory.cursor, 0);
    app.update(0.01);
    assert!(!app.cursor_hidden, "inventory releases the pointer cursor");
    let rects = overlays::inventory_slot_rects(120, 36);
    assert_eq!(rects.len(), 45);
    let target = rects[10];
    click_at(
        &mut app,
        (target.x + target.w / 2) as u16,
        (target.y + target.h / 2) as u16,
    );
    assert_eq!(app.mode, Mode::Inventory);
    assert_eq!(app.hotbar, [None; 9]);
    let slot = overlays::inventory_hotbar_rects(120, 36)[4];
    click_at(&mut app, slot.x as u16, slot.y as u16);
    assert_eq!(app.hotbar[4], Some(inventory_tab_items(0)[10]));
    assert_eq!(app.hotbar.iter().flatten().count(), 1);
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);
}

#[test]
fn empty_hand_never_places_and_pick_block_prefers_an_existing_slot() {
    let mut app = test_app();
    app.enter_playing();
    aim_at_edit_blocks(&mut app, &[(80, 56, 78)]);
    let revision = app.world.revision();
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Right));
    tick_edit(&mut app, 5);
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Right));
    assert_eq!(app.world.revision(), revision);
    assert_eq!(app.placed, 0);
    app.hotbar[0] = Some(PLANKS);
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Middle));
    assert_eq!(app.slot, 1);
    assert_eq!(app.hotbar[1], Some(BRICK));
    app.handle_key(KeyEvent::new(KeyCode::Char('7'), KeyModifiers::NONE));
    assert_eq!(app.slot, 6);
    app.handle_mouse(mouse(MouseEventKind::Down(MouseButton::Middle), 10, 10));
    assert_eq!(app.slot, 1);
    assert_eq!(app.hotbar[6], None);
    app.handle_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE));
    assert_eq!(app.hotbar[1], None);
    assert_eq!(app.hotbar[0], Some(PLANKS));
    assert!(!app.equip_block(crate::block::AIR));
    app.hotbar.fill(Some(BRICK));
    assert!(app.equip_block(PLANKS));
    assert_eq!(app.hotbar[1], Some(PLANKS));
    assert_eq!(
        app.hotbar.iter().filter(|&&id| id == Some(BRICK)).count(),
        8
    );
}

#[test]
fn inventory_tabs_switch_categories_and_move_grid_cursor() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.viewport_rows = 24;
    app.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    app.select_inventory_tab(2);
    assert_eq!(app.inventory.cursor, 0);
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    assert_eq!(app.inventory.tab, 3);
    assert_eq!(app.mode, Mode::Inventory);
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    assert_eq!(app.inventory.tab, 4);
    let last = crate::block::INVENTORY_TAB_COUNT - 1;
    app.select_inventory_tab(last);
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    assert_eq!(app.inventory.tab, 0, "last category wraps to building");
    assert_eq!(app.mode, Mode::Inventory);
    app.handle_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    assert_eq!(app.inventory.tab, last);

    app.select_inventory_tab(2);
    assert_eq!(app.inventory.cursor, 0);
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, 1);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, 10);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, 28);
    assert_eq!(
        app.inventory.scroll, 1,
        "cursor moving below the viewport scrolls rows"
    );
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, 37);
    assert_eq!(app.inventory.scroll, 2);
    app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, 27);

    let last_natural = inventory_tab_items(2).len() - 1;
    app.inventory.cursor = last_natural;
    app.inventory.resize(app.viewport_rows);
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, 0);
    assert_eq!(app.inventory.scroll, 0);
    app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
    assert_eq!(app.inventory.cursor, last_natural);

    // Number keys assign the focused item to a destination without closing.
    app.inventory.cursor = 10;
    app.handle_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Inventory);
    assert_eq!(app.hotbar[2], Some(inventory_tab_items(2)[10]));
    assert_eq!(app.slot, 0);
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Playing);
    assert_eq!(app.hotbar[0], Some(inventory_tab_items(2)[11]));
    assert_eq!(app.hotbar[2], Some(inventory_tab_items(2)[10]));
    app.show_inventory();
    assert_eq!(app.inventory.tab, 2);
    assert_eq!(app.inventory.cursor, 11);
}

#[test]
fn inventory_mouse_wheel_switches_tabs_and_scrolls_compact_grid() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.viewport_rows = 45;
    app.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    app.select_inventory_tab(2);
    // The grid scrolls independently from the tab strip, even in a long category.
    app.handle_mouse(mouse(MouseEventKind::ScrollDown, 20, 10));
    assert_eq!((app.inventory.tab, app.inventory.scroll), (2, 1));
    app.select_inventory_tab(3);
    let strip = overlays::inventory_tab_rects(app.viewport_cols, app.viewport_rows)[3];
    let (x, y) = ((strip.x + 1) as u16, (strip.y + 1) as u16);
    app.handle_mouse(mouse(MouseEventKind::ScrollDown, x, y));
    assert_eq!(app.inventory.tab, 4);
    app.select_inventory_tab(crate::block::INVENTORY_TAB_COUNT - 1);
    app.handle_mouse(mouse(MouseEventKind::ScrollDown, x, y));
    assert_eq!(app.inventory.tab, 0, "the tab strip wraps forward");
    app.select_inventory_tab(3);
    app.handle_mouse(mouse(MouseEventKind::ScrollUp, x, y));
    assert_eq!(app.inventory.tab, 2, "the tab strip moves backwards");
    assert_eq!(app.hotbar, [None; 9]);

    let mut compact = test_app();
    compact.set_snapshot_view("play");
    compact.viewport_cols = 80;
    compact.viewport_rows = 24;
    compact.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    compact.select_inventory_tab(2);
    assert_eq!(compact.inventory.scroll, 0);
    compact.handle_mouse(mouse(MouseEventKind::ScrollDown, 20, 10));
    assert_eq!(
        compact.inventory.tab, 2,
        "overflowing tabs scroll instead of switching"
    );
    assert_eq!(compact.inventory.scroll, 1);
    assert!((9..36).contains(&compact.inventory.cursor));
    compact.handle_mouse(mouse(MouseEventKind::ScrollDown, 20, 10));
    assert_eq!(compact.inventory.scroll, 2);
    let last_row =
        overlays::inventory_scroll_limit(compact.viewport_rows, inventory_tab_items(2).len());
    for _ in 0..=last_row {
        compact.handle_mouse(mouse(MouseEventKind::ScrollDown, 20, 10));
    }
    assert_eq!(
        compact.inventory.scroll, last_row,
        "wheel stops at the last visible row"
    );
    for _ in 0..=last_row {
        compact.handle_key(KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE));
    }
    assert_eq!(compact.inventory.scroll, 0);
}

#[test]
fn inventory_mouse_drag_click_swap_cancel_and_clear() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.viewport_cols = 120;
    app.viewport_rows = 36;
    app.update(0.01);
    app.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    assert_eq!(app.inventory.tab, 0);
    let tabs = overlays::inventory_tab_rects(120, 36);
    let hover_target = tabs[1];
    app.handle_mouse(mouse(
        MouseEventKind::Moved,
        (hover_target.x + hover_target.w / 2) as u16,
        (hover_target.y + 1) as u16,
    ));
    assert_eq!(app.inventory.hover_tab(), Some(1));
    app.handle_mouse(mouse(MouseEventKind::Moved, 1, 1));
    assert_eq!(app.inventory.hover_tab(), None);
    let tab = tabs[3];
    click_at(&mut app, (tab.x + tab.w / 2) as u16, (tab.y + 1) as u16);
    assert_eq!(app.inventory.tab, 3);
    assert_eq!(app.hotbar, [None; 9]);
    assert!(matches!(app.mode, Mode::Inventory));
    let rects = overlays::inventory_slot_rects(120, 36);
    let target = rects[1];
    click_at(
        &mut app,
        (target.x + target.w / 2) as u16,
        (target.y + target.h / 2) as u16,
    );
    let slots = overlays::inventory_hotbar_rects(120, 36);
    let click = |app: &mut App, rect: overlays::Rect| click_at(app, rect.x as u16, rect.y as u16);
    click(&mut app, slots[4]);
    assert_eq!(app.hotbar[4], Some(crate::block::FURNACE));
    click(&mut app, tabs[1]);
    assert_eq!(app.inventory.tab, 1);
    let orange = rects[1];
    app.handle_mouse(mouse(
        MouseEventKind::Down(MouseButton::Left),
        orange.x as u16,
        orange.y as u16,
    ));
    app.handle_mouse(mouse(
        MouseEventKind::Up(MouseButton::Left),
        slots[6].x as u16,
        slots[6].y as u16,
    ));
    assert_eq!(app.hotbar[6], Some(crate::block::ORANGE_WOOL));
    click(&mut app, slots[4]);
    click(&mut app, slots[6]);
    assert_eq!(app.hotbar[4], Some(crate::block::ORANGE_WOOL));
    assert_eq!(app.hotbar[6], Some(crate::block::FURNACE));
    click(&mut app, slots[4]);
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.hotbar[4], Some(crate::block::ORANGE_WOOL));
    app.show_inventory();
    app.handle_mouse(mouse(
        MouseEventKind::Down(MouseButton::Right),
        slots[4].x as u16,
        slots[4].y as u16,
    ));
    assert_eq!(app.hotbar[4], None);
    assert_eq!(app.hotbar[6], Some(crate::block::FURNACE));
}

#[test]
fn mouse_can_click_title_help_and_pause_menus() {
    let mut app = test_app();
    app.viewport_cols = 120;
    app.viewport_rows = 45;
    app.update(0.01);
    assert!(!app.cursor_hidden);
    let title = screens::title_layout(120, 45, !app.title_note.is_empty());
    let help_item = title.item_rect(3);
    click_at(
        &mut app,
        (help_item.x + help_item.w / 2) as u16,
        help_item.y as u16,
    );
    assert_eq!(
        app.mode,
        Mode::Help {
            from: HelpFrom::Title
        }
    );
    let close = screens::help_footer_rect(120, 45, "返回标题");
    click_at(&mut app, (close.x + close.w / 2) as u16, close.y as u16);
    assert_eq!(app.mode, Mode::Title);
    let play_item = title.item_rect(0);
    click_at(
        &mut app,
        (play_item.x + play_item.w / 2) as u16,
        play_item.y as u16,
    );
    assert_eq!(app.mode, Mode::Playing);
    app.update(0.01);
    assert!(app.cursor_hidden);
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Paused);
    app.update(0.01);
    assert!(!app.cursor_hidden);
    let pause = screens::pause_layout(120, 45);
    let quit = pause.item_rect(6);
    let signal = click_at(&mut app, (quit.x + quit.w / 2) as u16, quit.y as u16);
    assert_eq!(signal, AppSignal::Quit);
}

#[test]
fn save_failure_keeps_session_until_retry_or_explicit_discard() {
    let mut app = test_app();
    let directory = std::env::temp_dir().join(format!("octopus-exit-{}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    app.save_path = directory.clone();
    app.no_save = false;
    app.enter_playing();
    app.auto_save_clock = AUTOSAVE_INTERVAL;
    app.update(0.01);
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.save_in_flight.is_some() && Instant::now() < deadline {
        app.update(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        app.save_in_flight.is_none(),
        "background save should finish"
    );
    assert!(app.saved_revision.is_none());
    assert!(app.toast.as_ref().unwrap().text.contains("自动保存失败"));
    let discard = KeyEvent::new(KeyCode::F(10), KeyModifiers::NONE);
    app.open_paused();
    assert_eq!(app.handle_key(discard), AppSignal::Continue);
    assert_eq!(app.activate_pause_item(6), AppSignal::Continue);
    assert_eq!(app.mode, Mode::Paused);
    assert!(app.save_status.as_ref().unwrap().contains("F10"));
    let retry = KeyEvent::new(KeyCode::F(5), KeyModifiers::NONE);
    assert_eq!(app.handle_key(retry), AppSignal::Continue);
    assert_eq!(app.handle_key(discard), AppSignal::Continue);
    wait_for_background_save(&mut app);
    assert!(app.save_status.as_ref().unwrap().contains("F10"));
    assert_eq!(app.handle_key(discard), AppSignal::Quit);
    app.save_path = directory.join("retry.octo");
    let quit = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(app.handle_key(quit), AppSignal::Quit);
    assert_eq!(load_world(&app.save_path).unwrap().0.seed, app.seed);
    fs::remove_file(&app.save_path).unwrap();
    fs::remove_dir(directory).unwrap();
}

#[test]
fn pause_menu_returns_to_title_and_resumes_current_world() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    app.world.set(20, 40, 20, BRICK);
    app.hour = 19.25;
    app.mined = 7;
    let pos = app.player.pos;
    app.open_paused();
    app.pause_selection = 5;
    assert_eq!(
        app.activate_pause_item(5),
        AppSignal::Continue,
        "返回标题 keeps the session alive"
    );
    assert_eq!(app.mode, Mode::Title);
    assert!(app.can_continue);
    assert_eq!(app.title_selection, 0);
    assert!(app.title_note.contains("当前旅程"));
    app.update(0.08);
    assert!(app.title_hour > 19.25);
    assert_eq!(app.hour, 19.25);
    assert!(!app.has_played);
    assert_eq!(app.activate_title_item(0), AppSignal::Continue);
    assert_eq!(app.mode, Mode::Playing);
    assert_eq!(app.world.get(20, 40, 20), BRICK);
    assert_eq!(app.hour, 19.25);
    assert_eq!(app.mined, 7);
    assert_eq!(app.player.pos, pos);
}

#[test]
fn pause_menu_return_to_title_saves_and_stays_paused_on_failure() {
    let mut directory = std::env::temp_dir();
    directory.push(format!("octopus-app-return-title-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let save_path = directory.join("world.octo");
    let mut app = App::new(AppOptions {
        world: World::generate(100),
        loaded_meta: None,
        save_path: save_path.clone(),
        no_save: false,
        backup_pending: false,
        start_in_play: true,
        time_override: Some(16.8),
        threads: Some(2),
        glyphs: GlyphMode::Octant,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    app.world.set(80, 50, 80, PLANKS);
    app.hour = 20.5;
    app.mined = 3;
    app.open_paused();
    app.pause_selection = 5;
    assert_eq!(app.activate_pause_item(5), AppSignal::Continue);
    assert_eq!(app.mode, Mode::Title);
    assert!(app.title_note.contains("已保存"));
    let (saved, meta) = load_world(&save_path).unwrap();
    assert_eq!(saved.get(80, 50, 80), PLANKS);
    assert_eq!(meta.hour, 20.5);
    assert_eq!(meta.mined, 3);

    fs::remove_file(&save_path).unwrap();
    fs::create_dir_all(&save_path).unwrap();
    assert_eq!(app.request_quit(), AppSignal::Quit);
    assert_eq!(app.activate_title_item(0), AppSignal::Continue);
    app.open_paused();
    app.pause_selection = 5;
    assert_eq!(app.activate_pause_item(5), AppSignal::Continue);
    assert_eq!(app.mode, Mode::Paused);
    assert_eq!(app.pause_selection, 5);
    assert!(app
        .toast
        .as_ref()
        .is_some_and(|toast| toast.text.contains("保存失败")));
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn pointer_overlay_motion_rotates_and_wheel_changes_slot() {
    let mut app = test_app();
    app.set_snapshot_view("play");
    let yaw = app.player.yaw;
    let pitch = app.player.pitch;
    app.handle_pointer_event(pointer::PointerEvent::Motion { dx: 40, dy: -20 });
    assert!((app.player.yaw - (yaw + 40.0 * 0.0019)).abs() < 1e-5);
    assert!((app.player.pitch - (pitch + 20.0 * 0.0025)).abs() < 1e-5);

    app.slot = 0;
    app.handle_pointer_event(pointer::PointerEvent::WheelDown);
    assert_eq!(app.slot, 1);
    app.handle_pointer_event(pointer::PointerEvent::WheelUp);
    assert_eq!(app.slot, 0);

    // A drag is a camera gesture, not an accidental break/place click.
    let mined = app.mined;
    let placed = app.placed;
    app.handle_pointer_event(pointer::PointerEvent::Down(MouseButton::Left));
    app.handle_pointer_event(pointer::PointerEvent::Motion { dx: 3, dy: 0 });
    app.handle_pointer_event(pointer::PointerEvent::Up(MouseButton::Left));
    assert_eq!((app.mined, app.placed), (mined, placed));
}

#[test]
fn seed_backup_failure_keeps_active_world_accessible() {
    let mut app = test_app();
    let dir = std::env::temp_dir().join(format!("octopus-seed-failure-{}", std::process::id()));
    app.save_path = dir.join("world.octo");
    let backup = backup_path(&app.save_path);
    fs::create_dir(&dir).unwrap();
    fs::create_dir(&backup).unwrap();
    app.no_save = false;
    app.enter_playing();
    assert!(app.apply_command(CommandAction::NewWorld(42)).is_ok());
    assert_eq!(app.mode, Mode::Paused);
    assert_eq!(app.seed, 100);
    assert!(app.toast.as_ref().unwrap().text.contains("备份旧存档失败"));
    fs::remove_file(&app.save_path).unwrap();
    fs::remove_dir(backup).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn settings_panel_and_commands_persist_and_apply() {
    let mut app = test_app();
    let dir = std::env::temp_dir().join(format!("octopus-settings-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    app.settings_path = dir.join("settings.json");
    app.settings.volume = 60;
    app.set_snapshot_view("play");

    app.open_paused();
    assert_eq!(app.activate_pause_item(3), AppSignal::Continue);
    assert_eq!(
        app.mode,
        Mode::Settings {
            from: SettingsFrom::Paused
        }
    );
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.settings.view_distance, 112.0);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.settings.render_quality, RenderQuality::Low);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    let sound_before = app.sound_on;
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.sound_on, !sound_before);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.settings.volume, 65);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.settings.texture_pack, "none");
    assert!(app
        .settings_status
        .as_deref()
        .is_some_and(|status| status.contains("下次启动")));
    let saved = Settings::load_from(&app.settings_path).unwrap();
    assert_eq!(saved.view_distance, 112.0);
    assert_eq!(saved.render_quality, RenderQuality::Low);
    assert_eq!(saved.sound_enabled, !sound_before);
    assert_eq!(saved.volume, 65);
    assert_eq!(saved.texture_pack, "none");
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Paused);
    assert_eq!(app.activate_pause_item(5), AppSignal::Continue);
    assert_eq!(app.mode, Mode::Title);
    assert_eq!(app.activate_title_item(2), AppSignal::Continue);
    assert_eq!(
        app.mode,
        Mode::Settings {
            from: SettingsFrom::Title
        }
    );
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::Title);

    app.set_snapshot_view("play");
    assert!(app
        .apply_command(CommandAction::SetViewDistance(120.0))
        .is_ok());
    assert!(app
        .apply_command(CommandAction::SetRenderQuality(RenderQuality::Medium))
        .is_ok());
    assert!(app.apply_command(CommandAction::SetVolume(35)).is_ok());
    assert!(app
        .apply_command(CommandAction::SetTexturePack("auto".to_string()))
        .is_ok());
    assert_eq!(app.settings.view_distance, 120.0);
    assert_eq!(app.settings.render_quality, RenderQuality::Medium);
    assert_eq!(app.settings.volume, 35);
    assert_eq!(app.settings.texture_pack, "auto");
    assert!(app.apply_command(CommandAction::ResetSettings).is_ok());
    assert_eq!(app.settings, Settings::default());
    assert_eq!(
        Settings::load_from(&app.settings_path).unwrap(),
        Settings::default()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn seed_command_saves_current_progress_before_switching() {
    let mut directory = std::env::temp_dir();
    directory.push(format!("octopus-seed-command-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let save_path = directory.join("world.octo");
    let mut app = App::new(AppOptions {
        world: World::generate(100),
        loaded_meta: None,
        save_path: save_path.clone(),
        no_save: false,
        backup_pending: false,
        start_in_play: true,
        time_override: Some(16.8),
        threads: Some(2),
        glyphs: GlyphMode::Octant,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    app.world.set(40, 40, 40, BRICK);
    app.handle_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    app.handle_paste("seed 2026");
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.seed, 2026);
    let (saved, _) = load_world(&save_path).unwrap();
    assert_eq!(saved.seed, 2026);
    let (backup, _) = load_world(&backup_path(&save_path)).unwrap();
    assert_eq!(backup.seed, 100);
    assert_eq!(backup.get(40, 40, 40), BRICK);
    let _ = fs::remove_dir_all(&directory);
}

fn wait_for_background_save(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while (app.save_in_flight.is_some() || app.save_queued.is_some()) && Instant::now() < deadline {
        app.update(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        app.save_in_flight.is_none() && app.save_queued.is_none(),
        "background save should finish before the deadline"
    );
}

#[test]
fn background_autosave_uses_delta_after_first_full_snapshot() {
    let directory = std::env::temp_dir().join(format!(
        "octopus-app-background-save-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let save_path = directory.join("world.octo");
    let mut app = App::new(AppOptions {
        world: World::generate(100),
        loaded_meta: None,
        save_path: save_path.clone(),
        no_save: false,
        backup_pending: false,
        start_in_play: true,
        time_override: Some(16.8),
        threads: Some(2),
        glyphs: GlyphMode::Braille,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    app.world.set(80, 50, 80, PLANKS);
    app.auto_save_clock = AUTOSAVE_INTERVAL;
    app.update(0.01);
    assert!(
        app.save_in_flight.is_some(),
        "autosave must be handed to the background worker"
    );
    wait_for_background_save(&mut app);
    let first = app.save_stats();
    assert_eq!((first.full_saves, first.delta_saves), (1, 0));
    assert_eq!(app.saved_revision, Some(app.world.revision()));
    assert_eq!(load_world(&save_path).unwrap().0.get(80, 50, 80), PLANKS);

    app.world.set(81, 50, 80, BRICK);
    app.auto_save_clock = AUTOSAVE_INTERVAL;
    app.update(0.01);
    wait_for_background_save(&mut app);
    let second = app.save_stats();
    assert_eq!((second.full_saves, second.delta_saves), (1, 1));
    let (saved, _) = load_world(&save_path).unwrap();
    assert_eq!(saved.get(80, 50, 80), PLANKS);
    assert_eq!(saved.get(81, 50, 80), BRICK);
    drop(saved);

    // A player who only explores still needs a checkpoint.
    app.time_frozen = true;
    app.hour = 5.25;
    app.auto_save_clock = AUTOSAVE_INTERVAL;
    app.update(0.01);
    wait_for_background_save(&mut app);
    assert_eq!(app.save_stats().delta_saves, 2);
    let (saved, meta) = load_world(&save_path).unwrap();
    assert_eq!(meta.hour, 5.25);
    assert!(meta.time_frozen);
    assert_eq!(saved.get(81, 50, 80), BRICK);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn modal_scenes_reuse_cached_background_and_refresh_periodically() {
    let mut app = test_app();
    app.set_snapshot_view("pause");
    let _ = app.render_to_canvas(120, 36);
    assert_eq!(app.modal_cache_hits(), 0);
    let _ = app.render_to_canvas(120, 36);
    assert_eq!(app.modal_cache_hits(), 1);
    app.anim_time += MODAL_SCENE_REFRESH_SECS + 0.01;
    let _ = app.render_to_canvas(120, 36);
    assert_eq!(app.modal_cache_hits(), 1);
    assert!(
        app.preferred_frame_duration(Duration::from_millis(16))
            >= Duration::from_millis(MODAL_FRAME_INTERVAL_MS)
    );
    app.set_snapshot_view("play");
    assert_eq!(
        app.preferred_frame_duration(Duration::from_millis(16)),
        Duration::from_millis(16)
    );
}

#[test]
fn losing_focus_releases_controls_and_ignores_pending_pointer_events() {
    let mut app = test_app();
    app.enter_playing();
    app.handle_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::SHIFT));
    app.held_mouse = Some(MouseButton::Left);
    app.edge_steer = Some((1.0, 0.0));
    app.set_terminal_focus(false);
    assert!(!app.held_char('w'));
    assert!(app.held_mouse.is_none());
    assert!(app.edge_steer.is_none());
    assert!(!app.cursor_hidden);
    app.handle_pointer_event(pointer::PointerEvent::WheelDown);
    assert_eq!(app.slot, 0);
    app.set_terminal_focus(true);
    assert!(app.cursor_hidden);
    app.handle_pointer_event(pointer::PointerEvent::WheelDown);
    assert_eq!(app.slot, 1);
}

#[test]
fn failed_automatic_save_resolves_pending_manual_status_and_worker_loss_invalidates_base() {
    let mut app = test_app();
    app.saved_revision = Some(7);
    app.save_in_flight = Some(SaveFlavor::Auto);
    app.save_queued = Some(SaveFlavor::Explicit);
    app.save_status = Some("正在保存…".into());
    assert!(!app.finish_save(Ok(crate::save_service::SaveOutcome {
        revision: 8,
        result: Err(std::io::Error::other("disk full")),
        elapsed: Duration::ZERO,
        delta: true,
    })));
    assert!(app.save_status.as_ref().unwrap().contains("disk full"));
    assert_eq!(app.saved_revision, Some(7));
    assert!(app.save_queued.is_none());
    app.save_in_flight = Some(SaveFlavor::Auto);
    assert!(!app.finish_save(Err(std::io::Error::other("worker stopped"))));
    assert!(app.saved_revision.is_none());
}

#[test]
fn fill_only_counts_new_non_air_blocks_as_placements() {
    let mut app = test_app();
    let fill = |block| CommandAction::Fill {
        x1: 80,
        x2: 81,
        y1: 100,
        y2: 100,
        z1: 80,
        z2: 80,
        block,
    };
    for block in [BRICK, BRICK, crate::block::AIR] {
        assert!(app.apply_command(fill(block)).is_ok());
        assert_eq!(app.placed, 2);
    }
    app.placed = u64::MAX;
    assert!(app.apply_command(fill(BRICK)).is_ok());
    assert_eq!(app.placed, u64::MAX);
}

#[test]
fn creative_search_handles_chinese_paste_english_text_and_empty_results() {
    let mut app = test_app();
    app.enter_playing();
    let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
    app.handle_key(key(KeyCode::Char('e')));
    app.handle_key(key(KeyCode::Char('/')));
    assert_eq!(app.mode, Mode::Inventory);
    assert!(app.inventory.searching());
    let expected: Vec<_> = (0..crate::block::BLOCK_COUNT)
        .filter(|&id| crate::block::is_selectable(id))
        .collect();
    assert_eq!(app.inventory.items(), expected);
    app.handle_paste("黑色陶瓦");
    assert_eq!(app.inventory.items(), &[crate::block::BLACK_TERRACOTTA]);
    app.handle_key(key(KeyCode::Char('6')));
    assert_eq!(app.hotbar[5], Some(crate::block::BLACK_TERRACOTTA));
    app.handle_key(key(KeyCode::Char('e')));
    assert!(app.inventory.items().is_empty());
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.mode, Mode::Inventory);
    assert_eq!(app.hotbar[0], None);
    app.handle_key(key(KeyCode::Backspace));
    assert_eq!(app.inventory.items(), &[crate::block::BLACK_TERRACOTTA]);
    app.handle_key(key(KeyCode::Esc));
    assert_eq!(app.mode, Mode::Inventory);
    assert!(!app.inventory.searching());
    app.handle_key(key(KeyCode::Char('／')));
    for c in "ＯＡＫ_log".chars() {
        app.handle_key(key(KeyCode::Char(c)));
    }
    assert_eq!(app.inventory.items().first(), Some(&crate::block::LOG));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.mode, Mode::Playing);
    assert_eq!(app.hotbar[0], Some(crate::block::LOG));
    app.handle_key(key(KeyCode::Char('/')));
    assert!(matches!(app.mode, Mode::Command { .. }));
}

#[test]
fn quick_fill_uses_the_first_empty_slot_and_never_replaces_a_full_bar() {
    let mut app = test_app();
    app.hotbar = [Some(PLANKS); 9];
    app.hotbar[2] = None;
    app.hotbar[7] = None;
    app.slot = 8;
    app.show_inventory();
    app.handle_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    let high_id = crate::block::LAST_BLOCK_ID;
    app.handle_paste(def(high_id).name_zh);
    let cell = app
        .inventory
        .items()
        .iter()
        .position(|&id| id == high_id)
        .unwrap();
    let rect = overlays::inventory_slot_rects(app.viewport_cols, app.viewport_rows)[cell];
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ] {
        let mut event = mouse(kind, rect.x as u16, rect.y as u16);
        event.modifiers = KeyModifiers::SHIFT;
        app.handle_mouse(event);
    }
    assert_eq!(app.hotbar[2], Some(high_id));
    assert_eq!(app.hotbar[7], None);
    assert_eq!(app.slot, 8);
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT));
    assert_eq!(app.hotbar[7], Some(high_id));
    let full = app.hotbar;
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT));
    assert_eq!(app.hotbar, full);
    assert!(app
        .toast
        .as_ref()
        .is_some_and(|toast| toast.text.contains("已满")));
    assert_eq!(app.mode, Mode::Inventory);
}

#[test]
fn numbered_backup_keeps_the_original_migration_copy() {
    let dir = std::env::temp_dir().join(format!("octopus-numbered-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let world = dir.join("test.octo");
    let first = backup_path(&world);
    fs::write(&first, b"v4").unwrap();
    let second = next_backup_path(&world);
    assert_eq!(second, dir.join("test.backup-2.octo"));
    fs::write(&world, b"v5").unwrap();
    backup_world(&world, &second).unwrap();
    assert_eq!(fs::read(&first).unwrap(), b"v4");
    assert_eq!(fs::read(&second).unwrap(), b"v5");
    for path in [first, second, world] {
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn creative_search_prioritizes_command_aliases_and_deduplicates_matches() {
    let mut inventory = inventory::Inventory::default();
    for (term, id) in [
        ("glasspane", crate::block::GLASS_PANE),
        ("minecraft:oak_door", crate::block::OAK_DOOR),
        ("玻璃板", crate::block::GLASS_PANE),
    ] {
        inventory.append_query(term);
        assert_eq!(inventory.items().first(), Some(&id));
        assert_eq!(
            inventory
                .items()
                .iter()
                .filter(|&&matched| matched == id)
                .count(),
            1
        );
        inventory = inventory::Inventory::default();
    }
}
