use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SceneCacheKey {
    width_px: usize,
    height_px: usize,
    pixel_aspect: u32,
    camera_pos: [u32; 3],
    yaw: u32,
    pitch: u32,
    hour: u32,
    world: (u64, usize, u64),
    view_distance: u32,
    quality: RenderQuality,
}

pub(super) struct SceneCache {
    pub(super) key: SceneCacheKey,
    pub(super) rendered_at: f32,
    pub(super) cells: Vec<crate::ui::Cell>,
}

impl App {
    pub fn modal_cache_hits(&self) -> u64 {
        self.modal_cache_hits
    }

    pub fn preferred_frame_duration(&self, requested: Duration) -> Duration {
        if Self::is_modal_scene_mode(&self.mode) {
            requested.max(Duration::from_millis(MODAL_FRAME_INTERVAL_MS))
        } else {
            requested
        }
    }

    pub(super) fn is_modal_scene_mode(mode: &Mode) -> bool {
        !matches!(
            mode,
            Mode::Playing
                | Mode::Title
                | Mode::Help {
                    from: HelpFrom::Title
                }
                | Mode::Settings {
                    from: SettingsFrom::Title
                }
        )
    }

    pub(super) fn scene_cache_key(
        &self,
        width_px: usize,
        height_px: usize,
        pixel_aspect: f32,
    ) -> SceneCacheKey {
        let (camera, hour) = self.scene_for_mode();
        let render_settings = self.renderer.render_settings();
        SceneCacheKey {
            width_px,
            height_px,
            pixel_aspect: pixel_aspect.to_bits(),
            camera_pos: [
                camera.pos.x.to_bits(),
                camera.pos.y.to_bits(),
                camera.pos.z.to_bits(),
            ],
            yaw: camera.yaw.to_bits(),
            pitch: camera.pitch.to_bits(),
            hour: hour.to_bits(),
            world: self.world.render_key(),
            view_distance: render_settings.view_distance.to_bits(),
            quality: render_settings.quality,
        }
    }

    pub fn benchmark_turn(&mut self) {
        self.player.yaw += 0.025;
        self.anim_time += 1.0 / 60.0;
        self.target_fresh = false;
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
                    let model = (hit.block >= crate::block::SHAPE_START).then(|| {
                        crate::geometry::visual_boxes(&self.world, hit.x, hit.y, hit.z, hit.block)
                    });
                    draw_selection_outline(
                        &mut self.renderer.pixels,
                        px_w,
                        px_h,
                        &basis,
                        &hit,
                        self.anim_time,
                        model.as_ref(),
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

    pub fn render_world_pixels(&mut self, cols: usize, rows: usize) -> &[[u8; 3]] {
        if cols == 0 || rows == 0 {
            return &[];
        }
        self.render_scene_frame(
            self.glyphs.pixel_width(cols),
            self.glyphs.pixel_height(rows),
            self.glyphs.pixel_aspect(),
        );
        &self.renderer.pixels
    }

    /// Square-pixel high-resolution frame for PPM previews (2× horizontal and 2× vertical sampling).
    pub fn render_export_pixels(&mut self, cols: usize, rows: usize) -> &[[u8; 3]] {
        if cols == 0 || rows == 0 {
            return &[];
        }
        self.render_scene_frame(cols * 2, rows * 4, 1.0);
        &self.renderer.pixels
    }

    pub fn render_to_canvas(&mut self, cols: usize, rows: usize) -> &mut Canvas {
        if cols > 0 && rows > 0 && (cols, rows) != (self.viewport_cols, self.viewport_rows) {
            self.viewport_cols = cols;
            self.viewport_rows = rows;
            if self.mode == Mode::Inventory {
                self.inventory.resize(rows);
            }
        }
        let mut canvas = self
            .canvas
            .take()
            .filter(|canvas| canvas.width == cols && canvas.height == rows)
            .unwrap_or_else(|| Canvas::new(cols, rows));
        if cols < MIN_COLS || rows < MIN_ROWS {
            if cols > 0 && rows > 0 {
                crate::screens::draw_too_small(&mut canvas, cols, rows);
            }
            self.frame_profile = FrameProfile::default();
            return self.canvas.insert(canvas);
        }

        let canvas_started = Instant::now();
        let px_w = self.glyphs.pixel_width(cols);
        let px_h = self.glyphs.pixel_height(rows);
        let pixel_aspect = self.glyphs.pixel_aspect();
        let key = Self::is_modal_scene_mode(&self.mode)
            .then(|| self.scene_cache_key(px_w, px_h, pixel_aspect));
        let cached = self.scene_cache.as_ref().filter(|cache| {
            Some(cache.key) == key
                && (0.0..MODAL_SCENE_REFRESH_SECS).contains(&(self.anim_time - cache.rendered_at))
        });
        let reused_scene = cached.is_some();
        let pixels_done;
        if let Some(cache) = cached {
            // Cache the resolved background, before the interactive overlays.
            // Reuse includes expensive glyph clustering and error diffusion.
            canvas.cells.copy_from_slice(&cache.cells);
            self.modal_cache_hits += 1;
            pixels_done = Instant::now();
        } else {
            self.render_scene_frame(px_w, px_h, pixel_aspect);
            pixels_done = Instant::now();
            let pixels = &self.renderer.pixels;
            match self.glyphs {
                GlyphMode::Half => pixels_to_canvas_parallel(
                    &mut canvas,
                    pixels,
                    cols,
                    rows * 2,
                    self.renderer.pool(),
                ),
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

            if let Some(key) = key {
                let mut cells = self
                    .scene_cache
                    .take()
                    .map_or_else(Vec::new, |old| old.cells);
                cells.clone_from(&canvas.cells);
                self.scene_cache = Some(SceneCache {
                    key,
                    rendered_at: self.anim_time,
                    cells,
                });
            }
        }
        let glyphs_done = Instant::now();
        self.draw_overlays(&mut canvas);
        let finished = Instant::now();
        self.frame_profile = FrameProfile {
            render: if reused_scene {
                RenderProfile::default()
            } else {
                self.renderer.profile
            },
            world_pixels_ms: (pixels_done - canvas_started).as_secs_f64() * 1000.0,
            glyphs_ms: (glyphs_done - pixels_done).as_secs_f64() * 1000.0,
            ui_ms: (finished - glyphs_done).as_secs_f64() * 1000.0,
            canvas_ms: (finished - canvas_started).as_secs_f64() * 1000.0,
        };
        self.canvas.insert(canvas)
    }

    fn draw_overlays(&self, canvas: &mut Canvas) {
        let in_playing = self.mode == Mode::Playing;
        match &self.mode {
            Mode::Title => {
                let model = TitleModel {
                    selection: self.title_selection,
                    can_continue: self.can_continue,
                    note: &self.title_note,
                    time: self.anim_time,
                };
                draw_title(canvas, &model);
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
                    hotbar: self.hotbar,
                    slot: self.slot,
                    toast: toast_model,
                };
                draw_hud(canvas, &model);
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
                draw_pause(canvas, &model);
            }
            Mode::ConfirmNew { selection, .. } => {
                let backup_name = next_backup_path(&self.save_path)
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
                draw_confirm_new(canvas, &model);
            }
            Mode::Help { from } => {
                draw_help(canvas, help_return_label(*from));
            }
            Mode::Inventory => self.draw_inventory(canvas),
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
                overlays::draw_command(canvas, &model);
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
                overlays::draw_settings(canvas, &model);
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
                screens::draw_toast_overlay(canvas, &model);
            }
        }
    }
}
