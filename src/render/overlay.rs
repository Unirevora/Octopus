use super::*;

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: [u8; 3],
}

pub fn spawn_block_particles(
    particles: &mut Vec<Particle>,
    x: i32,
    y: i32,
    z: i32,
    block: BlockId,
    count: usize,
    rng: &mut Rng,
) {
    let palette = texture::icon_pixels(block);
    for _ in 0..count {
        let color_f = palette[(rng.next_u32() as usize) & 3];
        let brightness = 0.82 + rng.next_f32() * 0.32;
        let color = [
            ((color_f.x * brightness).clamp(0.0, 1.0) * 255.0) as u8,
            ((color_f.y * brightness).clamp(0.0, 1.0) * 255.0) as u8,
            ((color_f.z * brightness).clamp(0.0, 1.0) * 255.0) as u8,
        ];
        let life = 0.42 + rng.next_f32() * 0.55;
        let pos = Vec3::new(
            x as f32 + 0.14 + rng.next_f32() * 0.72,
            y as f32 + 0.14 + rng.next_f32() * 0.72,
            z as f32 + 0.14 + rng.next_f32() * 0.72,
        );
        let vel = Vec3::new(
            (rng.next_f32() - 0.5) * 4.2,
            1.2 + rng.next_f32() * 3.2,
            (rng.next_f32() - 0.5) * 4.2,
        );
        particles.push(Particle {
            pos,
            vel,
            life,
            max_life: life,
            size: 0.055 + rng.next_f32() * 0.055,
            color,
        });
    }
    if particles.len() > 220 {
        let excess = particles.len() - 220;
        particles.drain(0..excess);
    }
}

pub fn update_particles(particles: &mut Vec<Particle>, world: &World, dt: f32) {
    for particle in particles.iter_mut() {
        particle.life -= dt;
        particle.vel.y -= 13.0 * dt;
        let next = particle.pos + particle.vel * dt;
        if world.occludes_particle(next) {
            particle.vel.x *= -0.32;
            particle.vel.z *= -0.32;
            particle.vel.y *= -0.18;
            particle.pos.x += particle.vel.x * dt;
            particle.pos.z += particle.vel.z * dt;
        } else {
            particle.pos = next;
        }
    }
    particles.retain(|p| p.life > 0.0);
}

#[inline]
fn blend_pixel(
    pixels: &mut [[u8; 3]],
    width: usize,
    height: usize,
    x: i32,
    y: i32,
    color: [u8; 3],
    alpha: f32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let idx = y as usize * width + x as usize;
    let px = &mut pixels[idx];
    let a = alpha.clamp(0.0, 1.0);
    px[0] = (px[0] as f32 * (1.0 - a) + color[0] as f32 * a) as u8;
    px[1] = (px[1] as f32 * (1.0 - a) + color[1] as f32 * a) as u8;
    px[2] = (px[2] as f32 * (1.0 - a) + color[2] as f32 * a) as u8;
}

#[allow(clippy::too_many_arguments)]
fn draw_line_blended(
    pixels: &mut [[u8; 3]],
    width: usize,
    height: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: [u8; 3],
    alpha: f32,
    outline: [u8; 3],
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    let mut last = (i32::MIN, i32::MIN);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 + dx * t).round() as i32;
        let y = (y0 + dy * t).round() as i32;
        if (x, y) == last {
            continue;
        }
        last = (x, y);
        blend_pixel(pixels, width, height, x - 1, y, outline, 0.30);
        blend_pixel(pixels, width, height, x + 1, y, outline, 0.30);
        blend_pixel(pixels, width, height, x, y - 1, outline, 0.30);
        blend_pixel(pixels, width, height, x, y + 1, outline, 0.30);
        blend_pixel(pixels, width, height, x, y, color, alpha);
    }
}

fn clip_near(mut a: Vec3, mut b: Vec3, near: f32) -> Option<(Vec3, Vec3)> {
    let inside_a = a.z > near;
    let inside_b = b.z > near;
    if !inside_a && !inside_b {
        return None;
    }
    if inside_a != inside_b {
        let t = (near - a.z) / (b.z - a.z);
        let clipped = a.lerp(b, t);
        if inside_a {
            b = clipped;
        } else {
            a = clipped;
        }
    }
    Some((a, b))
}

/// Find the outline of the union, not the edges between individual pieces.
/// Each u16 holds the occupied intervals along one axis of the model. At a
/// grid line there is an edge if one or three quadrants are occupied, or
/// if two occupied quadrants touch diagonally. Collinear runs draw once.
fn model_edges(parts: &crate::geometry::Boxes, mut edge: impl FnMut(Vec3, Vec3)) {
    for axis in 0..3 {
        let mut occupancy = [[0u16; 18]; 18];
        for b in parts.iter() {
            let units = |p: Vec3| [p.x, p.y, p.z].map(|c| (c * 16.) as usize);
            let min = units(b.min);
            let max = units(b.max);
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let mask = ((1u32 << max[axis]) - (1u32 << min[axis])) as u16;
            for row in &mut occupancy[min[u] + 1..=max[u]] {
                for cell in &mut row[min[v] + 1..=max[v]] {
                    *cell |= mask;
                }
            }
        }
        for i in 0..=16 {
            for j in 0..=16 {
                let [a, b, c, d] = [
                    occupancy[i][j],
                    occupancy[i + 1][j],
                    occupancy[i + 1][j + 1],
                    occupancy[i][j + 1],
                ];
                let mut lines = u32::from((a ^ b ^ c ^ d) | ((a ^ b) & (b ^ c) & (c ^ d)));
                while lines != 0 {
                    let start = lines.trailing_zeros();
                    let end = start + (lines >> start).trailing_ones();
                    let vertex = |k: u32| {
                        let (t, u, v) = (k as f32 / 16., i as f32 / 16., j as f32 / 16.);
                        match axis {
                            0 => Vec3::new(t, u, v),
                            1 => Vec3::new(v, t, u),
                            _ => Vec3::new(u, v, t),
                        }
                    };
                    edge(vertex(start), vertex(end));
                    lines &= u32::MAX << end;
                }
            }
        }
    }
}

pub fn draw_selection_outline(
    pixels: &mut [[u8; 3]],
    width: usize,
    height: usize,
    basis: &CameraBasis,
    hit: &RayHit,
    time: f32,
    model: Option<&crate::geometry::Boxes>,
) {
    let (color, outline) = sight_colors(pixels, width, height);
    let alpha = 0.82 + 0.10 * (time * 4.0).sin();
    let mut draw = |a, b| {
        if let Some((a, b)) = clip_near(basis.to_camera_space(a), basis.to_camera_space(b), 0.06) {
            let (x0, y0) = basis.camera_to_screen(a);
            let (x1, y1) = basis.camera_to_screen(b);
            draw_line_blended(pixels, width, height, x0, y0, x1, y1, color, alpha, outline);
        }
    };
    if let Some(parts) = model {
        let at = Vec3::new(hit.x as f32, hit.y as f32, hit.z as f32);
        let eye = basis.origin - at;
        model_edges(parts, |a, b| {
            let mid = (a + b) * 0.5;
            if is_glass(hit.block) || parts.intersect(eye, mid - eye, 0.999).is_none() {
                draw(at + a, at + b);
            }
        });
        return;
    }
    let plant = is_environment_plant(hit.block);
    let (min, max) = if plant {
        // Crossed-plane plants have no collision volume. Keep their selection
        // box compact and rooted to the soil instead of drawing a full cube.
        (
            Vec3::new(
                hit.x as f32 + 0.22,
                hit.y as f32 + 0.02,
                hit.z as f32 + 0.22,
            ),
            Vec3::new(
                hit.x as f32 + 0.78,
                hit.y as f32 + 0.92,
                hit.z as f32 + 0.78,
            ),
        )
    } else {
        (
            Vec3::new(
                hit.x as f32 - 0.006,
                hit.y as f32 - 0.006,
                hit.z as f32 - 0.006,
            ),
            Vec3::new(
                hit.x as f32 + 1.006,
                hit.y as f32 + 1.006,
                hit.z as f32 + 1.006,
            ),
        )
    };
    let center = (min + max) * 0.5;
    let corners: [Vec3; 8] = [
        Vec3::new(min.x, min.y, min.z),
        Vec3::new(max.x, min.y, min.z),
        Vec3::new(min.x, max.y, min.z),
        Vec3::new(max.x, max.y, min.z),
        Vec3::new(min.x, min.y, max.z),
        Vec3::new(max.x, min.y, max.z),
        Vec3::new(min.x, max.y, max.z),
        Vec3::new(max.x, max.y, max.z),
    ];
    let edges = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    // A convex opaque block hides its own back edges. Corner bits encode
    // max-X / max-Y / max-Z; an edge belongs to the faces its corners share.
    // Glass, ice and perforated leaves retain the see-through wireframe.
    let visible_faces = if LIGHT_CLASSES[canonical(hit.block) as usize] == LIGHT_OPAQUE {
        let eye = basis.origin - center;
        [eye.x, eye.y, eye.z]
            .into_iter()
            .enumerate()
            .fold(0u8, |mask, (axis, d)| {
                if d.abs() >= 0.5 {
                    mask | (1 << (axis * 2 + usize::from(d > 0.0)))
                } else {
                    mask
                }
            })
    } else {
        0x3f
    };
    let corner_faces = |i: usize| -> u8 {
        (1 << (i & 1)) | (1 << (2 + ((i >> 1) & 1))) | (1 << (4 + ((i >> 2) & 1)))
    };
    for (ia, ib) in edges {
        if corner_faces(ia) & corner_faces(ib) & visible_faces != 0 {
            draw(corners[ia], corners[ib]);
        }
    }
}

pub fn draw_particles(
    pixels: &mut [[u8; 3]],
    width: usize,
    height: usize,
    basis: &CameraBasis,
    particles: &[Particle],
) {
    for particle in particles {
        let Some((sx, sy, depth)) = basis.project(particle.pos) else {
            continue;
        };
        if depth > 14.0 || depth < 0.1 {
            continue;
        }
        let fade = (particle.life / particle.max_life / 0.28).clamp(0.0, 1.0);
        let focal = 0.5 * height as f32 / basis.tan_half_y;
        let size = ((particle.size * focal / depth).round() as i32).clamp(1, 4);
        let cx = sx.round() as i32;
        let cy = sy.round() as i32;
        let half = size / 2;
        for oy in -half..=(size - 1 - half) {
            for ox in -half..=(size - 1 - half) {
                blend_pixel(
                    pixels,
                    width,
                    height,
                    cx + ox,
                    cy + oy,
                    particle.color,
                    0.93 * fade,
                );
            }
        }
    }
}

fn sight_colors(pixels: &[[u8; 3]], width: usize, height: usize) -> ([u8; 3], [u8; 3]) {
    let light = [252, 248, 236];
    let dark = [7, 14, 22];
    let center = pixels
        .get(height / 2 * width + width / 2)
        .copied()
        .unwrap_or_default();
    let [r, g, b] = center.map(u32::from);
    if r * 3 + g * 6 + b > 1470 {
        (dark, light)
    } else {
        (light, dark)
    }
}

pub fn draw_crosshair(pixels: &mut [[u8; 3]], width: usize, height: usize) {
    let cx = (width / 2) as i32;
    let cy = (height / 2) as i32;
    let (ink, outline) = sight_colors(pixels, width, height);
    for d in -4i32..=4 {
        blend_pixel(pixels, width, height, cx + d, cy, outline, 0.52);
        blend_pixel(pixels, width, height, cx, cy + d, outline, 0.52);
    }
    for d in -2i32..=2 {
        blend_pixel(pixels, width, height, cx + d, cy, ink, 0.96);
        blend_pixel(pixels, width, height, cx, cy + d, ink, 0.96);
    }
}

pub fn export_ppm(
    path: &std::path::Path,
    pixels: &[[u8; 3]],
    width: usize,
    height: usize,
) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let file = std::fs::File::create(path)?;
    let mut writer = std::io::BufWriter::new(file);
    writer.write_all(format!("P6\n{width} {height}\n255\n").as_bytes())?;
    let mut bytes = Vec::with_capacity(width * height * 3);
    for pixel in pixels {
        bytes.extend_from_slice(pixel);
    }
    writer.write_all(&bytes)?;
    writer.flush()
}

#[cfg(test)]
mod outline_tests {
    use super::*;

    #[test]
    fn union_outline_has_no_internal_tread_or_pane_seams() {
        for (id, count) in [(OAK_SLAB, 12), (OAK_STAIRS, 18), (GLASS_PANE, 12)] {
            let mut edges = 0;
            model_edges(&crate::geometry::icon_boxes(id), |a, b| {
                assert_ne!(a, b);
                edges += 1;
            });
            assert_eq!(edges, count, "{}", def(id).name_zh);
        }
    }

    #[test]
    fn opaque_cube_hides_its_back_edges_but_glass_preserves_them() {
        let (w, h) = (160, 100);
        let basis = Camera::new(Vec3::new(0.5, 0.5, 3.0), 0.0, 0.0).basis(w, h, 1.0);
        let background = [100, 112, 120];
        for (block, rear_visible) in [(STONE, false), (GLASS, true)] {
            let hit = RayHit {
                x: 0,
                y: 0,
                z: 0,
                block,
                normal: Vec3::new(0.0, 0.0, 1.0),
                dist: 2.0,
            };
            let mut frame = vec![background; w * h];
            draw_selection_outline(&mut frame, w, h, &basis, &hit, 0.0, None);
            let ink_at = |z| {
                let (x, y, _) = basis.project(Vec3::new(-0.006, 0.5, z)).unwrap();
                frame[y.round() as usize * w + x.round() as usize] != background
            };
            assert!(ink_at(1.006), "the front silhouette disappeared");
            assert_eq!(
                ink_at(-0.006),
                rear_visible,
                "wrong far-edge visibility for {block}"
            );
        }
    }
}
