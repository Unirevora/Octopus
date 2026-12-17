use crate::math::{smoothstep, Rng};

use super::{SEA_LEVEL, WORLD_X, WORLD_Y, WORLD_Z};

pub(super) const EROSION_STEP: usize = 4;
pub(super) const CLIMATE_STEP: usize = 8;

pub(super) fn sample_height_field(
    grid: &[f32],
    width: usize,
    height: usize,
    x: f32,
    z: f32,
) -> (f32, f32, f32) {
    let x = x.clamp(0.0, (width - 1) as f32);
    let z = z.clamp(0.0, (height - 1) as f32);
    let x0 = (x.floor() as usize).min(width - 2);
    let z0 = (z.floor() as usize).min(height - 2);
    let tx = (x - x0 as f32).clamp(0.0, 1.0);
    let tz = (z - z0 as f32).clamp(0.0, 1.0);
    let h00 = grid[z0 * width + x0];
    let h10 = grid[z0 * width + x0 + 1];
    let h01 = grid[(z0 + 1) * width + x0];
    let h11 = grid[(z0 + 1) * width + x0 + 1];
    let top = h00 + (h10 - h00) * tx;
    let bottom = h01 + (h11 - h01) * tx;
    let height_value = top + (bottom - top) * tz;
    let gx = (h10 - h00) * (1.0 - tz) + (h11 - h01) * tz;
    let gz = (h01 - h00) * (1.0 - tx) + (h11 - h10) * tx;
    (height_value, gx, gz)
}

pub(super) fn sample_field(grid: &[f32], width: usize, height: usize, x: f32, z: f32) -> f32 {
    let x = x.clamp(0.0, (width - 1) as f32);
    let z = z.clamp(0.0, (height - 1) as f32);
    let x0 = (x.floor() as usize).min(width - 2);
    let z0 = (z.floor() as usize).min(height - 2);
    let tx = (x - x0 as f32).clamp(0.0, 1.0);
    let tz = (z - z0 as f32).clamp(0.0, 1.0);
    let top = grid[z0 * width + x0] * (1.0 - tx) + grid[z0 * width + x0 + 1] * tx;
    let bottom = grid[(z0 + 1) * width + x0] * (1.0 - tx) + grid[(z0 + 1) * width + x0 + 1] * tx;
    top + (bottom - top) * tz
}

pub(super) fn deposit_bilinear(
    grid: &mut [f32],
    width: usize,
    height: usize,
    x: f32,
    z: f32,
    amount: f32,
) {
    let x0 = (x.floor() as usize).min(width - 2);
    let z0 = (z.floor() as usize).min(height - 2);
    let tx = (x - x0 as f32).clamp(0.0, 1.0);
    let tz = (z - z0 as f32).clamp(0.0, 1.0);
    let weights = [
        ((1.0 - tx) * (1.0 - tz), z0 * width + x0),
        (tx * (1.0 - tz), z0 * width + x0 + 1),
        ((1.0 - tx) * tz, (z0 + 1) * width + x0),
        (tx * tz, (z0 + 1) * width + x0 + 1),
    ];
    for (weight, index) in weights {
        grid[index] = (grid[index] + amount * weight).min(WORLD_Y as f32 - 4.0);
    }
}

pub(super) fn erode_brush(
    grid: &mut [f32],
    width: usize,
    height: usize,
    x: f32,
    z: f32,
    amount: f32,
    brush: &[(i32, i32, f32)],
) -> f32 {
    let cx = x.round() as i32;
    let cz = z.round() as i32;
    let floor = SEA_LEVEL as f32 + 1.2;
    let mut removed = 0.0f32;
    for &(dx, dz, weight) in brush {
        let nx = cx + dx;
        let nz = cz + dz;
        if nx < 0 || nz < 0 || nx >= width as i32 || nz >= height as i32 {
            continue;
        }
        let index = nz as usize * width + nx as usize;
        let take = (amount * weight).min((grid[index] - floor).max(0.0));
        grid[index] -= take;
        removed += take;
    }
    removed
}

// Coarse hydraulic erosion: droplets carve rills and deposit alluvium on a
// 4-block lattice, then a smooth delta field restores that detail at 1-block
// resolution without touching the underlying continental structure.
pub(super) fn erode_heights(heights: &mut [i32], seed: u64) {
    let width = WORLD_X / EROSION_STEP;
    let height = WORLD_Z / EROSION_STEP;
    let mut coarse = vec![0.0f32; width * height];
    for gz in 0..height {
        for gx in 0..width {
            let mut sum = 0.0f32;
            for dz in 0..EROSION_STEP {
                let row = (gz * EROSION_STEP + dz) * WORLD_X + gx * EROSION_STEP;
                for dx in 0..EROSION_STEP {
                    sum += heights[row + dx] as f32;
                }
            }
            coarse[gz * width + gx] = sum / (EROSION_STEP * EROSION_STEP) as f32;
        }
    }
    let original = coarse.clone();
    let mut brush = Vec::new();
    let mut total_weight = 0.0f32;
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            let distance = ((dx * dx + dz * dz) as f32).sqrt();
            if distance <= 2.25 {
                let weight = (1.0 - distance / 2.6).max(0.05);
                brush.push((dx, dz, weight));
                total_weight += weight;
            }
        }
    }
    for (_, _, weight) in &mut brush {
        *weight /= total_weight;
    }
    let mut rng = Rng::new(seed ^ 0xe4a7_10a1_5eed_1234);
    let sea = SEA_LEVEL as f32;
    for _ in 0..48_000 {
        let mut px = 2.0 + (rng.next_u64() % (width as u64 - 4)) as f32;
        let mut pz = 2.0 + (rng.next_u64() % (height as u64 - 4)) as f32;
        let start = pz as usize * width + px as usize;
        if coarse[start] <= sea + 1.2 {
            continue;
        }
        let mut dir_x = 0.0f32;
        let mut dir_z = 0.0f32;
        let mut speed = 1.0f32;
        let mut water = 1.0f32;
        let mut sediment = 0.0f32;
        for _ in 0..34 {
            let (current, gx, gz) = sample_height_field(&coarse, width, height, px, pz);
            if current <= sea + 0.8 {
                break;
            }
            dir_x = dir_x * 0.18 - gx * 0.82;
            dir_z = dir_z * 0.18 - gz * 0.82;
            let length = (dir_x * dir_x + dir_z * dir_z).sqrt();
            if length < 1e-4 {
                break;
            }
            dir_x /= length;
            dir_z /= length;
            let next_x = px + dir_x;
            let next_z = pz + dir_z;
            if next_x < 1.0
                || next_z < 1.0
                || next_x > width as f32 - 2.0
                || next_z > height as f32 - 2.0
            {
                break;
            }
            let (next_height, _, _) = sample_height_field(&coarse, width, height, next_x, next_z);
            let drop = next_height - current;
            let capacity = (-drop).max(0.015) * speed * water * 0.32;
            if sediment > capacity || drop > 0.0 {
                let amount = if drop > 0.0 {
                    sediment.min(drop * 0.55).min(0.35)
                } else {
                    (sediment - capacity) * 0.22
                };
                if amount > 0.0 {
                    deposit_bilinear(&mut coarse, width, height, px, pz, amount);
                    sediment -= amount;
                }
            } else {
                let amount = ((capacity - sediment) * 0.10).min(-drop * 0.32).min(0.30);
                if amount > 0.0 {
                    let removed = erode_brush(&mut coarse, width, height, px, pz, amount, &brush);
                    sediment += removed;
                }
            }
            speed = (speed * speed - drop * 0.75).max(0.04).sqrt();
            water *= 0.987;
            px = next_x;
            pz = next_z;
        }
    }
    let delta: Vec<f32> = coarse
        .iter()
        .zip(&original)
        .map(|(&eroded, &before)| (eroded - before).clamp(-7.0, 4.5))
        .collect();
    for z in 0..WORLD_Z {
        let cz = (z as f32 + 0.5) / EROSION_STEP as f32 - 0.5;
        for x in 0..WORLD_X {
            let index = z * WORLD_X + x;
            if heights[index] <= SEA_LEVEL + 1 {
                continue;
            }
            let cx = (x as f32 + 0.5) / EROSION_STEP as f32 - 0.5;
            let change = sample_field(&delta, width, height, cx, cz);
            let height = (heights[index] as f32 + change).round() as i32;
            heights[index] = height.clamp(SEA_LEVEL + 1, WORLD_Y as i32 - 28);
        }
    }
}

pub(super) fn build_rain_shadow(heights: &[i32]) -> Vec<f32> {
    let width = WORLD_X / CLIMATE_STEP;
    let height = WORLD_Z / CLIMATE_STEP;
    let mut average = vec![0.0f32; width * height];
    for gz in 0..height {
        for gx in 0..width {
            let mut sum = 0.0f32;
            for dz in 0..CLIMATE_STEP {
                let row = (gz * CLIMATE_STEP + dz) * WORLD_X + gx * CLIMATE_STEP;
                for dx in 0..CLIMATE_STEP {
                    sum += heights[row + dx] as f32;
                }
            }
            average[gz * width + gx] = sum / (CLIMATE_STEP * CLIMATE_STEP) as f32;
        }
    }
    let mut shadow = vec![0.0f32; width * height];
    for gz in 0..height {
        for gx in 0..width {
            let here = average[gz * width + gx];
            let upwind_near = average[gz * width + gx.saturating_sub(5)];
            let upwind_far = average[gz * width + gx.saturating_sub(10)];
            let barrier = upwind_near.max(upwind_far) - here;
            shadow[gz * width + gx] = smoothstep(3.0, 16.0, barrier);
        }
    }
    shadow
}

pub(super) fn rain_shadow_at(field: &[f32], x: usize, z: usize) -> f32 {
    if field.is_empty() {
        return 0.0;
    }
    let width = WORLD_X / CLIMATE_STEP;
    let height = WORLD_Z / CLIMATE_STEP;
    let cx = (x as f32 + 0.5) / CLIMATE_STEP as f32 - 0.5;
    let cz = (z as f32 + 0.5) / CLIMATE_STEP as f32 - 0.5;
    sample_field(field, width, height, cx, cz)
}
