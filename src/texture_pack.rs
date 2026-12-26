use std::collections::HashMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use crate::block::*;
use crate::math::Vec3;
use crate::texture::{FaceInfo, Texel};

#[cfg(any(test, octopus_private_minecraft))]
mod container;
#[cfg(any(test, octopus_private_minecraft))]
mod embedded;
mod spec;
use spec::{block_spec, FACE_SLOTS, GRASS_OVERLAY};

const MAX_TEXTURE_DIMENSION: u32 = 512;
const MAX_ANIMATION_HEIGHT: u32 = 4096;

#[derive(Clone, Debug)]
pub struct PackInfo {
    pub name: String,
    pub embedded_version: Option<String>,
    pub external_faces: usize,
    pub complete_blocks: usize,
    pub loaded_textures: usize,
    pub bound_faces: usize,
    pub missing_faces: usize,
    pub warnings: Vec<String>,
}

pub(crate) struct TextureTile {
    texels: [Texel; 256],
}

impl TextureTile {
    #[inline]
    pub(crate) fn sample(&self, tx: usize, ty: usize) -> Texel {
        self.texels[ty.clamp(0, 15) * 16 + tx.clamp(0, 15)]
    }

    fn tint_grayscale(mut self, tint: Vec3) -> Self {
        let mut chroma_sum = 0.0f32;
        let mut chromatic = 0.0f32;
        let mut count = 0.0f32;
        for texel in &self.texels {
            if texel.alpha <= 0.05 {
                continue;
            }
            let high = texel.color.x.max(texel.color.y).max(texel.color.z);
            let low = texel.color.x.min(texel.color.y).min(texel.color.z);
            let chroma = high - low;
            chroma_sum += chroma;
            if chroma > 0.12 {
                chromatic += 1.0;
            }
            count += 1.0;
        }
        // Vanilla leaf textures are nearly grayscale but can carry slight
        // warm/cool noise and a few saturated accent pixels (jungle leaves has
        // yellow-brown flecks). Judge the texture as a whole instead of
        // rejecting it because of those few pixels; truly colored packs have a
        // much higher average chroma and keep their baked colors.
        if count > 0.0 && chroma_sum / count < 0.085 && chromatic / count < 0.20 {
            for texel in &mut self.texels {
                if texel.alpha <= 0.05 {
                    continue;
                }
                texel.color = Vec3::new(
                    (texel.color.x * tint.x).min(1.0),
                    (texel.color.y * tint.y).min(1.0),
                    (texel.color.z * tint.z).min(1.0),
                );
            }
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tint {
    None,
    Grass,
    OakLeaves,
    SpruceLeaves,
    BirchLeaves,
    JungleLeaves,
    AcaciaLeaves,
    DarkOakLeaves,
    Fern,
    Water,
}

impl Tint {
    fn color(self) -> Option<Vec3> {
        match self {
            Self::None => None,
            Self::Grass => Some(Vec3::new(0.57, 0.74, 0.35)),
            Self::OakLeaves => Some(Vec3::new(0.47, 0.67, 0.18)),
            Self::SpruceLeaves => Some(Vec3::new(0.38, 0.60, 0.38)),
            Self::BirchLeaves => Some(Vec3::new(0.50, 0.65, 0.33)),
            Self::JungleLeaves => Some(Vec3::new(0.30, 0.66, 0.20)),
            Self::AcaciaLeaves => Some(Vec3::new(0.46, 0.55, 0.19)),
            Self::DarkOakLeaves => Some(Vec3::new(0.34, 0.54, 0.22)),
            Self::Fern => Some(Vec3::new(0.43, 0.60, 0.25)),
            Self::Water => Some(Vec3::new(0.25, 0.49, 0.79)),
        }
    }
}

#[inline]
fn tint_for(block: BlockId, slot: usize) -> Tint {
    match (block, slot) {
        (GRASS, 2) => Tint::Grass,
        (LEAVES, _) => Tint::OakLeaves,
        (PINE_LEAVES, _) => Tint::SpruceLeaves,
        (BIRCH_LEAVES, _) => Tint::BirchLeaves,
        (JUNGLE_LEAVES, _) => Tint::JungleLeaves,
        (ACACIA_LEAVES, _) => Tint::AcaciaLeaves,
        (DARK_OAK_LEAVES, _) => Tint::DarkOakLeaves,
        (SHORT_GRASS, _) => Tint::Grass,
        (FERN, _) => Tint::Fern,
        (WATER, _) => Tint::Water,
        _ => Tint::None,
    }
}

pub struct TexturePack {
    name: String,
    embedded_version: Option<String>,
    external_faces: usize,
    tiles: Vec<TextureTile>,
    bindings: Box<[[i16; FACE_SLOTS]; BLOCK_COUNT as usize]>,
    bound_faces: usize,
    missing_faces: usize,
    warnings: Vec<String>,
}

impl TexturePack {
    pub fn load(root: &Path) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!("材质包目录不存在：{}", root.display()));
        }
        let bases: Vec<_> = texture_bases(root)
            .into_iter()
            .filter(|dir| dir.is_dir())
            .collect();
        let name = root
            .file_name()
            .and_then(|part| part.to_str())
            .filter(|part| !part.is_empty())
            .unwrap_or("local")
            .to_string();
        let mut cache: HashMap<(PathBuf, Tint), Option<usize>> = HashMap::new();
        Ok(Self::bind(name, |pack, names, tint| {
            pack.load_first(&bases, names, tint, &mut cache)
        }))
    }

    fn bind(
        name: String,
        mut resolve: impl FnMut(&mut Self, &'static [&'static str], Tint) -> Option<usize>,
    ) -> Self {
        let mut pack = Self {
            name,
            embedded_version: None,
            external_faces: 0,
            tiles: Vec::new(),
            bindings: Box::new([[-1; FACE_SLOTS]; BLOCK_COUNT as usize]),
            bound_faces: 0,
            missing_faces: 0,
            warnings: Vec::new(),
        };
        // Shared alias lists bind once, including their misses in partial packs.
        let mut resolved = HashMap::new();
        let mut rotations = HashMap::new();
        for block in 1..BLOCK_COUNT {
            let spec = block_spec(block);
            for slot in 0..FACE_SLOTS {
                let names = spec.aliases(slot);
                let tint = tint_for(block, slot);
                let tile = *resolved
                    .entry((names, tint))
                    .or_insert_with(|| resolve(&mut pack, names, tint));
                if let Some(tile) = tile {
                    let rotated =
                        beam(block).is_some_and(|(_, axis)| rotate_grain(axis, (slot / 2) as u8));
                    let index = if rotated {
                        *rotations.entry(tile).or_insert_with(|| {
                            let texels = std::array::from_fn(|i| {
                                pack.tiles[tile].sample(i / 16, 15 - i % 16)
                            });
                            let next = pack.tiles.len();
                            pack.tiles.push(TextureTile { texels });
                            next
                        })
                    } else {
                        tile
                    };
                    pack.bindings[block as usize][slot] = index as i16;
                    pack.bound_faces += 1;
                } else {
                    pack.missing_faces += 1;
                }
            }
        }

        if [0, 1, 4, 5]
            .iter()
            .any(|&slot| pack.bindings[GRASS as usize][slot] >= 0)
        {
            if let Some(overlay) = resolve(&mut pack, GRASS_OVERLAY, Tint::Grass) {
                pack.compose_grass_overlay(overlay);
            }
        }
        pack
    }

    fn compose_grass_overlay(&mut self, overlay: usize) {
        let mut baked = [(-1, -1); 4];
        for (used, slot) in [0, 1, 4, 5].into_iter().enumerate() {
            let base = self.bindings[GRASS as usize][slot];
            if base < 0 {
                continue;
            }
            let merged = baked[..used]
                .iter()
                .find(|(source, _)| *source == base)
                .map_or_else(
                    || {
                        let top = &self.tiles[overlay];
                        let bottom = &self.tiles[base as usize];
                        let texels = std::array::from_fn(|i| {
                            let fg = top.texels[i];
                            let bg = bottom.texels[i];
                            let uncovered = bg.alpha * (1.0 - fg.alpha);
                            let alpha = fg.alpha + uncovered;
                            Texel {
                                color: (fg.color * fg.alpha + bg.color * uncovered)
                                    / alpha.max(0.0001),
                                alpha,
                            }
                        });
                        let merged = self.tiles.len() as i16;
                        self.tiles.push(TextureTile { texels });
                        merged
                    },
                    |(_, index)| *index,
                );
            baked[used] = (base, merged);
            self.bindings[GRASS as usize][slot] = merged;
        }
    }

    fn load_first(
        &mut self,
        bases: &[PathBuf],
        names: &'static [&'static str],
        tint: Tint,
        cache: &mut HashMap<(PathBuf, Tint), Option<usize>>,
    ) -> Option<usize> {
        for base in bases {
            for &name in names {
                let path = base.join(format!("{name}.png"));
                if !path.is_file() {
                    continue;
                }
                let key = (path.clone(), tint);
                if let Some(cached) = cache.get(&key) {
                    if let Some(index) = cached {
                        return Some(*index);
                    }
                    continue;
                }
                match File::open(&path)
                    .map_err(|error| format!("无法打开：{error}"))
                    .and_then(|file| decode_texture(BufReader::new(file)))
                {
                    Ok(mut tile) => {
                        if let Some(color) = tint.color() {
                            tile = tile.tint_grayscale(color);
                        }
                        let index = self.tiles.len();
                        self.tiles.push(tile);
                        cache.insert(key, Some(index));
                        return Some(index);
                    }
                    Err(error) => {
                        self.warnings.push(format!("{}：{error}", path.display()));
                        cache.insert(key, None);
                    }
                }
            }
        }
        None
    }

    pub fn load_embedded() -> Result<Option<Self>, String> {
        #[cfg(octopus_private_minecraft)]
        {
            embedded::load(embedded::BUILT_IN).map(Some)
        }
        #[cfg(not(octopus_private_minecraft))]
        {
            Ok(None)
        }
    }

    /// A private edition may layer an explicitly requested pack over the
    /// complete vanilla atlas. Blank/corrupt external faces never reach
    /// the procedural or placeholder sampler.
    pub fn layer_external(&mut self, other: Self) {
        let offset = self.tiles.len();
        self.external_faces = other.bound_faces;
        self.tiles.extend(other.tiles);
        for (base_row, overlay_row) in self.bindings.iter_mut().zip(other.bindings.iter()) {
            for (base, overlay) in base_row.iter_mut().zip(overlay_row) {
                if *overlay >= 0 {
                    debug_assert!(*base >= 0, "embedded base is complete");
                    *base = (offset + *overlay as usize) as i16;
                }
            }
        }
        self.warnings.extend(other.warnings);
    }

    #[inline]
    pub fn sample(&self, block: BlockId, face: FaceInfo, tx: usize, ty: usize) -> Option<Texel> {
        self.tile(block, face).map(|tile| tile.sample(tx, ty))
    }

    #[inline]
    pub(crate) fn tile(&self, block: BlockId, face: FaceInfo) -> Option<&TextureTile> {
        let slot = if shape(block) == Shape::Door {
            // The two door panels occupy different cells but share one catalog ID.
            if state(block) & 8 != 0 {
                2
            } else {
                3
            }
        } else {
            face_slot(face)
        };
        let index = self.bindings.get(canonical(block) as usize)?[slot];
        (index >= 0).then(|| &self.tiles[index as usize])
    }

    #[inline]
    pub fn has_block(&self, block: BlockId) -> bool {
        self.bindings
            .get(canonical(block) as usize)
            .is_some_and(|row| row.iter().any(|&binding| binding >= 0))
    }

    pub fn info(&self) -> PackInfo {
        PackInfo {
            name: self.name.clone(),
            embedded_version: self.embedded_version.clone(),
            external_faces: if self.embedded_version.is_some() {
                self.external_faces
            } else {
                self.bound_faces
            },
            complete_blocks: self
                .bindings
                .iter()
                .filter(|row| row.iter().all(|&tile| tile >= 0))
                .count(),
            loaded_textures: self.tiles.len(),
            bound_faces: self.bound_faces,
            missing_faces: self.missing_faces,
            warnings: self.warnings.clone(),
        }
    }
}

#[inline]
pub(crate) fn face_slot(face: FaceInfo) -> usize {
    face.axis.min(2) as usize * 2 + usize::from(face.neg)
}

pub fn texture_bases(root: &Path) -> Vec<PathBuf> {
    let mut bases = Vec::new();
    for relative in [
        "assets/minecraft/textures/block",
        "assets/minecraft/textures/blocks",
        "textures/block",
        "textures/blocks",
        "block",
        "blocks",
        "assets/minecraft/textures",
        "",
    ] {
        let base = if relative.is_empty() {
            root.to_path_buf()
        } else {
            root.join(relative)
        };
        if !bases.contains(&base) {
            bases.push(base);
        }
    }
    bases
}

pub fn looks_like_pack(root: &Path) -> bool {
    if !root.is_dir() {
        return false;
    }
    texture_bases(root).iter().any(|base| {
        let Ok(entries) = fs::read_dir(base) else {
            return false;
        };
        entries.flatten().any(|entry| {
            let path = entry.path();
            path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        })
    })
}

struct SourceImage<'a> {
    data: &'a [u8],
    stride: usize,
    channels: usize,
}

impl SourceImage<'_> {
    #[inline]
    fn pixel(&self, x: usize, y: usize) -> (Vec3, f32) {
        let offset = y * self.stride + x * self.channels;
        let bytes = &self.data[offset..offset + self.channels];
        match self.channels {
            1 => (
                Vec3::new(
                    bytes[0] as f32 / 255.0,
                    bytes[0] as f32 / 255.0,
                    bytes[0] as f32 / 255.0,
                ),
                1.0,
            ),
            2 => {
                let value = bytes[0] as f32 / 255.0;
                (Vec3::new(value, value, value), bytes[1] as f32 / 255.0)
            }
            3 => (
                Vec3::new(
                    bytes[0] as f32 / 255.0,
                    bytes[1] as f32 / 255.0,
                    bytes[2] as f32 / 255.0,
                ),
                1.0,
            ),
            _ => (
                Vec3::new(
                    bytes[0] as f32 / 255.0,
                    bytes[1] as f32 / 255.0,
                    bytes[2] as f32 / 255.0,
                ),
                bytes[3] as f32 / 255.0,
            ),
        }
    }
}

fn decode_texture(bytes: impl std::io::Read) -> Result<TextureTile, String> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("PNG 信息无效：{error}"))?;
    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
    };
    let animation = width > 0 && height > width && height.is_multiple_of(width);
    let height_limit = if animation {
        MAX_ANIMATION_HEIGHT
    } else {
        MAX_TEXTURE_DIMENSION
    };
    if width == 0 || height == 0 || width > MAX_TEXTURE_DIMENSION || height > height_limit {
        return Err(format!(
            "尺寸 {width}x{height} 无效（上限 {MAX_TEXTURE_DIMENSION}x{height_limit}）"
        ));
    }
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let output = reader
        .next_frame(&mut buffer)
        .map_err(|error| format!("PNG 解码失败：{error}"))?;
    if output.bit_depth != png::BitDepth::Eight {
        return Err(format!("暂不支持 {:?} 位深", output.bit_depth));
    }
    let channels = match output.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => return Err(format!("不支持的像素格式 {other:?}")),
    };
    let width = output.width as usize;
    let height = output.height as usize;
    if output.line_size < width * channels {
        return Err("PNG 行长度无效".to_string());
    }
    // Minecraft-style animated textures are vertical strips; use the first frame.
    let frame_height = if height > width && height.is_multiple_of(width) {
        width
    } else {
        height
    };
    let source = SourceImage {
        data: &buffer,
        stride: output.line_size,
        channels,
    };
    let mut texels = [Texel {
        color: Vec3::ZERO,
        alpha: 0.0,
    }; 256];
    if width == 16 && frame_height == 16 {
        for y in 0..16 {
            for x in 0..16 {
                let (color, alpha) = source.pixel(x, y);
                texels[y * 16 + x] = Texel { color, alpha };
            }
        }
    } else if width >= 16 && frame_height >= 16 {
        for y in 0..16 {
            let y0 = y * frame_height / 16;
            let y1 = ((y + 1) * frame_height / 16).max(y0 + 1);
            for x in 0..16 {
                let x0 = x * width / 16;
                let x1 = ((x + 1) * width / 16).max(x0 + 1);
                let mut weighted = Vec3::ZERO;
                let mut alpha_sum = 0.0;
                let mut count = 0.0f32;
                for sy in y0..y1.min(frame_height) {
                    for sx in x0..x1.min(width) {
                        let (color, alpha) = source.pixel(sx, sy);
                        weighted += color * alpha;
                        alpha_sum += alpha;
                        count += 1.0;
                    }
                }
                let alpha = alpha_sum / count.max(1.0);
                let color = if alpha_sum > 0.0 {
                    weighted / alpha_sum
                } else {
                    Vec3::ZERO
                };
                texels[y * 16 + x] = Texel { color, alpha };
            }
        }
    } else {
        for y in 0..16 {
            let sy = (((y as f32 + 0.5) * frame_height as f32 / 16.0).floor() as usize)
                .min(frame_height - 1);
            for x in 0..16 {
                let sx = (((x as f32 + 0.5) * width as f32 / 16.0).floor() as usize).min(width - 1);
                let (color, alpha) = source.pixel(sx, sy);
                texels[y * 16 + x] = Texel { color, alpha };
            }
        }
    }
    Ok(TextureTile { texels })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    const TOP: FaceInfo = FaceInfo {
        axis: 1,
        neg: false,
    };
    const SIDE: FaceInfo = FaceInfo {
        axis: 2,
        neg: false,
    };

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "octopus-pack-{tag}-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_png(path: &Path, width: u32, height: u32, pixel: impl Fn(usize, usize) -> [u8; 4]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let file = File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height as usize {
            for x in 0..width as usize {
                data.extend_from_slice(&pixel(x, y));
            }
        }
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn loads_modern_legacy_and_flat_pngs_with_fallback() {
        let root = TempDirectory::new("formats");
        let modern = root.0.join("assets/minecraft/textures/block");
        write_png(&modern.join("grass_block_top.png"), 16, 16, |_, _| {
            [255, 0, 0, 255]
        });
        write_png(&modern.join("grass_block_side.png"), 16, 16, |x, y| {
            if (x, y) == (8, 8) {
                [0, 0, 0, 0]
            } else {
                [0, 128, 255, 200]
            }
        });
        write_png(
            &root.0.join("assets/minecraft/textures/blocks/stone.png"),
            16,
            16,
            |_, _| [0, 255, 0, 255],
        );
        write_png(&root.0.join("oak_planks.png"), 16, 16, |_, _| {
            [255, 255, 0, 255]
        });
        let pack = TexturePack::load(&root.0).unwrap();
        assert!(pack.tile(GRASS, TOP).is_some());
        assert!(pack.tile(GRASS, FaceInfo { axis: 1, neg: true }).is_none());
        let top = pack.sample(GRASS, TOP, 3, 4).unwrap();
        assert!(close(top.color.x, 1.0) && close(top.color.y, 0.0));
        let side = pack.sample(GRASS, SIDE, 8, 8).unwrap();
        assert_eq!(side.alpha, 0.0);
        let side_visible = pack.sample(GRASS, SIDE, 2, 3).unwrap();
        assert!(close(side_visible.color.z, 1.0));
        assert!(close(side_visible.alpha, 200.0 / 255.0));
        let stone = pack.sample(STONE, SIDE, 0, 0).unwrap();
        assert!(close(stone.color.y, 1.0));
        let planks = pack.sample(PLANKS, SIDE, 0, 0).unwrap();
        assert!(close(planks.color.x, 1.0) && close(planks.color.y, 1.0));
        assert!(pack.sample(SAND, SIDE, 0, 0).is_none());
        let info = pack.info();
        assert!(info.loaded_textures >= 4);
        assert!(info.bound_faces >= 6);
        assert!(info.missing_faces > 0);
        assert_eq!(
            info.bound_faces + info.missing_faces,
            (BLOCK_COUNT as usize - 1) * FACE_SLOTS
        );
    }

    #[test]
    fn every_block_has_texture_names_for_all_faces() {
        for block in 1..BLOCK_COUNT {
            let spec = block_spec(block);
            for slot in 0..FACE_SLOTS {
                assert!(
                    !spec.aliases(slot).is_empty(),
                    "block {block} slot {slot} has no texture name"
                );
            }
        }
    }

    #[test]
    fn colored_blocks_map_modern_and_legacy_texture_names() {
        let wools: &[(BlockId, &str, &str)] = &[
            (ORANGE_WOOL, "orange_wool", "wool_colored_orange"),
            (MAGENTA_WOOL, "magenta_wool", "wool_colored_magenta"),
            (
                LIGHT_BLUE_WOOL,
                "light_blue_wool",
                "wool_colored_light_blue",
            ),
            (YELLOW_WOOL, "yellow_wool", "wool_colored_yellow"),
            (LIME_WOOL, "lime_wool", "wool_colored_lime"),
            (PINK_WOOL, "pink_wool", "wool_colored_pink"),
            (GRAY_WOOL, "gray_wool", "wool_colored_gray"),
            (LIGHT_GRAY_WOOL, "light_gray_wool", "wool_colored_silver"),
            (CYAN_WOOL, "cyan_wool", "wool_colored_cyan"),
            (PURPLE_WOOL, "purple_wool", "wool_colored_purple"),
            (BROWN_WOOL, "brown_wool", "wool_colored_brown"),
            (GREEN_WOOL, "green_wool", "wool_colored_green"),
            (BLACK_WOOL, "black_wool", "wool_colored_black"),
        ];
        for &(block, modern, legacy) in wools {
            let spec = block_spec(block);
            for slot in 0..FACE_SLOTS {
                assert_eq!(spec.aliases(slot), &[modern, legacy], "block {block}");
            }
        }

        let glasses: &[(BlockId, &str, &str)] = &[
            (WHITE_STAINED_GLASS, "white_stained_glass", "glass_white"),
            (ORANGE_STAINED_GLASS, "orange_stained_glass", "glass_orange"),
            (
                MAGENTA_STAINED_GLASS,
                "magenta_stained_glass",
                "glass_magenta",
            ),
            (
                LIGHT_BLUE_STAINED_GLASS,
                "light_blue_stained_glass",
                "glass_light_blue",
            ),
            (YELLOW_STAINED_GLASS, "yellow_stained_glass", "glass_yellow"),
            (LIME_STAINED_GLASS, "lime_stained_glass", "glass_lime"),
            (PINK_STAINED_GLASS, "pink_stained_glass", "glass_pink"),
            (GRAY_STAINED_GLASS, "gray_stained_glass", "glass_gray"),
            (
                LIGHT_GRAY_STAINED_GLASS,
                "light_gray_stained_glass",
                "glass_silver",
            ),
            (CYAN_STAINED_GLASS, "cyan_stained_glass", "glass_cyan"),
            (PURPLE_STAINED_GLASS, "purple_stained_glass", "glass_purple"),
            (BLUE_STAINED_GLASS, "blue_stained_glass", "glass_blue"),
            (BROWN_STAINED_GLASS, "brown_stained_glass", "glass_brown"),
            (GREEN_STAINED_GLASS, "green_stained_glass", "glass_green"),
            (RED_STAINED_GLASS, "red_stained_glass", "glass_red"),
            (BLACK_STAINED_GLASS, "black_stained_glass", "glass_black"),
        ];
        for &(block, modern, legacy) in glasses {
            let spec = block_spec(block);
            for slot in 0..FACE_SLOTS {
                assert_eq!(spec.aliases(slot), &[modern, legacy], "block {block}");
            }
        }
    }

    #[test]
    fn loads_colored_wool_and_stained_glass_textures() {
        let root = TempDirectory::new("colored");
        let modern = root.0.join("assets/minecraft/textures/block");
        write_png(&modern.join("orange_wool.png"), 1, 1, |_, _| {
            [255, 128, 0, 255]
        });
        write_png(
            &modern.join("light_gray_stained_glass.png"),
            1,
            1,
            |_, _| [200, 200, 200, 180],
        );
        write_png(&root.0.join("wool_colored_silver.png"), 1, 1, |_, _| {
            [170, 170, 170, 255]
        });
        write_png(&root.0.join("glass_gray.png"), 1, 1, |_, _| {
            [90, 90, 90, 180]
        });
        let pack = TexturePack::load(&root.0).unwrap();

        let orange = pack.sample(ORANGE_WOOL, SIDE, 0, 0).unwrap();
        assert!(close(orange.color.x, 1.0) && close(orange.color.y, 128.0 / 255.0));
        let light_gray_glass = pack.sample(LIGHT_GRAY_STAINED_GLASS, TOP, 0, 0).unwrap();
        assert!(close(light_gray_glass.alpha, 180.0 / 255.0));
        let silver_wool = pack.sample(LIGHT_GRAY_WOOL, SIDE, 0, 0).unwrap();
        assert!(close(silver_wool.color.x, 170.0 / 255.0));
        let gray_glass = pack.sample(GRAY_STAINED_GLASS, SIDE, 0, 0).unwrap();
        assert!(close(gray_glass.color.x, 90.0 / 255.0));
    }

    #[test]
    fn vanilla_grass_combines_tinted_overlay_and_bare_side() {
        let root = TempDirectory::new("grass-overlay");
        write_png(&root.0.join("grass_block_side.png"), 16, 16, |_, _| {
            [151, 89, 47, 255]
        });
        write_png(
            &root.0.join("grass_block_side_overlay.png"),
            16,
            16,
            |_, y| {
                if y < 4 {
                    [200, 200, 200, 255]
                } else {
                    [200, 200, 200, 0]
                }
            },
        );
        let pack = TexturePack::load(&root.0).unwrap();
        let fringe = pack.sample(GRASS, SIDE, 0, 2).unwrap();
        let dirt = pack.sample(GRASS, SIDE, 0, 8).unwrap();
        assert!(close(fringe.color.y, 200.0 / 255.0 * 0.74));
        assert!(fringe.color.y > fringe.color.x && fringe.color.x > fringe.color.z);
        assert!(close(dirt.color.x, 151.0 / 255.0));
        assert!(close(dirt.color.y, 89.0 / 255.0));
        assert!(close(dirt.color.z, 47.0 / 255.0));
        assert_eq!(fringe.alpha, 1.0);
        assert_eq!(dirt.alpha, 1.0);
    }

    #[test]
    fn vanilla_direction_uses_plain_pumpkin_and_flowing_water_sides() {
        let root = TempDirectory::new("vanilla-directions");
        for (name, pixel) in [
            ("pumpkin_side", [177, 83, 5, 255]),
            ("carved_pumpkin", [10, 56, 12, 255]),
            ("crafting_table_front", [0, 255, 0, 255]),
            ("crafting_table_side", [255, 0, 0, 255]),
            ("water_still", [0, 0, 255, 181]),
        ] {
            write_png(&root.0.join(format!("{name}.png")), 16, 16, |_, _| pixel);
        }
        // A wider Minecraft animation strip still has 32x32 frames.
        write_png(&root.0.join("water_flow.png"), 32, 1024, |_, y| {
            if y < 32 {
                [0, 255, 0, 140]
            } else {
                [255, 0, 0, 158]
            }
        });

        let pack = TexturePack::load(&root.0).unwrap();
        assert!(close(
            pack.sample(PUMPKIN, SIDE, 6, 4).unwrap().color.x,
            177.0 / 255.0
        ));
        let north = FaceInfo { axis: 2, neg: true };
        let west = FaceInfo { axis: 0, neg: true };
        for face in [north, west] {
            assert!(close(
                pack.sample(CRAFTING_TABLE, face, 4, 5).unwrap().color.y,
                1.0
            ));
        }
        assert!(close(
            pack.sample(CRAFTING_TABLE, SIDE, 4, 5).unwrap().color.x,
            1.0
        ));
        assert!(close(pack.sample(WATER, TOP, 4, 5).unwrap().color.z, 1.0));
        let flow = pack.sample(WATER, SIDE, 4, 5).unwrap();
        assert!(close(flow.color.y, 1.0));
        assert!(close(flow.alpha, 140.0 / 255.0));
    }

    #[test]
    fn uses_first_animation_frame_and_skips_corrupt_pngs() {
        let root = TempDirectory::new("animation");
        let modern = root.0.join("assets/minecraft/textures/block");
        fs::create_dir_all(&modern).unwrap();
        fs::write(modern.join("stone.png"), b"not a png").unwrap();
        write_png(
            &root.0.join("assets/minecraft/textures/blocks/stone.png"),
            16,
            16,
            |_, _| [10, 20, 30, 255],
        );
        write_png(&root.0.join("water_still.png"), 16, 32, |_, y| {
            if y < 16 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        });
        let pack = TexturePack::load(&root.0).unwrap();
        let stone = pack.sample(STONE, SIDE, 2, 2).unwrap();
        assert!(close(stone.color.x, 10.0 / 255.0));
        let water_first = pack.sample(WATER, SIDE, 0, 15).unwrap();
        assert!(close(water_first.color.x, 1.0) && close(water_first.color.z, 0.0));
        assert!(pack
            .info()
            .warnings
            .iter()
            .any(|line| line.contains("stone.png")));
    }

    #[test]
    fn resamples_larger_textures_without_losing_alpha() {
        let root = TempDirectory::new("resize");
        write_png(&root.0.join("dirt.png"), 32, 32, |x, _| {
            if x < 16 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        let pack = TexturePack::load(&root.0).unwrap();
        let left = pack.sample(DIRT, SIDE, 0, 0).unwrap();
        let right = pack.sample(DIRT, SIDE, 15, 0).unwrap();
        assert!(close(left.color.x, 1.0) && close(left.alpha, 1.0));
        assert_eq!(right.alpha, 0.0);
    }

    #[test]
    fn binds_expansion_pillars_logs_and_plain_material_pack_faces() {
        let root = TempDirectory::new("material-faces");
        let modern = root.0.join("assets/minecraft/textures/block");
        let red = [255, 0, 0, 255];
        let blue = [0, 0, 255, 255];
        for (name, color) in [
            ("quartz_pillar", red),
            ("quartz_pillar_top", blue),
            ("cherry_log", red),
            ("cherry_log_top", blue),
            ("black_terracotta", blue),
        ] {
            write_png(&modern.join(format!("{name}.png")), 1, 1, |_, _| color);
        }
        let pack = TexturePack::load(&root.0).unwrap();
        for block in [QUARTZ_PILLAR, CHERRY_LOG] {
            assert!(close(pack.sample(block, SIDE, 3, 5).unwrap().color.x, 1.0));
            assert!(close(pack.sample(block, TOP, 3, 5).unwrap().color.z, 1.0));
        }
        assert!(close(
            pack.sample(BLACK_TERRACOTTA, SIDE, 3, 5).unwrap().color.z,
            1.0
        ));
        assert!(pack.sample(CALCITE, SIDE, 3, 5).is_none());
    }

    #[test]
    fn stateful_shapes_share_base_tiles_but_keep_distinct_door_panels() {
        let root = TempDirectory::new("shaped");
        for (name, rgba) in [
            ("oak_planks", [255, 0, 0, 255]),
            ("oak_door_bottom", [0, 255, 0, 255]),
            ("oak_door_top", [0, 0, 255, 255]),
            ("oak_trapdoor", [96, 0, 0, 255]),
            ("red_stained_glass", [255, 0, 0, 73]),
            ("red_stained_glass_pane_top", [0, 0, 255, 255]),
            ("iron_bars", [32, 32, 32, 0]),
        ] {
            write_png(&root.0.join(format!("{name}.png")), 16, 16, |_, _| rgba);
        }
        let pack = TexturePack::load(&root.0).unwrap();
        let tile = |id, face| pack.sample(id, face, 4, 7).unwrap();
        for id in [OAK_SLAB, OAK_STAIRS, OAK_FENCE, OAK_FENCE_GATE] {
            assert_eq!(tile(with_state(id, 7), SIDE).color.x, 1.);
        }
        for flags in 0..=31 {
            let id = with_state(OAK_DOOR, flags);
            assert!(pack.has_block(id));
            let color = tile(id, SIDE).color;
            assert_eq!(color.z, if flags & 8 != 0 { 1. } else { 0. });
            assert_eq!(color.y, if flags & 8 != 0 { 0. } else { 1. });
        }
        assert!(close(
            tile(with_state(OAK_TRAPDOOR, 15), SIDE).color.x,
            96. / 255.
        ));
        assert!(close(
            tile(with_state(RED_STAINED_GLASS_PANE, 1), SIDE).alpha,
            73. / 255.
        ));
        assert_eq!(tile(with_state(RED_STAINED_GLASS_PANE, 1), TOP).color.z, 1.);
        assert_eq!(tile(IRON_BARS, SIDE).alpha, 0.);
    }

    #[test]
    fn horizontal_beams_rotate_custom_tiles_and_position_their_ends() {
        let root = TempDirectory::new("beams");
        write_png(&root.0.join("oak_log.png"), 16, 16, |x, _| {
            [x as u8 * 17, 0, 0, 255]
        });
        write_png(&root.0.join("oak_log_top.png"), 16, 16, |_, _| {
            [0, 255, 0, 255]
        });
        let pack = TexturePack::load(&root.0).unwrap();
        for (id, axis) in [(OAK_LOG_X, 0), (OAK_LOG_Z, 2)] {
            for normal in 0..3 {
                for neg in [false, true] {
                    let face = FaceInfo { axis: normal, neg };
                    let color = pack.sample(id, face, 3, 12).unwrap().color;
                    if normal == axis {
                        assert!(close(color.y, 1.0));
                    } else {
                        let rotated = normal != 1 || axis == 0;
                        assert!(close(color.x, if rotated { 0.8 } else { 0.2 }));
                    }
                }
            }
        }
        assert!(close(
            pack.sample(OAK_WOOD, TOP, 3, 12).unwrap().color.x,
            0.2
        ));
    }

    #[test]
    fn building_expansion_loads_directional_trim_and_highest_id_from_pack() {
        let root = TempDirectory::new("trim-faces");
        let modern = root.0.join("assets/minecraft/textures/block");
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        let blue = [0, 0, 255, 255];
        for (name, color) in [
            ("sandstone_top", blue),
            ("cut_sandstone", red),
            ("stripped_oak_log", green),
            ("stripped_oak_log_top", blue),
            ("chiseled_bookshelf_occupied", green),
            ("chiseled_bookshelf_empty", red),
            ("chiseled_bookshelf_side", blue),
            ("black_glazed_terracotta", green),
            ("copper_ore", blue),
            ("redstone_ore", red),
            ("barrel_top", green),
            ("barrel_side", blue),
            ("oxidized_copper_bulb_lit", red),
            ("oxidized_copper_bulb", green),
        ] {
            write_png(&modern.join(format!("{name}.png")), 1, 1, |_, _| color);
        }

        let pack = TexturePack::load(&root.0).unwrap();
        assert!(close(pack.sample(192, TOP, 0, 0).unwrap().color.z, 1.0));
        assert!(close(pack.sample(192, SIDE, 0, 0).unwrap().color.x, 1.0));
        assert!(close(pack.sample(205, TOP, 0, 0).unwrap().color.z, 1.0));
        assert!(close(pack.sample(205, SIDE, 0, 0).unwrap().color.y, 1.0));
        assert!(close(pack.sample(234, SIDE, 0, 0).unwrap().color.x, 1.0));
        assert!(close(pack.sample(254, SIDE, 0, 0).unwrap().color.y, 1.0));
        assert!(close(
            pack.sample(COPPER_ORE, SIDE, 0, 0).unwrap().color.z,
            1.0
        ));
        assert!(close(
            pack.sample(REDSTONE_ORE, SIDE, 0, 0).unwrap().color.x,
            1.0
        ));
        assert!(close(pack.sample(BARREL, TOP, 0, 0).unwrap().color.y, 1.0));
        assert!(close(pack.sample(BARREL, SIDE, 0, 0).unwrap().color.z, 1.0));
        assert!(close(
            pack.sample(OXIDIZED_COPPER_BULB, SIDE, 0, 0)
                .unwrap()
                .color
                .x,
            1.0
        ));
        assert!(pack.sample(EMPTY_SLOT, SIDE, 0, 0).is_none());
    }

    #[test]
    fn detects_resource_pack_and_flat_directories() {
        let root = TempDirectory::new("detect");
        assert!(!looks_like_pack(&root.0));
        write_png(
            &root.0.join("assets/minecraft/textures/block/stone.png"),
            1,
            1,
            |_, _| [1, 2, 3, 255],
        );
        assert!(looks_like_pack(&root.0));
        let flat = TempDirectory::new("detect-flat");
        write_png(&flat.0.join("dirt.png"), 1, 1, |_, _| [1, 2, 3, 255]);
        assert!(looks_like_pack(&flat.0));
    }

    #[test]
    fn tints_grayscale_grass_and_leaves_but_keeps_colored_packs() {
        let root = TempDirectory::new("tint");
        write_png(&root.0.join("grass_block_top.png"), 16, 16, |_, _| {
            [200, 200, 200, 255]
        });
        write_png(&root.0.join("oak_leaves.png"), 16, 16, |x, y| {
            if (x + y) % 4 == 0 {
                [180, 180, 180, 0]
            } else {
                [180, 180, 180, 255]
            }
        });
        write_png(&root.0.join("sand.png"), 16, 16, |_, _| [10, 200, 30, 255]);
        write_png(&root.0.join("jungle_leaves.png"), 16, 16, |x, y| {
            if (x + y) % 5 == 0 {
                [158, 154, 144, 0]
            } else if x == 3 && y == 5 {
                [222, 194, 95, 255]
            } else {
                [158, 154, 144, 255]
            }
        });
        let pack = TexturePack::load(&root.0).unwrap();
        let grass = pack.sample(GRASS, TOP, 0, 0).unwrap();
        assert!(grass.color.y > grass.color.x && grass.color.x > grass.color.z);
        let leaves = pack.sample(LEAVES, SIDE, 0, 0).unwrap();
        assert_eq!(leaves.alpha, 0.0);
        let leaves_solid = pack.sample(LEAVES, SIDE, 1, 0).unwrap();
        assert!(leaves_solid.color.y > leaves_solid.color.x);
        let sand = pack.sample(SAND, SIDE, 0, 0).unwrap();
        assert!(close(sand.color.x, 10.0 / 255.0));
        assert!(close(sand.color.y, 200.0 / 255.0));
        assert!(close(sand.color.z, 30.0 / 255.0));
        let jungle = pack.sample(JUNGLE_LEAVES, SIDE, 1, 0).unwrap();
        assert!(jungle.color.y > jungle.color.x * 1.5);
        assert!(jungle.color.y > jungle.color.z * 1.8);
        let jungle_accent = pack.sample(JUNGLE_LEAVES, SIDE, 3, 5).unwrap();
        assert!(jungle_accent.color.y > jungle_accent.color.x * 1.5);
        assert!(jungle_accent.color.y > jungle_accent.color.z * 1.8);

        let colored_root = TempDirectory::new("tint-colored");
        write_png(&colored_root.0.join("jungle_leaves.png"), 16, 16, |_, _| {
            [30, 180, 60, 255]
        });
        let colored_pack = TexturePack::load(&colored_root.0).unwrap();
        let colored_jungle = colored_pack.sample(JUNGLE_LEAVES, SIDE, 0, 0).unwrap();
        assert!(close(colored_jungle.color.x, 30.0 / 255.0));
        assert!(close(colored_jungle.color.y, 180.0 / 255.0));
        assert!(close(colored_jungle.color.z, 60.0 / 255.0));

        let mixed_root = TempDirectory::new("tint-mixed");
        write_png(&mixed_root.0.join("jungle_leaves.png"), 16, 16, |x, y| {
            if (x + y) % 4 == 0 {
                [158, 154, 144, 255]
            } else {
                [30, 180, 60, 255]
            }
        });
        let mixed_pack = TexturePack::load(&mixed_root.0).unwrap();
        let mixed_jungle = mixed_pack.sample(JUNGLE_LEAVES, SIDE, 1, 0).unwrap();
        assert!(close(mixed_jungle.color.x, 30.0 / 255.0));
        assert!(close(mixed_jungle.color.y, 180.0 / 255.0));
        assert!(close(mixed_jungle.color.z, 60.0 / 255.0));
    }
}
