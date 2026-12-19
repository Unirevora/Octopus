#![cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]

mod app;
mod art;
mod audio;
mod block;
mod commands;
mod ime;
mod launcher;
mod math;
mod overlays;
mod parallel;
mod player;
mod pointer;
mod render;
mod save_service;
mod screens;
mod settings;
mod texture;
mod texture_pack;
mod ui;
mod world;

use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyModifiers,
};
use crossterm::execute;
use crossterm::style::ResetColor;
use crossterm::terminal::{
    self, disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen,
    LeaveAlternateScreen,
};

use app::{random_seed_excluding, App, AppOptions, AppSignal};
use render::{export_ppm, GlyphMode};
use screens::ToastTone;
use settings::Settings;
use ui::{Canvas, FrameEncoder, FrameKind};
use world::{load_world, seed_from_text, SaveMeta, World, DEFAULT_SEED};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_FPS: u32 = 60;
const DEFAULT_COLS: usize = 140;
const DEFAULT_ROWS: usize = 40;
const DEFAULT_SNAPSHOT_HOUR: f32 = 16.8;

#[derive(Clone, Debug)]
struct Cli {
    seed: Option<u64>,
    seed_set: bool,
    fresh: bool,
    save: Option<PathBuf>,
    no_save: bool,
    mute: bool,
    time: Option<f32>,
    play: bool,
    fps: u32,
    threads: Option<usize>,
    glyphs: Option<GlyphMode>,
    texture_pack: Option<String>,
    texture_info: bool,
    benchmark: Option<u32>,
    export: Option<PathBuf>,
    render_ansi: Option<PathBuf>,
    view: String,
    cols: usize,
    rows: usize,
    anim: f32,
    no_terminal_setup: bool,
    restore_terminal: bool,
    help: bool,
    version: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            seed: None,
            seed_set: false,
            fresh: false,
            save: None,
            no_save: false,
            mute: false,
            time: None,
            play: false,
            fps: DEFAULT_FPS,
            threads: None,
            glyphs: None,
            texture_pack: None,
            texture_info: false,
            benchmark: None,
            export: None,
            render_ansi: None,
            view: "play".to_string(),
            cols: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
            anim: 0.0,
            no_terminal_setup: false,
            restore_terminal: false,
            help: false,
            version: false,
        }
    }
}

fn option_value(
    args: &[String],
    index: &mut usize,
    inline: Option<&str>,
    name: &str,
) -> Result<String, String> {
    if let Some(value) = inline {
        return Ok(value.to_string());
    }
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("{name} 需要一个参数"))
}

fn parse_u32(value: &str, name: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .map_err(|_| format!("{name} 需要非负整数，收到 {value:?}"))
}

fn parse_usize(value: &str, name: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .map_err(|_| format!("{name} 需要非负整数，收到 {value:?}"))
}

fn parse_args(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut i = 0usize;
    while i < args.len() {
        let raw = &args[i];
        let (name, inline) = match raw.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (raw.as_str(), None),
        };
        let inline_ref = inline.as_deref();
        let no_inline = |name: &str| -> Result<(), String> {
            if inline_ref.is_some() {
                Err(format!("{name} 不接受参数"))
            } else {
                Ok(())
            }
        };
        match name {
            "-h" | "--help" => {
                no_inline(name)?;
                cli.help = true;
            }
            "-V" | "--version" => {
                no_inline(name)?;
                cli.version = true;
            }
            "--seed" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                cli.seed = Some(seed_from_text(&value));
                cli.seed_set = true;
            }
            "--fresh" => {
                no_inline(name)?;
                cli.fresh = true;
            }
            "--save" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                cli.save = Some(PathBuf::from(value));
            }
            "--no-save" => {
                no_inline(name)?;
                cli.no_save = true;
            }
            "--mute" => {
                no_inline(name)?;
                cli.mute = true;
            }
            "--time" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                let hour = value
                    .parse::<f32>()
                    .map_err(|_| format!("--time 需要 0 到 24 的数字，收到 {value:?}"))?;
                if !hour.is_finite() || !(0.0..=24.0).contains(&hour) {
                    return Err("--time 必须在 0 到 24 之间".to_string());
                }
                cli.time = Some(hour);
            }
            "--play" => {
                no_inline(name)?;
                cli.play = true;
            }
            "--title" => {
                no_inline(name)?;
                cli.play = false;
            }
            "--fps" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                let fps = parse_u32(&value, "--fps")?;
                if !(15..=120).contains(&fps) {
                    return Err("--fps 必须在 15 到 120 之间".to_string());
                }
                cli.fps = fps;
            }
            "--threads" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                let threads = parse_usize(&value, "--threads")?;
                if !(1..=64).contains(&threads) {
                    return Err("--threads 必须在 1 到 64 之间".to_string());
                }
                cli.threads = Some(threads);
            }
            "--glyphs" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                if value.eq_ignore_ascii_case("auto") {
                    cli.glyphs = None;
                } else {
                    cli.glyphs = Some(GlyphMode::parse(&value).ok_or_else(|| {
                        format!("--glyphs 只能是 auto / octant / quad / half，收到 {value:?}")
                    })?);
                }
            }
            "--texture-pack" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                cli.texture_pack = Some(value);
            }
            "--texture-info" => {
                no_inline(name)?;
                cli.texture_info = true;
            }
            "--benchmark" => {
                let count = if let Some(value) = inline_ref {
                    parse_u32(value, "--benchmark")?
                } else if let Some(next) = args.get(i + 1) {
                    if let Ok(value) = next.parse::<u32>() {
                        i += 1;
                        value
                    } else {
                        30
                    }
                } else {
                    30
                };
                if !(1..=10_000).contains(&count) {
                    return Err("--benchmark 帧数必须在 1 到 10000 之间".to_string());
                }
                cli.benchmark = Some(count);
            }
            "--export" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                cli.export = Some(PathBuf::from(value));
            }
            "--render-ansi" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                cli.render_ansi = Some(PathBuf::from(value));
            }
            "--view" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                cli.view = value;
            }
            "--cols" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                let value = parse_usize(&value, "--cols")?;
                if !(20..=500).contains(&value) {
                    return Err("--cols 必须在 20 到 500 之间".to_string());
                }
                cli.cols = value;
            }
            "--rows" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                let value = parse_usize(&value, "--rows")?;
                if !(8..=200).contains(&value) {
                    return Err("--rows 必须在 8 到 200 之间".to_string());
                }
                cli.rows = value;
            }
            "--anim" => {
                let value = option_value(args, &mut i, inline_ref, name)?;
                let anim = value
                    .parse::<f32>()
                    .map_err(|_| format!("--anim 需要数字，收到 {value:?}"))?;
                if !anim.is_finite() || anim < 0.0 {
                    return Err("--anim 必须是非负数字".to_string());
                }
                cli.anim = anim;
            }
            "--no-terminal-setup" => {
                no_inline(name)?;
                cli.no_terminal_setup = true;
            }
            "--restore-terminal" => {
                no_inline(name)?;
                cli.restore_terminal = true;
            }
            _ => return Err(format!("未知参数 {raw:?}")),
        }
        i += 1;
    }

    let headless_count = usize::from(cli.benchmark.is_some())
        + usize::from(cli.export.is_some())
        + usize::from(cli.render_ansi.is_some());
    if headless_count > 1 {
        return Err("--benchmark、--export、--render-ansi 不能同时使用".to_string());
    }
    if cli.texture_info && headless_count > 0 {
        return Err("--texture-info 不能和渲染或基准测试同时使用".to_string());
    }
    if headless_count > 0 {
        let valid_views = [
            "title",
            "play",
            "pause",
            "help",
            "confirm",
            "title_help",
            "inventory",
            "command",
            "settings",
        ];
        if !valid_views.contains(&cli.view.as_str()) {
            return Err(format!(
                "--view 只能是 {} 之一，收到 {:?}",
                valid_views.join(" / "),
                cli.view
            ));
        }
    }
    Ok(cli)
}

fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = env::var_os("APPDATA") {
            if !appdata.is_empty() {
                return PathBuf::from(appdata).join("octopus");
            }
        }
        if let Some(profile) = env::var_os("USERPROFILE") {
            return PathBuf::from(profile).join(".octopus");
        }
        PathBuf::from(".octopus")
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("octopus");
        }
        PathBuf::from(".octopus")
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("octopus");
            }
        }
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("octopus");
        }
        PathBuf::from(".octopus")
    }
}

fn default_saves_dir() -> PathBuf {
    default_data_dir().join("saves")
}

fn default_texturepacks_dir() -> PathBuf {
    default_data_dir().join("texturepacks")
}

fn pack_disabled(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "none" | "off" | "builtin" | "disable" | "disabled"
    )
}

fn resolve_pack_directory(value: &str, default_dir: &Path) -> Result<PathBuf, String> {
    let direct = PathBuf::from(value);
    if direct.is_dir() {
        return Ok(direct);
    }
    let nested = default_dir.join(value);
    if nested.is_dir() {
        return Ok(nested);
    }
    Err(format!(
        "材质包目录不存在：{}（也尝试了 {}）",
        direct.display(),
        nested.display()
    ))
}

fn auto_pack_directory(default_dir: &Path) -> Option<PathBuf> {
    if texture_pack::looks_like_pack(default_dir) {
        return Some(default_dir.to_path_buf());
    }
    let entries = fs::read_dir(default_dir).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && texture_pack::looks_like_pack(path))
        .collect();
    candidates.sort();
    if candidates.len() == 1 {
        candidates.pop()
    } else {
        None
    }
}

fn configure_texture_pack(
    cli: &Cli,
    settings: &Settings,
) -> Result<Option<texture_pack::PackInfo>, String> {
    let default_dir = default_texturepacks_dir();
    if let Some(mut builtin) = texture_pack::TexturePack::load_embedded()? {
        // The private edition always opens on vanilla. An explicit CLI
        // override is intentional; settings written by public editions are not.
        if let Some(value) = cli.texture_pack.as_deref().map(str::trim).filter(|value| {
            !value.is_empty()
                && !pack_disabled(value)
                && !value.eq_ignore_ascii_case("auto")
                && !value.eq_ignore_ascii_case("embedded")
        }) {
            let other =
                texture_pack::TexturePack::load(&resolve_pack_directory(value, &default_dir)?)?;
            if other.info().bound_faces == 0 {
                return Err("覆盖包没有可识别的贴图".to_string());
            }
            builtin.layer_external(other);
        }
        let info = builtin.info();
        texture::install_pack(builtin)?;
        return Ok(Some(info));
    }

    let requested = cli
        .texture_pack
        .clone()
        .or_else(|| {
            env::var("OCTOPUS_TEXTURE_PACK")
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| {
            let value = settings.texture_pack.trim();
            (!value.is_empty() && value != "auto").then(|| value.to_string())
        });
    let explicit_value = match requested {
        Some(value) if pack_disabled(&value) => return Ok(None),
        Some(value) if value.eq_ignore_ascii_case("embedded") => {
            return Err("此公开构建没有内置 Minecraft 贴图".to_string())
        }
        Some(value) if !value.eq_ignore_ascii_case("auto") => Some(value),
        Some(_) => None,
        None => None,
    };
    let (directory, explicit) = if let Some(value) = explicit_value {
        (resolve_pack_directory(&value, &default_dir)?, true)
    } else {
        let _ = fs::create_dir_all(&default_dir);
        match auto_pack_directory(&default_dir) {
            Some(directory) => (directory, false),
            None => return Ok(None),
        }
    };
    let pack = texture_pack::TexturePack::load(&directory)
        .map_err(|error| format!("{}：{error}", directory.display()))?;
    let info = pack.info();
    if info.bound_faces == 0 {
        if explicit {
            return Err(format!(
                "目录中没有可识别的 PNG 贴图：{}",
                directory.display()
            ));
        }
        return Ok(None);
    }
    texture::install_pack(pack)?;
    Ok(Some(info))
}

fn resolve_glyphs(cli: &Cli, _headless: bool) -> GlyphMode {
    if let Some(glyphs) = cli.glyphs {
        return glyphs;
    }
    GlyphMode::Octant
}

fn live_font_misses_octants() -> bool {
    #[cfg(target_os = "windows")]
    {
        if env::var_os("WT_SESSION").is_some() {
            return matches!(detect_windows_terminal_glyphs(), Some(GlyphMode::Braille));
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn normalize_font_name(name: &str) -> String {
    name.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(|ch| ch.to_lowercase())
        .collect()
}

#[cfg(target_os = "windows")]
fn fallback_face_scan(text: &str) -> Option<String> {
    let mut search = text;
    while let Some(index) = search.find("\"face\"") {
        search = &search[index + 6..];
        let Some(colon) = search.find(':') else {
            break;
        };
        let rest = search[colon + 1..].trim_start();
        let Some(rest) = rest.strip_prefix('"') else {
            continue;
        };
        let Some(end) = rest.find('"') else {
            break;
        };
        let face = rest[..end].trim();
        if !face.is_empty() {
            return Some(face.to_string());
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn face_from_settings_text(text: &str) -> Option<String> {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => return fallback_face_scan(text),
    };
    let face_of = |profile: &serde_json::Value| -> Option<String> {
        profile
            .get("font")?
            .get("face")?
            .as_str()
            .map(str::trim)
            .filter(|face| !face.is_empty())
            .map(str::to_string)
    };
    let default_guid = value.get("defaultProfile").and_then(|v| v.as_str());
    if let Some(profiles) = value.get("profiles") {
        if let Some(list) = profiles.get("list").and_then(|v| v.as_array()) {
            if let Some(guid) = default_guid {
                if let Some(profile) = list
                    .iter()
                    .find(|item| item.get("guid").and_then(|v| v.as_str()) == Some(guid))
                {
                    if let Some(face) = face_of(profile) {
                        return Some(face);
                    }
                }
            }
        }
        if let Some(list) = profiles.as_array() {
            if let Some(guid) = default_guid {
                if let Some(profile) = list
                    .iter()
                    .find(|item| item.get("guid").and_then(|v| v.as_str()) == Some(guid))
                {
                    if let Some(face) = face_of(profile) {
                        return Some(face);
                    }
                }
            }
        }
        if let Some(defaults) = profiles.get("defaults") {
            if let Some(face) = face_of(defaults) {
                return Some(face);
            }
        }
    }
    fallback_face_scan(text)
}

#[cfg(target_os = "windows")]
fn windows_terminal_settings_text() -> Option<String> {
    let local = PathBuf::from(env::var_os("LOCALAPPDATA")?);
    let mut candidates = Vec::new();
    for package in [
        "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
        "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe",
        "Microsoft.WindowsTerminalCanary_8wekyb3d8bbwe",
    ] {
        candidates.push(
            local
                .join("Packages")
                .join(package)
                .join("LocalState")
                .join("settings.json"),
        );
    }
    candidates.push(
        local
            .join("Microsoft")
            .join("Windows Terminal")
            .join("settings.json"),
    );
    for path in candidates {
        if let Ok(text) = fs::read_to_string(path) {
            return Some(text);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn find_windows_terminal_bundled_font() -> Option<(Vec<u8>, u32)> {
    let program_files = PathBuf::from(env::var_os("ProgramFiles")?);
    let mut packages: Vec<PathBuf> = fs::read_dir(program_files.join("WindowsApps"))
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .map(|name| {
                    name.to_string_lossy()
                        .starts_with("Microsoft.WindowsTerminal")
                })
                .unwrap_or(false)
        })
        .collect();
    packages.sort();
    packages.reverse();
    for package in packages {
        for file_name in ["CascadiaMono.ttf", "CascadiaCode.ttf"] {
            if let Ok(data) = fs::read(package.join(file_name)) {
                return Some((data, 0));
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn find_installed_font(face: &str) -> Option<(Vec<u8>, u32)> {
    let target = normalize_font_name(face);
    if target.is_empty() {
        return None;
    }
    let mut directories = Vec::new();
    if let Some(windir) = env::var_os("WINDIR") {
        directories.push(PathBuf::from(windir).join("Fonts"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        directories.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts"),
        );
    }
    let mut files = Vec::new();
    for directory in directories {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let extension = path
                .extension()
                .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(extension.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                files.push(path);
            }
        }
    }
    let filename_likely = |path: &Path| -> bool {
        path.file_stem()
            .map(|stem| {
                let stem = normalize_font_name(&stem.to_string_lossy());
                stem == target || stem.starts_with(&target) || stem.contains(&target)
            })
            .unwrap_or(false)
    };
    files.sort_by_key(|path| if filename_likely(path) { 0 } else { 1 });
    for path in &files {
        let Ok(data) = fs::read(path) else {
            continue;
        };
        if data.len() > 64 * 1024 * 1024 {
            continue;
        }
        let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1).min(32);
        for index in 0..count {
            let Ok(parsed) = ttf_parser::Face::parse(&data, index) else {
                continue;
            };
            let mut exact = false;
            let mut prefix = false;
            for name in parsed.names() {
                if !matches!(name.name_id, 1 | 4 | 6 | 16 | 21) {
                    continue;
                }
                let Some(text) = name.to_string() else {
                    continue;
                };
                let normalized = normalize_font_name(&text);
                if normalized == target {
                    exact = true;
                    break;
                }
                if matches!(name.name_id, 1 | 16)
                    && (normalized.starts_with(&target) || target.starts_with(&normalized))
                    && normalized.len().abs_diff(target.len()) <= 5
                {
                    prefix = true;
                }
            }
            if exact || (prefix && filename_likely(path)) {
                return Some((data, index));
            }
        }
    }
    for path in &files {
        if !filename_likely(path) {
            continue;
        }
        if let Ok(data) = fs::read(path) {
            if ttf_parser::Face::parse(&data, 0).is_ok() {
                return Some((data, 0));
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn detect_windows_terminal_glyphs() -> Option<GlyphMode> {
    let configured_face =
        windows_terminal_settings_text().and_then(|text| face_from_settings_text(&text));
    let (data, index) = if let Some(face) = configured_face {
        if let Some(font) = find_installed_font(&face) {
            font
        } else if face.to_ascii_lowercase().contains("cascadia") {
            match find_windows_terminal_bundled_font() {
                Some(font) => font,
                None => return Some(GlyphMode::Braille),
            }
        } else {
            return Some(GlyphMode::Braille);
        }
    } else {
        find_windows_terminal_bundled_font()?
    };
    let parsed = ttf_parser::Face::parse(&data, index).ok()?;
    let required: Vec<char> = crate::screens::OCTANT_GLYPHS
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    if required.iter().all(|ch| parsed.glyph_index(*ch).is_some()) {
        Some(GlyphMode::Octant)
    } else {
        Some(GlyphMode::Braille)
    }
}

fn print_usage() {
    let saves = default_saves_dir();
    let texturepacks = default_texturepacks_dir();
    println!(
        "OCTOPUS v{VERSION}  ·  深野 — 终端体素沙盒

用法:
  octopus [选项]

世界:
  --seed <SEED>          进入指定种子（整数、0x 十六进制或任意文字）
                         未指定 --save 时使用独立存档槽 world-<种子>.octo
  --fresh                忽略现有进度并生成新世界（未给 --seed 时随机种子）
  --save <PATH>          指定存档文件路径
  --no-save              不读取也不写入任何存档（临时体验）
  --time <HOUR>          启动世界时间 0–24（新世界默认 {DEFAULT_SNAPSHOT_HOUR}，暮色时分）
  --play                 跳过标题页，直接进入世界

显示与性能:
  --fps <N>              帧率上限 15–120（默认 {DEFAULT_FPS}）
  --threads <N>          光线追踪线程数（默认自动选择，最多 32）
  --mute                 静音启动（游戏内按 F2 可随时开关音效）
  --glyphs <MODE>        auto（默认）| octant（2×4 实心方块）| braille（2×4 盲文点阵）
                         | quad（2×2）| half（半块）
                         auto = octant（无圆点、方形子像素）；实时画面需要支持
                         Unicode 16 八分格的字体；直接双击打包的 OCTOPUS.exe 会
                         自动安装并启用内嵌的 Cascadia Mono NF
  --texture-pack <DIR>   本地只读材质包（PNG；可含 assets/minecraft/textures/block）
                         公开版可用 none；私用版不传参数即使用内置 Minecraft
  --texture-info         显示贴图来源与覆盖情况（不加载或写入世界）

无界面快照与基准:
  --render-ansi <PATH>   渲染一帧完整终端画面（原始 ANSI，可用 tools/ansi_to_png.py 转 PNG）
  --export <PATH>        渲染一帧世界画面为 PPM 像素图
  --view <VIEW>          title | play | pause | help | confirm | title_help |
                         inventory | command | settings（默认 play）
  --cols <N> --rows <N>  快照/基准的终端格数（默认 {DEFAULT_COLS}x{DEFAULT_ROWS}）
  --anim <SEC>           快照的动画时间（默认 0）
  --benchmark [N]        无界面整帧基准（光追+八分格+HUD+ANSI，默认 30 帧）

其他:
  --no-terminal-setup    不自动配置或启动专用 Windows Terminal，直接在当前终端运行
  --restore-terminal     恢复 OCTOPUS 写入前的 Windows Terminal 配置并移除 OCTOPUS 片段
  -h, --help             显示本帮助
  -V, --version          显示版本

操作（游戏内按 H 随时查看）:
  W A S D 移动  ·  移动鼠标 / 方向键 转动视角
  游戏中隐藏鼠标指针并自动回中；GUI / 指令 / 物品栏中释放并显示鼠标
  Space 跳跃/上浮；双击 Space 切换飞行  ·  Shift 疾跑（飞行时下降）
  E 物品栏  ·  Tab / Shift+Tab 切换物品栏标签  ·  / 指令面板（支持中文输入法）
  鼠标左键采掘  ·  鼠标右键放置（可按住）
  1–9 / 滚轮 选择方块  ·  Tab 切换材料栏
  N 时间快进 1 小时  ·  T 冻结/恢复昼夜  ·  F5 保存  ·  F2 开关音效  ·  F3 隐藏/显示界面
  Esc 暂停菜单（可用鼠标点击）  ·  标题 / 菜单 / 物品栏 / 指令面板均支持鼠标
  标题/暂停菜单的“设置”或 /settings 可调视距、渲染精度、音量、声音与本地材质包

默认存档目录:
  {}

默认材质包目录:
  {}",
        saves.display(),
        texturepacks.display()
    );
}

struct LiveStartup {
    world: World,
    loaded_meta: Option<SaveMeta>,
    save_path: PathBuf,
    backup_pending: bool,
    startup_note: Option<String>,
    initial_toast: Option<(String, ToastTone)>,
}

fn prepare_live_startup(cli: &Cli) -> LiveStartup {
    let saves = default_saves_dir();
    let no_save = cli.no_save;
    let selected_seed = if cli.seed_set {
        cli.seed
    } else if cli.fresh {
        Some(random_seed_excluding(0))
    } else {
        None
    };
    let save_path = if let Some(path) = &cli.save {
        path.clone()
    } else if cli.seed_set {
        saves.join(format!("world-{}.octo", cli.seed.unwrap_or(DEFAULT_SEED)))
    } else {
        saves.join("world.octo")
    };

    if !no_save && !cli.fresh && save_path.exists() {
        match load_world(&save_path) {
            Ok((world, meta)) => {
                return LiveStartup {
                    world,
                    loaded_meta: Some(meta),
                    save_path,
                    backup_pending: false,
                    startup_note: None,
                    initial_toast: None,
                };
            }
            Err(err) => {
                let seed = selected_seed.unwrap_or(DEFAULT_SEED);
                let world = World::generate(seed);
                return LiveStartup {
                    world,
                    loaded_meta: None,
                    save_path,
                    backup_pending: true,
                    startup_note: Some(format!(
                        "旧存档无法读取（{err}），将保留原文件并开启新世界"
                    )),
                    initial_toast: Some((
                        "旧存档无法读取，原文件将在保存时保留备份".to_string(),
                        ToastTone::Warn,
                    )),
                };
            }
        }
    }

    let seed = selected_seed.unwrap_or(DEFAULT_SEED);
    let world = World::generate(seed);
    let backup_pending = !no_save && save_path.exists();
    let startup_note = if backup_pending {
        Some(format!("新世界  ·  种子 {seed}  ·  旧存档将保留备份"))
    } else if cli.fresh {
        Some(format!("新世界  ·  种子 {seed}  ·  一片尚未留下足迹的大陆"))
    } else {
        None
    };
    LiveStartup {
        world,
        loaded_meta: None,
        save_path,
        backup_pending,
        startup_note,
        initial_toast: None,
    }
}

fn build_headless_app(cli: &Cli, force_play: bool) -> App {
    let seed = cli.seed.unwrap_or(DEFAULT_SEED);
    let world = World::generate(seed);
    let hour = cli.time.unwrap_or(DEFAULT_SNAPSHOT_HOUR);
    let glyphs = resolve_glyphs(cli, true);
    let save_path = default_saves_dir().join("world.octo");
    let mut app = App::new(AppOptions {
        world,
        loaded_meta: None,
        save_path,
        no_save: true,
        backup_pending: false,
        start_in_play: false,
        time_override: Some(hour),
        fps: 60,
        threads: cli.threads,
        glyphs,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    app.set_snapshot_view(if force_play { "play" } else { &cli.view });
    app.prime_snapshot(cli.anim);
    app
}

fn run_export(cli: &Cli, path: &Path) -> io::Result<()> {
    let mut app = build_headless_app(cli, false);
    // Integrate a complete stationary sample pattern for still exports.
    for _ in 0..8 {
        app.render_export_pixels(cli.cols, cli.rows);
    }
    let pixels = app.render_export_pixels(cli.cols, cli.rows);
    export_ppm(path, &pixels, cli.cols * 2, cli.rows * 4)?;
    println!(
        "已导出 {}x{} 像素画面: {}",
        cli.cols * 2,
        cli.rows * 4,
        path.display()
    );
    Ok(())
}

fn run_render_ansi(cli: &Cli, path: &Path) -> io::Result<()> {
    let mut app = build_headless_app(cli, false);
    for _ in 0..8 {
        app.render_world_pixels(cli.cols, cli.rows);
    }
    let ansi = {
        let canvas = app.render_to_canvas(cli.cols, cli.rows);
        canvas.to_ansi(true)
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, ansi.as_bytes())?;
    println!(
        "已导出终端帧 {}x{} 格（{} 字节）: {}",
        cli.cols,
        cli.rows,
        ansi.len(),
        path.display()
    );
    Ok(())
}

fn run_benchmark(cli: &Cli, frames: u32) -> io::Result<()> {
    let mut app = build_headless_app(cli, true);
    let cols = cli.cols;
    let rows = cli.rows;
    for _ in 0..2 {
        let _ = app.render_to_canvas(cols, rows).to_ansi(true);
    }
    let mut samples = Vec::with_capacity(frames as usize);
    let mut profile = app::FrameProfile::default();
    let mut ansi_ms = 0.0;
    let mut ansi_bytes = 0usize;
    for _ in 0..frames {
        let start = Instant::now();
        let ansi = app.render_to_canvas(cols, rows).to_ansi(true);
        ansi_ms += start.elapsed().as_secs_f64() * 1000.0;
        ansi_bytes += ansi.len();
        let frame = app.frame_profile;
        profile.render.primary_ms += frame.render.primary_ms;
        profile.render.resolve_ms += frame.render.resolve_ms;
        profile.render.antialias_ms += frame.render.antialias_ms;
        profile.world_pixels_ms += frame.world_pixels_ms;
        profile.glyphs_ms += frame.glyphs_ms;
        profile.ui_ms += frame.ui_ms;
        profile.canvas_ms += frame.canvas_ms;
        std::hint::black_box(ansi.len());
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let mut sorted = samples.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let average = samples.iter().sum::<f64>() / samples.len() as f64;
    let median = sorted[sorted.len() / 2];
    let min = sorted.first().copied().unwrap_or(0.0);
    let max = sorted.last().copied().unwrap_or(0.0);
    let p95_index = ((sorted.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len().saturating_sub(1));
    let p95 = sorted.get(p95_index).copied().unwrap_or(max);
    let threads = cli
        .threads
        .map(|n| n.to_string())
        .unwrap_or_else(|| "自动".to_string());
    let glyphs = resolve_glyphs(cli, true);
    let (px_w, px_h) = (glyphs.pixel_width(cols), glyphs.pixel_height(rows));
    println!("OCTOPUS 渲染基准 · 种子 {}", app.seed());
    println!(
        "分辨率 {}x{} 格（{}x{} 像素 · {}）· {} 帧 · 线程 {}",
        cols,
        rows,
        px_w,
        px_h,
        glyphs.label(),
        frames,
        threads
    );
    println!(
        "平均 {:.2} ms  |  中位 {:.2} ms  |  P95 {:.2} ms  |  最小 {:.2} ms  |  最大 {:.2} ms",
        average, median, p95, min, max
    );
    println!(
        "整帧吞吐 {:.1} FPS（含渲染、八分格、HUD 与 ANSI 编码；不含终端输出延迟）",
        1000.0 / average
    );
    let n = frames as f64;
    println!(
        "阶段均值 主光线 {:.2} ms · 边缘/历史/编码 {:.2} ms · 抗锯齿 {:.2} ms · 场景像素 {:.2} ms · 八分格 {:.2} ms · HUD {:.2} ms · ANSI {:.2} ms（{} KB）",
        profile.render.primary_ms / n,
        profile.render.resolve_ms / n,
        profile.render.antialias_ms / n,
        profile.world_pixels_ms / n,
        profile.glyphs_ms / n,
        profile.ui_ms / n,
        (ansi_ms - profile.canvas_ms) / n,
        ansi_bytes / frames as usize / 1024
    );
    Ok(())
}

struct TerminalGuard {
    active: bool,
    #[cfg(target_os = "windows")]
    original_cp: Option<u32>,
}

struct OutputState {
    pending: Option<FrameSnapshot>,
    recycle: Vec<Canvas>,
    closing: bool,
    counters: OutputCounters,
}

struct FrameSnapshot {
    canvas: Canvas,
    clear: bool,
}

#[derive(Clone, Default)]
struct OutputCounters {
    submitted_frames: u64,
    overwritten_frames: u64,
    encoded_frames: u64,
    full_frames: u64,
    diff_frames: u64,
    unchanged_frames: u64,
    sgr_bytes: u64,
    cursor_bytes: u64,
    glyph_bytes: u64,
    changed_cells: u64,
    visible_cells: u64,
    diff_estimates: u64,
    full_estimate_bytes: u64,
    diff_estimate_bytes: u64,
    written_frames: u64,
    written_bytes: u64,
    encode_ns: u64,
    max_encode_ns: u64,
    write_ns: u64,
    max_write_ns: u64,
}

struct TerminalOutput {
    shared: Arc<(Mutex<OutputState>, Condvar)>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl TerminalOutput {
    fn new() -> io::Result<Self> {
        let shared = Arc::new((
            Mutex::new(OutputState {
                pending: None,
                recycle: Vec::new(),
                closing: false,
                counters: OutputCounters::default(),
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("octopus-terminal".to_string())
            .spawn(move || {
                #[cfg(target_os = "windows")]
                boost_terminal_writer_priority();
                terminal_writer_main(worker_shared)
            })?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    fn submit_canvas(&self, canvas: &Canvas, clear_before: bool) {
        let (lock, ready) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        let had_pending = state.pending.is_some();
        let mut snapshot = if let Some(mut pending) = state.pending.take() {
            pending.clear |= clear_before;
            pending
        } else {
            let recycled = state.recycle.pop().unwrap_or_else(|| Canvas::new(0, 0));
            FrameSnapshot {
                canvas: recycled,
                clear: clear_before,
            }
        };
        snapshot.clear |= clear_before;
        snapshot.canvas.width = canvas.width;
        snapshot.canvas.height = canvas.height;
        snapshot.canvas.cells.clear();
        snapshot.canvas.cells.extend_from_slice(&canvas.cells);
        state.counters.submitted_frames += 1;
        if had_pending {
            state.counters.overwritten_frames += 1;
        }
        state.pending = Some(snapshot);
        ready.notify_one();
    }

    fn finish(mut self) -> io::Result<OutputCounters> {
        {
            let (lock, ready) = &*self.shared;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            ready.notify_one();
        }
        self.join()?;
        let (lock, _) = &*self.shared;
        Ok(lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .counters
            .clone())
    }

    fn join(&mut self) -> io::Result<()> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        match worker.join() {
            Ok(result) => result,
            Err(_) => Err(io::Error::other("terminal writer thread panicked")),
        }
    }
}

impl Drop for TerminalOutput {
    fn drop(&mut self) {
        if self.worker.is_none() {
            return;
        }
        {
            let (lock, ready) = &*self.shared;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            ready.notify_one();
        }
        let _ = self.join();
    }
}

#[cfg(target_os = "windows")]
fn boost_terminal_writer_priority() {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }
    const THREAD_PRIORITY_HIGHEST: i32 = 2;
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
}

fn terminal_writer_main(shared: Arc<(Mutex<OutputState>, Condvar)>) -> io::Result<()> {
    let (lock, ready) = &*shared;
    let mut encoder = FrameEncoder::new();
    let mut encoded = Vec::new();
    let mut terminal = TerminalWriter::new()?;
    loop {
        let mut snapshot = {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(snapshot) = state.pending.take() {
                    break snapshot;
                }
                if state.closing {
                    return Ok(());
                }
                state = ready.wait(state).unwrap_or_else(|e| e.into_inner());
            }
        };
        let encode_started = Instant::now();
        let report = encoder.encode(&snapshot.canvas, snapshot.clear, &mut encoded);
        let encode_elapsed = encode_started.elapsed();
        let write_started = Instant::now();
        let write_result = if report.bytes > 0 {
            terminal.write(&encoded)
        } else {
            Ok(())
        };
        let write_elapsed = write_started.elapsed();
        {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.counters.encoded_frames += 1;
            match report.kind {
                FrameKind::Full => state.counters.full_frames += 1,
                FrameKind::Diff => state.counters.diff_frames += 1,
                FrameKind::Unchanged => state.counters.unchanged_frames += 1,
            }
            let encode_ns = encode_elapsed.as_nanos() as u64;
            state.counters.encode_ns += encode_ns;
            state.counters.max_encode_ns = state.counters.max_encode_ns.max(encode_ns);
            state.counters.changed_cells += report.changed_cells as u64;
            state.counters.visible_cells += report.visible_cells as u64;
            state.counters.sgr_bytes += report.sgr_bytes as u64;
            state.counters.cursor_bytes += report.cursor_bytes as u64;
            state.counters.glyph_bytes += report.glyph_bytes as u64;
            if report.full_cost != usize::MAX {
                state.counters.full_estimate_bytes += report.full_cost as u64;
            }
            if report.diff_cost != usize::MAX {
                state.counters.diff_estimates += 1;
                state.counters.diff_estimate_bytes += report.diff_cost as u64;
            }
            if write_result.is_ok() && report.bytes > 0 {
                state.counters.written_frames += 1;
                state.counters.written_bytes += report.bytes as u64;
                let write_ns = write_elapsed.as_nanos() as u64;
                state.counters.write_ns += write_ns;
                state.counters.max_write_ns = state.counters.max_write_ns.max(write_ns);
            }
            if state.recycle.len() < 4 {
                snapshot.canvas.cells.clear();
                state.recycle.push(snapshot.canvas);
            }
        }
        write_result?;
    }
}

#[cfg(target_os = "windows")]
struct TerminalWriter {
    handle: *mut std::ffi::c_void,
    direct: bool,
}

#[cfg(target_os = "windows")]
impl TerminalWriter {
    fn new() -> io::Result<Self> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(std_handle: u32) -> *mut c_void;
            fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
            fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
            fn GetConsoleOutputCP() -> u32;
        }
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
        let handle = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        if handle.is_null() || handle as isize == -1 {
            return Err(io::Error::other("无法取得标准输出句柄"));
        }
        let mut mode = 0u32;
        let is_console = unsafe { GetConsoleMode(handle, &mut mode) } != 0;
        if is_console
            && mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING == 0
            && unsafe { SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let direct = is_console && unsafe { GetConsoleOutputCP() } == 65001;
        Ok(Self { handle, direct })
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn WriteFile(
                handle: *mut c_void,
                buffer: *const u8,
                bytes_to_write: u32,
                bytes_written: *mut u32,
                overlapped: *mut c_void,
            ) -> i32;
        }
        if !self.direct {
            let stdout = io::stdout();
            let mut stdout = stdout.lock();
            stdout.write_all(bytes)?;
            return stdout.flush();
        }
        let mut offset = 0usize;
        while offset < bytes.len() {
            let chunk = (bytes.len() - offset).min(u32::MAX as usize) as u32;
            let mut written = 0u32;
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    bytes.as_ptr().add(offset),
                    chunk,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            if written == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "终端写入返回 0 字节",
                ));
            }
            offset += written as usize;
        }
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
struct TerminalWriter;

#[cfg(not(target_os = "windows"))]
impl TerminalWriter {
    fn new() -> io::Result<Self> {
        Ok(Self)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let stdout = io::stdout();
        let mut stdout = stdout.lock();
        stdout.write_all(bytes)?;
        stdout.flush()
    }
}

enum WaitTimer {
    #[cfg(target_os = "windows")]
    HighRes(WindowsWaitTimer),
    Poll,
}

impl WaitTimer {
    fn new() -> Self {
        #[cfg(target_os = "windows")]
        if let Some(timer) = WindowsWaitTimer::new() {
            return Self::HighRes(timer);
        }
        Self::Poll
    }

    fn label(&self) -> &'static str {
        match self {
            #[cfg(target_os = "windows")]
            Self::HighRes(_) => "highres",
            Self::Poll => "poll",
        }
    }

    fn wait_until_or_input(&self, deadline: Instant) -> io::Result<bool> {
        #[cfg(target_os = "windows")]
        if let Self::HighRes(timer) = self {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(false);
            }
            return timer.wait_until_or_input(remaining);
        }
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(false);
            }
            if event::poll(remaining)? {
                return Ok(true);
            }
        }
    }
}

#[cfg(target_os = "windows")]
struct WindowsWaitTimer {
    timer: *mut std::ffi::c_void,
    input: *mut std::ffi::c_void,
}

#[cfg(target_os = "windows")]
impl WindowsWaitTimer {
    fn new() -> Option<Self> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(std_handle: u32) -> *mut c_void;
            fn CreateWaitableTimerExW(
                timer_attributes: *mut c_void,
                timer_name: *const u16,
                flags: u32,
                desired_access: u32,
            ) -> *mut c_void;
        }
        const STD_INPUT_HANDLE: u32 = -10i32 as u32;
        const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
        const TIMER_ALL_ACCESS: u32 = 0x001f_0003;
        let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        if input.is_null() || input as isize == -1 {
            return None;
        }
        let timer = unsafe {
            CreateWaitableTimerExW(
                std::ptr::null_mut(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if timer.is_null() {
            return None;
        }
        Some(Self { timer, input })
    }

    fn wait_until_or_input(&self, remaining: Duration) -> io::Result<bool> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn SetWaitableTimer(
                timer: *mut c_void,
                due_time: *const i64,
                period: i32,
                completion_routine: *mut c_void,
                completion_arg: *mut c_void,
                resume: i32,
            ) -> i32;
            fn WaitForMultipleObjects(
                count: u32,
                handles: *const *mut c_void,
                wait_all: i32,
                milliseconds: u32,
            ) -> u32;
        }
        let ticks = remaining.as_nanos().div_ceil(100).min(i64::MAX as u128) as i64;
        let due_time = -ticks.max(1);
        let set = unsafe {
            SetWaitableTimer(
                self.timer,
                &due_time,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        let handles = [self.input, self.timer];
        match unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, u32::MAX) } {
            0 => Ok(true),
            1 => Ok(false),
            u32::MAX => Err(io::Error::last_os_error()),
            other => Err(io::Error::other(format!(
                "等待终端输入或帧时钟失败：{other}"
            ))),
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for WindowsWaitTimer {
    fn drop(&mut self) {
        #[link(name = "kernel32")]
        extern "system" {
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        unsafe {
            CloseHandle(self.timer);
        }
    }
}

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        #[cfg(target_os = "windows")]
        let original_cp = enable_utf8_console_output();
        let guard = Self {
            active: true,
            #[cfg(target_os = "windows")]
            original_cp,
        };
        let mut stdout = io::stdout();
        execute!(
            stdout,
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableFocusChange,
            EnableBracketedPaste,
            Hide,
            Clear(ClearType::All),
            ResetColor
        )?;
        let _ = write!(stdout, "\x1b]0;OCTOPUS · 深野\x07");
        let _ = stdout.flush();
        Ok(guard)
    }

    fn restore(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        let mut stdout = io::stdout();
        let _ = execute!(
            stdout,
            DisableBracketedPaste,
            DisableFocusChange,
            DisableMouseCapture,
            ResetColor,
            Show,
            LeaveAlternateScreen
        );
        pointer::ensure_visible();
        ime::restore();
        audio::shutdown();
        let _ = stdout.flush();
        let _ = disable_raw_mode();
        #[cfg(target_os = "windows")]
        restore_console_output_cp(self.original_cp.take());
    }
}

#[cfg(target_os = "windows")]
fn enable_utf8_console_output() -> Option<u32> {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn GetConsoleOutputCP() -> u32;
        fn SetConsoleOutputCP(code_page: u32) -> i32;
    }
    let handle = unsafe { GetStdHandle(-11i32 as u32) };
    if handle.is_null() || handle as isize == -1 {
        return None;
    }
    let original = unsafe { GetConsoleOutputCP() };
    if original == 0 || original == 65001 {
        return None;
    }
    if unsafe { SetConsoleOutputCP(65001) } == 0 {
        return None;
    }
    Some(original)
}

#[cfg(target_os = "windows")]
fn restore_console_output_cp(original: Option<u32>) {
    if let Some(code_page) = original {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetConsoleOutputCP(code_page: u32) -> i32;
        }
        unsafe {
            SetConsoleOutputCP(code_page);
        }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

fn run_live(
    cli: &Cli,
    pack_info: Option<texture_pack::PackInfo>,
    settings: Settings,
) -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other(
            "需要交互式终端。请在 Windows Terminal 等终端中直接运行；截图可使用 --render-ansi。",
        ));
    }
    // Bind before world generation, during which the user may switch windows.
    ime::terminal_focused();
    let mut startup = prepare_live_startup(cli);
    let glyphs = resolve_glyphs(cli, false);
    let missing_octant_font =
        cli.glyphs.is_none() && glyphs == GlyphMode::Octant && live_font_misses_octants();
    if missing_octant_font && startup.startup_note.is_none() {
        startup.startup_note = Some(
            "当前终端字体缺少八分格字符 · 请直接双击 OCTOPUS.exe 或换用 Cascadia Mono NF"
                .to_string(),
        );
    }
    let initial_toast = startup
        .initial_toast
        .or_else(|| {
            missing_octant_font.then(|| {
                (
                    "当前字体缺少八分格字符  ·  直接双击 OCTOPUS.exe 可自动启用内嵌完整字体"
                        .to_string(),
                    ToastTone::Warn,
                )
            })
        })
        .or_else(|| {
            pack_info.map(|info| {
                (
                    format!(
                        "材质包 {}  ·  已加载 {} 张本地贴图",
                        info.name, info.loaded_textures
                    ),
                    ToastTone::Info,
                )
            })
        });
    let mut guard = TerminalGuard::enter()?;
    audio::init(!cli.mute && settings.sound_enabled);
    audio::set_volume(settings.volume as f32 / 100.0);
    let mut app = App::new(AppOptions {
        world: startup.world,
        loaded_meta: startup.loaded_meta,
        save_path: startup.save_path,
        no_save: cli.no_save,
        backup_pending: startup.backup_pending,
        start_in_play: cli.play,
        time_override: cli.time,
        fps: cli.fps,
        threads: cli.threads,
        glyphs,
        settings,
        settings_path: None,
        startup_note: startup.startup_note,
        initial_toast,
    });

    pointer::start_capture();
    let output = TerminalOutput::new()?;
    let (mut cols, mut rows) = terminal::size()?;
    let frame_duration = Duration::from_secs_f64(1.0 / cli.fps.max(1) as f64);
    let live_started = Instant::now();
    let test_quit_after = env::var("OCTOPUS_LIVE_TEST_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_millis);
    let test_turn = env::var("OCTOPUS_LIVE_TEST_TURN").is_ok_and(|value| value == "1");
    if test_turn {
        let _ = app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    }
    let mut frames = 0u64;
    let mut render_ns = 0u64;
    let mut submit_ns = 0u64;
    let mut max_frame_gap_ns = 0u64;
    let mut previous_frame_at = live_started;
    let mut next_frame = Instant::now();
    let mut previous_frame_step = None;
    let mut last_frame = Instant::now();
    let mut clear_before_frame = false;
    let waiter = WaitTimer::new();
    'main: loop {
        let mut has_event = false;
        loop {
            if Instant::now() >= next_frame {
                break;
            }
            if waiter.wait_until_or_input(next_frame)? && event::poll(Duration::ZERO)? {
                has_event = true;
                break;
            }
            // 单独的 Shift/Ctrl/Alt 等修饰键也会唤醒原始输入句柄，
            // 但 crossterm 会过滤掉这些记录；继续等到真正的输入或帧截止，
            // 避免提前渲染，更不能直接调用会阻塞的 event::read()。
        }
        if has_event || event::poll(Duration::ZERO)? {
            loop {
                match event::read()? {
                    Event::Key(key) => match app.handle_key(key) {
                        AppSignal::Quit => {
                            break 'main;
                        }
                        AppSignal::Continue => {}
                    },
                    Event::Mouse(mouse) => match app.handle_mouse(mouse) {
                        AppSignal::Quit => {
                            break 'main;
                        }
                        AppSignal::Continue => {}
                    },
                    Event::FocusLost => app.set_terminal_focus(false),
                    Event::FocusGained => app.set_terminal_focus(true),
                    Event::Paste(text) => app.handle_paste(&text),
                    Event::Resize(new_cols, new_rows) => {
                        cols = new_cols;
                        rows = new_rows;
                        clear_before_frame = true;
                    }
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        for pointer_event in pointer::take_events() {
            if let AppSignal::Quit = app.handle_pointer_event(pointer_event) {
                break 'main;
            }
        }

        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().clamp(0.001, 0.08);
        last_frame = now;
        app.update(dt);
        {
            let render_started = Instant::now();
            let canvas = app.render_to_canvas(cols as usize, rows as usize);
            let submit_started = Instant::now();
            render_ns += (submit_started - render_started).as_nanos() as u64;
            output.submit_canvas(canvas, clear_before_frame);
            let submitted_at = Instant::now();
            submit_ns += (submitted_at - submit_started).as_nanos() as u64;
            if frames > 0 {
                max_frame_gap_ns =
                    max_frame_gap_ns.max((submitted_at - previous_frame_at).as_nanos() as u64);
            }
            previous_frame_at = submitted_at;
        }
        clear_before_frame = false;
        frames += 1;
        if test_quit_after.is_some_and(|limit| live_started.elapsed() >= limit) {
            break 'main;
        }

        let rendered_at = Instant::now();
        let frame_step = app.preferred_frame_duration(frame_duration);
        next_frame =
            advance_frame_deadline(next_frame, previous_frame_step, frame_step, rendered_at);
        previous_frame_step = Some(frame_step);
        continue 'main;
    }

    let loop_elapsed_ms = live_started.elapsed().as_secs_f64() * 1000.0;
    let waiter_label = waiter.label();
    let save_stats = app.save_stats();
    let modal_cache_hits = app.modal_cache_hits();
    let counters = output.finish()?;
    guard.restore();
    if let Some(path) = env::var_os("OCTOPUS_LIVE_STATS").filter(|path| !path.is_empty()) {
        let frames_f = frames.max(1) as f64;
        let encoded_f = counters.encoded_frames.max(1) as f64;
        let written_f = counters.written_frames.max(1) as f64;
        let visible_f = counters.visible_cells.max(1) as f64;
        let diff_estimates_f = counters.diff_estimates.max(1) as f64;
        let other_bytes = counters
            .written_bytes
            .saturating_sub(counters.sgr_bytes)
            .saturating_sub(counters.cursor_bytes)
            .saturating_sub(counters.glyph_bytes);
        let summary = format!(
            "elapsed_ms={loop_elapsed_ms:.1} cols={cols} rows={rows} frames={frames} fps={:.2} interval_ms_avg={:.2} interval_ms_max={:.2} render_ms_avg={:.2} submit_ms_avg={:.2} timer={waiter_label} queued={} overwritten={} encoded={} full={} diff={} unchanged={} written={} changed_pct_avg={:.1} full_est_kb={:.1} diff_est_kb={:.1} avg_kb={:.1} sgr_kb={:.1} cursor_kb={:.1} glyph_kb={:.1} other_kb={:.1} encode_ms_avg={:.2} encode_ms_max={:.2} write_ms_avg={:.2} write_ms_max={:.2} written_mb={:.1} write_mb_s={:.1} save_count={} save_full={} save_delta={} save_ms_avg={:.2} save_ms_max={:.2} modal_cache_hits={modal_cache_hits}\n",
            frames as f64 * 1000.0 / loop_elapsed_ms.max(1.0),
            loop_elapsed_ms / frames_f,
            max_frame_gap_ns as f64 / 1_000_000.0,
            render_ns as f64 / 1_000_000.0 / frames_f,
            submit_ns as f64 / 1_000_000.0 / frames_f,
            counters.submitted_frames,
            counters.overwritten_frames,
            counters.encoded_frames,
            counters.full_frames,
            counters.diff_frames,
            counters.unchanged_frames,
            counters.written_frames,
            counters.changed_cells as f64 * 100.0 / visible_f,
            counters.full_estimate_bytes as f64 / encoded_f / 1024.0,
            counters.diff_estimate_bytes as f64 / diff_estimates_f / 1024.0,
            counters.written_bytes as f64 / 1024.0 / written_f,
            counters.sgr_bytes as f64 / 1024.0 / written_f,
            counters.cursor_bytes as f64 / 1024.0 / written_f,
            counters.glyph_bytes as f64 / 1024.0 / written_f,
            other_bytes as f64 / 1024.0 / written_f,
            counters.encode_ns as f64 / 1_000_000.0 / encoded_f,
            counters.max_encode_ns as f64 / 1_000_000.0,
            counters.write_ns as f64 / 1_000_000.0 / written_f,
            counters.max_write_ns as f64 / 1_000_000.0,
            counters.written_bytes as f64 / (1024.0 * 1024.0),
            counters.written_bytes as f64 / (1024.0 * 1024.0)
                / (counters.write_ns as f64 / 1_000_000_000.0).max(0.001),
            save_stats.count,
            save_stats.full_saves,
            save_stats.delta_saves,
            if save_stats.count > 0 {
                save_stats.total_ms / save_stats.count as f64
            } else {
                0.0
            },
            save_stats.max_ms,
        );
        let _ = fs::write(path, summary);
    }
    Ok(())
}

fn advance_frame_deadline(
    previous_deadline: Instant,
    previous_step: Option<Duration>,
    frame_step: Duration,
    rendered_at: Instant,
) -> Instant {
    if previous_step.is_some_and(|previous| frame_step < previous) {
        return rendered_at;
    }
    let scheduled = previous_deadline + frame_step;
    if scheduled < rendered_at {
        rendered_at
    } else {
        scheduled
    }
}

fn run() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cli = match parse_args(&args) {
        Ok(cli) => cli,
        Err(message) => {
            eprintln!("参数错误：{message}\n\n使用 --help 查看完整用法。");
            std::process::exit(2);
        }
    };
    if cli.help {
        print_usage();
        return Ok(());
    }
    if cli.version {
        let label = if cfg!(octopus_private_minecraft) {
            "octopus-private"
        } else {
            "octopus"
        };
        println!("{label} {VERSION}");
        return Ok(());
    }
    if cli.restore_terminal {
        #[cfg(target_os = "windows")]
        {
            if launcher::restore_terminal()? {
                println!("已恢复 OCTOPUS 修改前的 Windows Terminal 配置，并移除 OCTOPUS 片段。");
            } else {
                println!("未找到可恢复的 Windows Terminal 备份，未做修改。");
            }
            return Ok(());
        }
        #[cfg(not(target_os = "windows"))]
        {
            println!("--restore-terminal 仅支持 Windows。");
            return Ok(());
        }
    }
    if args.is_empty() && !cli.no_terminal_setup && launcher::launch_in_terminal() {
        return Ok(());
    }
    let settings = Settings::load().normalized();
    let pack_info = match configure_texture_pack(&cli, &settings) {
        Ok(info) => info,
        Err(message) => {
            eprintln!("材质包错误：{message}");
            std::process::exit(2);
        }
    };
    if cli.texture_info {
        let expected_faces = (usize::from(crate::block::BLOCK_COUNT) - 1) * 6;
        let info = pack_info.as_ref();
        println!(
            "{}",
            serde_json::json!({
                "source": match info {
                    Some(pack) if pack.embedded_version.is_some() => "embedded-minecraft",
                    Some(_) => "external-pack",
                    None => "octopus-procedural",
                },
                "minecraft_version": info.and_then(|pack| pack.embedded_version.as_deref()),
                "complete_blocks": info.map_or(0, |pack| pack.complete_blocks),
                "bound_faces": info.map_or(0, |pack| pack.bound_faces),
                "expected_faces": expected_faces,
                "missing_faces": info.map_or(expected_faces, |pack| pack.missing_faces),
                "external_faces": info.map_or(0, |pack| pack.external_faces),
                "loaded_tiles": info.map_or(0, |pack| pack.loaded_textures),
                "air_id": crate::block::AIR,
                "empty_slot": crate::block::EMPTY_SLOT,
                "warnings": info.map_or(0, |pack| pack.warnings.len()),
            })
        );
        return Ok(());
    }
    if let Some(info) = &pack_info {
        if let Some(version) = &info.embedded_version {
            eprintln!(
                "内置 Minecraft Java {version}，已绑定 {} 种方块、{} 个面；外部包覆盖 {} 个面",
                info.complete_blocks, info.bound_faces, info.external_faces
            );
        } else {
            eprintln!(
                "材质包 {}：已加载 {} 个材质，绑定 {} 个方块面，{} 项使用 Octopus 原材质",
                info.name, info.loaded_textures, info.bound_faces, info.missing_faces
            );
        }
        for warning in &info.warnings {
            eprintln!("材质包提示：{warning}");
        }
    }
    if let Some(path) = &cli.export {
        return run_export(&cli, path);
    }
    if let Some(path) = &cli.render_ansi {
        return run_render_ansi(&cli, path);
    }
    if let Some(frames) = cli.benchmark {
        return run_benchmark(&cli, frames);
    }
    run_live(&cli, pack_info, settings)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("错误：{err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
