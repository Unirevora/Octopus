use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

const PROFILE_GUID: &str = "{4d08d6d2-7a63-4e8f-9e57-3c58c7a1b902}";
const PROFILE_NAME: &str = "OCTOPUS";
const FONT_FACE: &str = "Cascadia Mono NF";
const FONT_SIZE: i64 = 8;
const COLOR_SCHEME: &str = "One Half Dark";

struct EmbeddedFont {
    label: &'static str,
    filename: &'static str,
    bytes: &'static [u8],
}

static FONT_FILES: [EmbeddedFont; 2] = [
    EmbeddedFont {
        label: "Cascadia Mono NF Regular (TrueType)",
        filename: "CascadiaMonoNF-Regular.ttf",
        bytes: include_bytes!("../assets/fonts/CascadiaMonoNF-Regular.ttf"),
    },
    EmbeddedFont {
        label: "Cascadia Mono NF Bold (TrueType)",
        filename: "CascadiaMonoNF-Bold.ttf",
        bytes: include_bytes!("../assets/fonts/CascadiaMonoNF-Bold.ttf"),
    },
];

/// When the exe is started without arguments from outside Windows Terminal,
/// install the embedded font, refresh the dedicated OCTOPUS profile, and open
/// the game in a properly configured Windows Terminal window.
pub fn launch_in_terminal() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::launch_in_terminal()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn profile_commandline(exe: &Path) -> String {
    format!("\"{}\" --glyphs octant", exe.display())
}

fn octopus_profile(exe: &Path, start_dir: &Path) -> Value {
    json!({
        "guid": PROFILE_GUID,
        "hidden": false,
        "name": PROFILE_NAME,
        "commandline": profile_commandline(exe),
        "startingDirectory": start_dir.to_string_lossy(),
        "colorScheme": COLOR_SCHEME,
        "font": {
            "face": FONT_FACE,
            "size": FONT_SIZE,
        },
    })
}

fn fragment_document(exe: &Path, start_dir: &Path) -> Value {
    json!({
        "$schema": "https://aka.ms/terminal-profiles-schema",
        "profiles": [octopus_profile(exe, start_dir)],
    })
}

fn merge_profile_fields(object: &mut Map<String, Value>, desired: &Value) -> bool {
    let Some(desired_fields) = desired.as_object() else {
        return false;
    };
    let mut changed = false;
    for (key, value) in desired_fields {
        if object.get(key) != Some(value) {
            object.insert(key.clone(), value.clone());
            changed = true;
        }
    }
    if object.remove("source").is_some() {
        changed = true;
    }
    changed
}

#[cfg(test)]
fn upsert_profile_in_settings(settings: &mut Value, exe: &Path, start_dir: &Path) -> bool {
    let Some(root) = settings.as_object_mut() else {
        return false;
    };
    let list = match root.get_mut("profiles") {
        Some(Value::Object(profiles)) => {
            if !profiles.get("list").is_some_and(Value::is_array) {
                profiles.insert("list".to_string(), Value::Array(Vec::new()));
            }
            match profiles.get_mut("list") {
                Some(Value::Array(items)) => items,
                _ => return false,
            }
        }
        Some(Value::Array(items)) => items,
        _ => return false,
    };
    let desired = octopus_profile(exe, start_dir);
    let existing = list.iter_mut().find(|item| {
        item.get("guid")
            .and_then(Value::as_str)
            .is_some_and(|guid| guid.eq_ignore_ascii_case(PROFILE_GUID))
    });
    let Some(entry) = existing else {
        list.push(desired);
        return true;
    };
    let Some(object) = entry.as_object_mut() else {
        return false;
    };
    merge_profile_fields(object, &desired)
}

fn pretty_json(value: &Value) -> io::Result<String> {
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    text.push('\n');
    Ok(text)
}

fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("octopus");
    let (tmp, mut file) = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!(
            ".{file_name}.octopus-{}-{id}.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(file) => break (tmp, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };
    let write_result = file.write_all(data).and_then(|_| file.sync_all());
    drop(file);
    let result = write_result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn backup_path(settings_path: &Path) -> PathBuf {
    let mut name = settings_path.as_os_str().to_os_string();
    name.push(".octopus-backup");
    PathBuf::from(name)
}

fn versioned_backup_path(settings_path: &Path) -> PathBuf {
    let serial = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let base = settings_path.as_os_str().to_os_string();
    for attempt in 0..10_000u32 {
        let mut name = base.clone();
        if attempt == 0 {
            name.push(format!(".octopus-backup-{serial:020}"));
        } else {
            name.push(format!(".octopus-backup-{serial:020}-{attempt}"));
        }
        let candidate = PathBuf::from(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    let mut name = base;
    name.push(format!(
        ".octopus-backup-{serial:020}-{}",
        std::process::id()
    ));
    PathBuf::from(name)
}

fn backup_settings(settings_path: &Path, original: &[u8]) -> io::Result<()> {
    let original_backup = backup_path(settings_path);
    if !original_backup.exists() {
        write_atomic(&original_backup, original)?;
    }
    let versioned = versioned_backup_path(settings_path);
    write_atomic(&versioned, original)
}

fn terminal_settings_candidates(local: &Path) -> [PathBuf; 4] {
    [
        local
            .join("Packages")
            .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
            .join("LocalState")
            .join("settings.json"),
        local
            .join("Packages")
            .join("Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe")
            .join("LocalState")
            .join("settings.json"),
        local
            .join("Packages")
            .join("Microsoft.WindowsTerminalCanary_8wekyb3d8bbwe")
            .join("LocalState")
            .join("settings.json"),
        local
            .join("Microsoft")
            .join("Windows Terminal")
            .join("settings.json"),
    ]
}

fn fragment_file(local: &Path) -> PathBuf {
    local
        .join("Microsoft")
        .join("Windows Terminal")
        .join("Fragments")
        .join("Octopus")
        .join("octopus.json")
}

fn latest_backup(settings_path: &Path) -> io::Result<Option<PathBuf>> {
    let Some(parent) = settings_path.parent() else {
        return Ok(None);
    };
    let Some(file_name) = settings_path.file_name().and_then(|name| name.to_str()) else {
        return Ok(None);
    };
    let prefix = format!("{file_name}.octopus-backup-");
    let mut latest: Option<(u128, u32, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(suffix) = name.strip_prefix(&prefix) else {
                continue;
            };
            let (serial_text, attempt) = match suffix.split_once('-') {
                Some((serial, attempt)) => (serial, attempt.parse::<u32>().unwrap_or(0)),
                None => (suffix, 0),
            };
            let Ok(serial) = serial_text.parse::<u128>() else {
                continue;
            };
            let candidate = (serial, attempt, entry.path());
            if latest
                .as_ref()
                .is_none_or(|(best_serial, best_attempt, _)| {
                    (serial, attempt) > (*best_serial, *best_attempt)
                })
            {
                latest = Some(candidate);
            }
        }
    }
    if let Some((_, _, path)) = latest {
        return Ok(Some(path));
    }
    let original = backup_path(settings_path);
    Ok(original.exists().then_some(original))
}

/// Restore the most recent OCTOPUS backup of Windows Terminal settings and remove
/// the OCTOPUS fragment. Returns whether anything was restored or removed.
pub fn restore_terminal_at(local: &Path) -> io::Result<bool> {
    let mut restored = false;
    for settings_path in terminal_settings_candidates(local) {
        let Some(backup) = latest_backup(&settings_path)? else {
            continue;
        };
        let bytes = fs::read(&backup)?;
        let current = fs::read(&settings_path).ok();
        if current.as_deref() != Some(bytes.as_slice()) {
            write_atomic(&settings_path, &bytes)?;
            restored = true;
        }
        break;
    }
    let fragment = fragment_file(local);
    if fragment.exists() {
        fs::remove_file(&fragment)?;
        restored = true;
    }
    if let Some(directory) = fragment.parent() {
        let _ = fs::remove_dir(directory);
        if let Some(parent) = directory.parent() {
            let _ = fs::remove_dir(parent);
        }
    }
    Ok(restored)
}

/// Restore the real Windows Terminal configuration on Windows.
#[cfg(target_os = "windows")]
pub fn restore_terminal() -> io::Result<bool> {
    let Some(local) = windows::local_app_data() else {
        return Ok(false);
    };
    restore_terminal_at(&local)
}

#[cfg(not(target_os = "windows"))]
pub fn restore_terminal() -> io::Result<bool> {
    Ok(false)
}

#[derive(Debug)]
enum JsonKind {
    Object(Vec<JsonMember>),
    Array(Vec<JsonNode>),
    Scalar,
}

#[derive(Debug)]
struct JsonNode {
    start: usize,
    end: usize,
    kind: JsonKind,
}

#[derive(Debug)]
struct JsonMember {
    key: String,
    key_start: usize,
    value: JsonNode,
}

struct JsoncParser<'a> {
    raw: &'a str,
    bytes: &'a [u8],
}

impl<'a> JsoncParser<'a> {
    fn parse(raw: &'a str) -> Option<JsonNode> {
        let bytes = raw.as_bytes();
        let start = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        let parser = Self { raw, bytes };
        let (node, next) = parser.parse_value(start, 0)?;
        let end = skip_trivia(bytes, next)?;
        (end == bytes.len()).then_some(node)
    }

    fn parse_value(&self, pos: usize, depth: u8) -> Option<(JsonNode, usize)> {
        if depth > 128 {
            return None;
        }
        let i = skip_trivia(self.bytes, pos)?;
        match *self.bytes.get(i)? {
            b'{' => self.parse_object(i, depth),
            b'[' => self.parse_array(i, depth),
            b'"' => {
                let end = scan_string(self.bytes, i)?;
                serde_json::from_str::<String>(&self.raw[i..end]).ok()?;
                let node = JsonNode {
                    start: i,
                    end,
                    kind: JsonKind::Scalar,
                };
                Some((node, end))
            }
            b'-' | b'0'..=b'9' => {
                let end = scan_number(self.bytes, i)?;
                let node = JsonNode {
                    start: i,
                    end,
                    kind: JsonKind::Scalar,
                };
                Some((node, end))
            }
            _ => {
                for literal in ["true", "false", "null"] {
                    if self.raw[i..].starts_with(literal) {
                        let end = i + literal.len();
                        let node = JsonNode {
                            start: i,
                            end,
                            kind: JsonKind::Scalar,
                        };
                        return Some((node, end));
                    }
                }
                None
            }
        }
    }

    fn parse_object(&self, open: usize, depth: u8) -> Option<(JsonNode, usize)> {
        let mut i = skip_trivia(self.bytes, open + 1)?;
        let mut members = Vec::new();
        if self.bytes.get(i) == Some(&b'}') {
            let node = JsonNode {
                start: open,
                end: i + 1,
                kind: JsonKind::Object(members),
            };
            return Some((node, i + 1));
        }
        loop {
            i = skip_trivia(self.bytes, i)?;
            if self.bytes.get(i) != Some(&b'"') {
                return None;
            }
            let key_start = i;
            let key_end = scan_string(self.bytes, i)?;
            let key = serde_json::from_str::<String>(&self.raw[key_start..key_end]).ok()?;
            i = skip_trivia(self.bytes, key_end)?;
            if self.bytes.get(i) != Some(&b':') {
                return None;
            }
            let (value, next) = self.parse_value(i + 1, depth + 1)?;
            members.push(JsonMember {
                key,
                key_start,
                value,
            });
            i = skip_trivia(self.bytes, next)?;
            match self.bytes.get(i) {
                Some(b',') => {
                    i = skip_trivia(self.bytes, i + 1)?;
                    if self.bytes.get(i) == Some(&b'}') {
                        let node = JsonNode {
                            start: open,
                            end: i + 1,
                            kind: JsonKind::Object(members),
                        };
                        return Some((node, i + 1));
                    }
                }
                Some(b'}') => {
                    let node = JsonNode {
                        start: open,
                        end: i + 1,
                        kind: JsonKind::Object(members),
                    };
                    return Some((node, i + 1));
                }
                _ => return None,
            }
        }
    }

    fn parse_array(&self, open: usize, depth: u8) -> Option<(JsonNode, usize)> {
        let mut i = skip_trivia(self.bytes, open + 1)?;
        let mut elements = Vec::new();
        if self.bytes.get(i) == Some(&b']') {
            let node = JsonNode {
                start: open,
                end: i + 1,
                kind: JsonKind::Array(elements),
            };
            return Some((node, i + 1));
        }
        loop {
            let (value, next) = self.parse_value(i, depth + 1)?;
            elements.push(value);
            i = skip_trivia(self.bytes, next)?;
            match self.bytes.get(i) {
                Some(b',') => {
                    i = skip_trivia(self.bytes, i + 1)?;
                    if self.bytes.get(i) == Some(&b']') {
                        let node = JsonNode {
                            start: open,
                            end: i + 1,
                            kind: JsonKind::Array(elements),
                        };
                        return Some((node, i + 1));
                    }
                }
                Some(b']') => {
                    let node = JsonNode {
                        start: open,
                        end: i + 1,
                        kind: JsonKind::Array(elements),
                    };
                    return Some((node, i + 1));
                }
                _ => return None,
            }
        }
    }
}

fn skip_trivia(bytes: &[u8], mut i: usize) -> Option<usize> {
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let rest = &bytes[i + 2..];
            let offset = rest.windows(2).position(|window| window == b"*/")?;
            i += 2 + offset + 2;
            continue;
        }
        return Some(i);
    }
}

fn scan_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some(i + 1),
            b'\\' => {
                i += 2;
                if i > bytes.len() {
                    return None;
                }
            }
            0x00..=0x1f => return None,
            _ => i += 1,
        }
    }
    None
}

fn scan_number(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    if bytes.get(i) == Some(&b'-') {
        i += 1;
    }
    let digits = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits {
        return None;
    }
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        let fraction = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == fraction {
            return None;
        }
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exponent = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exponent {
            return None;
        }
    }
    Some(i)
}

fn strip_jsonc(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let start = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let mut without_comments = String::with_capacity(raw.len());
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let end = scan_string(bytes, i)?;
                without_comments.push_str(&raw[i..end]);
                i = end;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let rest = &bytes[i + 2..];
                let offset = rest.windows(2).position(|window| window == b"*/")?;
                i += 2 + offset + 2;
                without_comments.push(' ');
            }
            _ => {
                let ch = raw[i..].chars().next()?;
                without_comments.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    let bytes = without_comments.as_bytes();
    let mut cleaned = String::with_capacity(without_comments.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let end = scan_string(bytes, i)?;
            cleaned.push_str(&without_comments[i..end]);
            i = end;
            continue;
        }
        if bytes[i] == b',' {
            let mut next = i + 1;
            while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                next += 1;
            }
            if matches!(bytes.get(next), Some(b'}' | b']')) {
                i += 1;
                continue;
            }
        }
        let ch = without_comments[i..].chars().next()?;
        cleaned.push(ch);
        i += ch.len_utf8();
    }
    Some(cleaned)
}

fn parse_jsonc_value(raw: &str) -> Option<Value> {
    let stripped = strip_jsonc(raw)?;
    serde_json::from_str(&stripped).ok()
}

fn find_member<'a>(members: &'a [JsonMember], key: &str) -> Option<&'a JsonMember> {
    members.iter().rev().find(|member| member.key == key)
}

fn apply_edit(raw: &str, start: usize, end: usize, replacement: &str) -> String {
    let mut output =
        String::with_capacity(raw.len() - end.saturating_sub(start) + replacement.len());
    output.push_str(&raw[..start]);
    output.push_str(replacement);
    output.push_str(&raw[end..]);
    output
}

fn line_indent_at(raw: &str, pos: usize) -> String {
    let line_start = raw[..pos].rfind('\n').map_or(0, |index| index + 1);
    let prefix = &raw[line_start..pos];
    if prefix.chars().all(|ch| ch == ' ' || ch == '\t') {
        prefix.to_string()
    } else {
        String::new()
    }
}

fn object_guid(raw: &str, node: &JsonNode) -> Option<String> {
    let JsonKind::Object(members) = &node.kind else {
        return None;
    };
    let member = find_member(members, "guid")?;
    let slice = raw.get(member.value.start..member.value.end)?;
    serde_json::from_str::<String>(slice).ok()
}

fn validate_patched_text(raw: &str, desired: &Value) -> bool {
    let Some(value) = parse_jsonc_value(raw) else {
        return false;
    };
    let Some(list) = value.get("profiles").and_then(|profiles| {
        profiles
            .get("list")
            .and_then(Value::as_array)
            .or_else(|| profiles.as_array())
    }) else {
        return false;
    };
    let Some(entry) = list.iter().find(|item| {
        item.get("guid")
            .and_then(Value::as_str)
            .is_some_and(|guid| guid.eq_ignore_ascii_case(PROFILE_GUID))
    }) else {
        return false;
    };
    let Some(desired_fields) = desired.as_object() else {
        return false;
    };
    desired_fields
        .iter()
        .all(|(key, value)| entry.get(key) == Some(value))
        && entry.get("source").is_none()
}

fn validated_patch(candidate: String, desired: &Value) -> SettingsPatch {
    if validate_patched_text(&candidate, desired) {
        SettingsPatch::Updated(candidate)
    } else {
        SettingsPatch::Unsupported
    }
}

fn insert_object_member(
    raw: &str,
    object: &JsonNode,
    members: &[JsonMember],
    key: &str,
    value_json: &str,
) -> Option<String> {
    let key_json = serde_json::to_string(key).ok()?;
    let close = object.end.checked_sub(1)?;
    if members.is_empty() {
        let inner = raw.get(object.start + 1..close)?;
        if inner.trim().is_empty() {
            let base = if inner.contains('\n') {
                line_indent_at(raw, close)
            } else {
                line_indent_at(raw, object.start)
            };
            let replacement = format!("{{\n{base}    {key_json}: {value_json}\n{base}}}");
            return Some(apply_edit(raw, object.start, object.end, &replacement));
        }
        let trimmed = inner.trim();
        let separator = if inner.chars().last().is_some_and(char::is_whitespace) {
            ""
        } else if trimmed.contains("//") {
            "\n"
        } else {
            " "
        };
        return Some(apply_edit(
            raw,
            close,
            close,
            &format!("{separator}{key_json}: {value_json}"),
        ));
    }
    let multiline = raw
        .get(object.start..object.end)
        .is_some_and(|text| text.contains('\n'));
    let last = members.last()?;
    let after = skip_trivia(raw.as_bytes(), last.value.end)?;
    let trailing_comma = raw.as_bytes().get(after) == Some(&b',');
    if multiline {
        let close_indent = line_indent_at(raw, close);
        let first_indent = line_indent_at(raw, members.first()?.key_start);
        let indent =
            if first_indent.len() > close_indent.len() && first_indent.starts_with(&close_indent) {
                first_indent
            } else {
                format!("{close_indent}    ")
            };
        if trailing_comma {
            Some(apply_edit(
                raw,
                after + 1,
                after + 1,
                &format!("\n{indent}{key_json}: {value_json},"),
            ))
        } else {
            Some(apply_edit(
                raw,
                last.value.end,
                last.value.end,
                &format!(",\n{indent}{key_json}: {value_json}"),
            ))
        }
    } else if trailing_comma {
        Some(apply_edit(
            raw,
            after + 1,
            after + 1,
            &format!(" {key_json}: {value_json},"),
        ))
    } else {
        Some(apply_edit(
            raw,
            last.value.end,
            last.value.end,
            &format!(", {key_json}: {value_json}"),
        ))
    }
}

fn insert_array_element(
    raw: &str,
    array: &JsonNode,
    elements: &[JsonNode],
    profile_json: &str,
) -> Option<String> {
    let close = array.end.checked_sub(1)?;
    let multiline = raw
        .get(array.start..array.end)
        .is_some_and(|text| text.contains('\n'));
    if elements.is_empty() {
        let inner = raw.get(array.start + 1..close)?;
        if multiline {
            let line_start = raw[..close].rfind('\n').map_or(array.start + 1, |i| i + 1);
            let close_indent = &raw[line_start..close];
            if close_indent.chars().all(|ch| ch == ' ' || ch == '\t') {
                let insertion = format!("{close_indent}    {profile_json}\n");
                return Some(apply_edit(raw, line_start, line_start, &insertion));
            }
            return Some(apply_edit(raw, close, close, &format!("{profile_json}\n")));
        }
        let trimmed = inner.trim();
        let replacement = if trimmed.is_empty() {
            format!("[{profile_json}]")
        } else {
            format!("[{} {profile_json}]", inner.trim_end())
        };
        return Some(apply_edit(raw, array.start, array.end, &replacement));
    }
    let first = elements.first()?;
    let last = elements.last()?;
    let close_indent = line_indent_at(raw, close);
    let first_indent = line_indent_at(raw, first.start);
    let element_indent =
        if first_indent.len() > close_indent.len() && first_indent.starts_with(&close_indent) {
            first_indent
        } else if multiline {
            format!("{close_indent}    ")
        } else {
            String::new()
        };
    let after = skip_trivia(raw.as_bytes(), last.end)?;
    let trailing_comma = raw.as_bytes().get(after) == Some(&b',');
    if multiline {
        if trailing_comma {
            Some(apply_edit(
                raw,
                after + 1,
                after + 1,
                &format!("\n{element_indent}{profile_json},"),
            ))
        } else {
            Some(apply_edit(
                raw,
                last.end,
                last.end,
                &format!(",\n{element_indent}{profile_json}"),
            ))
        }
    } else if trailing_comma {
        Some(apply_edit(
            raw,
            after + 1,
            after + 1,
            &format!(" {profile_json},"),
        ))
    } else {
        Some(apply_edit(
            raw,
            last.end,
            last.end,
            &format!(", {profile_json}"),
        ))
    }
}

fn update_or_insert_profile(
    raw: &str,
    array: &JsonNode,
    elements: &[JsonNode],
    desired: &Value,
) -> SettingsPatch {
    let Ok(profile_json) = serde_json::to_string(desired) else {
        return SettingsPatch::Unsupported;
    };
    if let Some(entry) = elements.iter().find(|node| {
        object_guid(raw, node).is_some_and(|guid| guid.eq_ignore_ascii_case(PROFILE_GUID))
    }) {
        let Some(entry_slice) = raw.get(entry.start..entry.end) else {
            return SettingsPatch::Unsupported;
        };
        let Some(mut entry_value) = parse_jsonc_value(entry_slice) else {
            return SettingsPatch::Unsupported;
        };
        let Some(object) = entry_value.as_object_mut() else {
            return SettingsPatch::Unsupported;
        };
        if !merge_profile_fields(object, desired) {
            return SettingsPatch::Unchanged;
        }
        let Ok(serialized) = serde_json::to_string(&entry_value) else {
            return SettingsPatch::Unsupported;
        };
        let candidate = apply_edit(raw, entry.start, entry.end, &serialized);
        return validated_patch(candidate, desired);
    }
    match insert_array_element(raw, array, elements, &profile_json) {
        Some(candidate) => validated_patch(candidate, desired),
        None => SettingsPatch::Unsupported,
    }
}

enum SettingsPatch {
    Updated(String),
    Unchanged,
    Unsupported,
}

fn patch_settings_text(raw: &str, exe: &Path, start_dir: &Path) -> Option<SettingsPatch> {
    parse_jsonc_value(raw)?;
    let root = JsoncParser::parse(raw)?;
    let JsonKind::Object(members) = &root.kind else {
        return Some(SettingsPatch::Unsupported);
    };
    let Some(profiles) = find_member(members, "profiles") else {
        return Some(SettingsPatch::Unsupported);
    };
    let desired = octopus_profile(exe, start_dir);
    let Ok(profile_json) = serde_json::to_string(&desired) else {
        return Some(SettingsPatch::Unsupported);
    };
    let patch = match &profiles.value.kind {
        JsonKind::Object(profile_members) => match find_member(profile_members, "list") {
            Some(list_member) => match &list_member.value.kind {
                JsonKind::Array(elements) => {
                    update_or_insert_profile(raw, &list_member.value, elements, &desired)
                }
                _ => {
                    let replacement = format!("[{profile_json}]");
                    let candidate = apply_edit(
                        raw,
                        list_member.value.start,
                        list_member.value.end,
                        &replacement,
                    );
                    validated_patch(candidate, &desired)
                }
            },
            None => match insert_object_member(
                raw,
                &profiles.value,
                profile_members,
                "list",
                &format!("[{profile_json}]"),
            ) {
                Some(candidate) => validated_patch(candidate, &desired),
                None => SettingsPatch::Unsupported,
            },
        },
        JsonKind::Array(elements) => {
            update_or_insert_profile(raw, &profiles.value, elements, &desired)
        }
        _ => SettingsPatch::Unsupported,
    };
    Some(patch)
}

fn configure_terminal_at(local: &Path, exe: &Path) -> io::Result<bool> {
    let start_dir = exe
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fragment_path = fragment_file(local);
    let fragment_json = pretty_json(&fragment_document(exe, start_dir))?;
    let mut changed = false;
    if fs::read_to_string(&fragment_path).ok().as_deref() != Some(fragment_json.as_str()) {
        write_atomic(&fragment_path, fragment_json.as_bytes())?;
        changed = true;
    }

    for settings_path in terminal_settings_candidates(local) {
        if !settings_path.exists() {
            continue;
        }
        let raw = fs::read_to_string(&settings_path)?;
        let patch = match patch_settings_text(&raw, exe, start_dir) {
            Some(patch) => patch,
            None => continue,
        };
        match patch {
            SettingsPatch::Updated(text) => {
                backup_settings(&settings_path, raw.as_bytes())?;
                write_atomic(&settings_path, text.as_bytes())?;
                changed = true;
            }
            SettingsPatch::Unchanged | SettingsPatch::Unsupported => {}
        }
        break;
    }
    Ok(changed)
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use core::ffi::c_void;
    use core::ptr;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Duration;

    type Hkey = *mut c_void;
    type Hwnd = *mut c_void;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            key: Hkey,
            subkey: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            sam: u32,
            security: *mut c_void,
            result: *mut Hkey,
            disposition: *mut u32,
        ) -> i32;
        fn RegQueryValueExW(
            key: Hkey,
            value_name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            data_size: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            key: Hkey,
            value_name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            data_size: u32,
        ) -> i32;
        fn RegCloseKey(key: Hkey) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn AddFontResourceW(path: *const u16) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(process_list: *mut u32, count: u32) -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendMessageTimeoutW(
            window: Hwnd,
            message: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
        fn GetConsoleWindow() -> Hwnd;
        fn ShowWindow(window: Hwnd, command: i32) -> i32;
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Hwnd;
    }

    const KEY_QUERY_VALUE: u32 = 0x0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const WM_FONTCHANGE: u32 = 0x001d;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    const HWND_BROADCAST: usize = 0xffff;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn wide_os(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn hkey_current_user() -> Hkey {
        (0x8000_0001u32 as i32) as isize as Hkey
    }

    pub fn local_app_data() -> Option<PathBuf> {
        env::var_os("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("USERPROFILE")
                    .filter(|value| !value.is_empty())
                    .map(|profile| PathBuf::from(profile).join("AppData").join("Local"))
            })
    }

    fn find_wt(local: &Path) -> Option<PathBuf> {
        if let Some(path) = env::var_os("PATH") {
            for directory in env::split_paths(&path) {
                let candidate = directory.join("wt.exe");
                if fs::metadata(&candidate).is_ok() {
                    return Some(candidate);
                }
            }
        }
        let candidate = local.join("Microsoft").join("WindowsApps").join("wt.exe");
        fs::metadata(&candidate).is_ok().then_some(candidate)
    }

    fn register_font(label: &str, destination: &Path) -> io::Result<bool> {
        let subkey = wide(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts");
        let mut key: Hkey = ptr::null_mut();
        let status = unsafe {
            RegCreateKeyExW(
                hkey_current_user(),
                subkey.as_ptr(),
                0,
                ptr::null_mut(),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                ptr::null_mut(),
                &mut key,
                ptr::null_mut(),
            )
        };
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status));
        }
        let value_name = wide(label);
        let desired = destination.as_os_str().to_string_lossy().into_owned();
        let mut matches = false;
        let mut kind = 0u32;
        let mut size = 0u32;
        let query = unsafe {
            RegQueryValueExW(
                key,
                value_name.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                ptr::null_mut(),
                &mut size,
            )
        };
        if query == 0 && kind == REG_SZ && size >= 2 {
            let mut data = vec![0u16; (size as usize).div_ceil(2) + 1];
            let mut read_size = size;
            let read = unsafe {
                RegQueryValueExW(
                    key,
                    value_name.as_ptr(),
                    ptr::null_mut(),
                    &mut kind,
                    data.as_mut_ptr() as *mut u8,
                    &mut read_size,
                )
            };
            if read == 0 {
                let units = (read_size as usize / 2).min(data.len());
                let text = String::from_utf16_lossy(&data[..units]);
                matches = text.trim_end_matches('\0').eq_ignore_ascii_case(&desired);
            }
        }
        let mut changed = false;
        if !matches {
            let data = wide(&desired);
            let status = unsafe {
                RegSetValueExW(
                    key,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr() as *const u8,
                    (data.len() * 2) as u32,
                )
            };
            if status != 0 {
                unsafe {
                    RegCloseKey(key);
                }
                return Err(io::Error::from_raw_os_error(status));
            }
            changed = true;
        }
        unsafe {
            RegCloseKey(key);
        }
        Ok(changed)
    }

    pub fn install_fonts(local: &Path) -> io::Result<bool> {
        let font_dir = local.join("Microsoft").join("Windows").join("Fonts");
        fs::create_dir_all(&font_dir)?;
        let mut changed = false;
        for font in &FONT_FILES {
            let destination = font_dir.join(font.filename);
            let same = fs::read(&destination)
                .map(|existing| existing == font.bytes)
                .unwrap_or(false);
            if !same {
                fs::write(&destination, font.bytes)?;
                changed = true;
            }
            if register_font(font.label, &destination)? {
                changed = true;
            }
        }
        if changed {
            for font in &FONT_FILES {
                let destination = font_dir.join(font.filename);
                let path = wide_os(destination.as_os_str());
                unsafe {
                    AddFontResourceW(path.as_ptr());
                }
            }
            let mut result = 0usize;
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST as Hwnd,
                    WM_FONTCHANGE,
                    0,
                    0,
                    SMTO_ABORTIFHUNG,
                    1000,
                    &mut result,
                );
            }
        }
        Ok(changed)
    }

    fn windows_terminal_running() -> bool {
        let class_name = wide("CASCADIA_HOSTING_WINDOW_CLASS");
        !unsafe { FindWindowW(class_name.as_ptr(), ptr::null()) }.is_null()
    }

    pub fn launch_in_terminal() -> bool {
        if env::var_os("WT_SESSION").is_some() {
            return false;
        }
        let Ok(exe) = env::current_exe() else {
            return false;
        };
        let Some(local) = local_app_data() else {
            return false;
        };
        let Some(wt) = find_wt(&local) else {
            return false;
        };
        let console = unsafe { GetConsoleWindow() };
        let hidden = if !console.is_null() {
            let mut processes = [0u32; 4];
            let count =
                unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) };
            if count == 1 {
                unsafe {
                    ShowWindow(console, SW_HIDE);
                }
                true
            } else {
                false
            }
        } else {
            false
        };
        let launched = (|| -> Option<()> {
            install_fonts(&local).ok()?;
            let changed = configure_terminal_at(&local, &exe).ok()?;
            if changed && windows_terminal_running() {
                thread::sleep(Duration::from_millis(600));
            }
            let mut command = Command::new(&wt);
            command.args([
                "-w",
                "-1",
                "--maximized",
                "new-tab",
                "--profile",
                PROFILE_NAME,
            ]);
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command.creation_flags(CREATE_NO_WINDOW);
            let status = command.status().ok()?;
            status.success().then_some(())
        })()
        .is_some();
        if !launched && hidden {
            unsafe {
                ShowWindow(console, SW_SHOW);
            }
        }
        launched
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let mut directory = env::temp_dir();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        directory.push(format!(
            "octopus-launcher-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn profile_commandline_quotes_exe_and_requests_octant() {
        let exe = Path::new(r"C:\Program Files\Octopus\OCTOPUS.exe");
        assert_eq!(
            profile_commandline(exe),
            r#""C:\Program Files\Octopus\OCTOPUS.exe" --glyphs octant"#
        );
        let profile = octopus_profile(exe, Path::new(r"C:\Program Files\Octopus"));
        assert_eq!(profile["guid"], PROFILE_GUID);
        assert_eq!(profile["name"], PROFILE_NAME);
        assert_eq!(profile["font"]["face"], FONT_FACE);
        assert_eq!(profile["font"]["size"], 8);
    }

    #[test]
    fn upsert_profile_preserves_other_profiles_and_is_idempotent() {
        let mut settings = json!({
            "profiles": {
                "defaults": {"font": {"face": "Consolas"}},
                "list": [
                    {"guid": "{other}", "name": "PowerShell", "commandline": "pwsh.exe"},
                    {"guid": PROFILE_GUID, "name": "OCTOPUS", "source": "fragment", "extra": 7}
                ]
            },
            "theme": "dark"
        });
        let exe = Path::new(r"E:\games\octopus\OCTOPUS.exe");
        let start = Path::new(r"E:\games\octopus");
        assert!(upsert_profile_in_settings(&mut settings, exe, start));
        let list = settings["profiles"]["list"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["name"], "PowerShell");
        assert_eq!(
            list[1]["commandline"],
            r#""E:\games\octopus\OCTOPUS.exe" --glyphs octant"#
        );
        assert_eq!(list[1]["font"]["face"], FONT_FACE);
        assert!(list[1].get("source").is_none());
        assert!(!upsert_profile_in_settings(&mut settings, exe, start));
        assert_eq!(settings["theme"], "dark");
        assert_eq!(settings["profiles"]["defaults"]["font"]["face"], "Consolas");
    }

    #[test]
    fn upsert_adds_profile_when_missing_and_supports_array_profiles() {
        let mut settings = json!({"profiles": [{"guid": "{a}", "name": "A"}]});
        assert!(upsert_profile_in_settings(
            &mut settings,
            Path::new(r"C:\opt\octopus.exe"),
            Path::new(r"C:\opt")
        ));
        let list = settings["profiles"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1]["name"], PROFILE_NAME);
    }

    #[test]
    fn configure_terminal_writes_fragment_settings_and_backup_idempotently() {
        let root = temp_dir("config");
        let local = root.join("local");
        let local_state = local
            .join("Packages")
            .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
            .join("LocalState");
        fs::create_dir_all(&local_state).unwrap();
        let settings_path = local_state.join("settings.json");
        let original = r#"{"profiles":{"defaults":{"font":{"face":"Consolas"}},"list":[{"guid":"{keep}","name":"PowerShell"}]}}"#;
        fs::write(&settings_path, original).unwrap();
        let exe = Path::new(r"E:\dist\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe).unwrap());
        let fragment = local
            .join("Microsoft")
            .join("Windows Terminal")
            .join("Fragments")
            .join("Octopus")
            .join("octopus.json");
        let document: Value =
            serde_json::from_str(&fs::read_to_string(&fragment).unwrap()).unwrap();
        assert_eq!(document["profiles"][0]["name"], PROFILE_NAME);
        assert_eq!(
            document["profiles"][0]["commandline"],
            r#""E:\dist\OCTOPUS.exe" --glyphs octant"#
        );
        let updated: Value =
            serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
        assert_eq!(updated["profiles"]["list"].as_array().unwrap().len(), 2);
        assert_eq!(updated["profiles"]["defaults"]["font"]["face"], "Consolas");
        let backup = local_state.join("settings.json.octopus-backup");
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
        assert!(
            !configure_terminal_at(&local, exe).unwrap(),
            "second run should be a no-op"
        );
        let _ = fs::remove_dir_all(&root);
    }

    fn setup_terminal(tag: &str, settings: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = temp_dir(tag);
        let local = root.join("local");
        let local_state = local
            .join("Packages")
            .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
            .join("LocalState");
        fs::create_dir_all(&local_state).unwrap();
        let settings_path = local_state.join("settings.json");
        fs::write(&settings_path, settings).unwrap();
        (root, local, settings_path)
    }

    fn versioned_backups(settings_path: &Path) -> Vec<PathBuf> {
        let parent = settings_path.parent().unwrap();
        let mut backups: Vec<PathBuf> = fs::read_dir(parent)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("settings.json.octopus-backup-"))
            })
            .collect();
        backups.sort();
        backups
    }

    fn assert_no_temp_files(directory: &Path) {
        for entry in fs::read_dir(directory).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(!name.ends_with(".tmp"), "leftover temp file: {name}");
        }
    }

    #[test]
    fn jsonc_settings_preserve_comments_trailing_commas_and_indentation() {
        let settings = r#"{
  // keep this comment
  "profiles": {
    "defaults": { "font": { "face": "Consolas" } },
    "list": [
      { "guid": "{keep}", "name": "PowerShell" }, // profile comment
    ],
  },
  /* block comment */
  "theme": "dark",
}
"#;
        let (root, local, settings_path) = setup_terminal("jsonc", settings);
        let exe = Path::new(r"E:\games\octopus\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe).unwrap());
        let updated = fs::read_to_string(&settings_path).unwrap();
        assert!(updated.contains("// keep this comment"));
        assert!(updated.contains("// profile comment"));
        assert!(updated.contains("/* block comment */"));
        assert!(updated.contains("\"theme\": \"dark\","));
        assert!(updated.contains("\"name\": \"PowerShell\""));
        assert!(updated.contains("\"face\": \"Consolas\""));
        let parsed = parse_jsonc_value(&updated).unwrap();
        let list = parsed["profiles"]["list"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        let profile = list
            .iter()
            .find(|item| item["guid"] == PROFILE_GUID)
            .expect("OCTOPUS profile added");
        assert_eq!(
            profile["commandline"],
            r#""E:\games\octopus\OCTOPUS.exe" --glyphs octant"#
        );
        assert_eq!(profile["font"]["face"], FONT_FACE);
        assert_eq!(profile["font"]["size"], FONT_SIZE);
        assert_no_temp_files(settings_path.parent().unwrap());
        assert!(
            !configure_terminal_at(&local, exe).unwrap(),
            "second run should be a no-op"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn existing_octopus_entry_updates_in_place_and_preserves_siblings() {
        let settings = r#"{
  // header comment stays
  "profiles": {
    "list": [
      { "guid": "{other}", "name": "PowerShell" },
      {
        "guid": "{4D08D6D2-7A63-4E8F-9E57-3C58C7A1B902}",
        "name": "OLD",
        "commandline": "old.exe",
        "font": { "face": "Consolas", "size": 12 },
        "source": "fragment",
        "extra": 7
      }, // octopus trailing comment
    ],
  },
}
"#;
        let (root, local, settings_path) = setup_terminal("update", settings);
        let exe = Path::new(r"E:\new\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe).unwrap());
        let updated = fs::read_to_string(&settings_path).unwrap();
        assert!(updated.contains("// header comment stays"));
        assert!(updated.contains("// octopus trailing comment"));
        let parsed = parse_jsonc_value(&updated).unwrap();
        let list = parsed["profiles"]["list"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["name"], "PowerShell");
        let profile = &list[1];
        assert_eq!(profile["name"], PROFILE_NAME);
        assert_eq!(
            profile["commandline"],
            r#""E:\new\OCTOPUS.exe" --glyphs octant"#
        );
        assert_eq!(profile["font"]["face"], FONT_FACE);
        assert_eq!(profile["font"]["size"], FONT_SIZE);
        assert_eq!(profile["extra"], 7);
        assert!(profile.get("source").is_none());
        let second = configure_terminal_at(&local, exe).unwrap();
        assert!(!second, "idempotent update should not rewrite");
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), updated);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn adds_list_when_profiles_object_has_no_list_and_handles_profiles_array() {
        let settings = r#"{
  "profiles": {
    // defaults comment
    "defaults": { "font": { "face": "Consolas" } },
  },
}
"#;
        let (root, local, settings_path) = setup_terminal("no-list", settings);
        let exe = Path::new(r"C:\opt\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe).unwrap());
        let updated = fs::read_to_string(&settings_path).unwrap();
        assert!(updated.contains("// defaults comment"));
        let parsed = parse_jsonc_value(&updated).unwrap();
        assert_eq!(parsed["profiles"]["defaults"]["font"]["face"], "Consolas");
        let list = parsed["profiles"]["list"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["guid"], PROFILE_GUID);
        let _ = fs::remove_dir_all(&root);

        let array_settings = r#"{
  // array form
  "profiles": [
    { "guid": "{a}", "name": "A" },
  ],
}
"#;
        let (root, local, settings_path) = setup_terminal("array", array_settings);
        assert!(configure_terminal_at(&local, exe).unwrap());
        let updated = fs::read_to_string(&settings_path).unwrap();
        assert!(updated.contains("// array form"));
        let parsed = parse_jsonc_value(&updated).unwrap();
        assert_eq!(parsed["profiles"].as_array().unwrap().len(), 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn invalid_or_unsupported_settings_fall_back_to_fragment_without_touching_file() {
        let broken = "{\n  // broken jsonc\n  \"profiles\": { \"list\": [\n}";
        let (root, local, settings_path) = setup_terminal("invalid", broken);
        let exe = Path::new(r"E:\dist\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe).unwrap());
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), broken);
        assert!(!backup_path(&settings_path).exists());
        assert!(versioned_backups(&settings_path).is_empty());
        let fragment: Value =
            serde_json::from_str(&fs::read_to_string(fragment_file(&local)).unwrap()).unwrap();
        assert_eq!(fragment["profiles"][0]["name"], PROFILE_NAME);
        let _ = fs::remove_dir_all(&root);

        let unsupported = r#"{"theme": "dark"}"#;
        let (root, local, settings_path) = setup_terminal("unsupported", unsupported);
        assert!(configure_terminal_at(&local, exe).unwrap());
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), unsupported);
        assert!(!backup_path(&settings_path).exists());
        let _ = fs::remove_dir_all(&root);
        let desired = octopus_profile(exe, Path::new(r"E:\dist"));
        assert!(!validate_patched_text("{ broken", &desired));
        assert!(!validate_patched_text(
            r#"{"profiles":{"list":[]}}"#,
            &desired
        ));
    }

    #[test]
    fn backups_are_versioned_and_restore_uses_latest_backup() {
        let original =
            r#"{"profiles":{"list":[{"guid":"{keep}","name":"PowerShell"}]},"theme":"one"}"#;
        let (root, local, settings_path) = setup_terminal("restore-latest", original);
        let exe_one = Path::new(r"E:\one\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe_one).unwrap());
        assert_eq!(
            fs::read_to_string(backup_path(&settings_path)).unwrap(),
            original
        );
        let backups_after_first = versioned_backups(&settings_path);
        assert_eq!(backups_after_first.len(), 1);
        assert_eq!(
            fs::read_to_string(&backups_after_first[0]).unwrap(),
            original
        );

        let after_first = fs::read_to_string(&settings_path).unwrap();
        assert!(after_first.contains("\"theme\":\"one\""));
        let second_state = after_first.replace("\"theme\":\"one\"", "\"theme\":\"two\"");
        fs::write(&settings_path, &second_state).unwrap();
        let exe_two = Path::new(r"E:\two\OCTOPUS.exe");
        assert!(configure_terminal_at(&local, exe_two).unwrap());
        let backups_after_second = versioned_backups(&settings_path);
        assert_eq!(backups_after_second.len(), 2);
        assert_eq!(
            fs::read_to_string(backup_path(&settings_path)).unwrap(),
            original,
            "original backup must never be overwritten"
        );
        assert!(backups_after_second
            .iter()
            .any(|path| fs::read_to_string(path).unwrap() == second_state));

        assert!(restore_terminal_at(&local).unwrap());
        assert_eq!(
            fs::read_to_string(&settings_path).unwrap(),
            second_state,
            "restore should use the most recent backup"
        );
        assert!(!fragment_file(&local).exists());
        assert!(backup_path(&settings_path).exists());
        assert!(!restore_terminal_at(&local).unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restore_falls_back_to_original_backup_and_cleans_fragment() {
        let original = r#"{"profiles":{"list":[]},"theme":"original"}"#;
        let (root, local, settings_path) =
            setup_terminal("restore-original", r#"{"theme":"changed"}"#);
        fs::write(backup_path(&settings_path), original).unwrap();
        let fragment = fragment_file(&local);
        fs::create_dir_all(fragment.parent().unwrap()).unwrap();
        fs::write(&fragment, r#"{"profiles":[]}"#).unwrap();
        assert!(restore_terminal_at(&local).unwrap());
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), original);
        assert!(!fragment.exists());
        assert!(!fragment.parent().unwrap().exists());
        assert!(backup_path(&settings_path).exists());
        assert!(!restore_terminal_at(&local).unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn atomic_write_replaces_existing_file_and_cleans_temporary_files() {
        let directory = temp_dir("atomic");
        let target = directory.join("settings.json");
        write_atomic(&target, b"first").unwrap();
        write_atomic(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        assert_no_temp_files(&directory);

        let occupied = directory.join("occupied");
        fs::create_dir(&occupied).unwrap();
        assert!(write_atomic(&occupied, b"data").is_err());
        assert_no_temp_files(&directory);
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn embedded_fonts_are_present() {
        assert!(FONT_FILES[0].bytes.len() > 1_000_000);
        assert_eq!(&FONT_FILES[0].bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
        assert!(FONT_FILES[1].bytes.len() > 1_000_000);
        assert_eq!(&FONT_FILES[1].bytes[..4], &[0x00, 0x01, 0x00, 0x00]);
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "reads the real user font registry; run explicitly to verify font setup"]
    fn windows_embedded_fonts_are_installed_idempotently() {
        let local = windows::local_app_data().expect("LOCALAPPDATA");
        let changed = windows::install_fonts(&local).expect("font install");
        println!("font setup changed: {changed}");
    }
}
