//! A spine of linked uplands supports the main landmass. Spurs can run
//! out into the sea. Each upland has its own aspect and foothill radius.
use crate::math::{mix, smoothstep, Perlin, Rng};
use crate::world::{SEA_LEVEL, WORLD_X, WORLD_Z};

struct Hill {
    x: f32,
    z: f32,
    along: f32,
    across: f32,
    skew: f32,
    peak: f32,
}

pub(super) struct Divide {
    hills: Vec<Hill>,
    bend: Perlin,
    coast: Perlin,
    crags: Perlin,
    slope: Perlin,
    pub(super) swapped: bool,
}

impl Divide {
    pub(super) fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x97a9_c2b3);
        let swapped = rng.next_u32() & 1 != 0;
        let mut roll = || rng.next_f32();
        let mut hills = Vec::new();
        let lean = roll() * 0.88 - 0.44;
        let mut z = -630.0 + roll() * 80.0;
        while z < 790.0 {
            let x = z * lean + (roll() - 0.5) * 220.0;
            hills.push(Hill {
                x,
                z,
                along: 235.0 + roll() * 95.0,
                across: 385.0 + roll() * 326.0,
                skew: (roll() - 0.5) * 0.64,
                peak: 32.0 + roll() * 45.0,
            });
            // Forks of the range form secondary promontories.
            if roll() < 0.76 {
                let sign = if roll() < 0.5 { -1.0 } else { 1.0 };
                hills.push(Hill {
                    x: x + sign * (290.0 + roll() * 280.0),
                    z: z + roll() * 146.0 - 73.0,
                    along: 145.0 + roll() * 132.0,
                    across: 205.0 + roll() * 158.0,
                    skew: sign * (roll() - 0.5),
                    peak: 9.0 + roll() * 32.0,
                });
            }
            z += 165.0 + roll() * 115.0;
        }
        Self {
            hills,
            bend: Perlin::new(seed ^ 0xe364_0cfa),
            coast: Perlin::new(seed ^ 0x74d6_2ac1),
            crags: Perlin::new(seed ^ 0xfce7_73be),
            slope: Perlin::new(seed ^ 0x5b62_dd84),
            swapped,
        }
    }

    pub(super) fn elevation(&self, x: usize, z: usize) -> f32 {
        let x = x as f32 - WORLD_X as f32 * 0.5;
        let z = z as f32 - WORLD_Z as f32 * 0.5;
        let (a, b) = if self.swapped { (z, x) } else { (x, z) };
        let u = a + self.bend.noise2(a * 0.0023 + 31.7, b * 0.0023 - 16.9) * 188.0;
        let v = b + self.bend.noise2(a * 0.0021 - 8.8, b * 0.0021 + 22.3) * 157.0;
        let mut coast = -2.0f32;
        let mut mass = 0.0;
        for hill in &self.hills {
            let north = v - hill.z;
            let east = u - hill.x;
            let dx = (east + hill.skew * north) / hill.across;
            let dz = (north - 0.28 * hill.skew * east) / hill.along;
            let distance = dx * dx + dz * dz;
            let margin = 1.0 - distance;
            // Smooth union. Valleys between adjoining peaks remain gentle.
            let overlap = (0.40 - (coast - margin).abs()).max(0.0);
            coast = coast.max(margin) + overlap * overlap * 0.625;
            mass += hill.peak * (1.0 - dx * dx * 5.5 - dz * dz * 1.2).max(0.0).powi(2);
        }
        let sea = SEA_LEVEL as f32;
        let headland = self
            .coast
            .fbm2(a * 0.0045 - 12.7, b * 0.0045 + 3.4, 4, 2.1, 0.58);
        // Deep bays eat into the low terrain, never the summit.
        let marine = self.coast.noise2(u * 0.0024 + 23.0, v * 0.0024 - 47.0);
        let drowned = smoothstep(0.02, 0.46, marine) * smoothstep(130.0, 500.0, a.abs());
        let shelf = coast + 1.46 * headland - 1.04 * drowned;
        let beach = sea + 10.0 * shelf.clamp(-1.0, 1.0);
        let folds = self.slope.noise2(u * 0.009 - 42.5, v * 0.008 - 13.2);
        let mut relief = beach + folds * (2.7 + smoothstep(0.1, 0.78, shelf) * 7.4);
        if mass > 0.0 {
            let rock = self.crags.ridged2(
                (u + v * 0.44) * 0.007,
                (v - u * 0.22) * 0.011,
                3,
                2.13,
                0.44,
            );
            let lift = mass * (0.35 + 0.82 * rock);
            relief += lift / (1.0 + lift * 0.005);
        }
        let deep = 7.5 + folds * 3.5 + 2.0 * headland;
        let edge = 1024.0 - a.abs().max(b.abs());
        let offshore =
            smoothstep(-1.4, -0.15, shelf) * smoothstep(8.0, 174.0 + 143.0 * headland, edge);
        let terrain = mix(deep, relief, offshore);
        if terrain < 78.0 {
            terrain
        } else {
            78.0 + 22.0 * (terrain - 78.0) / (terrain - 56.0)
        }
    }
}
