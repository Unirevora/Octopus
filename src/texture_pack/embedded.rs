//! The optional local-only binary atlas. This module is not linked into the
//! distributable build. All bytes here come from the local build output.
use std::collections::HashMap;
use std::str;

use super::{container, decode_texture, TexturePack, GRASS_OVERLAY};

#[cfg(octopus_private_minecraft)]
pub(super) const BUILT_IN: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/private-minecraft.octopack"));

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (part, rest) = input
        .split_at_checked(n)
        .ok_or("内置 Minecraft 贴图数据不完整")?;
    *input = rest;
    Ok(part)
}

pub(super) fn load(mut input: &[u8]) -> Result<TexturePack, String> {
    if take(&mut input, container::MAGIC.len())? != container::MAGIC {
        return Err("内置 Minecraft 贴图数据标识无效".into());
    }
    let version_length = usize::from(take(&mut input, 1)?[0]);
    let version =
        str::from_utf8(take(&mut input, version_length)?).map_err(|_| "Minecraft 版本信息无效")?;
    if version.is_empty() {
        return Err("Minecraft 版本信息为空".into());
    }
    let stored_count = u16::from_le_bytes(take(&mut input, 2)?.try_into().unwrap());
    let mut textures = HashMap::new();
    for _ in 0..stored_count {
        let name_length = usize::from(take(&mut input, 1)?[0]);
        let name =
            str::from_utf8(take(&mut input, name_length)?).map_err(|_| "Minecraft 贴图名称无效")?;
        let len = u32::from_le_bytes(take(&mut input, 4)?.try_into().unwrap()) as usize;
        if len > container::MAX_PNG_BYTES || textures.insert(name, take(&mut input, len)?).is_some()
        {
            return Err(format!("Minecraft 贴图长度或命名无效：{name}"));
        }
    }
    if !input.is_empty() || !textures.contains_key(GRASS_OVERLAY[0]) {
        return Err("Minecraft 贴图数据校验失败".to_string());
    }

    let mut cache = HashMap::new();
    let mut pack = TexturePack::bind(
        format!("Minecraft Java {version}"),
        |pack, aliases, tint| {
            let canonical = *aliases.first()?;
            let name = if textures.contains_key(canonical) {
                canonical
            } else {
                container::legacy_equivalent(canonical)?
            };
            let bytes = *textures.get(name)?;
            *cache
                .entry((name, tint))
                .or_insert_with(|| match decode_texture(bytes) {
                    Ok(mut tile) => {
                        if let Some(color) = tint.color() {
                            tile = tile.tint_grayscale(color);
                        }
                        let idx = pack.tiles.len();
                        pack.tiles.push(tile);
                        Some(idx)
                    }
                    Err(error) => {
                        pack.warnings.push(format!("{name}.png：{error}"));
                        None
                    }
                })
        },
    );
    if pack.missing_faces != 0 || !pack.warnings.is_empty() {
        return Err(format!(
            "内置 Minecraft 共有 {} 个方块面缺失：{}",
            pack.missing_faces,
            pack.warnings.join("；")
        ));
    }
    pack.embedded_version = Some(version.to_owned());
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::*;
    use crate::texture::FaceInfo;
    use crate::texture_pack::{spec::block_spec, FACE_SLOTS};
    use std::collections::BTreeSet;

    fn fixture(omit: Option<&str>) -> Vec<u8> {
        let mut pixels = Vec::new();
        let mut png = png::Encoder::new(&mut pixels, 1, 1);
        png.set_color(png::ColorType::Rgba);
        let mut png = png.write_header().unwrap();
        png.write_image_data(&[98, 65, 41, 255]).unwrap();
        png.finish().unwrap();
        let mut names = BTreeSet::from([GRASS_OVERLAY[0]]);
        for id in 1..BLOCK_COUNT {
            for slot in 0..FACE_SLOTS {
                names.insert(block_spec(id).aliases(slot)[0]);
            }
        }
        if let Some(omission) = omit {
            names.remove(omission);
            names.insert("log_oak_top"); // Legacy alias must not patch a strict atlas.
        }
        let mut bytes = container::MAGIC.to_vec();
        bytes.extend_from_slice(b"\x03qa1");
        bytes.extend_from_slice(&(names.len() as u16).to_le_bytes());
        for name in names {
            bytes.push(name.len() as u8);
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&pixels);
        }
        bytes
    }

    #[test]
    fn every_face_must_be_present_and_canonical_in_an_embedded_edition() {
        let pack = load(&fixture(None)).expect("full coverage");
        let info = pack.info();
        assert_eq!(info.embedded_version.as_deref(), Some("qa1"));
        assert_eq!(info.complete_blocks, usize::from(BLOCK_COUNT) - 1);
        assert_eq!(info.missing_faces, 0);
        assert_eq!(info.external_faces, 0);
        let face = FaceInfo {
            axis: 1,
            neg: false,
        };
        assert!(pack.sample(AIR, face, 0, 0).is_none());
        assert!(pack.sample(EMPTY_SLOT, face, 0, 0).is_none());
        for id in COPPER_ORE..=LAST_BLOCK_ID {
            for axis in 0..3 {
                for neg in [false, true] {
                    let face = FaceInfo { axis, neg };
                    assert!(
                        pack.sample(id, face, 0, 0).is_some(),
                        "ID {id} face {face:?}"
                    );
                }
            }
        }
        let partial = load(&fixture(Some("copper_ore")));
        assert!(partial.err().unwrap().contains("6 个方块面缺失"));
        let partial = load(&fixture(Some("oak_log_top")));
        assert!(partial.err().unwrap().contains("6 个方块面缺失"));
        let older = load(&fixture(Some("poplar_log_top"))).expect("allowed poplar substitution");
        assert_eq!(older.info().missing_faces, 0);
    }
}
