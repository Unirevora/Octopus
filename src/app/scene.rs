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
    pub(super) pixels: Vec<[u8; 3]>,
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
}
