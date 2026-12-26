//! Weather is evaluated at actual ground elevation. The 256×256 lee
//! field is persisted so a roof, reservoir or mine cannot alter rainfall.
use super::{SEA_LEVEL, WORLD_X, WORLD_Z};
use crate::math::{mix, smoothstep, Perlin, Rng};
const PITCH: usize = 8;
const COLS: usize = WORLD_X / PITCH;
const ROWS: usize = WORLD_Z / PITCH;
pub(super) const SHADOW_CELLS: usize = COLS * ROWS;

#[derive(Clone)]
pub(super) struct NoiseSet {
    storms: Perlin,
    wind: Perlin,
    dry_east: bool,
    cold_north: bool,
    rainline: f32,
}
#[derive(Clone, Copy)]
pub(super) struct Climate {
    pub(super) temp: f32,
    pub(super) humid: f32,
}

impl NoiseSet {
    pub(super) fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x55bc_930b);
        Self {
            storms: Perlin::new(rng.next_u64()),
            wind: Perlin::new(rng.next_u64()),
            dry_east: rng.next_u32() & 1 == 1,
            cold_north: rng.next_u32() & 1 == 1,
            rainline: 0.40 + 0.2 * rng.next_f32(),
        }
    }
    pub(super) fn rain_shadow(&self, heights: &[f32]) -> Vec<f32> {
        let mut result = vec![0.0; SHADOW_CELLS];
        for z in 0..ROWS {
            let mut cloud = 0.0f32;
            for dx in 0..COLS {
                let x = if self.dry_east { dx } else { COLS - 1 - dx };
                let mut crest = 0.0f32;
                for row in (z * PITCH..(z + 1) * PITCH).step_by(2) {
                    for col in (x * PITCH..(x + 1) * PITCH).step_by(2) {
                        crest = crest.max(heights[row * WORLD_X + col]);
                    }
                }
                if crest < SEA_LEVEL as f32 {
                    cloud = 0.0;
                }
                cloud = crest.max(cloud - 2.5);
                result[z * COLS + x] = smoothstep(3.0, 33.0, cloud - crest);
            }
        }
        result
    }
    pub(super) fn climate(&self, x: usize, z: usize, y: i32, shade: &[f32]) -> Climate {
        let xx = x as f32;
        let zz = z as f32;
        let lat = if self.cold_north {
            zz / WORLD_Z as f32
        } else {
            1.0 - zz / WORLD_Z as f32
        };
        let west = if self.dry_east {
            1.0 - xx / WORLD_X as f32
        } else {
            xx / WORLD_X as f32
        };
        let warmth = self.wind.noise2(xx * 0.0018 + 3.5, zz * 0.0018 - 6.9);
        let temp = 1.40 * (lat - 0.43) + warmth * 0.29 - (y - SEA_LEVEL).max(0) as f32 * 0.0115;
        let field = self
            .storms
            .fbm2(xx * 0.00276 + 5.6, zz * 0.00276 - 8.3, 2, 1.96, 0.53);
        let shadow = if shade.is_empty() {
            0.0
        } else {
            let u = (xx / 8.0 - 0.4375).clamp(0.0, (COLS - 1) as f32);
            let v = (zz / 8.0 - 0.4375).clamp(0.0, (ROWS - 1) as f32);
            let i = (u as usize).min(COLS - 2);
            let j = (v as usize).min(ROWS - 2);
            let row = |k: usize| mix(shade[k], shade[k + 1], u - i as f32);
            mix(row(j * COLS + i), row((j + 1) * COLS + i), v - j as f32)
        };
        let humid = 0.09
            + field * 0.70
            + (west - self.rainline) * (0.25 + smoothstep(0.0, 0.37, temp) * 0.92)
            - 0.24 * shadow;
        Climate { temp, humid }
    }
}
