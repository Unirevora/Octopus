use crate::block::*;
use crate::math::*;
use crate::parallel::WorkerPool;
use crate::settings::{
    RenderQuality, RenderSettings, DEFAULT_VIEW_DISTANCE, MAX_VIEW_DISTANCE, MIN_VIEW_DISTANCE,
};
use crate::texture::{self, FaceInfo};
use crate::world::{RayHit, World, CELL_BITS, X_MASK, Y_STRIDE_SHIFT, Z_MASK, Z_STRIDE_SHIFT};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

pub const DEFAULT_RAY_MAX_DIST: f32 = DEFAULT_VIEW_DISTANCE;
#[allow(dead_code)]
pub const RAY_MAX_DIST: f32 = DEFAULT_RAY_MAX_DIST;
const DEFAULT_REFLECT_MAX_DIST: f32 = 82.0;
const REFLECT_DISTANCE_RATIO: f32 = DEFAULT_REFLECT_MAX_DIST / DEFAULT_RAY_MAX_DIST;
const CLOUD_Y: f32 = 86.0;
const DEFAULT_FOV_Y: f32 = 62.0 * std::f32::consts::PI / 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphMode {
    /// One pixel column per cell, two vertical pixels via `▀`.
    Half,
    /// Two-by-two sub-cell pixels using all sixteen quadrant block glyphs.
    Quad,
    /// Two-by-four square sub-cell pixels using Unicode block octants (crispest; needs a modern font).
    Octant,
    /// Two-by-four square dot pixels using widely supported Braille patterns.
    Braille,
}

impl GlyphMode {
    pub const fn pixel_width(self, cols: usize) -> usize {
        match self {
            Self::Half => cols,
            Self::Quad | Self::Octant | Self::Braille => cols * 2,
        }
    }

    pub const fn pixel_height(self, rows: usize) -> usize {
        match self {
            Self::Half | Self::Quad => rows * 2,
            Self::Octant | Self::Braille => rows * 4,
        }
    }

    pub const fn pixel_aspect(self) -> f32 {
        match self {
            Self::Half => 1.0,
            Self::Quad => 0.5,
            Self::Octant | Self::Braille => 1.0,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Half => "半块",
            Self::Quad => "象限",
            Self::Octant => "八分格",
            Self::Braille => "盲文点阵",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "octant" | "octants" | "2x4" | "block" => Some(Self::Octant),
            "braille" | "dot" | "dots" | "dotmatrix" => Some(Self::Braille),
            "quad" | "quadrant" | "2x2" => Some(Self::Quad),
            "half" | "halfblock" | "compat" => Some(Self::Half),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_y: f32,
}

impl Camera {
    pub fn new(pos: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            pos,
            yaw,
            pitch,
            fov_y: DEFAULT_FOV_Y,
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp).normalized()
    }

    pub fn basis(&self, width_px: usize, height_px: usize, pixel_aspect: f32) -> CameraBasis {
        let forward = self.forward();
        let right = forward.cross(Vec3::UP).normalized();
        let up = right.cross(forward).normalized();
        let tan_half_y = (self.fov_y * 0.5).tan();
        let aspect = width_px.max(1) as f32 / height_px.max(1) as f32 * pixel_aspect;
        let tan_half_x = tan_half_y * aspect;
        CameraBasis {
            origin: self.pos,
            forward,
            right,
            up,
            tan_half_x,
            tan_half_y,
            width: width_px,
            height: height_px,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraBasis {
    pub origin: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub tan_half_x: f32,
    pub tan_half_y: f32,
    pub width: usize,
    pub height: usize,
}

impl CameraBasis {
    #[allow(dead_code)]
    #[inline]
    pub fn ray(&self, px: usize, py: usize) -> Vec3 {
        self.sample_ray(px, py, (0.0, 0.0))
    }

    fn sample_ray(&self, px: usize, py: usize, offset: (f32, f32)) -> Vec3 {
        let sx =
            (2.0 * (px as f32 + 0.5 + offset.0) / self.width.max(1) as f32 - 1.0) * self.tan_half_x;
        let sy = (1.0 - 2.0 * (py as f32 + 0.5 + offset.1) / self.height.max(1) as f32)
            * self.tan_half_y;
        (self.forward + self.right * sx + self.up * sy).normalized()
    }

    #[inline]
    pub fn to_camera_space(self, point: Vec3) -> Vec3 {
        let rel = point - self.origin;
        Vec3::new(rel.dot(self.right), rel.dot(self.up), rel.dot(self.forward))
    }

    #[inline]
    fn camera_to_screen(&self, cam: Vec3) -> (f32, f32) {
        let nx = cam.x / (cam.z * self.tan_half_x);
        let ny = cam.y / (cam.z * self.tan_half_y);
        (
            (nx * 0.5 + 0.5) * self.width as f32,
            (0.5 - ny * 0.5) * self.height as f32,
        )
    }

    pub fn project(&self, point: Vec3) -> Option<(f32, f32, f32)> {
        let cam = self.to_camera_space(point);
        if cam.z <= 0.04 {
            return None;
        }
        let (x, y) = self.camera_to_screen(cam);
        Some((x, y, cam.z))
    }
}

mod color;
mod grids;
mod lighting;
mod overlay;
mod pipeline;
mod ray;
mod sky;

pub use color::to_linear;
use color::{encode_pixel, rgb_hex};
use grids::*;
use lighting::*;
pub use overlay::{
    draw_crosshair, draw_particles, draw_selection_outline, export_ppm, spawn_block_particles,
    update_particles, Particle,
};
pub use pipeline::{RenderProfile, Renderer};
use ray::*;
pub use sky::SkyState;

#[cfg(test)]
mod tests;
