//! Pick a safe, open clearing, then look for a horizon visible across
//! several sightlines. The central ray alone cannot tell a valley from a wall.
use super::*;
use crate::math::TAU;

#[derive(Clone, Copy)]
struct Opening {
    x: i32,
    y: i32,
    z: i32,
    score: f32,
}

impl World {
    pub(super) fn footing(&self, x: i32, z: i32) -> Option<i32> {
        let y = self.column_top_y(x, z);
        let plant = self.get(x, y, z);
        let y = if is_environment_plant(plant) {
            y - 1
        } else {
            y
        };
        if !(SEA_LEVEL + 2..=65).contains(&y)
            || !matches!(
                self.get(x, y, z),
                GRASS | PODZOL | SNOW | DIRT | MOSS_BLOCK | SAND | RED_SAND | STONE
            )
        {
            return None;
        }
        if matches!(self.get(x, y + 1, z), WATER | CACTUS) {
            return None;
        }
        Some(y)
    }

    fn clearing(&self, x: i32, z: i32) -> Option<Opening> {
        let y = self.footing(x, z)?;
        if self.get(x, y + 1, z) != AIR || self.get(x, y + 2, z) != AIR {
            return None;
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                if (self.footing(x + dx, z + dz)? - y).abs() > 1 {
                    return None;
                }
            }
        }
        let mut score = match self.get(x, y, z) {
            GRASS => 4.5,
            PODZOL | MOSS_BLOCK => 2.0,
            _ => 0.0,
        };
        for (dx, dz) in [
            (4, 0),
            (0, 4),
            (-4, 0),
            (0, -4),
            (3, 3),
            (-3, -3),
            (3, -3),
            (-3, 3),
        ] {
            if self
                .footing(x + dx, z + dz)
                .is_some_and(|h| (h - y).abs() <= 2)
            {
                score += 0.48;
            }
        }
        let central = (x - WORLD_X as i32 / 2).abs() + (z - WORLD_Z as i32 / 2).abs();
        score -= central as f32 / 1050.0;
        // Prioritise actual mapped riverbanks for the more costly sightline pass.
        let near_water = [-30, -16, 0, 16, 30].iter().any(|&dx| {
            [-30, -16, 0, 16, 30].iter().any(|&dz| {
                self.rivers[(z + dz) as usize * WORLD_X + (x + dx) as usize] > RIVER_BIOME_THRESHOLD
            })
        });
        if near_water {
            score += 3.0;
        }
        Some(Opening {
            x,
            y: y + 1,
            z,
            score,
        })
    }

    fn vista(&self, o: Opening, yaw: f32) -> f32 {
        let mut score = o.score;
        let mut shores = 0;
        let mut green = 0;
        let mut peaks = 0;
        for side in -3i32..=3 {
            let (dx, dz) = (yaw + side as f32 * 0.205).sin_cos();
            let mut horizon = -2.0f32;
            let mut visible_water = false;
            let mut wooded = false;
            let mut ridge = false;
            for distance in [3, 6, 10, 14, 19, 25, 32, 41, 52, 66, 82] {
                let x = o.x + (dx * distance as f32).round() as i32;
                let z = o.z - (dz * distance as f32).round() as i32;
                let mut y = self.column_top_y(x, z);
                let mut top = self.get(x, y, z);
                if is_environment_plant(top) {
                    y -= 1;
                    top = self.get(x, y, z);
                }
                while y + 1 < WORLD_Y as i32 && self.get(x, y + 1, z) == WATER {
                    y += 1;
                    top = WATER;
                }
                let angle = (y as f32 - o.y as f32 - 0.62) / distance as f32;
                if distance <= 14 && angle > 0.05 {
                    if side.abs() <= 1 {
                        return -100.0;
                    }
                    score -= 1.5;
                }
                if angle < horizon - 0.007 {
                    continue;
                }
                horizon = horizon.max(angle);
                if top == WATER && distance <= 41 && angle < -0.032 && angle > -0.36 {
                    visible_water = true;
                } else if matches!(
                    top,
                    LEAVES
                        | BIRCH_LEAVES
                        | PINE_LEAVES
                        | ACACIA_LEAVES
                        | DARK_OAK_LEAVES
                        | JUNGLE_LEAVES
                ) && distance > 14
                {
                    wooded = true;
                } else if distance >= 41 && angle > 0.065 {
                    ridge = true;
                }
            }
            shores += i32::from(visible_water);
            green += i32::from(wooded);
            peaks += i32::from(ridge);
            if visible_water && side.abs() <= 1 {
                score += 1.2;
            }
            if horizon > 0.44 {
                score -= 2.8;
            }
            if side.abs() <= 1 && horizon > 0.30 {
                score -= 4.2;
            }
            if (0.03..0.29).contains(&horizon) {
                score += 0.80;
            }
        }
        score
            + green.min(4) as f32 * 1.1
            + peaks.min(3) as f32 * 0.92
            + match shores {
                0 => -5.0,
                1 => 1.0,
                2..=5 => 5.0,
                _ => 2.5,
            }
    }

    pub fn find_spawn(&self) -> SpawnPoint {
        let mut openings = Vec::new();
        for z in (160..WORLD_Z as i32 - 160).step_by(23) {
            for x in (160..WORLD_X as i32 - 160).step_by(23) {
                if let Some(o) = self.clearing(x, z) {
                    openings.push(o);
                }
            }
        }
        openings.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut best = None;
        for o in openings.iter().take(36) {
            for direction in 0..16 {
                let yaw = TAU * direction as f32 / 16.0;
                let score = self.vista(*o, yaw);
                if best.as_ref().is_none_or(|(s, _)| score > *s) {
                    best = Some((
                        score,
                        SpawnPoint {
                            pos: Vec3::new(o.x as f32 + 0.5, o.y as f32, o.z as f32 + 0.5),
                            yaw,
                        },
                    ));
                }
            }
        }
        if let Some((_, spawn)) = best {
            return spawn;
        }
        // Creative edits can make an old save uninhabitable on the mainland.
        for z in (2..WORLD_Z as i32 - 2).step_by(5) {
            for x in (2..WORLD_X as i32 - 2).step_by(5) {
                let y = self.column_top_y(x, z);
                if y > SEA_LEVEL
                    && y + 2 < WORLD_Y as i32
                    && is_solid(self.get(x, y, z))
                    && self.get(x, y + 1, z) == AIR
                    && self.get(x, y + 2, z) == AIR
                {
                    return SpawnPoint {
                        pos: Vec3::new(x as f32 + 0.5, (y + 1) as f32, z as f32 + 0.5),
                        yaw: 0.0,
                    };
                }
            }
        }
        SpawnPoint {
            pos: Vec3::new(
                WORLD_X as f32 * 0.5,
                SEA_SURFACE + 2.0,
                WORLD_Z as f32 * 0.5,
            ),
            yaw: 0.0,
        }
    }
}
