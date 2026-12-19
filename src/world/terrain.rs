use crate::math::{mix, smoothstep, Perlin};

use super::{SEA_LEVEL, WORLD_X, WORLD_Z};

struct LandShape {
    wx: f32,
    wz: f32,
    base_temp: f32,
    humid_noise: f32,
    inland: f32,
    valley: f32,
    rolling: f32,
    land_base: f32,
}

#[derive(Clone)]
pub(super) struct NoiseSet {
    pub(super) continent: Perlin,
    pub(super) hills: Perlin,
    pub(super) ridge: Perlin,
    pub(super) mountain: Perlin,
    pub(super) erosion: Perlin,
    pub(super) warp: Perlin,
    pub(super) strata: Perlin,
    pub(super) temperature: Perlin,
    pub(super) humidity: Perlin,
    pub(super) forest: Perlin,
    pub(super) edge: Perlin,
    pub(super) plate: Perlin,
    pub(super) detail: Perlin,
    pub(super) cave: Perlin,
    pub(super) cave2: Perlin,
}

impl NoiseSet {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            continent: Perlin::new(seed ^ 0x1a2b_3c4d_5e6f_7081),
            hills: Perlin::new(seed.wrapping_add(0x1020_3040_5060_7080)),
            ridge: Perlin::new(seed ^ 0x8877_6655_4433_2211),
            mountain: Perlin::new(seed.wrapping_mul(31).wrapping_add(9_135_713)),
            erosion: Perlin::new(seed ^ 0x4e0d_1a11_6b2c_3f84),
            warp: Perlin::new(seed ^ 0xd1b5_4a32_d192_ed03),
            strata: Perlin::new(seed.wrapping_add(0x94d0_49bb_1331_11eb)),
            temperature: Perlin::new(seed ^ 0xdead_beef_cafe_f00d),
            humidity: Perlin::new(seed.wrapping_add(0x0bad_f00d_1234_5678)),
            forest: Perlin::new(seed ^ 0x55aa_55aa_1234_9876),
            edge: Perlin::new(seed.wrapping_add(0x7777_1111_9999_3333)),
            plate: Perlin::new(seed ^ 0x3c6e_f372_fe94_f82b),
            detail: Perlin::new(seed.wrapping_add(0x243f_6a88_85a3_08d3)),
            cave: Perlin::new(seed ^ 0xc0ff_ee00_abcd_ef01),
            cave2: Perlin::new(seed.wrapping_add(0x3141_5926_5358_9793)),
        }
    }

    pub(super) fn terrain(&self, x: f32, z: f32) -> TerrainSample {
        let (base_height, land) = self.inherited_height(x, z);
        let height = soften_shore_join(base_height);
        self.surface_climate(x, z, height, land)
    }

    fn surface_climate(&self, x: f32, z: f32, height: f32, land: f32) -> TerrainSample {
        // Bend the latitude bands on a regional scale, independent of the
        // local warps that shape mountains and coastlines.
        let half_z = (WORLD_Z as f32 - 1.0) * 0.5;
        let band_shift = self
            .temperature
            .noise2(x * 0.00068 + 7.3, z * 0.00068 - 12.9)
            * 0.090;
        let latitude = ((z - half_z) / half_z + band_shift).abs();
        let weather = self
            .temperature
            .noise2(x * 0.00118 - 13.0, z * 0.00118 + 18.7)
            * 0.061;
        let sea_temp = mix(0.45, -0.48, smoothstep(0.065, 1.0, latitude)) + weather;
        let temp = sea_temp - elevation_cooling(height);

        // Moisture has its own continuous regional field. Onshore moisture
        // fades well before the interior; local rain shadows enter after erosion.
        let inland = smoothstep(0.16, 0.86, land);
        let region_humidity =
            self.humidity
                .fbm2(x * 0.00188 - 12.35, z * 0.00188 + 25.63, 3, 2.0, 0.46);
        let regional_dryness = self.plate.noise2(x * 0.0027 + 4.2, z * 0.0027 - 6.7);
        let humid =
            region_humidity * 0.96 + regional_dryness * 0.078 + 0.023 + (1.0 - inland) * 0.084
                - elevation_drying(height);

        TerrainSample {
            height,
            temp,
            humid,
        }
    }

    // Keep the original (035916b) ridges, shelves, foothills and province
    // shapes. These legacy climate fields select landforms (e.g. dunes and
    // marsh basins) only: they must not decide which materials or flora grow.
    fn inherited_height(&self, x: f32, z: f32) -> (f32, f32) {
        let half = (WORLD_X as f32 - 1.0) * 0.5;
        let nx = (x - half) / half;
        let nz = (z - half) / half;

        // Two scales of domain warping keep continental outlines and coastlines
        // organic. The large warp also bends climate belts and mountain belts
        // together, which keeps them geologically consistent.
        let (wx, wz) = self.warped(x, z);
        // Broad tectonic plates create independent landmasses with straits,
        // inland seas and offshore island chains. Only a thin, noise-modulated
        // margin fades into ocean at the map boundary; using a radial mask here
        // would force every seed into a ring-shaped supercontinent.
        let continent = self
            .continent
            .fbm2(wx * 0.00132 + 17.9, wz * 0.00132 - 19.0, 5, 2.0, 0.52);
        let plate = self
            .plate
            .fbm2(wx * 0.00082 - 17.2, wz * 0.00082 + 9.6, 4, 2.0, 0.5);
        let coastal = self
            .edge
            .fbm2(wx * 0.0058 + 5.1, wz * 0.0058 - 8.3, 4, 2.0, 0.52);
        let border_distance = (1.0 - nx.abs()).min(1.0 - nz.abs());
        let border_wiggle = self
            .edge
            .fbm2(wx * 0.0085 - 4.7, wz * 0.0085 + 12.4, 3, 2.0, 0.5);
        let border_fade = 1.0 - smoothstep(0.0, 0.115, border_distance + border_wiggle * 0.052);
        let land_raw =
            continent * 0.96 + plate * 0.34 + coastal * 0.09 + 0.005 - border_fade * 1.35;
        let land = smoothstep(-0.13, 0.10, land_raw);
        let inland = smoothstep(0.16, 0.80, land);

        // Latitude bands give warm equatorial zones, cold poles and noise-driven
        // regional weather; altitude cools them again after terrain shaping.
        let temp_noise =
            self.temperature
                .fbm2(wx * 0.00145 + 14.37, wz * 0.00145 - 22.61, 4, 2.0, 0.52);
        let base_temp = (0.50 - nz.abs() * 0.80 + temp_noise * 0.44).clamp(-0.9, 0.9);
        let humid_noise =
            self.humidity
                .fbm2(wx * 0.00185 - 12.35, wz * 0.00185 + 25.63, 4, 2.0, 0.52)
                + self.plate.noise2(wx * 0.0041 + 4.2, wz * 0.0041 - 6.7) * 0.17;

        let shelf = smoothstep(-0.44, -0.015, land_raw);
        let ocean_floor = self.ocean_floor(wx, wz, continent, land, land_raw, shelf);
        if land <= 0.0 {
            return (ocean_floor, land);
        }

        let rolling = self
            .hills
            .fbm2(wx * 0.0040 + 13.1, wz * 0.0040 - 7.7, 4, 2.0, 0.5)
            * 11.8
            + self
                .detail
                .fbm2(wx * 0.016 - 21.0, wz * 0.016 + 4.0, 3, 2.0, 0.5)
                * 2.6;
        let erosion = self
            .erosion
            .fbm2(wx * 0.0022 + 27.3, wz * 0.0022 - 14.8, 4, 2.0, 0.52);
        let valley = 0.5 + 0.5 * (erosion / 0.34).clamp(-1.0, 1.0);
        let relief = smoothstep(-0.18, 0.22, erosion);
        let land_base = 25.4
            + continent * 6.2
            + plate * 2.8
            + rolling * (0.62 + relief * 0.52)
            + (valley - 0.48) * 9.2;

        let mut shape = LandShape {
            wx,
            wz,
            base_temp,
            humid_noise,
            inland,
            valley,
            rolling,
            land_base,
        };
        let mesa_mask = self.shape_badlands(&mut shape);
        self.shape_wetlands(&mut shape);
        self.shape_savanna(&mut shape);
        self.shape_dunes(&mut shape, mesa_mask);
        let land_base = shape.land_base;
        let uplift = self.mountain_uplift(wx, wz, plate, valley, land);
        let height =
            soft_height_ceiling(mix(ocean_floor, land_base + uplift, land)).clamp(4.0, 100.0);
        (height, land)
    }
    fn warped(&self, x: f32, z: f32) -> (f32, f32) {
        let warp_x = self.warp.noise2(x * 0.0017 + 11.3, z * 0.0017 - 7.1) * 105.0
            + self.warp.noise2(x * 0.0058 - 23.1, z * 0.0058 + 5.7) * 30.0;
        let warp_z = self.warp.noise2(x * 0.0017 - 31.7, z * 0.0017 + 19.4) * 105.0
            + self.warp.noise2(x * 0.0058 + 17.4, z * 0.0058 - 11.8) * 30.0;
        (x + warp_x, z + warp_z)
    }

    fn ocean_floor(
        &self,
        wx: f32,
        wz: f32,
        continent: f32,
        land: f32,
        land_raw: f32,
        shelf: f32,
    ) -> f32 {
        if land < 0.9999 {
            let ocean_hills = self
                .hills
                .fbm2(wx * 0.011 + 13.1, wz * 0.011 - 7.7, 3, 2.0, 0.5);
            let trench_field =
                self.ridge
                    .ridged2(wx * 0.0038 - 4.2, wz * 0.0038 + 8.1, 3, 2.0, 0.5);
            let trench = smoothstep(0.58, 0.92, trench_field)
                * (1.0 - shelf)
                * smoothstep(-0.50, -0.12, land_raw);
            (8.5 + shelf * 10.2 + ocean_hills * 2.2 + continent * 2.2 - trench * 6.0)
                .clamp(4.0, SEA_LEVEL as f32 - 0.25)
        } else {
            4.0
        }
    }

    fn shape_badlands(&self, shape: &mut LandShape) -> f32 {
        // Badlands: dry tablelands with steep eroded rims, distinct from dunes.
        let dry_climate = smoothstep(0.10, 0.24, shape.base_temp)
            * smoothstep(-0.015, -0.18, shape.humid_noise)
            * smoothstep(0.45, 0.82, shape.inland);
        let mesa_field = self.strata.fbm2(
            shape.wx * 0.0040 + 7.9,
            shape.wz * 0.0040 - 13.2,
            3,
            2.0,
            0.5,
        );
        let mesa_mask =
            dry_climate * smoothstep(0.02, 0.20, mesa_field + (shape.valley - 0.50) * 0.18);
        if mesa_mask > 0.0 {
            let mesa_warp =
                self.strata
                    .fbm2(shape.wx * 0.013 - 2.7, shape.wz * 0.013 + 5.4, 2, 2.0, 0.5);
            let mesa_top = 37.0 + mesa_warp * 4.5 + (shape.valley - 0.50) * 3.0;
            shape.land_base = mix(shape.land_base, mesa_top, mesa_mask * 0.90);
        }
        mesa_mask
    }

    fn shape_wetlands(&self, shape: &mut LandShape) {
        // Wetlands sit in flat, shallow basins rather than ordinary hills.
        let wetland = smoothstep(-0.08, 0.02, shape.base_temp)
            * (1.0 - smoothstep(0.23, 0.32, shape.base_temp))
            * smoothstep(0.05, 0.22, shape.humid_noise)
            * smoothstep(0.40, 0.76, shape.inland);
        if wetland > 0.0 {
            let marsh_relief = self
                .hills
                .noise2(shape.wx * 0.022 + 5.3, shape.wz * 0.022 - 3.1)
                * 1.25
                + self
                    .detail
                    .noise2(shape.wx * 0.075 - 8.0, shape.wz * 0.075 + 4.0)
                    * 0.35;
            let marsh_floor = SEA_LEVEL as f32 + 3.8 + marsh_relief * 0.9;
            shape.land_base = mix(shape.land_base, marsh_floor, wetland * 0.88);
        }
    }

    fn shape_savanna(&self, shape: &mut LandShape) {
        // Warm semi-arid regions become broad savanna tablelands with inselbergs.
        let savanna = smoothstep(0.06, 0.12, shape.base_temp)
            * (1.0 - smoothstep(0.25, 0.34, shape.base_temp))
            * smoothstep(-0.15, -0.07, shape.humid_noise)
            * (1.0 - smoothstep(0.04, 0.11, shape.humid_noise))
            * smoothstep(0.35, 0.70, shape.inland);
        if savanna > 0.0 {
            let tableland = 29.5
                + shape.rolling * 0.38
                + (shape.valley - 0.50) * 3.2
                + self
                    .detail
                    .noise2(shape.wx * 0.012 + 9.0, shape.wz * 0.012 - 4.0)
                    * 1.2;
            shape.land_base = mix(shape.land_base, tableland, savanna * 0.60);
        }
    }

    fn shape_dunes(&self, shape: &mut LandShape, mesa_mask: f32) {
        let dune_zone = smoothstep(0.12, 0.25, shape.base_temp)
            * smoothstep(-0.02, -0.20, shape.humid_noise)
            * shape.inland
            * (1.0 - mesa_mask);
        if dune_zone > 0.0 {
            let dune = self.hills.noise2(
                shape.wx * 0.028 + shape.wz * 0.008,
                shape.wz * 0.018 - shape.wx * 0.005,
            ) * 3.1
                + self
                    .detail
                    .noise2(shape.wx * 0.082 - 6.0, shape.wz * 0.051 + 9.0)
                    * 0.7;
            shape.land_base += dune * dune_zone;
        }
    }

    fn mountain_uplift(&self, wx: f32, wz: f32, plate: f32, valley: f32, land: f32) -> f32 {
        let mountain_coast = smoothstep(0.24, 0.80, land);
        if mountain_coast > 0.0 {
            let province =
                self.mountain
                    .fbm2(wx * 0.00114 + 14.91, wz * 0.00114 - 11.25, 4, 2.0, 0.52);
            let collision = self
                .plate
                .ridged2(wx * 0.0020 - 17.0, wz * 0.0020 + 9.0, 3, 2.0, 0.5);
            let belt = smoothstep(
                0.015,
                0.225,
                province * 0.82 + plate * 0.30 + (collision - 0.50) * 0.12,
            ) * mountain_coast
                * (0.62 + 0.38 * smoothstep(0.28, 0.76, collision));
            if belt > 0.0 {
                let ru = wx * 0.86 + wz * 0.51;
                let rv = (-wx * 0.51 + wz * 0.86) * 2.10;
                let ridge = self
                    .ridge
                    .ridged2(ru * 0.0035 + 4.4, rv * 0.0035 - 9.1, 5, 2.0, 0.52);
                let folds = self
                    .ridge
                    .ridged2(ru * 0.0092 - 8.0, rv * 0.0092 + 2.0, 4, 2.0, 0.50);
                let crags = self
                    .ridge
                    .ridged2(wx * 0.021 - 8.0, wz * 0.021 + 2.0, 3, 2.0, 0.50);
                let peak =
                    ridge.powf(1.52) * 0.69 + folds.powf(1.82) * 0.21 + crags.powf(2.1) * 0.10;
                let plateau = smoothstep(0.12, 0.38, province) * 3.2;
                belt * (peak * 104.0 + ridge * 9.0 + plateau) * (0.82 + 0.18 * valley)
            } else {
                0.0
            }
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct TerrainSample {
    pub(super) height: f32,
    pub(super) temp: f32,
    pub(super) humid: f32,
}

impl TerrainSample {
    pub(super) fn temperature_at(self, height: f32) -> f32 {
        self.temp + elevation_cooling(self.height) - elevation_cooling(height)
    }

    pub(super) fn humidity_at(self, height: f32) -> f32 {
        self.humid + elevation_drying(self.height) - elevation_drying(height)
    }

    pub(super) fn with_terrain_context(self, height: f32, rain_shadow: f32) -> Self {
        Self {
            height,
            temp: self.temperature_at(height).clamp(-1.0, 0.9),
            humid: (self.humidity_at(height) - rain_shadow.clamp(0.0, 1.0) * 0.16).clamp(-1.0, 1.0),
        }
    }
}

#[inline]
fn elevation_cooling(height: f32) -> f32 {
    (height - SEA_LEVEL as f32).max(0.0) * 0.0114
}

#[inline]
fn elevation_drying(height: f32) -> f32 {
    smoothstep(45.0, 84.0, height) * 0.064
}

// The shoreline stays in the same place, and the curve is the identity both
// inland and offshore. Only the six-block band around sea level is touched
// (maximum correction is about 0.36 block), not ridgelines or valley floors.
#[inline]
fn soften_shore_join(height: f32) -> f32 {
    let offset = height - SEA_LEVEL as f32;
    if offset.abs() >= 3.0 {
        height
    } else {
        let t = offset / 3.0;
        let taper = 1.0 - t * t;
        height - offset * 0.42 * taper * taper
    }
}

#[inline]
pub(super) fn soft_height_ceiling(height: f32) -> f32 {
    const KNEE: f32 = 72.0;
    const LIMIT: f32 = 100.0;
    if height <= KNEE {
        height
    } else {
        KNEE + (LIMIT - KNEE) * (1.0 - (-(height - KNEE) / (LIMIT - KNEE)).exp())
    }
}

#[cfg(test)]
#[path = "terrain/tests.rs"]
mod tests;
