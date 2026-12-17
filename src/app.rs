use std::collections::HashSet;
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::audio::{self, Sound};
use crate::block::{
    def, inventory_tab_for_block, inventory_tab_items, is_solid, palette_block, HOTBARS,
    INVENTORY_TAB_COUNT, PAGE_NAMES, PALETTE_PAGES,
};
use crate::commands::{self, CommandAction};
use crate::ime;
use crate::math::{fnv1a64, hash_u32, Rng, Vec3, TAU};
use crate::overlays::{self, CommandSuggestion, CommandViewModel};
use crate::player::{
    block_intersects_player, break_block, collides, place_block, target_block, update_player,
    BreakOutcome, MoveInput, PlaceOutcome, Player,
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
    Inventory {
        hover: Option<usize>,
    },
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
    Close(Option<(String, ToastTone)>),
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

struct MouseDrag {
    button: MouseButton,
    last_x: u16,
    last_y: u16,
    accum_x: i32,
    accum_y: i32,
    dragged: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameProfile {
    pub render: RenderProfile,
    pub world_pixels_ms: f64,
    pub glyphs_ms: f64,
    pub ui_ms: f64,
    pub canvas_ms: f64,
    pub ansi_ms: f64,
}

pub struct AppOptions {
    pub world: World,
    pub loaded_meta: Option<SaveMeta>,
    pub save_path: PathBuf,
    pub no_save: bool,
    pub backup_pending: bool,
    pub start_in_play: bool,
    pub time_override: Option<f32>,
    pub fps: u32,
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
    inventory_cursor: usize,
    inventory_tab: usize,
    inventory_scroll: usize,
    inventory_hover_tab: Option<usize>,
    command_history: Vec<String>,
    command_history_pos: Option<usize>,
    hour: f32,
    time_frozen: bool,
    page: usize,
    slot: usize,
    mined: u64,
    placed: u64,
    play_seconds: f64,
    save_path: PathBuf,
    no_save: bool,
    backup_pending: bool,
    dirty: bool,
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
    mouse_drag: Option<MouseDrag>,
    held_mouse: Option<MouseButton>,
    edit_repeat_accum: f32,
    fps: f32,
    fps_limit: u32,
    glyphs: GlyphMode,
    free_look: bool,
    last_mouse: Option<(u16, u16)>,
    recenter_guard_until: Option<Instant>,
    edge_steer: Option<(f32, f32)>,
    ui_mouse_down: Option<(u16, u16)>,
    last_space_tap: Option<Instant>,
    space_down: bool,
    ime_command_active: bool,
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
            fps,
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
        let page;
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
            page = meta.page;
            slot = meta.slot;
            mined = meta.mined;
            placed = meta.placed;
            play_seconds = meta.play_seconds;
            if player.pos.y < 1.0
                || player.pos.y > WORLD_Y as f32 + 10.0
                || collides(&world, player.pos)
            {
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
            page = 0;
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
            inventory_cursor: 0,
            inventory_tab: 0,
            inventory_scroll: 0,
            inventory_hover_tab: None,
            command_history: Vec::new(),
            command_history_pos: None,
            hour,
            time_frozen,
            page,
            slot,
            mined,
            placed,
            play_seconds,
            save_path,
            no_save,
            backup_pending,
            dirty: false,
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
            mouse_drag: None,
            held_mouse: None,
            edit_repeat_accum: 0.0,
            fps: fps as f32,
            fps_limit: fps.clamp(15, 120),
            glyphs,
            free_look: true,
            last_mouse: None,
            recenter_guard_until: None,
            edge_steer: None,
            ui_mouse_down: None,
            last_space_tap: None,
            space_down: false,
            ime_command_active: false,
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
        app.normalize_palette_slot();
        app.reset_title_cam_height();
        app
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn prime_snapshot(&mut self, anim_time: f32) {
        self.anim_time = anim_time.max(0.0);
        self.reset_title_cam_height();
        self.fps = self.fps_limit as f32;
        if self.mode == Mode::Playing {
            self.refresh_target();
        }
    }

    pub fn set_snapshot_view(&mut self, view: &str) {
        self.held.clear();
        self.modifiers = KeyModifiers::empty();
        self.mouse_drag = None;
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
            "inventory" => {
                let selected = palette_block(self.page, self.slot.min(8)).unwrap_or(HOTBARS[0][0]);
                self.inventory_tab = inventory_tab_for_block(selected);
                let items = inventory_tab_items(self.inventory_tab);
                self.inventory_cursor = items
                    .iter()
                    .position(|&block| block == selected)
                    .unwrap_or(0);
                self.inventory_scroll = 0;
                self.inventory_hover_tab = None;
                let hover = if items.len() > 7 {
                    Some(7)
                } else if items.len() > 1 {
                    Some(1)
                } else {
                    None
                };
                self.mode = Mode::Inventory { hover };
                self.clear_target();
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

    fn block_below_player(&self) -> u8 {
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
        self.mouse_drag = None;
        self.last_mouse = None;
        self.recenter_guard_until = None;
        self.edge_steer = None;
        self.ui_mouse_down = None;
        self.last_space_tap = None;
        self.held_mouse = None;
        self.edit_repeat_accum = 0.0;
        self.space_down = false;
    }

    fn enter_playing(&mut self) {
        self.exit_save_failed = false;
        self.mode = Mode::Playing;
        self.has_played = true;
        self.save_status = None;
        self.inventory_hover_tab = None;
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

    fn open_inventory(&mut self) {
        let selected = palette_block(self.page, self.slot.min(8)).unwrap_or(HOTBARS[0][0]);
        self.inventory_tab = inventory_tab_for_block(selected);
        let items = inventory_tab_items(self.inventory_tab);
        self.inventory_cursor = items
            .iter()
            .position(|&block| block == selected)
            .unwrap_or(0);
        self.inventory_scroll = 0;
        self.ensure_inventory_visible();
        self.inventory_hover_tab = None;
        self.mode = Mode::Inventory { hover: None };
        self.clear_target();
        self.clear_input();
        audio::play(Sound::UiOpen);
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
        let hide = matches!(self.mode, Mode::Playing);
        if hide != self.cursor_hidden {
            pointer::set_hidden(hide);
            self.cursor_hidden = hide;
            self.last_mouse = None;
            self.recenter_guard_until = None;
            self.edge_steer = None;
            self.mouse_drag = None;
            self.ui_mouse_down = None;
        }
    }

    fn sync_ime_mode(&mut self) {
        let command = matches!(self.mode, Mode::Command { .. });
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
                self.ime_command_active = false;
                self.ime_focused = false;
            }
            ime::restore_on_blur();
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
            let backup = backup_path(&self.save_path);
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
        self.page = 0;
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
        self.inventory_cursor = 0;
        self.inventory_tab = 0;
        self.inventory_scroll = 0;
        self.inventory_hover_tab = None;
        self.command_history.clear();
        self.command_history_pos = None;
        self.free_look = true;
        self.title_note = "一片尚未留下足迹的大陆".to_string();
        self.dirty = true;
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

    fn do_break(&mut self) {
        self.do_break_with_feedback(true);
    }

    fn do_break_with_feedback(&mut self, announce: bool) {
        match break_block(&mut self.world, &self.player) {
            BreakOutcome::Broken {
                hit,
                flooded,
                extra_blocks,
            } => {
                self.dirty = true;
                self.mined += 1 + extra_blocks as u64;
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
                } else if extra_blocks > 0 {
                    audio::play_with(Sound::BreakLeaf, 0.42, 1.0);
                }
                if announce && flooded {
                    self.toast("湖水涌入了缺口", ToastTone::Warn);
                } else if announce && extra_blocks > 0 {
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

    fn do_place(&mut self) {
        self.do_place_with_feedback(true);
    }

    fn do_place_with_feedback(&mut self, announce: bool) {
        let block = self.current_block();
        match place_block(&mut self.world, &self.player, block) {
            PlaceOutcome::Placed { x, y, z, block } => {
                self.dirty = true;
                self.placed += 1;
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

    fn begin_mouse_edit(&mut self, button: MouseButton) {
        if self.held_mouse == Some(button) {
            return;
        }
        self.held_mouse = Some(button);
        self.edit_repeat_accum = 0.0;
        self.trigger_mouse_edit(button, true);
    }

    fn stop_mouse_edit(&mut self, button: MouseButton) {
        if self.held_mouse == Some(button) {
            self.held_mouse = None;
            self.edit_repeat_accum = 0.0;
        }
    }

    fn update_held_mouse(&mut self, dt: f32) {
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

    fn select_slot(&mut self, slot: usize) {
        let next = slot.min(8);
        if palette_block(self.page, next).is_none() {
            return;
        }
        if next != self.slot {
            self.slot = next;
            audio::play(Sound::UiMove);
        }
    }

    fn normalize_palette_slot(&mut self) {
        if palette_block(self.page, self.slot).is_some() {
            return;
        }
        if let Some(slot) = (0..9)
            .rev()
            .find(|&slot| palette_block(self.page, slot).is_some())
        {
            self.slot = slot;
        }
    }

    fn current_block(&self) -> u8 {
        palette_block(self.page, self.slot).unwrap_or(HOTBARS[0][0])
    }

    fn cycle_page(&mut self, delta: i32) {
        self.page = ((self.page as i32 + delta).rem_euclid(PALETTE_PAGES as i32)) as usize;
        self.normalize_palette_slot();
        self.toast(PAGE_NAMES[self.page], ToastTone::Info);
        audio::play(Sound::Page);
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

    fn toggle_mouse_look(&mut self) {
        self.free_look = !self.free_look;
        self.mouse_drag = None;
        self.last_mouse = None;
        audio::play(Sound::UiToggle);
        if self.free_look {
            self.toast("自由视角", ToastTone::Info);
        } else {
            self.toast("拖拽视角", ToastTone::Info);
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

    fn handle_free_look_move(&mut self, column: u16, row: u16) {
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

    fn command_matches_for(&self, input: &str, selected: Option<usize>) -> Vec<usize> {
        if selected.is_some() {
            return (0..commands::COMMAND_SPECS.len()).collect();
        }
        let trimmed = input.trim();
        if trimmed.is_empty() || trimmed == "/" || trimmed == "／" {
            return (0..commands::COMMAND_SPECS.len()).collect();
        }
        let mut found = commands::matching_specs(trimmed);
        if found.is_empty() {
            let body = trimmed.trim_start_matches(['/', '／']).trim();
            if let Some(first) = body.split_whitespace().next() {
                if !first.is_empty() {
                    found = commands::matching_specs(&format!("/{first}"));
                }
            }
        }
        found
    }

    fn push_command_history(&mut self, input: &str) {
        let entry = input.trim().to_string();
        if entry.is_empty() || entry == "/" {
            self.command_history_pos = None;
            return;
        }
        if self.command_history.last().map(|last| last.as_str()) != Some(entry.as_str()) {
            self.command_history.push(entry);
            if self.command_history.len() > 64 {
                self.command_history.remove(0);
            }
        }
        self.command_history_pos = None;
    }

    fn inventory_visible_rows(&self) -> usize {
        overlays::inventory_visible_rows(self.viewport_rows)
    }

    fn ensure_inventory_visible(&mut self) {
        let len = inventory_tab_items(self.inventory_tab).len();
        if len == 0 {
            self.inventory_cursor = 0;
            self.inventory_scroll = 0;
            return;
        }
        self.inventory_cursor = self.inventory_cursor.min(len - 1);
        let visible = self.inventory_visible_rows();
        let max_scroll = overlays::inventory_scroll_limit(self.viewport_rows, len);
        self.inventory_scroll = self.inventory_scroll.min(max_scroll);
        let row = self.inventory_cursor / 9;
        if row < self.inventory_scroll {
            self.inventory_scroll = row;
        } else if row >= self.inventory_scroll + visible {
            self.inventory_scroll = (row + 1 - visible).min(max_scroll);
        }
    }

    fn select_inventory_tab(&mut self, tab: usize) {
        let tab = tab.min(INVENTORY_TAB_COUNT - 1);
        if tab == self.inventory_tab {
            return;
        }
        self.inventory_tab = tab;
        let selected = palette_block(self.page, self.slot.min(8)).unwrap_or(HOTBARS[0][0]);
        let items = inventory_tab_items(tab);
        self.inventory_cursor = items
            .iter()
            .position(|&block| block == selected)
            .unwrap_or(0);
        self.inventory_scroll = 0;
        self.ensure_inventory_visible();
        self.inventory_hover_tab = None;
        audio::play(Sound::Page);
    }

    fn cycle_inventory_tab(&mut self, delta: i32) {
        let next =
            (self.inventory_tab as i32 + delta).rem_euclid(INVENTORY_TAB_COUNT as i32) as usize;
        self.select_inventory_tab(next);
    }

    fn move_inventory_cursor(&mut self, dx: i32, dy: i32) {
        let len = inventory_tab_items(self.inventory_tab).len();
        if len == 0 {
            return;
        }
        let mut cursor = self.inventory_cursor.min(len - 1);
        if dx != 0 {
            cursor = (cursor as i32 + dx).rem_euclid(len as i32) as usize;
        } else if dy != 0 {
            let col = cursor % 9;
            let max_row = (len - 1) / 9;
            let mut row = (cursor / 9) as i32 + dy;
            if row < 0 {
                row = max_row as i32;
            } else if row as usize > max_row {
                row = 0;
            }
            cursor = ((row as usize) * 9 + col).min(len - 1);
        }
        self.inventory_cursor = cursor;
        self.ensure_inventory_visible();
        audio::play(Sound::UiMove);
    }

    fn scroll_inventory(&mut self, delta: i32) -> bool {
        let len = inventory_tab_items(self.inventory_tab).len();
        let max_scroll = overlays::inventory_scroll_limit(self.viewport_rows, len);
        if max_scroll == 0 {
            return false;
        }
        self.inventory_scroll =
            (self.inventory_scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
        let visible = self.inventory_visible_rows();
        let col = self.inventory_cursor % 9;
        let row = self.inventory_cursor / 9;
        let bottom = self.inventory_scroll + visible - 1;
        if row < self.inventory_scroll {
            self.inventory_cursor = (self.inventory_scroll * 9 + col).min(len - 1);
        } else if row > bottom {
            self.inventory_cursor = (bottom * 9 + col).min(len - 1);
        }
        audio::play(Sound::UiMove);
        true
    }

    fn select_inventory_slot(&mut self, index: usize) {
        let Some(&block) = inventory_tab_items(self.inventory_tab).get(index) else {
            audio::play(Sound::Deny);
            return;
        };
        let Some((page, slot)) = commands::hotbar_position(block) else {
            audio::play(Sound::Deny);
            return;
        };
        self.page = page;
        self.slot = slot;
        let info = def(block);
        self.enter_playing();
        self.toast(format!("已选择 {}", info.name_zh), ToastTone::Info);
        audio::play(Sound::UiConfirm);
    }

    fn handle_inventory_key(&mut self, key: KeyEvent, mode: Mode) {
        let Mode::Inventory { hover } = mode else {
            return;
        };
        let fresh = key.kind == KeyEventKind::Press;
        let nav = matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat);
        let code = canonical_key(key.code);
        let page_step = self.inventory_visible_rows().saturating_sub(1).max(1) as i32;
        let mut handled = true;
        match code {
            KeyCode::Esc | KeyCode::Char('e') if fresh => {
                self.enter_playing();
                audio::play(Sound::UiBack);
                return;
            }
            KeyCode::Tab if fresh => self.cycle_inventory_tab(1),
            KeyCode::BackTab if fresh => self.cycle_inventory_tab(-1),
            KeyCode::Left | KeyCode::Char('a') if nav => self.move_inventory_cursor(-1, 0),
            KeyCode::Right | KeyCode::Char('d') if nav => self.move_inventory_cursor(1, 0),
            KeyCode::Up | KeyCode::Char('w') if nav => self.move_inventory_cursor(0, -1),
            KeyCode::Down | KeyCode::Char('s') if nav => self.move_inventory_cursor(0, 1),
            KeyCode::PageUp if nav => {
                let _ = self.scroll_inventory(-page_step);
            }
            KeyCode::PageDown if nav => {
                let _ = self.scroll_inventory(page_step);
            }
            KeyCode::Enter | KeyCode::Char(' ') if fresh => {
                self.select_inventory_slot(self.inventory_cursor);
                return;
            }
            KeyCode::Char(c @ '1'..='9') if fresh => {
                let row = self.inventory_cursor / 9;
                self.select_inventory_slot(row * 9 + (c as u8 - b'1') as usize);
                return;
            }
            _ => handled = false,
        }
        if handled {
            self.mode = Mode::Inventory { hover: None };
            self.inventory_hover_tab = None;
        } else {
            self.mode = Mode::Inventory { hover };
        }
    }

    fn handle_command_key(&mut self, key: KeyEvent, mode: Mode) {
        let Mode::Command {
            mut input,
            mut cursor_chars,
            mut feedback,
            mut hover,
            mut selected,
        } = mode
        else {
            return;
        };
        let fresh = key.kind == KeyEventKind::Press;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let char_count = input.chars().count();
        cursor_chars = cursor_chars.min(char_count);

        match key.code {
            KeyCode::Esc if fresh => {
                self.enter_playing();
                audio::play(Sound::UiBack);
                return;
            }
            KeyCode::Enter if fresh => {
                self.execute_command(input, cursor_chars, feedback, hover, selected);
                return;
            }
            KeyCode::Backspace if ctrl => {
                input.clear();
                cursor_chars = 0;
                feedback = None;
                selected = None;
                hover = None;
            }
            KeyCode::Backspace => {
                if cursor_chars > 0 {
                    remove_char_before(&mut input, &mut cursor_chars);
                }
                feedback = None;
                selected = None;
                hover = None;
            }
            KeyCode::Delete => {
                remove_char_at(&mut input, cursor_chars);
                feedback = None;
                selected = None;
                hover = None;
            }
            KeyCode::Left => {
                cursor_chars = cursor_chars.saturating_sub(1);
            }
            KeyCode::Right => {
                cursor_chars = (cursor_chars + 1).min(input.chars().count());
            }
            KeyCode::Home => cursor_chars = 0,
            KeyCode::End => cursor_chars = input.chars().count(),
            KeyCode::Up if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                if !self.command_history.is_empty() {
                    let position = match self.command_history_pos {
                        Some(index) => index.saturating_sub(1),
                        None => self.command_history.len() - 1,
                    };
                    self.command_history_pos = Some(position);
                    if let Some(command) = self.command_history.get(position).cloned() {
                        cursor_chars = command.chars().count();
                        input = command;
                        feedback = None;
                        selected = None;
                        hover = None;
                        audio::play(Sound::UiMove);
                    }
                }
            }
            KeyCode::Down if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                if let Some(index) = self.command_history_pos {
                    if index + 1 < self.command_history.len() {
                        let next = index + 1;
                        self.command_history_pos = Some(next);
                        if let Some(command) = self.command_history.get(next).cloned() {
                            cursor_chars = command.chars().count();
                            input = command;
                            audio::play(Sound::UiMove);
                        }
                    } else {
                        self.command_history_pos = None;
                        input = "/".to_string();
                        cursor_chars = 1;
                        audio::play(Sound::UiMove);
                    }
                    feedback = None;
                    selected = None;
                    hover = None;
                }
            }
            KeyCode::Tab | KeyCode::BackTab if fresh => {
                if let Some(position) = selected {
                    let next = if key.code == KeyCode::BackTab {
                        (position + commands::COMMAND_SPECS.len() - 1)
                            % commands::COMMAND_SPECS.len()
                    } else {
                        (position + 1) % commands::COMMAND_SPECS.len()
                    };
                    input = commands::COMMAND_SPECS[next].template.to_string();
                    cursor_chars = input.chars().count();
                    selected = Some(next);
                    feedback = None;
                    hover = None;
                    audio::play(Sound::UiMove);
                } else {
                    let body = input.trim_start_matches(['/', '／']).trim();
                    if !body.chars().any(char::is_whitespace) {
                        let matches = self.command_matches_for(&input, None);
                        if !matches.is_empty() {
                            let position = if key.code == KeyCode::BackTab {
                                matches.len() - 1
                            } else {
                                0
                            };
                            let spec_index = matches[position];
                            input = commands::COMMAND_SPECS[spec_index].template.to_string();
                            cursor_chars = input.chars().count();
                            selected = Some(spec_index);
                            feedback = None;
                            hover = None;
                            audio::play(Sound::UiMove);
                        }
                    }
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') if ctrl && !alt => {
                if let Some(text) = pointer::clipboard_text() {
                    let clean = sanitize_single_line(&text);
                    if !clean.is_empty() {
                        insert_text_at(&mut input, &mut cursor_chars, &clean);
                        feedback = None;
                        selected = None;
                        hover = None;
                    }
                }
            }
            KeyCode::Char('a') | KeyCode::Char('A') if ctrl => {
                cursor_chars = 0;
            }
            KeyCode::Char('e') | KeyCode::Char('E') if ctrl => {
                cursor_chars = input.chars().count();
            }
            KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
                input.clear();
                cursor_chars = 0;
                feedback = None;
                selected = None;
                hover = None;
            }
            KeyCode::Char(c) if !c.is_control() && ((!ctrl && !alt) || (ctrl && alt)) => {
                insert_text_at(&mut input, &mut cursor_chars, &c.to_string());
                feedback = None;
                selected = None;
                hover = None;
            }
            _ => {}
        }

        self.mode = Mode::Command {
            input,
            cursor_chars,
            feedback,
            hover,
            selected,
        };
    }

    pub fn handle_paste(&mut self, text: &str) {
        if let Mode::Command {
            mut input,
            mut cursor_chars,
            ..
        } = self.mode.clone()
        {
            let clean = sanitize_single_line(text);
            if clean.is_empty() {
                return;
            }
            insert_text_at(&mut input, &mut cursor_chars, &clean);
            self.mode = Mode::Command {
                input,
                cursor_chars,
                feedback: None,
                hover: None,
                selected: None,
            };
        }
    }

    fn execute_command(
        &mut self,
        input: String,
        cursor_chars: usize,
        _feedback: Option<String>,
        hover: Option<usize>,
        selected: Option<usize>,
    ) {
        match commands::parse_command(&input) {
            Err(message) => {
                let trimmed = input.trim();
                if trimmed == "/" || trimmed == "／" || trimmed.is_empty() {
                    audio::play(Sound::CommandError);
                    self.mode = Mode::Command {
                        input,
                        cursor_chars,
                        feedback: Some("请输入指令，例如 /help".to_string()),
                        hover,
                        selected,
                    };
                    return;
                }
                self.push_command_history(&input);
                audio::play(Sound::CommandError);
                self.mode = Mode::Command {
                    input,
                    cursor_chars,
                    feedback: Some(message),
                    hover,
                    selected,
                };
            }
            Ok(action) => {
                self.push_command_history(&input);
                match self.apply_command(action) {
                    Ok(CommandEffect::Close(toast)) => {
                        self.enter_playing();
                        audio::play(Sound::CommandSuccess);
                        if let Some((message, tone)) = toast {
                            self.toast(message, tone);
                        }
                    }
                    Ok(CommandEffect::ModeChanged) => {}
                    Err(message) => {
                        audio::play(Sound::CommandError);
                        self.mode = Mode::Command {
                            input,
                            cursor_chars,
                            feedback: Some(message),
                            hover,
                            selected,
                        };
                    }
                }
            }
        }
    }

    fn apply_command(&mut self, action: CommandAction) -> Result<CommandEffect, String> {
        let ok = ToastTone::Success;
        match action {
            CommandAction::Help => {
                self.open_help(HelpFrom::Playing);
                Ok(CommandEffect::ModeChanged)
            }
            CommandAction::TimeSet(hour) => {
                self.hour = hour.rem_euclid(24.0);
                Ok(CommandEffect::Close(Some((
                    format!("时间已设为 {}", format_hour(self.hour)),
                    ok,
                ))))
            }
            CommandAction::TimeAdd(delta) => {
                self.hour = (self.hour + delta).rem_euclid(24.0);
                Ok(CommandEffect::Close(Some((
                    format!("时间已调整为 {}", format_hour(self.hour)),
                    ok,
                ))))
            }
            CommandAction::TimeFreeze(frozen) => {
                self.time_frozen = frozen;
                let message = if frozen {
                    "昼夜流转已冻结"
                } else {
                    "昼夜流转已恢复"
                };
                Ok(CommandEffect::Close(Some((message.to_string(), ok))))
            }
            CommandAction::Teleport { x, y, z } => {
                let target = Vec3::new(x, y, z);
                if !self
                    .world
                    .in_bounds(x.floor() as i32, y.floor() as i32, z.floor() as i32)
                    || collides(&self.world, target)
                {
                    return Err("目标位置被方块阻挡，无法传送".to_string());
                }
                self.player.pos = target;
                self.player.vel = Vec3::ZERO;
                self.player.on_ground = false;
                self.player.step_visual = 0.0;
                Ok(CommandEffect::Close(Some((
                    format!("已传送至 ({x:.1}, {y:.1}, {z:.1})"),
                    ok,
                ))))
            }
            CommandAction::TeleportSpawn => {
                self.player.pos = self.home.pos;
                self.player.vel = Vec3::ZERO;
                self.player.yaw = self.home.yaw;
                self.player.pitch = -0.075;
                self.player.flying = false;
                self.player.on_ground = false;
                self.player.step_visual = 0.0;
                Ok(CommandEffect::Close(Some(("已返回出生点".to_string(), ok))))
            }
            CommandAction::SetFlying(target) => {
                let flying = target.unwrap_or(!self.player.flying);
                self.set_flying_state(flying, false);
                let message = if flying {
                    "飞行已开启"
                } else {
                    "飞行已关闭"
                };
                Ok(CommandEffect::Close(Some((message.to_string(), ok))))
            }
            CommandAction::GiveBlock(block) => {
                let Some((page, slot)) = commands::hotbar_position(block) else {
                    return Err("该方块不在材料栏中".to_string());
                };
                self.page = page;
                self.slot = slot;
                let info = def(block);
                Ok(CommandEffect::Close(Some((
                    format!("已选择 {}  {}", info.name_zh, info.name_en),
                    ok,
                ))))
            }
            CommandAction::SetBlock { x, y, z, block } => {
                if !self.world.in_bounds(x, y, z) {
                    return Err("坐标超出世界范围".to_string());
                }
                if is_solid(block) && block_intersects_player(self.player.pos, x, y, z) {
                    return Err("目标位置与玩家重叠".to_string());
                }
                let old = self.world.get(x, y, z);
                if !self.world.set(x, y, z, block) {
                    return Err("无法在该位置设置方块".to_string());
                }
                if old != block {
                    self.dirty = true;
                    if block != crate::block::AIR {
                        self.placed += 1;
                        spawn_block_particles(
                            &mut self.particles,
                            x,
                            y,
                            z,
                            block,
                            8,
                            &mut self.rng,
                        );
                    }
                }
                let message = if block == crate::block::AIR {
                    format!("已清除 ({x}, {y}, {z}) 的方块")
                } else {
                    format!("已在 ({x}, {y}, {z}) 放置 {}", def(block).name_zh)
                };
                Ok(CommandEffect::Close(Some((message, ok))))
            }
            CommandAction::Fill {
                x1,
                y1,
                z1,
                x2,
                y2,
                z2,
                block,
            } => {
                let (x0, xa) = (x1.min(x2), x1.max(x2));
                let (y0, ya) = (y1.min(y2), y1.max(y2));
                let (z0, za) = (z1.min(z2), z1.max(z2));
                let volume = (xa - x0 + 1) as i64 * (ya - y0 + 1) as i64 * (za - z0 + 1) as i64;
                if volume > 4096 {
                    return Err("填充区域过大（最多 4096 格）".to_string());
                }
                if is_solid(block) {
                    for y in y0..=ya {
                        for z in z0..=za {
                            for x in x0..=xa {
                                if block_intersects_player(self.player.pos, x, y, z) {
                                    return Err("填充区域与玩家重叠".to_string());
                                }
                            }
                        }
                    }
                }
                let mut changed = 0u64;
                for y in y0..=ya {
                    for z in z0..=za {
                        for x in x0..=xa {
                            if self.world.get(x, y, z) != block && self.world.set(x, y, z, block) {
                                changed += 1;
                            }
                        }
                    }
                }
                if changed > 0 {
                    self.dirty = true;
                    self.placed += changed;
                }
                let message = format!(
                    "已填充 {} 个方块（{}）",
                    changed,
                    if block == crate::block::AIR {
                        "空气"
                    } else {
                        def(block).name_zh
                    }
                );
                Ok(CommandEffect::Close(Some((message, ok))))
            }
            CommandAction::ShowSeed => Ok(CommandEffect::Close(Some((
                format!("世界种子：{}", self.seed),
                ToastTone::Info,
            )))),
            CommandAction::NewWorld(seed) => {
                if self.has_played && !self.no_save && !self.save_current(false) {
                    return Err("无法保存当前世界，已取消切换种子".to_string());
                }
                self.command_history_pos = None;
                self.generate_new_world(seed, ConfirmFrom::Title);
                Ok(CommandEffect::ModeChanged)
            }
            CommandAction::OpenSettings => {
                self.open_settings(SettingsFrom::Playing);
                Ok(CommandEffect::ModeChanged)
            }
            CommandAction::SetViewDistance(distance) => {
                self.set_view_distance(distance);
                Ok(CommandEffect::Close(Some((
                    format!("视距已设为 {:.0} 格", self.settings.view_distance),
                    ok,
                ))))
            }
            CommandAction::SetRenderQuality(quality) => {
                self.set_render_quality(quality);
                Ok(CommandEffect::Close(Some((
                    format!("渲染精度：{}", quality.label_zh()),
                    ok,
                ))))
            }
            CommandAction::SetSound(target) => {
                let enabled = target.unwrap_or(!self.sound_on);
                self.set_sound_setting(enabled, false);
                Ok(CommandEffect::Close(Some((
                    if enabled {
                        "声音已开启".to_string()
                    } else {
                        "声音已关闭".to_string()
                    },
                    ok,
                ))))
            }
            CommandAction::SetVolume(volume) => {
                self.set_volume_level(volume);
                Ok(CommandEffect::Close(Some((
                    format!("音量已设为 {}%", self.settings.volume),
                    ok,
                ))))
            }
            CommandAction::SetTexturePack(value) => {
                self.set_texture_pack_setting(value.clone());
                Ok(CommandEffect::Close(Some((
                    format!(
                        "材质包：{}  ·  下次启动生效",
                        self.texture_pack_label(&value)
                    ),
                    ok,
                ))))
            }
            CommandAction::SaveNow => {
                if self.no_save {
                    return Err("当前为不存档模式，无法保存".to_string());
                }
                if self.request_save_async(true) {
                    Ok(CommandEffect::Close(Some((
                        "正在保存世界…".to_string(),
                        ToastTone::Info,
                    ))))
                } else {
                    Err("保存失败，请检查存档目录".to_string())
                }
            }
            CommandAction::WorldInfo => {
                let biome = self.world.biome_at(self.player.pos.x, self.player.pos.z).zh;
                Ok(CommandEffect::Close(Some((
                    format!(
                        "{}×{}×{}  ·  种子 {}  ·  {}",
                        WORLD_X, WORLD_Y, WORLD_Z, self.seed, biome
                    ),
                    ToastTone::Info,
                ))))
            }
            CommandAction::ResetSettings => {
                self.reset_settings();
                Ok(CommandEffect::Close(Some((
                    "已恢复默认设置".to_string(),
                    ok,
                ))))
            }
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
        if matches!(mode, Mode::Inventory { .. }) {
            self.handle_inventory_key(key, mode);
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
                    KeyCode::Char('h') | KeyCode::F(1) if fresh => {
                        self.open_help(HelpFrom::Title);
                        false
                    }
                    KeyCode::Char('n') if fresh => {
                        self.title_selection = 1;
                        true
                    }
                    KeyCode::Char('q') if fresh => return self.request_quit(),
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
                    KeyCode::Char('h') | KeyCode::F(1) => self.open_help(HelpFrom::Playing),
                    KeyCode::Char('/') | KeyCode::Char('／') | KeyCode::Char('、') => {
                        self.open_command()
                    }
                    KeyCode::Char('e') => self.open_inventory(),
                    KeyCode::Char(' ') => {
                        if !self.space_down {
                            self.space_down = true;
                            self.handle_space_tap();
                        }
                    }
                    KeyCode::Char('f') => self.do_break(),
                    KeyCode::Char('r') => self.do_place(),
                    KeyCode::Char('g') => self.toggle_flying(),
                    KeyCode::Char('m') => self.toggle_mouse_look(),
                    KeyCode::Tab => self.cycle_page(1),
                    KeyCode::BackTab => self.cycle_page(-1),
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
                    KeyCode::Char('h') | KeyCode::F(1) if fresh => {
                        self.open_help(HelpFrom::Paused);
                        false
                    }
                    KeyCode::Char('o') if fresh => {
                        self.open_settings(SettingsFrom::Paused);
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
                    && (matches!(
                        code,
                        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('h') | KeyCode::F(1)
                    ) || (code == KeyCode::Char(' ') && from == HelpFrom::Title))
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
            Mode::Inventory { .. } | Mode::Command { .. } => {}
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
                self.slot = (self.slot as i32 + 9 + direction).rem_euclid(9) as usize;
                self.refresh_target();
                self.last_mouse = Some(pos);
                audio::play(Sound::UiMove);
            }
            Mode::Inventory { .. } => {
                let len = inventory_tab_items(self.inventory_tab).len();
                let scrollable = overlays::inventory_scroll_limit(self.viewport_rows, len) > 0;
                if scrollable {
                    let _ = self.scroll_inventory(direction);
                    self.inventory_hover_tab = None;
                } else {
                    self.cycle_inventory_tab(direction);
                }
                self.mode = Mode::Inventory { hover: None };
            }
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
            Mode::Inventory { hover } => {
                self.inventory_hover_tab = overlays::inventory_tab_at(cols, rows, column, row);
                let items_len = inventory_tab_items(self.inventory_tab).len();
                let new_hover = overlays::inventory_slot_at(cols, rows, column, row)
                    .map(|cell| (self.inventory_scroll + cell / 9) * 9 + cell % 9)
                    .filter(|&index| index < items_len);
                if let Some(index) = new_hover {
                    self.inventory_cursor = index;
                }
                if new_hover != hover {
                    self.mode = Mode::Inventory { hover: new_hover };
                }
            }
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
            Mode::Inventory { hover } => {
                if let Some(index) = overlays::inventory_tab_at(cols, rows, column, row) {
                    if index != self.inventory_tab {
                        self.select_inventory_tab(index);
                    }
                    self.inventory_hover_tab = Some(index);
                    self.mode = Mode::Inventory { hover: None };
                    return AppSignal::Continue;
                }
                if let Some(cell) = overlays::inventory_slot_at(cols, rows, column, row) {
                    let len = inventory_tab_items(self.inventory_tab).len();
                    let index = (self.inventory_scroll + cell / 9) * 9 + cell % 9;
                    if index < len {
                        self.inventory_cursor = index;
                        self.select_inventory_slot(index);
                    }
                    return AppSignal::Continue;
                }
                let inside = overlays::inventory_panel_rect(cols, rows).contains(column, row);
                if !inside {
                    self.enter_playing();
                    audio::play(Sound::UiBack);
                } else {
                    self.mode = Mode::Inventory { hover };
                }
            }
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

    fn handle_playing_mouse(&mut self, mouse: MouseEvent) {
        let pos = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(
                button @ (MouseButton::Left | MouseButton::Right | MouseButton::Middle),
            ) => {
                self.last_mouse = Some(pos);
                self.mouse_drag = Some(MouseDrag {
                    button,
                    last_x: mouse.column,
                    last_y: mouse.row,
                    accum_x: 0,
                    accum_y: 0,
                    dragged: false,
                });
                if self.free_look && button != MouseButton::Middle {
                    self.begin_mouse_edit(button);
                }
            }
            MouseEventKind::Drag(button) => {
                self.last_mouse = Some(pos);
                let delta = if let Some(drag) = self.mouse_drag.as_mut() {
                    if drag.button != button {
                        None
                    } else {
                        let dx = mouse.column as i32 - drag.last_x as i32;
                        let dy = mouse.row as i32 - drag.last_y as i32;
                        drag.last_x = mouse.column;
                        drag.last_y = mouse.row;
                        drag.accum_x += dx;
                        drag.accum_y += dy;
                        if drag.accum_x.abs() + drag.accum_y.abs() >= 2 {
                            drag.dragged = true;
                        }
                        Some((dx, dy))
                    }
                } else {
                    None
                };
                if let Some((dx, dy)) = delta {
                    self.rotate_view(dx, dy);
                }
            }
            MouseEventKind::Moved => {
                if self.free_look && self.mouse_drag.is_none() {
                    self.handle_free_look_move(mouse.column, mouse.row);
                } else {
                    self.last_mouse = Some(pos);
                }
            }
            MouseEventKind::Up(button) => {
                self.last_mouse = Some(pos);
                self.stop_mouse_edit(button);
                let Some(drag) = self.mouse_drag.take() else {
                    return;
                };
                if drag.button == button && !drag.dragged && !self.free_look {
                    self.trigger_mouse_edit(button, true);
                }
            }
            _ => {}
        }
    }

    pub fn handle_pointer_event(&mut self, event: pointer::PointerEvent) -> AppSignal {
        if self.mode != Mode::Playing {
            return AppSignal::Continue;
        }
        self.hud_idle = 0.0;
        match event {
            pointer::PointerEvent::Cancel => {
                self.mouse_drag = None;
                self.held_mouse = None;
                self.edit_repeat_accum = 0.0;
                self.held.clear();
                self.modifiers = KeyModifiers::empty();
                self.last_space_tap = None;
                self.space_down = false;
                self.edge_steer = None;
            }
            pointer::PointerEvent::Motion { dx, dy } => {
                let dx = dx.clamp(-2048, 2048);
                let dy = dy.clamp(-2048, 2048);
                if let Some(drag) = self.mouse_drag.as_mut() {
                    drag.accum_x = drag.accum_x.saturating_add(dx.abs());
                    drag.accum_y = drag.accum_y.saturating_add(dy.abs());
                    if drag.accum_x + drag.accum_y >= 2 {
                        drag.dragged = true;
                    }
                }
                if self.free_look || self.mouse_drag.is_some() {
                    self.rotate_view_by_counts(dx as f32, dy as f32);
                }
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
            pointer::PointerEvent::WheelUp => {
                self.slot = (self.slot + 8) % 9;
                self.refresh_target();
            }
            pointer::PointerEvent::WheelDown => {
                self.slot = (self.slot + 1) % 9;
                self.refresh_target();
            }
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
        self.anim_time += dt;
        let instant_fps = 1.0 / dt;
        if instant_fps.is_finite() {
            self.fps = self.fps * 0.90 + instant_fps * 0.10;
        }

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
            if self.free_look && self.mouse_drag.is_none() {
                if let Some((steer_x, steer_y)) = self.edge_steer {
                    self.player.yaw = (self.player.yaw + steer_x * 2.1 * dt).rem_euclid(TAU);
                    self.player.pitch =
                        (self.player.pitch - steer_y * 1.45 * dt).clamp(-1.47, 1.47);
                }
            }
            let shift = resolve_shift(pointer::physical_shift_down(), self.modifiers);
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
                if self.dirty && !self.no_save {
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
        self.sync_ime_mode();
    }

    fn render_scene_frame(&mut self, px_w: usize, px_h: usize, pixel_aspect: f32) {
        let (camera, hour) = self.scene_for_mode();
        self.renderer.render(
            &self.world,
            &camera,
            px_w,
            px_h,
            pixel_aspect,
            hour,
            self.anim_time,
        );
        if self.mode == Mode::Playing {
            if !self.target_fresh {
                self.refresh_target();
            }
            self.target_fresh = false;
            let outline = self.target.filter(|_| !self.hud_hidden);
            let has_particles = !self.particles.is_empty();
            if outline.is_some() || has_particles {
                let basis = camera.basis(px_w, px_h, pixel_aspect);
                if let Some(hit) = outline {
                    draw_selection_outline(
                        &mut self.renderer.pixels,
                        px_w,
                        px_h,
                        &basis,
                        &hit,
                        self.anim_time,
                    );
                }
                if has_particles {
                    draw_particles(
                        &mut self.renderer.pixels,
                        px_w,
                        px_h,
                        &basis,
                        &self.particles,
                    );
                }
            }
            if !self.hud_hidden {
                draw_crosshair(&mut self.renderer.pixels, px_w, px_h);
            }
        }
    }

    pub fn render_world_pixels(&mut self, cols: usize, rows: usize) -> Vec<[u8; 3]> {
        if cols == 0 || rows == 0 {
            return Vec::new();
        }
        self.render_scene_frame(
            self.glyphs.pixel_width(cols),
            self.glyphs.pixel_height(rows),
            self.glyphs.pixel_aspect(),
        );
        self.renderer.pixels.clone()
    }

    /// Square-pixel high-resolution frame for PPM previews (2× horizontal and 2× vertical sampling).
    pub fn render_export_pixels(&mut self, cols: usize, rows: usize) -> Vec<[u8; 3]> {
        if cols == 0 || rows == 0 {
            return Vec::new();
        }
        self.render_scene_frame(cols * 2, rows * 4, 1.0);
        self.renderer.pixels.clone()
    }

    pub fn render_to_canvas(&mut self, cols: usize, rows: usize) -> &Canvas {
        if cols > 0 && rows > 0 {
            self.viewport_cols = cols;
            self.viewport_rows = rows;
        }
        if cols == 0 || rows == 0 {
            self.canvas = Some(Canvas::new(cols, rows));
            return self.canvas.as_ref().unwrap();
        }
        let size_matches = self
            .canvas
            .as_ref()
            .is_some_and(|canvas| canvas.width == cols && canvas.height == rows);
        if !size_matches {
            self.canvas = Some(Canvas::new(cols, rows));
        }
        let mut canvas = self
            .canvas
            .take()
            .unwrap_or_else(|| Canvas::new(cols, rows));
        if cols == 0 || rows == 0 {
            self.canvas = Some(canvas);
            return self.canvas.as_ref().unwrap();
        }
        if cols < MIN_COLS || rows < MIN_ROWS {
            crate::screens::draw_too_small(&mut canvas, cols, rows);
            self.canvas = Some(canvas);
            return self.canvas.as_ref().unwrap();
        }

        let canvas_started = Instant::now();
        let px_w = self.glyphs.pixel_width(cols);
        let px_h = self.glyphs.pixel_height(rows);
        let pixel_aspect = self.glyphs.pixel_aspect();
        let modal_scene = Self::is_modal_scene_mode(&self.mode);
        let mut reused_scene = false;
        if modal_scene {
            let key = self.scene_cache_key(px_w, px_h, pixel_aspect);
            let fresh = self.scene_cache.as_ref().is_some_and(|cache| {
                cache.key == key
                    && self.anim_time >= cache.rendered_at
                    && self.anim_time - cache.rendered_at < MODAL_SCENE_REFRESH_SECS
            });
            if fresh {
                if let Some(cache) = self.scene_cache.as_ref() {
                    if self.renderer.pixels.len() != cache.pixels.len() {
                        self.renderer.pixels.resize(cache.pixels.len(), [0; 3]);
                    }
                    self.renderer.pixels.copy_from_slice(&cache.pixels);
                }
                self.modal_cache_hits += 1;
                reused_scene = true;
            }
        }
        if !reused_scene {
            self.render_scene_frame(px_w, px_h, pixel_aspect);
            if modal_scene {
                let key = self.scene_cache_key(px_w, px_h, pixel_aspect);
                self.scene_cache = Some(SceneCache {
                    key,
                    rendered_at: self.anim_time,
                    pixels: self.renderer.pixels.clone(),
                });
            }
        }
        let pixels_done = Instant::now();
        let pixels = &self.renderer.pixels;
        match self.glyphs {
            GlyphMode::Half => {
                pixels_to_canvas_parallel(&mut canvas, pixels, cols, rows * 2, self.renderer.pool())
            }
            GlyphMode::Quad => quadrant_pixels_to_canvas_parallel(
                &mut canvas,
                pixels,
                cols * 2,
                rows * 2,
                self.renderer.pool(),
            ),
            GlyphMode::Octant => octant_pixels_to_canvas_parallel(
                &mut canvas,
                pixels,
                cols * 2,
                rows * 4,
                self.renderer.pool(),
            ),
            GlyphMode::Braille => braille_pixels_to_canvas_parallel(
                &mut canvas,
                pixels,
                cols * 2,
                rows * 4,
                self.renderer.pool(),
            ),
        }
        let glyphs_done = Instant::now();
        let in_playing = self.mode == Mode::Playing;
        match &self.mode {
            Mode::Title => {
                let model = TitleModel {
                    selection: self.title_selection,
                    can_continue: self.can_continue,
                    note: &self.title_note,
                    time: self.anim_time,
                };
                draw_title(&mut canvas, &model);
            }
            Mode::Playing if self.hud_hidden => {}
            Mode::Playing => {
                let toast_model = self.toast.as_ref().map(|toast| ToastModel {
                    text: &toast.text,
                    tone: toast.tone,
                    alpha: toast.alpha(),
                });
                let model = HudModel {
                    octant: self.glyphs == GlyphMode::Octant,
                    idle: self.hud_idle,
                    world: &self.world,
                    player: &self.player,
                    target: self.target,
                    hour: self.hour,
                    frozen: self.time_frozen,
                    page: self.page,
                    slot: self.slot,
                    toast: toast_model,
                };
                draw_hud(&mut canvas, &model);
            }
            Mode::Paused => {
                let save_name = file_label(&self.save_path);
                let model = PauseModel {
                    selection: self.pause_selection,
                    seed: self.seed,
                    hour: self.hour,
                    mined: self.mined,
                    placed: self.placed,
                    save_name: &save_name,
                    status: self.save_status.as_deref(),
                };
                draw_pause(&mut canvas, &model);
            }
            Mode::ConfirmNew { selection, .. } => {
                let backup_name = backup_path(&self.save_path)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "world.backup.octo".to_string());
                let note = if Canvas::text_width(&backup_name) <= 26 {
                    format!("旧世界将备份为 {backup_name}")
                } else {
                    "旧世界会先安全备份，再开始新旅程。".to_string()
                };
                let model = ConfirmModel {
                    selection: *selection,
                    seed: self.pending_confirm_seed,
                    backup_note: &note,
                };
                draw_confirm_new(&mut canvas, &model);
            }
            Mode::Help { from } => {
                draw_help(&mut canvas, help_return_label(*from));
            }
            Mode::Inventory { hover } => {
                let page = self.page.min(PALETTE_PAGES - 1);
                let slot = self.slot.min(8);
                let block = palette_block(page, slot)
                    .or_else(|| {
                        (0..9usize)
                            .rev()
                            .find_map(|index| palette_block(page, index))
                    })
                    .unwrap_or(HOTBARS[0][0]);
                let view = overlays::InventoryView {
                    hover: *hover,
                    hover_tab: self.inventory_hover_tab,
                    selected_block: block,
                    tab: self.inventory_tab,
                    cursor: self.inventory_cursor,
                    scroll_row: self.inventory_scroll,
                    octant: self.glyphs == GlyphMode::Octant,
                };
                overlays::draw_inventory(&mut canvas, &view);
            }
            Mode::Command {
                input,
                cursor_chars,
                feedback,
                hover,
                selected,
            } => {
                let matches = self.command_matches_for(input, *selected);
                let suggestions: Vec<CommandSuggestion> = matches
                    .iter()
                    .map(|&index| {
                        let spec = &commands::COMMAND_SPECS[index];
                        CommandSuggestion {
                            usage: spec.usage,
                            summary: spec.summary,
                        }
                    })
                    .collect();
                let highlight = hover.or(*selected).filter(|pos| *pos < suggestions.len());
                let model = CommandViewModel {
                    input,
                    cursor_chars: *cursor_chars,
                    suggestions: &suggestions,
                    hover: highlight,
                    feedback: feedback.as_deref(),
                };
                overlays::draw_command(&mut canvas, &model);
            }
            Mode::Settings { .. } => {
                let quality = self.settings.render_quality.label_zh();
                let pack = self.texture_pack_label(&self.settings.texture_pack);
                let model = overlays::SettingsViewModel {
                    selection: self.settings_selection.min(overlays::SETTINGS_ROWS - 1),
                    view_distance: self.settings.view_distance,
                    quality,
                    sound_on: self.sound_on,
                    volume: self.settings.volume,
                    pack: &pack,
                    status: self.settings_status.as_deref(),
                };
                overlays::draw_settings(&mut canvas, &model);
            }
        }
        if !in_playing
            || (self.hud_hidden
                && self
                    .toast
                    .as_ref()
                    .is_some_and(|t| t.tone == ToastTone::Warn))
        {
            if let Some(toast) = &self.toast {
                let model = ToastModel {
                    text: &toast.text,
                    tone: toast.tone,
                    alpha: toast.alpha(),
                };
                screens::draw_toast_overlay(&mut canvas, &model);
            }
        }
        let finished = Instant::now();
        self.frame_profile = FrameProfile {
            render: if reused_scene {
                RenderProfile {
                    primary_ms: 0.0,
                    resolve_ms: 0.0,
                    antialias_ms: 0.0,
                }
            } else {
                self.renderer.profile
            },
            world_pixels_ms: (pixels_done - canvas_started).as_secs_f64() * 1000.0,
            glyphs_ms: (glyphs_done - pixels_done).as_secs_f64() * 1000.0,
            ui_ms: (finished - glyphs_done).as_secs_f64() * 1000.0,
            canvas_ms: (finished - canvas_started).as_secs_f64() * 1000.0,
            ansi_ms: self.frame_profile.ansi_ms,
        };
        self.canvas = Some(canvas);
        self.canvas.as_ref().unwrap()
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

fn char_to_byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn insert_text_at(text: &mut String, cursor_chars: &mut usize, insert: &str) {
    let count = text.chars().count();
    *cursor_chars = (*cursor_chars).min(count);
    let byte_index = char_to_byte_index(text, *cursor_chars);
    text.insert_str(byte_index, insert);
    *cursor_chars += insert.chars().count();
}

fn remove_char_before(text: &mut String, cursor_chars: &mut usize) {
    if *cursor_chars == 0 {
        return;
    }
    let start = char_to_byte_index(text, *cursor_chars - 1);
    let end = char_to_byte_index(text, *cursor_chars);
    text.replace_range(start..end, "");
    *cursor_chars -= 1;
}

fn remove_char_at(text: &mut String, cursor_chars: usize) {
    if cursor_chars >= text.chars().count() {
        return;
    }
    let start = char_to_byte_index(text, cursor_chars);
    let end = char_to_byte_index(text, cursor_chars + 1);
    text.replace_range(start..end, "");
}

fn sanitize_single_line(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if matches!(ch, '\r' | '\n' | '\t') {
            out.push(' ');
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    out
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
