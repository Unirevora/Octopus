use super::*;

#[derive(Clone, Copy, Debug)]
pub struct SkyState {
    pub elev: f32,
    pub sun_dir: Vec3,
    pub moon_dir: Vec3,
    pub sun_h: Vec3,
    pub sun_color: Vec3,
    pub sun_core: Vec3,
    pub sun_glow: Vec3,
    pub moon_color: Vec3,
    pub moon_glow: Vec3,
    pub sun_visible: f32,
    pub moon_visible: f32,
    pub sunset_glow: f32,
    pub day: f32,
    pub twilight: f32,
    pub night: f32,
    pub zenith: Vec3,
    pub horizon: Vec3,
    // Signed change from the antisolar horizon to the sunward horizon.
    sunward_delta: Vec3,
    pub ambient: Vec3,
    pub key_dir: Vec3,
    pub key_color: Vec3,
    pub fog_density: f32,
    pub(super) mist: f32,
    pub cloud_lit: Vec3,
    pub cloud_shadow: Vec3,
    pub deep_water: Vec3,
    pub sky_rotation: f32,
}

impl SkyState {
    pub fn new(hour: f32) -> Self {
        let hour = hour.rem_euclid(24.0);
        let angle = (hour - 6.0) / 24.0 * TAU;
        let sun_dir = Vec3::new(angle.cos(), angle.sin(), 0.2).normalized();
        let moon_dir = Vec3::new(-angle.cos(), -angle.sin(), 0.16).normalized();
        let sun_h = Vec3::new(angle.cos(), 0.0, 0.2).normalized();
        let elev = sun_dir.y;

        let night = (1.0 - smoothstep(-0.22, 0.02, elev)).clamp(0.0, 1.0);
        let day = smoothstep(0.02, 0.34, elev);
        let twilight = (1.0 - night - day).clamp(0.0, 1.0);
        let dusk_w = smoothstep(-0.28, -0.03, elev);
        let day_w = smoothstep(0.02, 0.34, elev);
        let sun_height = smoothstep(0.0, 0.34, elev);
        let sun_visible = smoothstep(-0.10, 0.02, elev);
        let moon_visible =
            (1.0 - smoothstep(-0.08, 0.08, elev)) * smoothstep(-0.05, 0.08, moon_dir.y);

        let night_zen = to_linear(rgb_hex(0x01040f));
        let night_hor = to_linear(rgb_hex(0x0a1937));
        let dusk_zen = to_linear(rgb_hex(0x253a74));
        let dusk_hor = to_linear(rgb_hex(0x7d90b6));
        let dusk_sunward = to_linear(rgb_hex(0xef8751));
        let day_zen = to_linear(rgb_hex(0x1d67bd));
        let day_hor = to_linear(rgb_hex(0x8cc6ea));
        // The warm arc is a twilight effect, not a permanent orange cast at noon.
        let sunset_glow = smoothstep(-0.30, -0.02, elev) * (1.0 - day_w);

        let zenith = night_zen.lerp(dusk_zen, dusk_w).lerp(day_zen, day_w);
        let horizon = night_hor.lerp(dusk_hor, dusk_w).lerp(day_hor, day_w);

        let sun_color = to_linear(rgb_hex(0xff6b2c)).lerp(to_linear(rgb_hex(0xffefd3)), sun_height);
        let sun_core = to_linear(rgb_hex(0xffb45f)).lerp(to_linear(rgb_hex(0xfff6e2)), sun_height);
        let sun_glow = to_linear(rgb_hex(0xff7330)).lerp(to_linear(rgb_hex(0xffc88a)), sun_height);
        // Keep this per-frame, rather than mixing the day cycle for each sky or fog ray.
        let sunward_delta =
            (dusk_sunward - dusk_hor) * (dusk_w * (1.0 - day_w)) + sun_glow * (sunset_glow * 0.38);
        let moon_color = to_linear(rgb_hex(0xd4e2ff));
        let moon_glow = to_linear(rgb_hex(0xa9c3f5));

        let night_amb = to_linear(rgb_hex(0x728acc)) * 0.65;
        let dusk_amb = to_linear(rgb_hex(0xb7a7c0)) * 0.68;
        let day_amb = to_linear(rgb_hex(0xb0cbe3)) * 0.71;
        let ambient = night_amb.lerp(dusk_amb, dusk_w).lerp(day_amb, day_w);

        // The solar disc/glow can still be visible just below the geometric
        // horizon, but a below-ground ray cannot be the scene's direct light.
        // Fade both sources to zero before swapping direction. Ambient sky
        // keeps twilight readable without an abrupt flip of surface shadows.
        let (key_dir, key_color) = if elev > 0.0 {
            let strength = smoothstep(0.0, 0.14, elev) * (0.94 + 0.24 * sun_height);
            (sun_dir, sun_color * strength)
        } else {
            let strength =
                smoothstep(0.0, 0.16, moon_dir.y) * (1.0 - sun_visible) * (0.12 + 0.055 * night);
            (moon_dir, moon_color * strength)
        };

        let cloud_lit = to_linear(
            rgb_hex(0x485a86)
                .lerp(rgb_hex(0xf29a78), dusk_w)
                .lerp(rgb_hex(0xfff5e6), day_w),
        );
        let cloud_shadow = to_linear(
            rgb_hex(0x10182c)
                .lerp(rgb_hex(0x775d79), dusk_w)
                .lerp(rgb_hex(0x829ab8), day_w),
        );
        let deep_water = to_linear(rgb_hex(0x0a405d))
            .lerp(to_linear(rgb_hex(0x103b59)), dusk_w * 0.45 * (1.0 - day_w));

        Self {
            elev,
            sun_dir,
            moon_dir,
            sun_h,
            sun_color,
            sun_core,
            sun_glow,
            moon_color,
            moon_glow,
            sun_visible,
            moon_visible,
            sunset_glow,
            day,
            twilight,
            night,
            zenith,
            horizon,
            sunward_delta,
            ambient,
            key_dir,
            key_color,
            fog_density: 0.0075 + 0.0030 * (1.0 - day_w),
            mist: 0.0016 + 0.0065 * (1.0 - smoothstep(0.0, 2.6, (hour - 6.3).abs())),
            cloud_lit,
            cloud_shadow,
            deep_water,
            sky_rotation: angle,
        }
    }

    #[inline]
    fn horizon_airlight(&self, dir: Vec3) -> Vec3 {
        // Midday and deep night have no azimuthal band, so their hot path
        // costs no directional work. At twilight the turn to blue is gradual.
        if self.sunset_glow <= 0.0 {
            return self.horizon;
        }
        let t = (0.5 + 0.5 * dir.dot(self.sun_h)).clamp(0.0, 1.0);
        self.horizon + self.sunward_delta * (t * t * (3.0 - 2.0 * t))
    }

    pub fn sun_sky_color(&self, dir: Vec3) -> Vec3 {
        // Sky and reflected sky share the same warm/cool horizon as distant geometry.
        let horizon = self.horizon_airlight(dir);
        if dir.y < 0.0 {
            horizon * (1.0 - 0.55 * (-dir.y * 3.0).clamp(0.0, 1.0))
        } else {
            horizon.lerp(self.zenith, dir.y.powf(0.42))
        }
    }

    pub(super) fn haze(&self, distance: f32, mid_y: f32) -> f32 {
        // Keep the immediate building area clear. Mist hugs low ground near sea level.
        let d = (distance - 4.0).max(0.0);
        let low = 1.0 - smoothstep(0.0, 21.0, mid_y - crate::world::SEA_SURFACE);
        let optical_depth = (d * self.fog_density).powi(2) + d * self.mist * low;
        1.0 - (-optical_depth).exp()
    }

    pub fn fog_color(&self, dir: Vec3) -> Vec3 {
        // Distant terrain meets the clear sky at exactly the same color
        // on the horizon; a steep upward sightline picks up some zenith light.
        self.horizon_airlight(dir)
            .lerp(self.zenith, 0.14 * dir.y.max(0.0))
    }

    pub fn sky_color(&self, dir: Vec3, origin: Vec3, clouds: &Perlin, time: f32) -> Vec3 {
        let dy = dir.y;
        let mut color = self.sun_sky_color(dir);

        let sun_dot = dir.dot(self.sun_dir).max(0.0);
        let sun_horizon_vis = smoothstep(-0.12, 0.02, self.elev);
        let halo = (sun_dot.powi(5) * 0.10 + sun_dot.powi(36) * 0.22 + sun_dot.powi(256) * 0.46)
            * sun_horizon_vis;
        color += self.sun_color * halo;
        let sun_disc = smoothstep(0.99905, 0.99934, sun_dot);
        color += self.sun_core * (sun_disc * 5.6 * sun_horizon_vis);

        let moon_dot = dir.dot(self.moon_dir).max(0.0);
        let moon_vis = self.moon_visible;
        color +=
            self.moon_glow * ((moon_dot.powi(24) * 0.10 + moon_dot.powi(160) * 0.24) * moon_vis);
        let moon_disc = smoothstep(0.99891, 0.99931, moon_dot);
        if moon_disc > 0.001 {
            let tangent = self.moon_dir.cross(Vec3::UP).normalized();
            let tangent = if tangent.length_squared() < 0.001 {
                Vec3::new(1.0, 0.0, 0.0)
            } else {
                tangent
            };
            let bitangent = tangent.cross(self.moon_dir).normalized();
            let du = dir.dot(tangent) / 0.037;
            let dv = dir.dot(bitangent) / 0.037;
            let mut shade = 1.0;
            let craters = [
                (0.28, 0.22, 0.27, 0.28),
                (-0.34, -0.18, 0.22, 0.23),
                (0.02, -0.42, 0.16, 0.20),
                (-0.26, 0.42, 0.13, 0.17),
                (0.48, -0.34, 0.12, 0.15),
            ];
            for (cx, cy, cr, depth) in craters {
                let d = ((du - cx).powi(2) + (dv - cy).powi(2)).sqrt();
                shade -= depth * (1.0 - smoothstep(cr * 0.45, cr, d));
            }
            let rim = 1.0 - smoothstep(0.84, 1.0, (du * du + dv * dv).sqrt());
            color += self.moon_color * (moon_disc * (0.74 + 0.42 * shade) * rim * 2.5 * moon_vis);
        }

        let star_weight = (self.night + self.twilight * 0.28).clamp(0.0, 1.0);
        if star_weight > 0.02 && dy > -0.06 {
            let rotated = rotate_z(dir, -self.sky_rotation);
            let star_vis = smoothstep(-0.05, 0.16, dy);
            color += star_field(rotated, time) * (star_weight * star_vis);
        }

        if dy > 0.012 {
            let cloud = cloud_layer(self, dir, origin, clouds, time);
            color = color + (cloud.color - color) * cloud.a;
        }

        color.max_elem(Vec3::ZERO)
    }
}

#[derive(Clone, Copy)]
struct CloudSample {
    color: Vec3,
    a: f32,
}

fn cloud_layer(sky: &SkyState, dir: Vec3, origin: Vec3, noise: &Perlin, time: f32) -> CloudSample {
    let dy = dir.y;
    if dy <= 0.012 || origin.y >= CLOUD_Y - 0.2 {
        return CloudSample {
            color: Vec3::ZERO,
            a: 0.0,
        };
    }
    let t = (CLOUD_Y - origin.y) / dy;
    if t <= 0.0 || t > 560.0 {
        return CloudSample {
            color: Vec3::ZERO,
            a: 0.0,
        };
    }
    let hit = origin + dir * t;
    let scale = 0.0115;
    let drift_x = time * 0.012;
    let drift_z = time * 0.0035;
    let n = noise.fbm2(
        hit.x * scale + drift_x,
        hit.z * scale + drift_z,
        4,
        2.05,
        0.52,
    );
    let density = smoothstep(0.02, 0.31, n);
    if density <= 0.001 {
        return CloudSample {
            color: Vec3::ZERO,
            a: 0.0,
        };
    }
    let toward_sun_x = hit.x + sky.sun_dir.x * 12.0;
    let toward_sun_z = hit.z + sky.sun_dir.z * 12.0;
    let n2 = noise.fbm2(
        toward_sun_x * scale + drift_x,
        toward_sun_z * scale + drift_z,
        3,
        2.05,
        0.52,
    );
    let lit = smoothstep(-0.09, 0.14, n - n2 * 0.82 + 0.025);
    let mut base = sky.cloud_shadow.lerp(sky.cloud_lit, lit);
    let sun_side = dir.dot(sky.sun_h).max(0.0);
    let warm = sky.sunset_glow * (1.0 - sky.day * 0.7) * sun_side.powi(3) * 0.68;
    base += sky.sun_glow * (warm * (0.35 + 0.45 * density));
    let horizon_fade = smoothstep(0.012, 0.16, dy);
    let far_fade = 1.0 - smoothstep(390.0, 560.0, t);
    let alpha = (density * 0.83 * horizon_fade * far_fade).clamp(0.0, 0.89);
    CloudSample {
        color: base,
        a: alpha,
    }
}

fn star_field(dir: Vec3, time: f32) -> Vec3 {
    let ax = dir.x.abs();
    let ay = dir.y.abs();
    let az = dir.z.abs();
    let (face, u, v) = if ax >= ay && ax >= az {
        let face = if dir.x > 0.0 { 0 } else { 1 };
        (face, dir.y / ax, dir.z / ax)
    } else if ay >= az {
        let face = if dir.y > 0.0 { 2 } else { 3 };
        (face, dir.x / ay, dir.z / ay)
    } else {
        let face = if dir.z > 0.0 { 4 } else { 5 };
        (face, dir.x / az, dir.y / az)
    };
    let mut light = Vec3::ZERO;
    for layer in 0..2 {
        let scale = if layer == 0 { 55.0 } else { 91.0 };
        let threshold = if layer == 0 { 0.936 } else { 0.952 };
        let seed = 0x5741_5200 ^ (layer * 0x3133);
        let x = (u * scale + 512.0) * 1.0;
        let y = (v * scale + 512.0) * 1.0;
        let ix = x.floor() as i32;
        let iy = y.floor() as i32;
        let fx = x - ix as f32;
        let fy = y - iy as f32;
        let h = hash3_i(ix, iy, face + layer as i32 * 8, seed);
        let r0 = hash_unit(h);
        if r0 < threshold {
            continue;
        }
        let ox = 0.18 + hash_unit(hash_u32(h ^ 0x1111_2222)) * 0.64;
        let oy = 0.18 + hash_unit(hash_u32(h ^ 0x3333_4444)) * 0.64;
        let dx = fx - ox;
        let dy = fy - oy;
        let dist = (dx * dx + dy * dy).sqrt();
        let brightness = hash_unit(hash_u32(h ^ 0x5555_6666));
        let radius = 0.09 + 0.24 * brightness * brightness;
        if dist >= radius {
            continue;
        }
        let twinkle_phase = hash_unit(hash_u32(h ^ 0x7777_8888)) * TAU;
        let twinkle_speed = 0.7 + hash_unit(hash_u32(h ^ 0x9999_aaaa)) * 2.2;
        let twinkle = 0.72 + 0.28 * (time * twinkle_speed + twinkle_phase).sin();
        let tint = hash_unit(hash_u32(h ^ 0xbbbb_cccc));
        let star_color = if tint < 0.55 {
            to_linear(rgb_hex(0xeaf1ff))
        } else if tint < 0.82 {
            to_linear(rgb_hex(0xb9d2ff))
        } else {
            to_linear(rgb_hex(0xffe2b5))
        };
        let core = 1.0 - smoothstep(radius * 0.2, radius, dist);
        let intensity = (0.35 + 0.95 * brightness * brightness) * core * twinkle;
        light += star_color * intensity;
    }
    light * 1.45
}

#[cfg(test)]
mod atmosphere_tests {
    use super::*;

    #[test]
    fn sunset_is_directional_and_does_not_tint_noon() {
        let dawn = SkyState::new(6.0);
        let facing = dawn.sun_sky_color(dawn.sun_h);
        let away = dawn.sun_sky_color(-dawn.sun_h);
        assert!(facing.x > facing.z * 2.0, "sunward horizon: {facing:?}");
        assert!(away.z > away.x * 1.35, "antisolar horizon: {away:?}");
        let noon = SkyState::new(12.0);
        assert_eq!(noon.sunset_glow, 0.0);
        assert_eq!(
            noon.sun_sky_color(noon.sun_h),
            noon.sun_sky_color(-noon.sun_h)
        );
    }

    #[test]
    fn distant_haze_and_clear_horizon_share_an_airlight_color() {
        for hour in [0.0, 5.7, 6.0, 7.0, 12.0, 18.2, 23.99] {
            let sky = SkyState::new(hour);
            for dir in [sky.sun_h, -sky.sun_h, sky.sun_h.cross(Vec3::UP)] {
                let delta = sky.sun_sky_color(dir) - sky.fog_color(dir);
                assert!(
                    delta.length() < 0.005,
                    "{hour}h surface/sky mismatch: {delta:?}"
                );
            }
        }
    }

    #[test]
    fn direct_light_fades_through_the_horizon_before_changing_direction() {
        for hour in [5.99, 6.0, 6.01, 17.99, 18.0, 18.01] {
            let sky = SkyState::new(hour);
            assert!(sky.key_dir.y >= -1e-6, "{hour}h uses an underground light");
            assert!(
                sky.key_color.length() < 0.01,
                "{hour}h direct light spike {:?}",
                sky.key_color
            );
            assert!(
                sky.ambient.length() > 0.10,
                "twilight still needs diffuse light"
            );
        }
    }
}
