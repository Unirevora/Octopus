//! Trace curved routes from the divide to the open sea, then carve the
//! whole drainage basin in one pass. A lake has its own basin and shore,
//! independent of the river width. Tributaries merge by sharing pixels.
use super::AREA;
use crate::math::{mix, smoothstep, Perlin, Rng, TAU};
use crate::world::{SEA_LEVEL, WORLD_X, WORLD_Z};

const MID: f32 = WORLD_X as f32 * 0.5;
const SEA: u8 = SEA_LEVEL as u8;

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    z: f32,
}

impl Point {
    fn index(self) -> usize {
        self.z.round() as usize * WORLD_X + self.x.round() as usize
    }
    fn interpolate(self, other: Self, t: f32) -> Self {
        Self {
            x: mix(self.x, other.x, t),
            z: mix(self.z, other.z, t),
        }
    }
    fn translate(self, dx: f32, dz: f32) -> Self {
        Self {
            x: (self.x + dx).clamp(12.0, 2.0 * MID - 13.0),
            z: (self.z + dz).clamp(12.0, 2.0 * MID - 13.0),
        }
    }
}

struct Basin {
    water: Vec<u8>,
    depth: Vec<u8>,
    // Only floodplain cells are visited during grading.
    active: Vec<usize>,
}

fn adjacent(i: usize) -> [usize; 4] {
    [i - 1, i + 1, i - WORLD_X, i + WORLD_X]
}

impl Basin {
    fn flood(&mut self, i: usize, level: u8, depth: u8) {
        if self.water[i] == 0 {
            self.active.push(i);
            self.water[i] = level;
        }
        self.water[i] = self.water[i].min(level);
        self.depth[i] = self.depth[i].max(depth);
    }

    fn reach(&mut self, p: Point, level: u8, width: f32) {
        let extent = width.ceil() as i32;
        let (x, z) = (p.x.round() as i32, p.z.round() as i32);
        for j in z - extent..=z + extent {
            for i in x - extent..=x + extent {
                let d = (i as f32 - p.x).powi(2) + (j as f32 - p.z).powi(2);
                if d >= width * width {
                    continue;
                }
                let depth = 1 + (0.36 * width * (1.0 - d / (width * width))) as u8;
                self.flood(j as usize * WORLD_X + i as usize, level, depth);
            }
        }
    }

    // A chain of overlapping coves follows an oblique, sometimes forked
    // depression. Shared noise cuts headlands and shallows across its lobes.
    fn lake(&mut self, center: Point, level: u8, rng: &mut Rng) {
        let shore = Perlin::new(rng.next_u64());
        let arms = 2 + rng.next_u32() % 3;
        let angle = rng.next_f32() * TAU;
        let mut hub = center;
        for arm in 0..arms {
            let turn = angle + arm as f32 * 2.4 + rng.next_f32();
            let (s, c) = turn.sin_cos();
            let length = 23.0 + 34.0 * rng.next_f32();
            let breadth = 14.0 + 17.0 * rng.next_f32();
            let p = hub.translate(c * length * 0.57, s * length * 0.57);
            if arm == 0 && rng.next_u32() & 1 == 0 {
                hub = p;
            }
            let r = (length.max(breadth) * 1.45).ceil() as i32;
            for z in (p.z as i32 - r).max(2)..=(p.z as i32 + r).min(WORLD_Z as i32 - 3) {
                for x in (p.x as i32 - r).max(2)..=(p.x as i32 + r).min(WORLD_X as i32 - 3) {
                    let dx = x as f32 - p.x;
                    let dz = z as f32 - p.z;
                    let d = ((dx * c + dz * s) / length).powi(2)
                        + ((dz * c - dx * s) / breadth).powi(2);
                    if d > 1.75 {
                        continue;
                    }
                    let relief = shore.fbm2(x as f32 * 0.040, z as f32 * 0.040, 3, 2.1, 0.52);
                    let pool = 1.0 - d + 0.84 * relief;
                    if pool > 0.0 {
                        self.flood(
                            z as usize * WORLD_X + x as usize,
                            level,
                            1 + (pool * 5.5) as u8,
                        );
                    }
                }
            }
        }
    }

    fn route(&mut self, points: &[Point], levels: &[u8], scale: f32, bend: &Perlin) {
        for i in 0..points.len() - 1 {
            let a = points[i];
            let b = points[i + 1];
            let t = i as f32 / points.len() as f32;
            let width = scale
                * (0.42
                    + 0.43 * t
                    + 0.25 * smoothstep(0.78, 1.0, t)
                    + 0.27 * bend.noise2(a.x * 0.016, a.z * 0.016));
            let steps = (a.x - b.x).abs().max((a.z - b.z).abs()).ceil().max(1.0) as usize;
            for j in 0..steps {
                self.reach(
                    a.interpolate(b, j as f32 / steps as f32),
                    levels[i],
                    width.clamp(2.35, 10.5),
                );
            }
        }
    }

    fn grade(mut self, bed: &mut [f32]) -> Vec<u8> {
        // Level backwaters and make both sides of every confluence meet at
        // most one block apart. Every accepted step has a downstream parent.
        let mut seen = vec![false; AREA];
        let mut queue = Vec::new();
        for &i in &self.active {
            if self.water[i] == SEA {
                queue.push(i);
                seen[i] = true;
            }
        }
        let mut next = 0;
        while next < queue.len() {
            let i = queue[next];
            next += 1;
            for j in adjacent(i) {
                if self.water[j] == 0 || seen[j] {
                    continue;
                }
                self.water[j] = self.water[j].clamp(self.water[i], self.water[i] + 1);
                queue.push(j);
                seen[j] = true;
            }
        }
        // The edge noise of a cove can cut off a few pixels behind a
        // headland. They have no outlet, so leave the original bed intact.
        self.active.retain(|&i| {
            if !seen[i] {
                self.water[i] = 0;
            }
            seen[i]
        });
        // A lower surface arriving from another arm can lower its upstream
        // neighbours, never raise them or remove their path to the sea.
        while let Some(i) = queue.pop() {
            for j in adjacent(i) {
                if self.water[j] > self.water[i] + 1 {
                    self.water[j] = self.water[i] + 1;
                    queue.push(j);
                }
            }
        }
        let mut banks = vec![0u8; AREA];
        let mut edge = Vec::new();
        for &i in &self.active {
            let level = self.water[i];
            let floor = (level - self.depth[i]) as f32;
            bed[i] = if level == SEA {
                bed[i].min(floor)
            } else {
                floor
            };
            if adjacent(i).iter().any(|&j| self.water[j] == 0) {
                banks[i] = level;
                edge.push(i);
            }
        }
        // Spread each bank's grade inland with eight-way sections. Preserve
        // local relief and tidal shelves outside the narrow alluvial zone.
        let mut next_edge = Vec::new();
        for d in 1..=46 {
            let t = smoothstep(1.0, 46.0, d as f32);
            for i in edge.drain(..) {
                let x = i % WORLD_X;
                if !(WORLD_X..AREA - WORLD_X).contains(&i) || x == 0 || x == WORLD_X - 1 {
                    continue;
                }
                let n = i - WORLD_X;
                let s = i + WORLD_X;
                for j in [n - 1, n, n + 1, i - 1, i + 1, s - 1, s, s + 1] {
                    if self.water[j] != 0 || banks[j] != 0 {
                        continue;
                    }
                    banks[j] = banks[i];
                    let grade = banks[i] as f32 + 0.68 + d as f32 * 0.135;
                    let carved = mix(grade, bed[j], t);
                    bed[j] = if banks[i] == SEA {
                        bed[j].min(carved)
                    } else {
                        carved
                    };
                    next_edge.push(j);
                }
            }
            std::mem::swap(&mut edge, &mut next_edge);
        }
        for &i in &self.active {
            if self.water[i] > SEA {
                for j in adjacent(i) {
                    if self.water[j] == 0 {
                        bed[j] = bed[j].max(self.water[i] as f32);
                    }
                }
            }
        }
        self.water
    }
}

fn meander(point: Point, field: &Perlin, gain: f32) -> Point {
    let wave = |offset: f32| {
        let x = point.x;
        let z = point.z;
        (field.noise2(x * 0.0047 + offset, z * 0.0047) * 99.0
            + field.noise2(x * 0.014, z * 0.014 - offset) * 33.0
            + field.noise2(x * 0.033 + offset, z * 0.033) * 8.0)
            * gain
    };
    point.translate(wave(13.8), wave(-26.2))
}

pub(super) fn carve(seed: u64, bed: &mut [f32], swapped: bool) -> Vec<u8> {
    let mut rng = Rng::new(seed ^ 0xbb84_ae6f);
    let mut basin = Basin {
        water: vec![0; AREA],
        depth: vec![0; AREA],
        active: Vec::new(),
    };
    let mut lakes = 0;
    for sign in [-1.0, 1.0] {
        let count = 2 + rng.next_u32() % 3;
        let position = |u: f32, v: f32| {
            let x = MID + sign * u;
            let z = MID + v;
            if swapped {
                Point { x: z, z: x }
            } else {
                Point { x, z }
            }
        };
        for k in 0..count {
            let lateral = -694.0 + 1388.0 * (k as f32 + 0.2 + 0.6 * rng.next_f32()) / count as f32;
            let bend = Perlin::new(rng.next_u64());
            let start = 70.0 + 147.0 * rng.next_f32();
            let tilt = (rng.next_f32() - 0.5) * 0.57;
            let mut points = Vec::new();
            let mut outlet = 0;
            for u in (start as usize..1013).step_by(2) {
                let v = lateral + tilt * (u as f32 - start);
                let point = meander(
                    position(u as f32, v),
                    &bend,
                    smoothstep(1010.0, 862.0, u as f32),
                );
                if bed[point.index()] >= SEA as f32 - 1.0 {
                    outlet = points.len();
                }
                points.push(point);
            }
            if outlet < 95 {
                continue;
            }
            points.truncate(outlet + 10);
            let n = points.len();
            let lake = if n > 160 && (lakes == 0 || rng.next_f32() < 0.40) {
                lakes += 1;
                Some((n as f32 * (0.18 + 0.43 * rng.next_f32())) as usize)
            } else {
                None
            };
            let mut levels = vec![SEA; n];
            let head = 15.0 + 15.0 * rng.next_f32();
            for i in (0..n - 1).rev() {
                let mut distance = i;
                if let Some(center) = lake {
                    let lo = center.saturating_sub(32);
                    let hi = center + 32;
                    distance = if i < lo {
                        i
                    } else if i <= hi {
                        lo
                    } else {
                        i - (hi - lo)
                    };
                }
                let travel =
                    (distance as f32 / (n - if lake.is_some() { 64 } else { 0 }) as f32).min(1.0);
                let height = SEA + (head * (1.0 - travel).powi(3)).round() as u8;
                let limit = (bed[points[i].index()] - 1.0) as u8;
                levels[i] = height.min(limit).clamp(levels[i + 1], levels[i + 1] + 1);
            }
            basin.route(&points, &levels, 8.0, &bend);
            if let Some(center) = lake {
                basin.lake(points[center], levels[center], &mut rng);
            }
            let arms = if n > 160 {
                rng.next_u32() % 3 + 1
            } else {
                rng.next_u32() % 2
            };
            let side = if rng.next_u32() & 1 == 0 { 1.0 } else { -1.0 };
            for arm in 0..arms {
                let join = (n as f32 * (0.25 + 0.50 * (arm as f32 + rng.next_f32()) / arms as f32))
                    as usize;
                let dir = if arm % 2 == 0 { side } else { -side };
                let length = (84.0 + 180.0 * rng.next_f32()).min(join as f32 * 1.8);
                let v = dir * (70.0 + 135.0 * rng.next_f32());
                let end = points[join];
                let start = if swapped {
                    end.translate(v, -sign * length)
                } else {
                    end.translate(-sign * length, v)
                };
                let tributary = Perlin::new(rng.next_u64());
                let mut branch = Vec::new();
                let mut slope = Vec::new();
                for j in 0..=100 {
                    let t = j as f32 / 100.0;
                    branch.push(meander(
                        start.interpolate(end, t),
                        &tributary,
                        1.0 - smoothstep(0.80, 1.0, t),
                    ));
                    slope.push(levels[join] + (13.0 * (1.0 - t).powi(2)).round() as u8);
                }
                basin.route(&branch, &slope, 4.65, &tributary);
            }
        }
    }
    basin.grade(bed)
}
