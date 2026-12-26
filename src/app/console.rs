//! Command editing, history and application of parsed actions.
use super::*;

impl App {
    pub(super) fn command_matches_for(&self, input: &str, selected: Option<usize>) -> Vec<usize> {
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

    pub(super) fn handle_command_key(&mut self, key: KeyEvent, mode: Mode) {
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
                self.execute_command(input, cursor_chars, hover, selected);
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
        if self.mode == Mode::Inventory && self.inventory.searching() {
            self.inventory.append_query(text);
            return;
        }
        if let Mode::Command {
            input,
            cursor_chars,
            feedback,
            hover,
            selected,
        } = &mut self.mode
        {
            let clean = sanitize_single_line(text);
            if !clean.is_empty() {
                insert_text_at(input, cursor_chars, &clean);
                *feedback = None;
                *hover = None;
                *selected = None;
            }
        }
    }

    pub(super) fn execute_command(
        &mut self,
        input: String,
        cursor_chars: usize,
        hover: Option<usize>,
        selected: Option<usize>,
    ) {
        let result = if matches!(input.trim(), "" | "/" | "／") {
            Err("请输入指令，例如 /help".to_string())
        } else {
            self.push_command_history(&input);
            commands::parse_command(&input).and_then(|action| self.apply_command(action))
        };
        match result {
            Ok(CommandEffect::Close(message, tone)) => {
                self.enter_playing();
                audio::play(Sound::CommandSuccess);
                self.toast(message, tone);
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

    pub(super) fn apply_command(&mut self, action: CommandAction) -> Result<CommandEffect, String> {
        let ok = ToastTone::Success;
        match action {
            CommandAction::Help => {
                self.open_help(HelpFrom::Playing);
                Ok(CommandEffect::ModeChanged)
            }
            CommandAction::TimeSet(hour) => {
                self.hour = hour.rem_euclid(24.0);
                Ok(CommandEffect::Close(
                    format!("时间已设为 {}", format_hour(self.hour)),
                    ok,
                ))
            }
            CommandAction::TimeAdd(delta) => {
                self.hour = (self.hour + delta).rem_euclid(24.0);
                Ok(CommandEffect::Close(
                    format!("时间已调整为 {}", format_hour(self.hour)),
                    ok,
                ))
            }
            CommandAction::TimeFreeze(frozen) => {
                self.time_frozen = frozen;
                let message = if frozen {
                    "昼夜流转已冻结"
                } else {
                    "昼夜流转已恢复"
                };
                Ok(CommandEffect::Close(message.to_string(), ok))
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
                Ok(CommandEffect::Close(
                    format!("已传送至 ({x:.1}, {y:.1}, {z:.1})"),
                    ok,
                ))
            }
            CommandAction::TeleportSpawn => {
                self.player.pos = self.home.pos;
                self.player.vel = Vec3::ZERO;
                self.player.yaw = self.home.yaw;
                self.player.pitch = -0.075;
                self.player.flying = false;
                self.player.on_ground = false;
                self.player.step_visual = 0.0;
                Ok(CommandEffect::Close("已返回出生点".to_string(), ok))
            }
            CommandAction::SetFlying(target) => {
                let flying = target.unwrap_or(!self.player.flying);
                self.set_flying_state(flying, false);
                let message = if flying {
                    "飞行已开启"
                } else {
                    "飞行已关闭"
                };
                Ok(CommandEffect::Close(message.to_string(), ok))
            }
            CommandAction::GiveBlock(block) => {
                if !self.equip_block(block) {
                    return Err("该方块无法加入快捷栏".to_string());
                }
                let info = def(block);
                Ok(CommandEffect::Close(
                    format!("已选择 {}  {}", info.name_zh, info.name_en),
                    ok,
                ))
            }
            CommandAction::SetBlock { x, y, z, block } => {
                let changed = command_blocks(
                    &mut self.world,
                    self.player.pos,
                    (x, y, z),
                    (x, y, z),
                    block,
                )?;
                if changed > 0 && block != crate::block::AIR {
                    self.placed = self.placed.saturating_add(changed);
                    spawn_block_particles(&mut self.particles, x, y, z, block, 8, &mut self.rng);
                }
                let message = if block == crate::block::AIR {
                    format!("已清除 ({x}, {y}, {z}) 的方块")
                } else {
                    format!("已在 ({x}, {y}, {z}) 放置 {}", def(block).name_zh)
                };
                Ok(CommandEffect::Close(message, ok))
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
                let changed = command_blocks(
                    &mut self.world,
                    self.player.pos,
                    (x1, y1, z1),
                    (x2, y2, z2),
                    block,
                )?;
                if block != crate::block::AIR {
                    self.placed = self.placed.saturating_add(changed);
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
                Ok(CommandEffect::Close(message, ok))
            }
            CommandAction::ShowSeed => Ok(CommandEffect::Close(
                format!("世界种子：{}", self.seed),
                ToastTone::Info,
            )),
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
                Ok(CommandEffect::Close(
                    format!("视距已设为 {:.0} 格", self.settings.view_distance),
                    ok,
                ))
            }
            CommandAction::SetRenderQuality(quality) => {
                self.set_render_quality(quality);
                Ok(CommandEffect::Close(
                    format!("渲染精度：{}", quality.label_zh()),
                    ok,
                ))
            }
            CommandAction::SetSound(target) => {
                let enabled = target.unwrap_or(!self.sound_on);
                self.set_sound_setting(enabled, false);
                Ok(CommandEffect::Close(
                    if enabled {
                        "声音已开启".to_string()
                    } else {
                        "声音已关闭".to_string()
                    },
                    ok,
                ))
            }
            CommandAction::SetVolume(volume) => {
                self.set_volume_level(volume);
                Ok(CommandEffect::Close(
                    format!("音量已设为 {}%", self.settings.volume),
                    ok,
                ))
            }
            CommandAction::SetTexturePack(value) => {
                self.set_texture_pack_setting(value.clone());
                Ok(CommandEffect::Close(
                    format!(
                        "材质包：{}  ·  下次启动生效",
                        self.texture_pack_label(&value)
                    ),
                    ok,
                ))
            }
            CommandAction::SaveNow => {
                if self.no_save {
                    return Err("当前为不存档模式，无法保存".to_string());
                }
                if self.request_save_async(true) {
                    Ok(CommandEffect::Close(
                        "正在保存世界…".to_string(),
                        ToastTone::Info,
                    ))
                } else {
                    Err("保存失败，请检查存档目录".to_string())
                }
            }
            CommandAction::WorldInfo => {
                let biome = self.world.biome_at(self.player.pos.x, self.player.pos.z).zh;
                Ok(CommandEffect::Close(
                    format!(
                        "{}×{}×{}  ·  种子 {}  ·  {}",
                        WORLD_X, WORLD_Y, WORLD_Z, self.seed, biome
                    ),
                    ToastTone::Info,
                ))
            }
            CommandAction::ResetSettings => {
                self.reset_settings();
                Ok(CommandEffect::Close("已恢复默认设置".to_string(), ok))
            }
        }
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
