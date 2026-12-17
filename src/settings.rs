use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;

pub const MIN_VIEW_DISTANCE: f32 = 48.0;
pub const MAX_VIEW_DISTANCE: f32 = 160.0;
pub const DEFAULT_VIEW_DISTANCE: f32 = 104.0;
pub const DEFAULT_VOLUME: u8 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RenderQuality {
    Low,
    Medium,
    #[default]
    High,
}

impl RenderQuality {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "low" | "fast" | "draft" | "低" | "流畅" => Some(Self::Low),
            "medium" | "balanced" | "mid" | "中" | "均衡" => Some(Self::Medium),
            "high" | "fine" | "quality" | "高" | "精细" => Some(Self::High),
            _ => None,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub const fn previous(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::Medium => Self::Low,
            Self::High => Self::Medium,
        }
    }

    pub const fn prev(self) -> Self {
        self.previous()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderSettings {
    pub view_distance: f32,
    pub quality: RenderQuality,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            view_distance: DEFAULT_VIEW_DISTANCE,
            quality: RenderQuality::High,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub view_distance: f32,
    pub render_quality: RenderQuality,
    pub sound_enabled: bool,
    pub volume: u8,
    pub texture_pack: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            view_distance: DEFAULT_VIEW_DISTANCE,
            render_quality: RenderQuality::High,
            sound_enabled: true,
            volume: DEFAULT_VOLUME,
            texture_pack: "auto".to_string(),
        }
    }
}

impl Settings {
    pub fn normalized(mut self) -> Self {
        self.view_distance = if self.view_distance.is_finite() {
            self.view_distance
                .clamp(MIN_VIEW_DISTANCE, MAX_VIEW_DISTANCE)
        } else {
            DEFAULT_VIEW_DISTANCE
        };
        self.volume = self.volume.min(100);
        self.texture_pack = self.texture_pack.trim().to_string();
        if self.texture_pack.is_empty() {
            self.texture_pack = "auto".to_string();
        }
        if self.texture_pack.chars().count() > 160 {
            self.texture_pack = self.texture_pack.chars().take(160).collect();
        }
        self
    }

    pub fn render_settings(&self) -> RenderSettings {
        let normalized = self.clone().normalized();
        RenderSettings {
            view_distance: normalized.view_distance,
            quality: normalized.render_quality,
        }
    }

    pub fn path() -> PathBuf {
        default_data_dir().join("settings.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path()).unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> io::Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path)?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let Some(object) = value.as_object() else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "设置文件必须是 JSON 对象",
            ));
        };
        let defaults = Self::default();
        let view_distance = object
            .get("view_distance")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .map(|value| value as f32)
            .unwrap_or(defaults.view_distance);
        let render_quality = object
            .get("render_quality")
            .and_then(Value::as_str)
            .and_then(RenderQuality::parse)
            .unwrap_or(defaults.render_quality);
        let sound_enabled = object
            .get("sound_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(defaults.sound_enabled);
        let volume = object
            .get("volume")
            .and_then(Value::as_u64)
            .map(|value| value.min(100) as u8)
            .unwrap_or(defaults.volume);
        let texture_pack = object
            .get("texture_pack")
            .and_then(Value::as_str)
            .unwrap_or(&defaults.texture_pack)
            .to_string();
        Ok(Self {
            view_distance,
            render_quality,
            sound_enabled,
            volume,
            texture_pack,
        }
        .normalized())
    }

    #[allow(dead_code)]
    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let normalized = self.clone().normalized();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut value = serde_json::Map::new();
        value.insert(
            "view_distance".to_string(),
            Value::from((normalized.view_distance * 10.0).round() / 10.0),
        );
        value.insert(
            "render_quality".to_string(),
            Value::from(normalized.render_quality.as_str()),
        );
        value.insert(
            "sound_enabled".to_string(),
            Value::from(normalized.sound_enabled),
        );
        value.insert("volume".to_string(), Value::from(normalized.volume));
        value.insert(
            "texture_pack".to_string(),
            Value::from(normalized.texture_pack.clone()),
        );
        let text = serde_json::to_string_pretty(&Value::Object(value))
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("settings.json");
        let temporary = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
        let write_result = (|| -> io::Result<()> {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(text.as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, path)
        })();
        if write_result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        write_result
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let path = env::temp_dir().join(format!(
            "octopus-settings-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn defaults_and_normalization_clamp_values() {
        let defaults = Settings::default();
        assert_eq!(defaults.view_distance, DEFAULT_VIEW_DISTANCE);
        assert_eq!(defaults.render_quality, RenderQuality::High);
        assert!(defaults.sound_enabled);
        assert_eq!(defaults.volume, DEFAULT_VOLUME);
        assert_eq!(defaults.texture_pack, "auto");
        assert_eq!(defaults.render_settings(), RenderSettings::default());
        let normalized = Settings {
            view_distance: 999.0,
            render_quality: RenderQuality::Low,
            sound_enabled: false,
            volume: 250,
            texture_pack: "  mc-vanilla  ".to_string(),
        }
        .normalized();
        assert_eq!(normalized.view_distance, MAX_VIEW_DISTANCE);
        assert_eq!(normalized.volume, 100);
        assert_eq!(normalized.texture_pack, "mc-vanilla");
        let nan = Settings {
            view_distance: f32::NAN,
            ..Settings::default()
        }
        .normalized();
        assert_eq!(nan.view_distance, DEFAULT_VIEW_DISTANCE);
        assert_eq!(
            Settings {
                texture_pack: "   ".to_string(),
                ..Settings::default()
            }
            .normalized()
            .texture_pack,
            "auto"
        );
    }

    #[test]
    fn quality_cycle_and_parse_are_stable() {
        for (quality, name) in [
            (RenderQuality::Low, "low"),
            (RenderQuality::Medium, "medium"),
            (RenderQuality::High, "high"),
        ] {
            assert_eq!(quality.as_str(), name);
            assert_eq!(RenderQuality::parse(name), Some(quality));
            assert_eq!(RenderQuality::parse(quality.label_zh()), Some(quality));
        }
        assert_eq!(RenderQuality::Low.next(), RenderQuality::Medium);
        assert_eq!(RenderQuality::High.next(), RenderQuality::Low);
        assert_eq!(RenderQuality::Low.previous(), RenderQuality::High);
        assert_eq!(RenderQuality::parse("unknown"), None);
    }

    #[test]
    fn save_and_load_round_trip_survives_missing_fields_and_bad_json() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("settings.json");
        let settings = Settings {
            view_distance: 128.0,
            render_quality: RenderQuality::Medium,
            sound_enabled: false,
            volume: 35,
            texture_pack: "mc-vanilla-1.20.1".to_string(),
        };
        settings.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap(), settings);
        fs::write(
            &path,
            r#"{"view_distance": 12, "render_quality": "not-a-level", "volume": 900}"#,
        )
        .unwrap();
        let loaded = Settings::load_from(&path).unwrap();
        assert_eq!(loaded.view_distance, MIN_VIEW_DISTANCE);
        assert_eq!(loaded.render_quality, RenderQuality::High);
        assert_eq!(loaded.volume, 100);
        fs::write(&path, "{broken").unwrap();
        assert!(Settings::load_from(&path).is_err());
        assert_eq!(
            Settings::load_from(&dir.join("missing.json")).unwrap(),
            Settings::default()
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
