use std::collections::HashSet;
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::audio::{self, Sound};
use crate::block::{def, shape, BlockId, Shape};
use crate::commands::{self, CommandAction};
use crate::ime;
use crate::math::{fnv1a64, hash_u32, Rng, Vec3, TAU};
use crate::overlays::{self, CommandSuggestion, CommandViewModel};
use crate::player::{
    break_block, collides, command_blocks, place_block, target_block, update_player, use_block,
    BreakOutcome, MoveInput, PlaceOutcome, Player, UseOutcome, MAX_PLAYER_Y,
};
use crate::pointer;
use crate::render::{
    draw_crosshair, draw_particles, draw_selection_outline, spawn_block_particles,
    update_particles, Camera, GlyphMode, RenderProfile, Renderer,
};
use crate::save_service::SaveService;
use crate::screens::{
    self, braille_pixels_to_canvas_parallel, draw_confirm_new, draw_help, draw_hud, draw_pause,
    draw_title, format_hour, octant_pixels_to_canvas_parallel, pixels_to_canvas_parallel,
    quadrant_pixels_to_canvas_parallel, ConfirmModel, HudModel, PauseModel, TitleModel, ToastModel,
    ToastTone, MIN_COLS, MIN_ROWS,
};
use crate::settings::{RenderQuality, Settings};
use crate::ui::Canvas;
use crate::world::{
    backup_world, RayHit, SaveMeta, SpawnPoint, World, SEA_SURFACE, WORLD_X, WORLD_Y, WORLD_Z,
};

mod console;
mod inventory;
mod save;
mod scene;

use save::SaveFlavor;
pub use save::SaveStats;
use scene::SceneCache;

pub const SECONDS_PER_HOUR: f32 = 55.0;
const TITLE_TIME_SCALE: f32 = 0.35;
const AUTOSAVE_INTERVAL: f32 = 60.0;
const DEFAULT_START_HOUR: f32 = 16.8;
const TITLE_SCALE: f32 = 0.21;
const BREAK_REPEAT_SECS: f32 = 0.18;
const PLACE_REPEAT_SECS: f32 = 0.20;
const MODAL_SCENE_REFRESH_SECS: f32 = 0.25;
const MODAL_FRAME_INTERVAL_MS: u64 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Title,
    Playing,
    Paused,
    Help {
        from: HelpFrom,
    },
    ConfirmNew {
        from: ConfirmFrom,
        selection: usize,
    },
    Inventory,
    Command {
        input: String,
        cursor_chars: usize,
        feedback: Option<String>,
        hover: Option<usize>,
        selected: Option<usize>,
    },
    Settings {
        from: SettingsFrom,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpFrom {
    Title,
    Playing,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsFrom {
    Title,
    Paused,
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmFrom {
    Title,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppSignal {
    Continue,
    Quit,
}

enum CommandEffect {
    Close(String, ToastTone),
    ModeChanged,
}

struct Toast {
    text: String,
    tone: ToastTone,
    age: f32,
    ttl: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TargetKey {
    world: (u64, usize, u64),
    eye: [u32; 3],
    yaw: u32,
    pitch: u32,
}

impl Toast {
    fn alpha(&self) -> f32 {
        ((self.ttl - self.age) / 0.35).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameProfile {
    pub render: RenderProfile,
    pub world_pixels_ms: f64,
    pub glyphs_ms: f64,
    pub ui_ms: f64,
    pub canvas_ms: f64,
}

pub struct AppOptions {
    pub world: World,
    pub loaded_meta: Option<SaveMeta>,
    pub save_path: PathBuf,
    pub no_save: bool,
    pub backup_pending: bool,
    pub start_in_play: bool,
    pub time_override: Option<f32>,
    pub threads: Option<usize>,
    pub glyphs: GlyphMode,
    pub settings: Settings,
    pub settings_path: Option<PathBuf>,
    pub startup_note: Option<String>,
    pub initial_toast: Option<(String, ToastTone)>,
}

pub struct App {
    world: World,
    player: Player,
    renderer: Renderer,
    canvas: Option<Canvas>,
    mode: Mode,
    home: SpawnPoint,
    seed: u64,
    can_continue: bool,
    title_note: String,
    title_selection: usize,
    pause_selection: usize,
    settings_selection: usize,
    settings_status: Option<String>,
    settings: Settings,
    settings_path: PathBuf,
    inventory: inventory::Inventory,
    command_history: Vec<String>,
    command_history_pos: Option<usize>,
    hour: f32,
    time_frozen: bool,
    hotbar: [Option<BlockId>; 9],
    slot: usize,
    mined: u64,
    placed: u64,
    play_seconds: f64,
    save_path: PathBuf,
    no_save: bool,
    backup_pending: bool,
    has_played: bool,
    exit_save_failed: bool,
    particles: Vec<crate::render::Particle>,
    target: Option<RayHit>,
    target_fresh: bool,
    target_key: Option<TargetKey>,
    toast: Option<Toast>,
    save_status: Option<String>,
    held: HashSet<KeyCode>,
    modifiers: KeyModifiers,
    held_mouse: Option<MouseButton>,
    interaction_latched: bool,
    edit_repeat_accum: f32,
    glyphs: GlyphMode,
    last_mouse: Option<(u16, u16)>,
    recenter_guard_until: Option<Instant>,
    edge_steer: Option<(f32, f32)>,
    ui_mouse_down: Option<(u16, u16)>,
    last_space_tap: Option<Instant>,
    space_down: bool,
    ime_command_active: bool,
    terminal_active: bool,
    ime_focused: bool,
    ime_checked_at: Option<Instant>,
    cursor_hidden: bool,
    sound_on: bool,
    last_step_count: i64,
    water_sound_clock: f32,
    viewport_cols: usize,
    viewport_rows: usize,
    anim_time: f32,
    rng: Rng,
    auto_save_clock: f32,
    pending_confirm_seed: u64,
    title_cam_y: f32,
    title_hour: f32,
    hud_hidden: bool,
    hud_idle: f32,
    saved_revision: Option<u64>,
    save_service: Option<SaveService>,
    save_in_flight: Option<SaveFlavor>,
    save_queued: Option<SaveFlavor>,
    save_stats: SaveStats,
    scene_cache: Option<SceneCache>,
    modal_cache_hits: u64,
    pub frame_profile: FrameProfile,
}

impl App {
    pub fn new(options: AppOptions) -> Self {
        let AppOptions {
            world,
            loaded_meta,
            save_path,
            no_save,
            backup_pending,
            start_in_play,
            time_override,
            threads,
            glyphs,
            settings,
            settings_path,
            startup_note,
            initial_toast,
        } = options;
        let settings = settings.normalized();
        let settings_path = settings_path.unwrap_or_else(Settings::path);
        let home = world.find_spawn();
        let seed = world.seed;
        let can_continue = loaded_meta.is_some();
        let mut player;
        let mut hour;
        let time_frozen;
        let hotbar;
        let slot;
        let mined;
        let placed;
        let play_seconds;
        let mut title_note;

        if let Some(meta) = loaded_meta {
            player = Player::new(meta.player_pos, meta.yaw);
            player.pitch = meta.pitch.clamp(-1.47, 1.47);
            player.flying = meta.flying;
            hour = meta.hour.rem_euclid(24.0);
            time_frozen = meta.time_frozen;
            hotbar = meta.hotbar;
            slot = meta.slot.min(8);
            mined = meta.mined;
            placed = meta.placed;
            play_seconds = meta.play_seconds;
            if player.pos.y < 1.0 || player.pos.y > MAX_PLAYER_Y || collides(&world, player.pos) {
                player = Player::new(home.pos, home.yaw);
            }
            title_note = format!(
                "已找到存档  ·  世界时间 {}  ·  种子 {}",
                format_hour(hour),
                seed
            );
        } else {
            player = Player::new(home.pos, home.yaw);
            player.pitch = -0.075;
            hour = DEFAULT_START_HOUR;
            time_frozen = false;
            hotbar = [None; 9];
            slot = 0;
            mined = 0;
            placed = 0;
            play_seconds = 0.0;
            title_note = "一片尚未留下足迹的大陆".to_string();
        }
        if let Some(ref note) = startup_note {
            title_note = note.clone();
        }
        if let Some(override_hour) = time_override {
            hour = override_hour.rem_euclid(24.0);
            if !can_continue {
                title_note = format!("新世界  ·  种子 {seed}  ·  从 {} 启程", format_hour(hour));
            } else if startup_note.is_none() {
                title_note = format!(
                    "已找到存档  ·  世界时间 {}  ·  种子 {}",
                    format_hour(hour),
                    seed
                );
            }
        }

        let toast = initial_toast.map(|(text, tone)| Toast {
            text,
            tone,
            age: 0.0,
            ttl: 4.2,
        });
        let mode = if start_in_play {
            Mode::Playing
        } else {
            Mode::Title
        };
        let mut renderer = Renderer::new(threads);
        renderer.set_render_settings(&settings.render_settings());
        let mut app = Self {
            world,
            player,
            renderer,
            canvas: None,
            mode,
            home,
            seed,
            can_continue,
            title_note,
            title_selection: 0,
            pause_selection: 0,
            settings_selection: 0,
            settings_status: None,
            settings,
            settings_path,
            inventory: inventory::Inventory::default(),
            command_history: Vec::new(),
            command_history_pos: None,
            hour,
            time_frozen,
            hotbar,
            slot,
            mined,
            placed,
            play_seconds,
            save_path,
            no_save,
            backup_pending,
            has_played: start_in_play,
            exit_save_failed: false,
            particles: Vec::new(),
            target: None,
            target_fresh: false,
            target_key: None,
            toast,
            save_status: None,
            held: HashSet::new(),
            modifiers: KeyModifiers::empty(),
            held_mouse: None,
            interaction_latched: false,
            edit_repeat_accum: 0.0,
            glyphs,
            last_mouse: None,
            recenter_guard_until: None,
            edge_steer: None,
            ui_mouse_down: None,
            last_space_tap: None,
            space_down: false,
            ime_command_active: false,
            terminal_active: true,
            ime_focused: false,
            ime_checked_at: None,
            cursor_hidden: false,
            sound_on: audio::enabled(),
            last_step_count: 0,
            water_sound_clock: 0.0,
            viewport_cols: 160,
            viewport_rows: 45,
            anim_time: 0.0,
            rng: Rng::new(seed ^ 0x0c70_9055_1234_5678),
            auto_save_clock: 0.0,
            pending_confirm_seed: 0,
            title_cam_y: 0.0,
            title_hour: hour,
            hud_hidden: false,
            hud_idle: 0.0,
            saved_revision: None,
            save_service: None,
            save_in_flight: None,
            save_queued: None,
            save_stats: SaveStats::default(),
            scene_cache: None,
            modal_cache_hits: 0,
            frame_profile: FrameProfile::default(),
        };
        app.reset_title_cam_height();
        app
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn prime_snapshot(&mut self, anim_time: f32) {
        self.anim_time = anim_time.max(0.0);
        self.reset_title_cam_height();
        if self.mode == Mode::Playing {
            self.refresh_target();
        }
    }

    pub fn set_snapshot_view(&mut self, view: &str) {
        self.held.clear();
        self.modifiers = KeyModifiers::empty();
        self.toast = None;
        match view {
            "title" => {
                self.mode = Mode::Title;
            }
            "play" | "playing" | "world" => {
                self.mode = Mode::Playing;
                self.has_played = true;
                self.refresh_target();
            }
            "pause" | "paused" => {
                self.mode = Mode::Paused;
                self.pause_selection = 2;
                self.save_status = Some(format!("已保存  ·  世界时间 {}", format_hour(self.hour)));
                self.clear_target();
            }
            "help" => {
                self.mode = Mode::Help {
                    from: HelpFrom::Playing,
                };
                self.clear_target();
            }
            "confirm" => {
                self.pending_confirm_seed = random_seed_excluding(self.seed);
                self.mode = Mode::ConfirmNew {
                    from: ConfirmFrom::Paused,
                    selection: 0,
                };
                self.clear_target();
            }
            "title_help" => {
                self.mode = Mode::Help {
                    from: HelpFrom::Title,
                };
            }
            "inventory" | "stairs" | "fixtures" => {
                self.show_inventory();
                let sample = match view {
                    "stairs" => Some(crate::block::OAK_STAIRS),
                    "fixtures" => Some(crate::block::OAK_DOOR),
                    _ => None,
                };
                if let Some(id) = sample {
                    self.select_inventory_tab(crate::block::inventory_tab_for_block(id));
                }
            }
            "command" => {
                self.mode = Mode::Command {
                    input: "/".to_string(),
                    cursor_chars: 1,
                    feedback: None,
                    hover: Some(0),
                    selected: None,
                };
                self.clear_target();
            }
            "settings" => {
                self.mode = Mode::Settings {
                    from: SettingsFrom::Playing,
                };
                self.settings_selection = 0;
                self.settings_status = None;
                self.clear_target();
            }
            _ => {}
        }
    }

    fn toast(&mut self, text: impl Into<String>, tone: ToastTone) {
        self.toast = Some(Toast {
            text: text.into(),
            tone,
            age: 0.0,
            ttl: 2.35,
        });
    }

    fn toggle_sound(&mut self) {
        let enabled = !self.sound_on;
        self.set_sound_state(enabled, true);
        self.persist_settings("声音设置已更新");
    }

    fn block_below_player(&self) -> BlockId {
        let x = self.player.pos.x.floor() as i32;
        let y = (self.player.pos.y - 0.15).floor() as i32;
        let z = self.player.pos.z.floor() as i32;
        self.world.get(x, y, z)
    }

    fn title_geometry(&self, anim: f32) -> (Vec3, Vec3, f32, f32, f32) {
        let forward = Vec3::new(self.home.yaw.sin(), 0.0, -self.home.yaw.cos());
        let mut focus = self.home.pos + forward * 11.0 + Vec3::new(0.0, 4.0, 0.0);
        focus.x = focus.x.clamp(10.0, WORLD_X as f32 - 10.0);
        focus.z = focus.z.clamp(10.0, WORLD_Z as f32 - 10.0);
        let base_offset = Vec3::new(-forward.x * 25.0, 15.5, -forward.z * 25.0);
        let offset = rotate_y(base_offset, anim * TITLE_SCALE);
        let mut pos = focus + offset;
        pos.x = pos.x.clamp(5.0, WORLD_X as f32 - 5.0);
        pos.z = pos.z.clamp(5.0, WORLD_Z as f32 - 5.0);

        let cx = pos.x.floor() as i32;
        let cz = pos.z.floor() as i32;
        let mut max_top = SEA_SURFACE;
        for (ox, oz) in [(0, 0), (3, 0), (-3, 0), (0, 3), (0, -3), (2, 2), (-2, -2)] {
            let tx = (cx + ox).clamp(0, WORLD_X as i32 - 1);
            let tz = (cz + oz).clamp(0, WORLD_Z as i32 - 1);
            max_top = max_top.max(self.world.top_surface_y(tx, tz));
        }
        let min_y = (max_top + 4.4)
            .max(SEA_SURFACE + 6.0)
            .min(WORLD_Y as f32 + 8.0);
        let pos = Vec3::new(pos.x, pos.y.max(min_y), pos.z);
        let dir = (focus - pos).normalized();
        let yaw = dir.x.atan2(-dir.z);
        let pitch = dir.y.clamp(-1.0, 1.0).asin().clamp(-1.45, 1.45);
        (pos, focus, yaw, pitch, min_y)
    }

    fn reset_title_cam_height(&mut self) {
        let (pos, _, _, _, min_y) = self.title_geometry(self.anim_time);
        self.title_cam_y = pos.y.max(min_y);
    }

    fn title_camera(&self) -> Camera {
        let (pos, _, yaw, pitch, min_y) = self.title_geometry(self.anim_time);
        Camera::new(
            Vec3::new(pos.x, self.title_cam_y.max(min_y), pos.z),
            yaw,
            pitch,
        )
    }

    fn update_title_camera(&mut self, dt: f32) {
        let (pos, _, _, _, min_y) = self.title_geometry(self.anim_time);
        let desired = pos.y.max(min_y);
        let rate = if desired > self.title_cam_y { 7.0 } else { 1.5 };
        let blend = 1.0 - (-dt * rate).exp();
        self.title_cam_y += (desired - self.title_cam_y) * blend;
    }

    fn scene_for_mode(&self) -> (Camera, f32) {
        match &self.mode {
            Mode::Title
            | Mode::Help {
                from: HelpFrom::Title,
            }
            | Mode::Settings {
                from: SettingsFrom::Title,
            } => (self.title_camera(), self.title_hour),
            _ => (self.player.camera(), self.hour),
        }
    }

    fn refresh_target(&mut self) {
        if self.mode == Mode::Playing {
            let eye = self.player.eye();
            let key = TargetKey {
                world: self.world.render_key(),
                eye: [eye.x.to_bits(), eye.y.to_bits(), eye.z.to_bits()],
                yaw: self.player.yaw.to_bits(),
                pitch: self.player.pitch.to_bits(),
            };
            if self.target_key != Some(key) {
                self.target = target_block(&self.world, &self.player);
                self.target_key = Some(key);
            }
            self.target_fresh = true;
        } else {
            self.clear_target();
        }
    }

    fn clear_target(&mut self) {
        self.target = None;
        self.target_key = None;
        self.target_fresh = false;
    }

    fn held(&self, code: KeyCode) -> bool {
        self.held.contains(&code)
    }

    fn held_char(&self, ch: char) -> bool {
        self.held.contains(&KeyCode::Char(ch))
    }

    fn clear_input(&mut self) {
        self.held.clear();
        self.modifiers = KeyModifiers::empty();
        self.last_mouse = None;
        self.recenter_guard_until = None;
        self.edge_steer = None;
        self.ui_mouse_down = None;
        self.inventory.cancel_press();
        self.last_space_tap = None;
        self.held_mouse = None;
        self.interaction_latched = false;
        self.edit_repeat_accum = 0.0;
        self.space_down = false;
    }

    fn enter_playing(&mut self) {
        self.exit_save_failed = false;
        self.mode = Mode::Playing;
        self.has_played = true;
        self.save_status = None;
        self.inventory = inventory::Inventory::default();
        self.clear_input();
        self.refresh_target();
    }

    fn open_paused(&mut self) {
        self.mode = Mode::Paused;
        self.pause_selection = 0;
        self.save_status = None;
        self.clear_target();
        self.clear_input();
        audio::play(Sound::UiOpen);
    }

    fn return_to_title(&mut self) {
        let saved = !self.no_save && self.has_played;
        if !self.no_save && self.has_played && !self.save_current(false) {
            self.toast("返回标题前保存失败，已留在暂停菜单", ToastTone::Warn);
            audio::play(Sound::CommandError);
            return;
        }
        let note = if self.no_save {
            "当前旅程"
        } else {
            "已保存"
        };
        self.particles.clear();
        self.clear_target();
        self.toast = None;
        self.save_status = None;
        self.clear_input();
        self.can_continue = true;
        self.title_selection = 0;
        self.pause_selection = 0;
        self.auto_save_clock = 0.0;
        self.title_note = format!(
            "{}  ·  世界时间 {}  ·  种子 {}",
            note,
            format_hour(self.hour),
            self.seed
        );
        self.has_played = false;
        self.title_hour = self.hour;
        self.mode = Mode::Title;
        self.reset_title_cam_height();
        audio::play(if saved { Sound::Save } else { Sound::UiBack });
    }

    fn open_help(&mut self, from: HelpFrom) {
        self.mode = Mode::Help { from };
        self.clear_target();
        self.clear_input();
        audio::play(Sound::UiOpen);
    }

    fn open_settings(&mut self, from: SettingsFrom) {
        self.mode = Mode::Settings { from };
        self.settings_selection = 0;
        self.settings_status = None;
        self.clear_target();
        self.clear_input();
        audio::play(Sound::UiOpen);
    }

    fn close_settings(&mut self, from: SettingsFrom) {
        self.clear_input();
        audio::play(Sound::UiBack);
        match from {
            SettingsFrom::Title => self.mode = Mode::Title,
            SettingsFrom::Paused => self.mode = Mode::Paused,
            SettingsFrom::Playing => {
                self.mode = Mode::Playing;
                self.refresh_target();
            }
        }
    }

    fn persist_settings(&mut self, ok_message: &str) {
        self.settings = self.settings.clone().normalized();
        match self.settings.save_to(&self.settings_path) {
            Ok(()) => self.settings_status = Some(ok_message.to_string()),
            Err(err) => {
                self.settings_status = Some("设置保存失败".to_string());
                self.toast(format!("保存设置失败：{err}"), ToastTone::Warn);
            }
        }
    }

    fn apply_live_settings(&mut self) {
        self.renderer
            .set_render_settings(&self.settings.render_settings());
        audio::set_volume(self.settings.volume as f32 / 100.0);
    }

    fn set_sound_state(&mut self, enabled: bool, announce: bool) {
        self.sound_on = enabled;
        self.settings.sound_enabled = enabled;
        audio::set_enabled(enabled);
        if announce {
            if enabled {
                audio::play(Sound::UiConfirm);
                self.toast("音效已开启", ToastTone::Info);
            } else {
                self.toast("音效已关闭", ToastTone::Info);
            }
        }
    }

    fn set_view_distance(&mut self, distance: f32) {
        self.settings.view_distance = if distance.is_finite() {
            distance.clamp(48.0, 160.0).round()
        } else {
            104.0
        };
        self.apply_live_settings();
        self.persist_settings("视距已更新");
    }

    fn set_render_quality(&mut self, quality: RenderQuality) {
        self.settings.render_quality = quality;
        self.apply_live_settings();
        self.persist_settings("渲染精度已更新");
    }

    fn set_volume_level(&mut self, volume: u8) {
        self.settings.volume = volume.min(100);
        self.apply_live_settings();
        self.persist_settings("音量已更新");
    }

    fn set_sound_setting(&mut self, enabled: bool, announce: bool) {
        self.set_sound_state(enabled, announce);
        self.persist_settings("声音设置已更新");
    }

    fn texture_pack_choices(&self) -> Vec<String> {
        let mut choices = vec!["auto".to_string(), "none".to_string()];
        let current = self.settings.texture_pack.clone();
        if current != "auto" && current != "none" && !choices.contains(&current) {
            choices.push(current);
        }
        if let Some(directory) = Settings::path()
            .parent()
            .map(|path| path.join("texturepacks"))
        {
            if let Ok(entries) = std::fs::read_dir(directory) {
                let mut names: Vec<String> = entries
                    .flatten()
                    .filter_map(|entry| {
                        let path = entry.path();
                        (path.is_dir() && crate::texture_pack::looks_like_pack(&path))
                            .then(|| entry.file_name().to_string_lossy().into_owned())
                    })
                    .collect();
                names.sort();
                for name in names {
                    if !choices.contains(&name) {
                        choices.push(name);
                    }
                }
            }
        }
        choices
    }

    fn texture_pack_label(&self, value: &str) -> String {
        match value {
            "auto" => "自动".to_string(),
            "none" => "内置".to_string(),
            other => other.to_string(),
        }
    }

    fn set_texture_pack_setting(&mut self, value: String) {
        self.settings.texture_pack = value;
        self.persist_settings("材质包将在下次启动生效");
    }

    fn reset_settings(&mut self) {
        self.settings = Settings::default();
        self.sound_on = self.settings.sound_enabled;
        audio::set_enabled(self.sound_on);
        self.apply_live_settings();
        self.persist_settings("已恢复默认设置");
    }

    fn adjust_selected_setting(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        match self.settings_selection {
            0 => self.set_view_distance(self.settings.view_distance + delta as f32 * 8.0),
            1 => {
                let quality = if delta > 0 {
                    self.settings.render_quality.next()
                } else {
                    self.settings.render_quality.prev()
                };
                self.set_render_quality(quality);
            }
            2 => self.set_sound_setting(!self.sound_on, true),
            3 => {
                let next = (self.settings.volume as i32 + delta * 5).clamp(0, 100) as u8;
                self.set_volume_level(next);
            }
            4 => {
                let choices = self.texture_pack_choices();
                let current = choices
                    .iter()
                    .position(|choice| choice == &self.settings.texture_pack)
                    .unwrap_or(0) as i32;
                let next = (current + delta).rem_euclid(choices.len() as i32) as usize;
                let value = choices[next].clone();
                self.set_texture_pack_setting(value);
            }
            _ => {}
        }
        audio::play(Sound::UiMove);
    }

    fn open_command(&mut self) {
        self.command_history_pos = None;
        self.mode = Mode::Command {
            input: "/".to_string(),
            cursor_chars: 1,
            feedback: None,
            hover: None,
            selected: None,
        };
        self.clear_target();
        self.clear_input();
        audio::play(Sound::UiOpen);
    }

    fn sync_pointer_mode(&mut self) {
        let hide = self.terminal_active && matches!(self.mode, Mode::Playing);
        if hide != self.cursor_hidden {
            pointer::set_hidden(hide);
            self.cursor_hidden = hide;
            self.last_mouse = None;
            self.recenter_guard_until = None;
            self.edge_steer = None;
            self.ui_mouse_down = None;
        }
    }

    pub fn set_terminal_focus(&mut self, active: bool) {
        self.terminal_active = active;
        self.ime_checked_at = None;
        if !active {
            self.focus_lost();
        }
        self.sync_pointer_mode();
    }

    fn focus_lost(&mut self) {
        self.clear_input();
        self.ime_checked_at = None;
        self.ime_command_active = false;
        self.ime_focused = false;
        ime::restore_on_blur();
    }

    fn sync_ime_mode(&mut self) {
        if !self.terminal_active {
            ime::restore_on_blur();
            return;
        }
        let command = matches!(self.mode, Mode::Command { .. })
            || (self.mode == Mode::Inventory && self.inventory.searching());
        let now = Instant::now();
        let due = self
            .ime_checked_at
            .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(100));
        if !due && self.ime_focused && command == self.ime_command_active {
            return;
        }
        self.ime_checked_at = Some(now);
        if !ime::terminal_focused() {
            if self.ime_focused {
                self.focus_lost();
            } else {
                ime::restore_on_blur();
            }
            return;
        }
        let refocused = !self.ime_focused;
        if refocused {
            self.ime_focused = true;
        }
        if command != self.ime_command_active || refocused {
            ime::set_command_mode(command);
            self.ime_command_active = command;
        }
    }

    fn close_help(&mut self, from: HelpFrom) {
        self.clear_input();
        audio::play(Sound::UiBack);
        match from {
            HelpFrom::Title => self.mode = Mode::Title,
            HelpFrom::Paused => self.mode = Mode::Paused,
            HelpFrom::Playing => {
                self.mode = Mode::Playing;
                self.refresh_target();
            }
        }
    }

    fn request_new_world(&mut self, from: ConfirmFrom) {
        self.pending_confirm_seed = random_seed_excluding(self.seed);
        let needs_confirm = match from {
            ConfirmFrom::Paused => true,
            ConfirmFrom::Title => {
                self.can_continue || self.save_path.exists() || self.backup_pending
            }
        };
        if needs_confirm {
            self.mode = Mode::ConfirmNew { from, selection: 0 };
            self.clear_input();
            audio::play(Sound::UiConfirm);
        } else {
            self.generate_new_world(self.pending_confirm_seed, from);
        }
    }

    fn cancel_confirm(&mut self, from: ConfirmFrom) {
        self.clear_input();
        audio::play(Sound::UiBack);
        match from {
            ConfirmFrom::Title => self.mode = Mode::Title,
            ConfirmFrom::Paused => self.mode = Mode::Paused,
        }
    }

    fn generate_new_world(&mut self, seed: u64, from: ConfirmFrom) {
        if from == ConfirmFrom::Paused
            && self.has_played
            && !self.no_save
            && !self.save_current(false)
        {
            self.mode = Mode::Paused;
            self.toast("无法保存当前世界，已取消新建", ToastTone::Warn);
            audio::play(Sound::CommandError);
            return;
        }
        if !self.no_save && self.save_path.exists() {
            let backup = next_backup_path(&self.save_path);
            if let Err(err) = backup_world(&self.save_path, &backup) {
                self.toast(format!("备份旧存档失败：{err}"), ToastTone::Warn);
                // A /seed command has an active session even though it skips the title prompt.
                self.mode = if self.has_played || from == ConfirmFrom::Paused {
                    Mode::Paused
                } else {
                    Mode::Title
                };
                audio::play(Sound::CommandError);
                return;
            }
        }
        self.backup_pending = false;
        let world = World::generate(seed);
        let home = world.find_spawn();
        let player = Player::new(home.pos, home.yaw);
        self.world = world;
        self.saved_revision = None;
        self.home = home;
        self.player = player;
        self.seed = seed;
        self.hour = DEFAULT_START_HOUR;
        self.time_frozen = false;
        self.hotbar = [None; 9];
        self.slot = 0;
        self.mined = 0;
        self.placed = 0;
        self.play_seconds = 0.0;
        self.particles.clear();
        self.clear_target();
        self.save_status = None;
        self.can_continue = false;
        self.title_selection = 0;
        self.pause_selection = 0;
        self.inventory = inventory::Inventory::default();
        self.command_history.clear();
        self.command_history_pos = None;
        self.title_note = "一片尚未留下足迹的大陆".to_string();
        self.has_played = true;
        self.hud_hidden = false;
        self.hud_idle = 0.0;
        self.auto_save_clock = 0.0;
        self.last_step_count = 0;
        self.water_sound_clock = 0.0;
        self.anim_time = 0.0;
        self.rng = Rng::new(seed ^ 0x0c70_9055_1234_5678);
        self.exit_save_failed = false;
        self.mode = Mode::Playing;
        self.clear_input();
        self.reset_title_cam_height();
        self.toast = None;
        let mut save_failed = false;
        if !self.no_save && !self.save_current(false) {
            save_failed = true;
        }
        if save_failed {
            self.toast(
                format!("新世界已生成，但写入存档失败  ·  种子 {seed}"),
                ToastTone::Warn,
            );
        } else {
            self.toast(format!("新世界  ·  种子 {seed}"), ToastTone::Success);
        }
        self.refresh_target();
        audio::play(Sound::WorldNew);
    }

    fn request_quit(&mut self) -> AppSignal {
        if !self.has_played || self.no_save || self.save_current(false) {
            return AppSignal::Quit;
        }
        self.open_paused();
        self.exit_save_failed = true;
        self.save_status = Some("保存失败 · F5 重试 · F10 放弃进度退出".into());
        self.toast("保存失败，已取消退出", ToastTone::Warn);
        AppSignal::Continue
    }

    fn do_break_with_feedback(&mut self, announce: bool) {
        match break_block(&mut self.world, &self.player) {
            BreakOutcome::Broken {
                hit,
                flooded,
                extra_blocks,
                cactus,
            } => {
                self.mined = self.mined.saturating_add(1 + extra_blocks as u64);
                spawn_block_particles(
                    &mut self.particles,
                    hit.x,
                    hit.y,
                    hit.z,
                    hit.block,
                    if flooded { 8 } else { 16 },
                    &mut self.rng,
                );
                audio::block_break(hit.block);
                if flooded {
                    audio::play_with(Sound::Splash, 0.55, 1.0);
                } else if cactus {
                    audio::play_with(Sound::BreakLeaf, 0.42, 1.0);
                }
                if announce && flooded {
                    self.toast("湖水涌入了缺口", ToastTone::Warn);
                } else if announce && cactus {
                    self.toast("仙人掌倒下了", ToastTone::Info);
                }
            }
            BreakOutcome::Bedrock => {
                if announce {
                    self.toast("基岩无法破坏", ToastTone::Warn);
                    audio::play(Sound::Deny);
                }
            }
            BreakOutcome::Nothing => {}
        }
        self.refresh_target();
    }

    fn do_place_with_feedback(&mut self, announce: bool) {
        let Some(block) = self.hotbar[self.slot] else {
            if announce {
                self.toast("空手 · 按 E 选择方块", ToastTone::Info);
            }
            return;
        };
        match place_block(&mut self.world, &self.player, block) {
            PlaceOutcome::Placed { x, y, z, block } => {
                self.placed =
                    self.placed
                        .saturating_add(if shape(block) == Shape::Door { 2 } else { 1 });
                spawn_block_particles(&mut self.particles, x, y, z, block, 5, &mut self.rng);
                audio::block_place(block);
            }
            PlaceOutcome::OccupiedByPlayer => {
                if announce {
                    self.toast("这里会挡住你自己", ToastTone::Warn);
                    audio::play(Sound::Deny);
                }
            }
            PlaceOutcome::OutOfBounds => {
                if announce {
                    self.toast("世界边缘之外无法放置", ToastTone::Warn);
                    audio::play(Sound::Deny);
                }
            }
            PlaceOutcome::Blocked if announce && shape(block) == Shape::Door => {
                self.toast("门需要稳固的地面和两格空间", ToastTone::Warn);
                audio::play(Sound::Deny);
            }
            PlaceOutcome::Blocked => {}
            PlaceOutcome::Nothing => {}
        }
        self.refresh_target();
    }

    fn trigger_mouse_edit(&mut self, button: MouseButton, announce: bool) {
        match button {
            MouseButton::Left => self.do_break_with_feedback(announce),
            MouseButton::Right => self.do_place_with_feedback(announce),
            _ => {}
        }
    }

    fn begin_mouse_edit(&mut self, button: MouseButton, shift: bool) {
        if self.held_mouse == Some(button) {
            return;
        }
        self.held_mouse = Some(button);
        self.edit_repeat_accum = 0.0;
        self.interaction_latched = false;
        if button == MouseButton::Right && !shift {
            match use_block(&mut self.world, &self.player) {
                UseOutcome::Toggled(id) => {
                    self.interaction_latched = true;
                    audio::block_place(id);
                    self.refresh_target();
                    return;
                }
                UseOutcome::Blocked => {
                    self.interaction_latched = true;
                    self.toast("门被挡住了", ToastTone::Warn);
                    audio::play(Sound::Deny);
                    return;
                }
                UseOutcome::NotInteractive => {}
            }
        }
        self.trigger_mouse_edit(button, true);
    }

    fn stop_mouse_edit(&mut self, button: MouseButton) {
        if self.held_mouse == Some(button) {
            self.held_mouse = None;
            self.interaction_latched = false;
            self.edit_repeat_accum = 0.0;
        }
    }

    fn update_held_mouse(&mut self, dt: f32) {
        if self.interaction_latched {
            return;
        }
        let Some(button) = self.held_mouse else {
            return;
        };
        let interval = match button {
            MouseButton::Left => BREAK_REPEAT_SECS,
            MouseButton::Right => PLACE_REPEAT_SECS,
            _ => return,
        };
        self.edit_repeat_accum += dt;
        while self.edit_repeat_accum >= interval {
            self.edit_repeat_accum -= interval;
            self.trigger_mouse_edit(button, false);
        }
    }

    fn toggle_flying(&mut self) {
        let target = !self.player.flying;
        self.set_flying_state(target, true);
    }

    fn set_flying_state(&mut self, flying: bool, announce: bool) {
        self.player.flying = flying;
        self.player.vel.y = 0.0;
        self.player.on_ground = false;
        if !announce {
            return;
        }
        if flying {
            audio::play(Sound::FlyOn);
            self.toast("飞行开启", ToastTone::Info);
        } else {
            audio::play(Sound::FlyOff);
            self.toast("飞行关闭", ToastTone::Info);
        }
    }

    fn handle_space_tap(&mut self) {
        let now = Instant::now();
        let double_tap = self
            .last_space_tap
            .map(|previous| now.duration_since(previous) <= Duration::from_millis(320))
            .unwrap_or(false);
        if double_tap {
            self.last_space_tap = None;
            self.toggle_flying();
        } else {
            self.last_space_tap = Some(now);
        }
    }

    fn rotate_view(&mut self, delta_x: i32, delta_y: i32) {
        self.player.yaw = (self.player.yaw + delta_x as f32 * 0.0105).rem_euclid(TAU);
        self.player.pitch = (self.player.pitch - delta_y as f32 * 0.020).clamp(-1.47, 1.47);
    }

    fn rotate_view_by_counts(&mut self, delta_x: f32, delta_y: f32) {
        self.player.yaw = (self.player.yaw + delta_x * 0.0019).rem_euclid(TAU);
        self.player.pitch = (self.player.pitch - delta_y * 0.0025).clamp(-1.47, 1.47);
    }

    fn handle_mouse_look_move(&mut self, column: u16, row: u16) {
        let cols = self.viewport_cols.max(MIN_COLS) as i32;
        let rows = self.viewport_rows.max(MIN_ROWS) as i32;
        let center_x = cols / 2;
        let center_y = rows / 2;
        let col = column as i32;
        let line = row as i32;
        let now = Instant::now();
        if let Some(until) = self.recenter_guard_until {
            if now < until && (col - center_x).abs() <= 3 && (line - center_y).abs() <= 3 {
                self.last_mouse = Some((column, row));
                return;
            }
            if now >= until {
                self.recenter_guard_until = None;
            }
        }

        let previous = self.last_mouse.replace((column, row));
        if let Some((last_x, last_y)) = previous {
            let dx = col - last_x as i32;
            let dy = line - last_y as i32;
            if (dx != 0 || dy != 0) && dx.abs() <= 96 && dy.abs() <= 48 {
                self.rotate_view(dx, dy);
            }
        }

        let recenter_dx = (cols / 5).max(12);
        let recenter_dy = (rows / 5).max(5);
        let near_edge_x = col <= 2 || col >= cols - 3;
        let near_edge_y = line <= 1 || line >= rows - 2;
        let far_from_center =
            (col - center_x).abs() >= recenter_dx || (line - center_y).abs() >= recenter_dy;
        if far_from_center || near_edge_x || near_edge_y {
            let warped = pointer::recenter();
            if warped {
                self.last_mouse = None;
                self.recenter_guard_until = Some(Instant::now() + Duration::from_millis(140));
                self.edge_steer = None;
            } else {
                let mut steer_x = 0.0;
                let mut steer_y = 0.0;
                if col <= 2 {
                    steer_x = -1.0;
                } else if col >= cols - 3 {
                    steer_x = 1.0;
                }
                if line <= 1 {
                    steer_y = -1.0;
                } else if line >= rows - 2 {
                    steer_y = 1.0;
                }
                self.edge_steer = if steer_x != 0.0 || steer_y != 0.0 {
                    Some((steer_x, steer_y))
                } else {
                    None
                };
            }
        } else {
            self.edge_steer = None;
        }
    }

    fn skip_time(&mut self) {
        self.hour = (self.hour + 1.0).rem_euclid(24.0);
        audio::play(Sound::TimeSkip);
        self.toast(
            format!("时间快进  ·  {}", format_hour(self.hour)),
            ToastTone::Info,
        );
    }

    fn toggle_time(&mut self) {
        self.time_frozen = !self.time_frozen;
        audio::play(Sound::UiToggle);
        if self.time_frozen {
            self.toast("昼夜流转已定格", ToastTone::Info);
        } else {
            self.toast("昼夜流转已恢复", ToastTone::Info);
        }
    }

    fn activate_pause_item(&mut self, index: usize) -> AppSignal {
        match index {
            0 => {
                self.enter_playing();
                audio::play(Sound::UiBack);
                AppSignal::Continue
            }
            1 => {
                let _ = self.request_save_async(true);
                AppSignal::Continue
            }
            2 => {
                self.open_help(HelpFrom::Paused);
                AppSignal::Continue
            }
            3 => {
                self.open_settings(SettingsFrom::Paused);
                AppSignal::Continue
            }
            4 => {
                self.request_new_world(ConfirmFrom::Paused);
                AppSignal::Continue
            }
            5 => {
                self.return_to_title();
                AppSignal::Continue
            }
            6 => self.request_quit(),
            _ => AppSignal::Continue,
        }
    }

    fn activate_title_item(&mut self, index: usize) -> AppSignal {
        match index {
            0 => {
                self.enter_playing();
                audio::play(Sound::UiConfirm);
                AppSignal::Continue
            }
            1 => {
                self.request_new_world(ConfirmFrom::Title);
                AppSignal::Continue
            }
            2 => {
                self.open_settings(SettingsFrom::Title);
                AppSignal::Continue
            }
            3 => {
                self.open_help(HelpFrom::Title);
                AppSignal::Continue
            }
            4 => self.request_quit(),
            _ => AppSignal::Continue,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> AppSignal {
        self.ime_checked_at = None;
        let is_release = key.kind == KeyEventKind::Release;
        if !is_release {
            self.hud_idle = 0.0;
        }
        let raw_code = key.code;
        let code = canonical_key(raw_code);
        if is_release {
            self.modifiers = key.modifiers;
            self.held.remove(&code);
            if code == KeyCode::Char(' ') {
                self.space_down = false;
            }
            return AppSignal::Continue;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(raw_code, KeyCode::Char('c') | KeyCode::Char('C'))
        {
            return self.request_quit();
        }
        if self.exit_save_failed
            && self.save_in_flight.is_none()
            && self.mode == Mode::Paused
            && key.kind == KeyEventKind::Press
            && code == KeyCode::F(10)
        {
            return AppSignal::Quit;
        }
        if key.kind == KeyEventKind::Press && code == KeyCode::F(2) {
            self.toggle_sound();
            return AppSignal::Continue;
        }
        let mode = self.mode.clone();

        if matches!(mode, Mode::Command { .. }) {
            self.handle_command_key(key, mode);
            return AppSignal::Continue;
        }
        if mode == Mode::Inventory {
            self.handle_inventory_key(key);
            return AppSignal::Continue;
        }

        self.modifiers = key.modifiers;
        let fresh = key.kind == KeyEventKind::Press;
        let command_mod = key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);

        match mode {
            Mode::Title => {
                let activate = match code {
                    KeyCode::Up | KeyCode::Char('w') => {
                        self.title_selection =
                            (self.title_selection + screens::TITLE_ITEMS_FRESH.len() - 1)
                                % screens::TITLE_ITEMS_FRESH.len();
                        audio::play(Sound::UiMove);
                        false
                    }
                    KeyCode::Down | KeyCode::Char('s') => {
                        self.title_selection =
                            (self.title_selection + 1) % screens::TITLE_ITEMS_FRESH.len();
                        audio::play(Sound::UiMove);
                        false
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if fresh => true,
                    KeyCode::Esc if fresh => return self.request_quit(),
                    KeyCode::Char('h') if fresh => {
                        self.open_help(HelpFrom::Title);
                        false
                    }
                    _ => false,
                };
                if activate {
                    return self.activate_title_item(self.title_selection);
                }
            }
            Mode::Playing => {
                let holdable = matches!(
                    code,
                    KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down
                ) || matches!(code, KeyCode::Char(c) if c.is_ascii());
                if holdable && !command_mod {
                    self.held.insert(code);
                }
                if !fresh || command_mod {
                    return AppSignal::Continue;
                }
                match code {
                    KeyCode::Esc => self.open_paused(),
                    KeyCode::F(3) => self.hud_hidden = !self.hud_hidden,
                    KeyCode::Char('h') => self.open_help(HelpFrom::Playing),
                    KeyCode::Char('/') | KeyCode::Char('／') | KeyCode::Char('、') => {
                        self.open_command()
                    }
                    KeyCode::Char('e') => {
                        self.show_inventory();
                        audio::play(Sound::UiOpen);
                    }
                    KeyCode::Char(' ') => {
                        if !self.space_down {
                            self.space_down = true;
                            self.handle_space_tap();
                        }
                    }
                    KeyCode::Char('q') => self.clear_slot(self.slot),
                    KeyCode::Char(c @ '1'..='9') => {
                        self.select_slot((c as u8 - b'1') as usize);
                    }
                    KeyCode::Char('n') => self.skip_time(),
                    KeyCode::Char('t') => self.toggle_time(),
                    KeyCode::F(5) => {
                        let _ = self.request_save_async(true);
                    }
                    _ => {}
                }
            }
            Mode::Paused => {
                let activate = match code {
                    KeyCode::Up | KeyCode::Char('w') => {
                        self.pause_selection = (self.pause_selection + screens::PAUSE_ITEMS.len()
                            - 1)
                            % screens::PAUSE_ITEMS.len();
                        audio::play(Sound::UiMove);
                        false
                    }
                    KeyCode::Down | KeyCode::Char('s') => {
                        self.pause_selection =
                            (self.pause_selection + 1) % screens::PAUSE_ITEMS.len();
                        audio::play(Sound::UiMove);
                        false
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if fresh => true,
                    KeyCode::Esc if fresh => {
                        self.enter_playing();
                        audio::play(Sound::UiBack);
                        false
                    }
                    KeyCode::Char('h') if fresh => {
                        self.open_help(HelpFrom::Paused);
                        false
                    }
                    KeyCode::F(5) if fresh => {
                        let _ = self.request_save_async(true);
                        false
                    }
                    _ => false,
                };
                if activate {
                    return self.activate_pause_item(self.pause_selection);
                }
            }
            Mode::Help { from } => {
                if fresh
                    && (matches!(code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('h'))
                        || (code == KeyCode::Char(' ') && from == HelpFrom::Title))
                {
                    self.close_help(from);
                }
            }
            Mode::ConfirmNew { from, selection } => {
                let mut selection = selection;
                let mut activate = false;
                match code {
                    KeyCode::Up | KeyCode::Char('w') | KeyCode::Down | KeyCode::Char('s') => {
                        selection = 1 - selection;
                        audio::play(Sound::UiMove);
                    }
                    KeyCode::Left | KeyCode::Char('a') | KeyCode::Right | KeyCode::Char('d') => {
                        selection = 1 - selection;
                        audio::play(Sound::UiMove);
                    }
                    KeyCode::Enter if fresh => activate = true,
                    KeyCode::Esc if fresh => {
                        self.cancel_confirm(from);
                        return AppSignal::Continue;
                    }
                    _ => {}
                }
                self.mode = Mode::ConfirmNew { from, selection };
                if activate {
                    if selection == 0 {
                        self.generate_new_world(self.pending_confirm_seed, from);
                    } else {
                        self.cancel_confirm(from);
                    }
                }
            }
            Mode::Settings { from } => {
                let nav = matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat);
                match code {
                    KeyCode::Up | KeyCode::Char('w') if nav => {
                        self.settings_selection =
                            (self.settings_selection + overlays::SETTINGS_ROWS - 1)
                                % overlays::SETTINGS_ROWS;
                        self.settings_status = None;
                        audio::play(Sound::UiMove);
                    }
                    KeyCode::Down | KeyCode::Char('s') if nav => {
                        self.settings_selection =
                            (self.settings_selection + 1) % overlays::SETTINGS_ROWS;
                        self.settings_status = None;
                        audio::play(Sound::UiMove);
                    }
                    KeyCode::Left | KeyCode::Char('a') if nav => {
                        self.adjust_selected_setting(-1);
                    }
                    KeyCode::Right | KeyCode::Char('d') if nav => {
                        self.adjust_selected_setting(1);
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if fresh => {
                        self.adjust_selected_setting(1);
                    }
                    KeyCode::Esc | KeyCode::Backspace if fresh => {
                        self.close_settings(from);
                    }
                    _ => {}
                }
            }
            Mode::Inventory | Mode::Command { .. } => {}
        }
        AppSignal::Continue
    }

    fn handle_mouse_wheel(&mut self, direction: i32, pos: (u16, u16)) -> AppSignal {
        match self.mode.clone() {
            Mode::Title => {
                self.title_selection = (self.title_selection as i32
                    + screens::TITLE_ITEMS_FRESH.len() as i32
                    + direction)
                    .rem_euclid(screens::TITLE_ITEMS_FRESH.len() as i32)
                    as usize;
                audio::play(Sound::UiMove);
            }
            Mode::Paused => {
                let len = screens::PAUSE_ITEMS.len() as i32;
                self.pause_selection =
                    (self.pause_selection as i32 + len + direction).rem_euclid(len) as usize;
                audio::play(Sound::UiMove);
            }
            Mode::ConfirmNew { from, selection } => {
                self.mode = Mode::ConfirmNew {
                    from,
                    selection: (selection as i32 + 2 + direction).rem_euclid(2) as usize,
                };
                audio::play(Sound::UiMove);
            }
            Mode::Playing => {
                self.cycle_slot(direction);
                self.last_mouse = Some(pos);
            }
            Mode::Inventory => self.inventory_wheel(direction, pos),
            Mode::Settings { .. } => {
                self.adjust_selected_setting(direction);
            }
            Mode::Help { .. } | Mode::Command { .. } => {}
        }
        AppSignal::Continue
    }

    fn update_ui_hover(&mut self, column: i32, row: i32) {
        let cols = self.viewport_cols.max(MIN_COLS);
        let rows = self.viewport_rows.max(MIN_ROWS);
        match self.mode.clone() {
            Mode::Title => {
                let layout = screens::title_layout(cols, rows, !self.title_note.is_empty());
                for index in 0..screens::TITLE_ITEMS_FRESH.len() {
                    if layout.item_rect(index).contains(column, row) {
                        self.title_selection = index;
                    }
                }
            }
            Mode::Paused => {
                let layout = screens::pause_layout(cols, rows);
                for index in 0..screens::PAUSE_ITEMS.len() {
                    if layout.item_rect(index).contains(column, row) {
                        self.pause_selection = index;
                    }
                }
            }
            Mode::ConfirmNew { from, .. } => {
                for index in 0..2 {
                    if screens::confirm_item_rect(cols, rows, index).contains(column, row) {
                        self.mode = Mode::ConfirmNew {
                            from,
                            selection: index,
                        };
                    }
                }
            }
            Mode::Inventory => {}
            Mode::Command {
                input,
                cursor_chars,
                feedback,
                hover,
                selected,
            } => {
                let matches = self.command_matches_for(&input, selected);
                let rects = overlays::command_suggestion_rects(cols, rows, matches.len());
                let new_hover = rects.iter().position(|rect| rect.contains(column, row));
                if new_hover != hover {
                    self.mode = Mode::Command {
                        input,
                        cursor_chars,
                        feedback,
                        hover: new_hover,
                        selected,
                    };
                }
            }
            Mode::Settings { .. } => {
                for (index, rect) in overlays::settings_item_rects(cols, rows)
                    .into_iter()
                    .enumerate()
                {
                    if rect.contains(column, row) {
                        self.settings_selection = index;
                    }
                }
            }
            Mode::Playing => {}
            Mode::Help { .. } => {}
        }
    }

    fn handle_ui_click(&mut self, column: i32, row: i32) -> AppSignal {
        let cols = self.viewport_cols.max(MIN_COLS);
        let rows = self.viewport_rows.max(MIN_ROWS);
        match self.mode.clone() {
            Mode::Title => {
                let layout = screens::title_layout(cols, rows, !self.title_note.is_empty());
                for index in 0..screens::TITLE_ITEMS_FRESH.len() {
                    if layout.item_rect(index).contains(column, row) {
                        self.title_selection = index;
                        return self.activate_title_item(index);
                    }
                }
            }
            Mode::Paused => {
                let layout = screens::pause_layout(cols, rows);
                for index in 0..screens::PAUSE_ITEMS.len() {
                    if layout.item_rect(index).contains(column, row) {
                        self.pause_selection = index;
                        return self.activate_pause_item(index);
                    }
                }
            }
            Mode::ConfirmNew { from, .. } => {
                for index in 0..2 {
                    if screens::confirm_item_rect(cols, rows, index).contains(column, row) {
                        self.mode = Mode::ConfirmNew {
                            from,
                            selection: index,
                        };
                        if index == 0 {
                            self.generate_new_world(self.pending_confirm_seed, from);
                        } else {
                            self.cancel_confirm(from);
                        }
                        break;
                    }
                }
            }
            Mode::Help { from } => {
                let label = help_return_label(from);
                let close = screens::help_footer_rect(cols, rows, label);
                let panel = screens::help_panel_rect(cols, rows);
                if close.contains(column, row) || !panel.contains(column, row) {
                    self.close_help(from);
                }
            }
            Mode::Inventory => {}
            Mode::Command {
                input,
                cursor_chars,
                feedback,
                hover,
                selected,
            } => {
                let matches = self.command_matches_for(&input, selected);
                let rects = overlays::command_suggestion_rects(cols, rows, matches.len());
                if let Some(position) = rects.iter().position(|rect| rect.contains(column, row)) {
                    let spec_index = matches[position];
                    let template = commands::COMMAND_SPECS[spec_index].template.to_string();
                    let cursor = template.chars().count();
                    self.mode = Mode::Command {
                        input: template,
                        cursor_chars: cursor,
                        feedback: None,
                        hover: None,
                        selected: Some(spec_index),
                    };
                    audio::play(Sound::UiMove);
                    return AppSignal::Continue;
                }
                let inside = overlays::command_panel_rect(cols, rows).contains(column, row);
                if !inside {
                    self.enter_playing();
                    audio::play(Sound::UiBack);
                } else {
                    self.mode = Mode::Command {
                        input,
                        cursor_chars,
                        feedback,
                        hover,
                        selected,
                    };
                }
            }
            Mode::Settings { from } => {
                let rects = overlays::settings_item_rects(cols, rows);
                if let Some(index) = rects.iter().position(|rect| rect.contains(column, row)) {
                    self.settings_selection = index;
                    let rect = rects[index];
                    let delta = if column < rect.x + rect.w / 2 { -1 } else { 1 };
                    self.adjust_selected_setting(delta);
                } else if !overlays::settings_panel_rect(cols, rows).contains(column, row) {
                    self.close_settings(from);
                }
            }
            Mode::Playing => {}
        }
        AppSignal::Continue
    }

    fn shift_down(&self) -> bool {
        resolve_shift(
            if self.ime_focused {
                pointer::physical_shift_down()
            } else {
                None
            },
            self.modifiers,
        )
    }

    fn handle_playing_mouse(&mut self, mouse: MouseEvent) {
        let pos = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(
                button @ (MouseButton::Left | MouseButton::Right | MouseButton::Middle),
            ) => {
                self.last_mouse = Some(pos);
                if button == MouseButton::Middle {
                    self.pick_target();
                } else {
                    let shift = mouse.modifiers.contains(KeyModifiers::SHIFT) || self.shift_down();
                    self.begin_mouse_edit(button, shift);
                }
            }
            MouseEventKind::Drag(_) | MouseEventKind::Moved => {
                self.handle_mouse_look_move(mouse.column, mouse.row);
            }
            MouseEventKind::Up(button) => {
                self.last_mouse = Some(pos);
                self.stop_mouse_edit(button);
            }
            _ => {}
        }
    }

    pub fn handle_pointer_event(&mut self, event: pointer::PointerEvent) -> AppSignal {
        if !self.terminal_active || self.mode != Mode::Playing {
            return AppSignal::Continue;
        }
        self.hud_idle = 0.0;
        match event {
            pointer::PointerEvent::Cancel => {
                self.clear_input();
            }
            pointer::PointerEvent::Motion { dx, dy } => {
                let dx = dx.clamp(-2048, 2048);
                let dy = dy.clamp(-2048, 2048);
                self.rotate_view_by_counts(dx as f32, dy as f32);
            }
            pointer::PointerEvent::Down(button) => {
                self.handle_playing_mouse(MouseEvent {
                    kind: MouseEventKind::Down(button),
                    column: 0,
                    row: 0,
                    modifiers: KeyModifiers::empty(),
                });
            }
            pointer::PointerEvent::Up(button) => {
                self.handle_playing_mouse(MouseEvent {
                    kind: MouseEventKind::Up(button),
                    column: 0,
                    row: 0,
                    modifiers: KeyModifiers::empty(),
                });
            }
            pointer::PointerEvent::WheelUp => self.cycle_slot(-1),
            pointer::PointerEvent::WheelDown => self.cycle_slot(1),
        }
        AppSignal::Continue
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) -> AppSignal {
        self.hud_idle = 0.0;
        match mouse.kind {
            MouseEventKind::ScrollDown => {
                return self.handle_mouse_wheel(1, (mouse.column, mouse.row))
            }
            MouseEventKind::ScrollUp => {
                return self.handle_mouse_wheel(-1, (mouse.column, mouse.row))
            }
            _ => {}
        }
        if self.mode == Mode::Inventory {
            self.handle_inventory_mouse(mouse);
            return AppSignal::Continue;
        }
        if self.mode == Mode::Playing {
            self.handle_playing_mouse(mouse);
            return AppSignal::Continue;
        }
        match mouse.kind {
            MouseEventKind::Moved | MouseEventKind::Drag(_) => {
                self.update_ui_hover(mouse.column as i32, mouse.row as i32);
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.ui_mouse_down = Some((mouse.column, mouse.row));
                self.update_ui_hover(mouse.column as i32, mouse.row as i32);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                if let Some((start_x, start_y)) = self.ui_mouse_down.take() {
                    let distance = (mouse.column as i32 - start_x as i32).abs()
                        + (mouse.row as i32 - start_y as i32).abs();
                    if distance <= 2 {
                        return self.handle_ui_click(mouse.column as i32, mouse.row as i32);
                    }
                }
            }
            _ => {}
        }
        AppSignal::Continue
    }

    pub fn update(&mut self, dt: f32) {
        let dt = dt.clamp(0.001, 0.08);
        self.poll_save();
        self.sync_ime_mode();
        self.anim_time += dt;
        if matches!(self.mode, Mode::Title) {
            if !self.time_frozen {
                self.title_hour =
                    (self.title_hour + dt / SECONDS_PER_HOUR * TITLE_TIME_SCALE).rem_euclid(24.0);
            }
            self.update_title_camera(dt);
        } else if matches!(self.mode, Mode::Playing) {
            self.hud_idle = if self.held.is_empty() && self.held_mouse.is_none() {
                self.hud_idle + dt
            } else {
                0.0
            };
            self.play_seconds += dt as f64;
            if !self.time_frozen {
                self.hour = (self.hour + dt / SECONDS_PER_HOUR).rem_euclid(24.0);
            }
            let look_x =
                (self.held(KeyCode::Right) as i32 - self.held(KeyCode::Left) as i32) as f32;
            let look_y = (self.held(KeyCode::Up) as i32 - self.held(KeyCode::Down) as i32) as f32;
            if look_x != 0.0 {
                self.player.yaw = (self.player.yaw + look_x * 2.15 * dt).rem_euclid(TAU);
            }
            if look_y != 0.0 {
                self.player.pitch = (self.player.pitch + look_y * 1.65 * dt).clamp(-1.47, 1.47);
            }
            if let Some((steer_x, steer_y)) = self.edge_steer {
                self.player.yaw = (self.player.yaw + steer_x * 2.1 * dt).rem_euclid(TAU);
                self.player.pitch = (self.player.pitch - steer_y * 1.45 * dt).clamp(-1.47, 1.47);
            }
            let shift = self.shift_down();
            let input = MoveInput {
                forward: self.held_char('w') as i32 as f32 - self.held_char('s') as i32 as f32,
                strafe: self.held_char('d') as i32 as f32 - self.held_char('a') as i32 as f32,
                jump: self.held_char(' '),
                down: shift,
                sprint: shift,
            };
            let was_on_ground = self.player.on_ground;
            let was_flying = self.player.flying;
            let was_in_water = self.player.in_water;
            let fall_speed = self.player.vel.y;
            update_player(&mut self.player, &self.world, input, dt);
            if was_on_ground
                && !self.player.on_ground
                && !was_flying
                && !was_in_water
                && self.player.vel.y > 2.0
            {
                audio::play(Sound::Jump);
            }
            if !was_on_ground
                && self.player.on_ground
                && !was_flying
                && !self.player.in_water
                && fall_speed < -3.0
            {
                let impact = ((-fall_speed - 3.0) / 18.0).clamp(0.0, 1.0);
                audio::play_with(Sound::Land, 0.55 + impact * 0.55, 1.0);
            }
            if !was_in_water && self.player.in_water && !was_flying {
                audio::play_with(Sound::Splash, 0.70, 1.0);
                self.water_sound_clock = 0.80;
            }
            self.water_sound_clock = (self.water_sound_clock - dt).max(0.0);
            if self.player.in_water && !self.player.flying && self.water_sound_clock <= 0.0 {
                let horizontal =
                    self.player.vel.x * self.player.vel.x + self.player.vel.z * self.player.vel.z;
                if horizontal > 0.8 {
                    audio::play_with(Sound::Splash, 0.24, 0.92);
                    self.water_sound_clock = 0.62;
                }
            }
            if !self.player.flying
                && !self.player.in_water
                && self.player.on_ground
                && self.player.bob_amp > 0.35
            {
                let step_count = (self.player.bob_phase / std::f32::consts::PI).floor() as i64;
                if step_count != self.last_step_count {
                    if step_count > self.last_step_count {
                        let ground = self.block_below_player();
                        let gain = if shift { 1.2 } else { 0.95 };
                        audio::block_step(ground, gain);
                    }
                    self.last_step_count = step_count;
                }
            }
            if !self.particles.is_empty() {
                update_particles(&mut self.particles, &self.world, dt);
            }
            self.refresh_target();
            self.update_held_mouse(dt);

            self.auto_save_clock += dt;
            if self.auto_save_clock >= AUTOSAVE_INTERVAL {
                self.auto_save_clock = 0.0;
                if !self.no_save {
                    let _ = self.request_save_async(false);
                }
            }
        }
        if let Some(toast) = self.toast.as_mut() {
            toast.age += dt;
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|toast| toast.age >= toast.ttl)
        {
            self.toast = None;
        }
        self.sync_pointer_mode();
    }
}

fn resolve_shift(physical: Option<bool>, modifiers: KeyModifiers) -> bool {
    physical.unwrap_or_else(|| modifiers.contains(KeyModifiers::SHIFT))
}

fn canonical_key(code: KeyCode) -> KeyCode {
    match code {
        KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
        other => other,
    }
}

fn help_return_label(from: HelpFrom) -> &'static str {
    match from {
        HelpFrom::Title => "返回标题",
        HelpFrom::Paused => "返回暂停",
        HelpFrom::Playing => "返回探索",
    }
}

fn rotate_y(v: Vec3, angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
}

pub fn backup_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "world".to_string());
    path.with_file_name(format!("{stem}.backup.octo"))
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn random_seed_excluding(previous: u64) -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mixed = fnv1a64(&nanos.to_le_bytes()) ^ hash_u32(std::process::id()) as u64;
    let mut seed = 100_000_000 + mixed % 900_000_000;
    if seed == previous {
        seed = 100_000_000 + (seed - 100_000_000 + 1) % 900_000_000;
    }
    seed
}

#[cfg(test)]
mod tests;

// Keep earlier backups (including the original v4 file) through later world changes.
fn next_backup_path(path: &Path) -> PathBuf {
    let primary = backup_path(path);
    if !primary.is_file() {
        return primary;
    }
    let stem = primary.file_stem().unwrap().to_string_lossy();
    for n in 2.. {
        let next = primary.with_file_name(format!("{stem}-{n}.octo"));
        if !next.exists() {
            return next;
        }
    }
    unreachable!()
}
