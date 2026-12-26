use super::*;

#[cfg(target_os = "windows")]
#[test]
fn windows_terminal_settings_choose_default_profile_font() {
    let settings = r#"{
        "defaultProfile": "{11111111-1111-1111-1111-111111111111}",
        "profiles": {
            "defaults": { "font": { "face": "Default Face" } },
            "list": [
                { "guid": "{00000000-0000-0000-0000-000000000000}", "font": { "face": "Other Face" } },
                { "guid": "{11111111-1111-1111-1111-111111111111}", "font": { "face": "MesloLGM Nerd Font" } }
            ]
        }
    }"#;
    assert_eq!(
        face_from_settings_text(settings).as_deref(),
        Some("MesloLGM Nerd Font")
    );
    let fallback =
        r#"{ "profiles": { "defaults": { "font": { "face": "Cascadia Mono" } }, "list": [] } }"#;
    assert_eq!(
        face_from_settings_text(fallback).as_deref(),
        Some("Cascadia Mono")
    );
    assert_eq!(
        fallback_face_scan("{ \"font\": { \"face\": \"Fira Code\" } }").as_deref(),
        Some("Fira Code")
    );
}

#[cfg(target_os = "windows")]
#[test]
fn font_detection_returns_a_supported_mode_when_configured() {
    if let Some(face) = windows_terminal_settings_text().and_then(|t| face_from_settings_text(&t)) {
        let mode = detect_windows_terminal_glyphs();
        println!("configured WT font: {face} -> {mode:?}");
        assert!(matches!(
            mode,
            Some(GlyphMode::Octant) | Some(GlyphMode::Braille)
        ));
    }
}

#[test]
fn glyph_names_parse() {
    assert_eq!(GlyphMode::parse("octant"), Some(GlyphMode::Octant));
    assert_eq!(GlyphMode::parse("braille"), Some(GlyphMode::Braille));
    assert_eq!(GlyphMode::parse("quad"), Some(GlyphMode::Quad));
    assert_eq!(GlyphMode::parse("half"), Some(GlyphMode::Half));
    assert_eq!(GlyphMode::parse("unknown"), None);
}

#[test]
fn terminal_setup_flags_parse() {
    let cli = parse_args(&[
        "--no-terminal-setup".to_string(),
        "--restore-terminal".to_string(),
    ])
    .unwrap();
    assert!(cli.no_terminal_setup);
    assert!(cli.restore_terminal);
    assert!(parse_args(&["--restore-terminal=1".to_string()]).is_err());
    assert!(parse_args(&["--no-terminal-setup=1".to_string()]).is_err());
}

#[test]
fn texture_pack_option_parses_and_disables() {
    let cli = parse_args(&["--texture-pack".to_string(), "my-pack".to_string()]).unwrap();
    assert_eq!(cli.texture_pack.as_deref(), Some("my-pack"));
    let inline = parse_args(&["--texture-pack=none".to_string()]).unwrap();
    assert_eq!(inline.texture_pack.as_deref(), Some("none"));
    for value in ["none", "off", "builtin", "disabled"] {
        assert!(pack_disabled(value));
    }
    assert!(!pack_disabled("my-pack"));
}

#[test]
fn texture_pack_directory_resolves_direct_and_nested_paths() {
    let root = env::temp_dir().join(format!("octopus-pack-resolve-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let direct = root.join("direct");
    let nested = root.join("packs").join("named");
    fs::create_dir_all(&direct).unwrap();
    fs::create_dir_all(&nested).unwrap();
    assert_eq!(
        resolve_pack_directory(direct.to_str().unwrap(), &root.join("packs")).unwrap(),
        direct
    );
    assert_eq!(
        resolve_pack_directory("named", &root.join("packs")).unwrap(),
        nested
    );
    assert!(resolve_pack_directory("missing", &root.join("packs")).is_err());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn incompatible_save_is_preserved_until_a_replacement_is_saved() {
    let root = env::temp_dir().join(format!("octopus-preserve-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("old.octo");
    let original = b"OCTO\x03\x00012345678901234567890123456789";
    fs::write(&path, original).unwrap();
    let cli = parse_args(&["--save".into(), path.to_string_lossy().into_owned()]).unwrap();
    let startup = prepare_live_startup(&cli);
    assert!(startup.backup_pending);
    assert!(startup.loaded_meta.is_none());
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_file(path).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn missed_frame_deadline_starts_next_frame_immediately() {
    let start = Instant::now();
    let duration = Duration::from_millis(16);
    let on_time = start + Duration::from_millis(5);
    assert_eq!(
        advance_frame_deadline(start, Some(duration), duration, on_time),
        start + duration
    );
    let overrun = start + Duration::from_millis(17);
    let recovered = advance_frame_deadline(start, Some(duration), duration, overrun);
    assert_eq!(recovered, overrun);
    let next_on_time = start + Duration::from_millis(20);
    assert_eq!(
        advance_frame_deadline(recovered, Some(duration), duration, next_on_time),
        overrun + duration
    );
}

#[test]
fn modal_to_playing_step_shortening_starts_next_frame_immediately() {
    let start = Instant::now();
    let modal_step = Duration::from_millis(100);
    let play_step = Duration::from_millis(16);
    let modal_deadline = start + modal_step;
    let rendered_at = start + Duration::from_millis(35);
    assert_eq!(
        advance_frame_deadline(modal_deadline, Some(modal_step), play_step, rendered_at),
        rendered_at
    );
    let just_after_start = start + Duration::from_millis(2);
    assert_eq!(
        advance_frame_deadline(start, Some(modal_step), play_step, just_after_start),
        just_after_start
    );
}

#[test]
fn frame_step_not_shortened_keeps_scheduled_cadence() {
    let start = Instant::now();
    let play_step = Duration::from_millis(16);
    let modal_step = Duration::from_millis(100);
    let rendered_at = start + Duration::from_millis(5);
    assert_eq!(
        advance_frame_deadline(start, None, play_step, rendered_at),
        start + play_step
    );
    assert_eq!(
        advance_frame_deadline(start, None, modal_step, rendered_at),
        start + modal_step
    );
    assert_eq!(
        advance_frame_deadline(start, Some(play_step), play_step, rendered_at),
        start + play_step
    );
    assert_eq!(
        advance_frame_deadline(start, Some(play_step), modal_step, rendered_at),
        start + modal_step
    );
}

#[test]
fn camera_turn_argument_requires_benchmark() {
    assert!(parse_args(&["--benchmark-turn".into()]).is_err());
    let cli = parse_args(&["--benchmark-turn".into(), "--benchmark=12".into()]).unwrap();
    assert!(cli.benchmark_turn);
    assert_eq!(cli.benchmark, Some(12));
}

#[test]
fn early_input_frames_do_not_accumulate_future_deadlines() {
    let start = Instant::now();
    let step = Duration::from_millis(16);
    let mut deadline = start + step;
    for _ in 0..500 {
        deadline = advance_frame_deadline(deadline, Some(step), step, start);
    }
    assert_eq!(deadline, start + step);
}
