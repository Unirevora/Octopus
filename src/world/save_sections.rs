//! Version 5 divides the flat map into independently compressed 64 KiB sections.
//! A worker owns the last committed image. An edit copies only touched sections,
//! so a failed write can drop the candidate without undoing any mutations.
use std::io;
use std::sync::Arc;

use super::save::{decode_save_blocks, encode_save_blocks, invalid_data};
use super::{
    ExtendedBlocks, World, EXTENDED, RIVER_BIOME_THRESHOLD, SHADOW_CELLS, WORLD_X, WORLD_Y, WORLD_Z,
};
use crate::block::{is_valid_id, BlockId};

const SIZE: usize = 1 << 16;
const COUNT: usize = WORLD_X * WORLD_Y * WORLD_Z;
const _: () = assert!(COUNT.is_multiple_of(SIZE));

#[derive(Clone)]
pub(crate) struct SaveSections {
    chunks: Vec<Arc<[u8]>>,
    climate: Arc<[u8]>,
}

const RIVER_BYTES: usize = WORLD_X * WORLD_Z / 8;
// Climate is immutable for the life of a world. Rebuilding it from the
// player's blocks would turn rooftops with pools into river valleys.
pub(crate) struct WorldSnapshot {
    blocks: Arc<Vec<u8>>,
    extended: ExtendedBlocks,
    climate: Arc<[u8]>,
}

impl World {
    pub(crate) fn snapshot(&self) -> WorldSnapshot {
        WorldSnapshot {
            blocks: self.blocks.snapshot(),
            extended: self.extended.clone(),
            climate: self.encode_climate(),
        }
    }

    pub(super) fn encode_climate(&self) -> Arc<[u8]> {
        let mut climate = Vec::with_capacity(RIVER_BYTES + SHADOW_CELLS * 4);
        for flows in self.rivers.as_chunks::<8>().0 {
            let mut mask = 0;
            for (bit, &flow) in flows.iter().enumerate() {
                mask |= u8::from(flow > RIVER_BIOME_THRESHOLD) << bit;
            }
            climate.push(mask);
        }
        for value in &self.rain_shadow {
            climate.extend_from_slice(&value.to_le_bytes());
        }
        // v4 maps have no orographic data. A zero-filled field preserves that fallback.
        climate.resize(RIVER_BYTES + SHADOW_CELLS * 4, 0);
        climate.into()
    }
}

// Length equal to SIZE denotes raw bytes. RLE is always strictly shorter.
// Each 0xff marker consumes one additional little-endian ID, in cell order.
fn encode(bytes: &[u8], extended: &ExtendedBlocks, offset: usize) -> Arc<[u8]> {
    let (_, payload) = encode_save_blocks(bytes);
    let mut section = Vec::with_capacity(4 + payload.len());
    section.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    section.extend(payload);
    if bytes.contains(&EXTENDED) {
        for (index, &raw) in bytes.iter().enumerate() {
            if raw == EXTENDED {
                section.extend_from_slice(&extended.get(offset + index).to_le_bytes());
            }
        }
    }
    section.into()
}

fn decode(input: &mut &[u8], extended: &mut ExtendedBlocks, offset: usize) -> io::Result<Vec<u8>> {
    let len = input
        .split_off(..4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
        .filter(|&n| n > 0 && n <= SIZE)
        .ok_or_else(|| invalid_data("存档分段长度无效"))?;
    let encoded = input
        .split_off(..len)
        .ok_or_else(|| invalid_data("方块分段不完整"))?;
    let bytes = decode_save_blocks(u8::from(len != SIZE), encoded, SIZE)?;
    if bytes.contains(&EXTENDED) {
        for (index, &raw) in bytes.iter().enumerate() {
            if raw == EXTENDED {
                let id = input
                    .split_off(..2)
                    .map(|bytes| BlockId::from_le_bytes(bytes.try_into().unwrap()))
                    .filter(|&id| id >= BlockId::from(EXTENDED) && is_valid_id(id))
                    .ok_or_else(|| invalid_data("扩展方块 ID 无效"))?;
                extended.insert(offset + index, id);
            }
        }
    }
    Ok(bytes)
}

impl SaveSections {
    pub(crate) fn from_snapshot(snapshot: &WorldSnapshot) -> io::Result<Self> {
        Self::new(
            &snapshot.blocks,
            &snapshot.extended,
            Arc::clone(&snapshot.climate),
        )
    }

    pub(super) fn new(
        bytes: &[u8],
        extended: &ExtendedBlocks,
        climate: Arc<[u8]>,
    ) -> io::Result<Self> {
        if bytes.len() != COUNT || climate.len() != RIVER_BYTES + SHADOW_CELLS * 4 {
            return Err(invalid_data("完整存档快照尺寸不正确"));
        }
        let chunks = bytes
            .as_chunks::<SIZE>()
            .0
            .iter()
            .enumerate()
            .map(|(i, chunk)| encode(chunk, extended, i * SIZE))
            .collect();
        Ok(Self { chunks, climate })
    }

    pub(crate) fn patched(&self, edits: &[(u32, BlockId)]) -> io::Result<Self> {
        let mut edits = edits.to_vec();
        // Stable order matters when several updates target the same cell.
        edits.sort_by_key(|&(cell, _)| cell as usize / SIZE);
        let mut next = self.clone();
        for group in edits.chunk_by(|a, b| a.0 as usize / SIZE == b.0 as usize / SIZE) {
            let i = group[0].0 as usize / SIZE;
            let section = next
                .chunks
                .get_mut(i)
                .ok_or_else(|| invalid_data("增量方块索引越界"))?;
            let mut extended = ExtendedBlocks::default();
            let mut bytes = decode(&mut section.as_ref(), &mut extended, 0)?;
            for &(cell, id) in group {
                if !is_valid_id(id) {
                    return Err(invalid_data("增量方块 ID 无效"));
                }
                let index = cell as usize % SIZE;
                bytes[index] = if id >= BlockId::from(EXTENDED) {
                    extended.insert(index, id);
                    EXTENDED
                } else {
                    id as u8
                };
            }
            *section = encode(&bytes, &extended, 0);
        }
        Ok(next)
    }

    pub(super) fn unpack(seed: u64, mut payload: &[u8]) -> io::Result<World> {
        let river_mask = payload
            .split_off(..RIVER_BYTES)
            .ok_or_else(|| invalid_data("缺少河道数据"))?;
        let shadow = payload
            .split_off(..SHADOW_CELLS * 4)
            .ok_or_else(|| invalid_data("缺少雨影数据"))?;
        let rain_shadow: Vec<_> = shadow
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&v| f32::from_le_bytes(v))
            .collect();
        if rain_shadow.iter().any(|value| !(0.0..=1.0).contains(value)) {
            return Err(invalid_data("雨影数据无效"));
        }
        let rivers = river_mask
            .iter()
            .flat_map(|&mask| (0..8).map(move |bit| ((mask >> bit) & 1) as f32))
            .collect();
        let mut extended = ExtendedBlocks::default();
        let mut bytes = Vec::with_capacity(COUNT);
        for start in (0..COUNT).step_by(SIZE) {
            bytes.extend(decode(&mut payload, &mut extended, start)?);
        }
        if !payload.is_empty() {
            return Err(invalid_data("存档分段包含多余数据"));
        }
        Ok(World::loaded(seed, bytes, extended, rivers, rain_shadow))
    }

    pub(super) fn size(&self) -> usize {
        self.climate.len() + self.chunks.iter().map(|s| s.len()).sum::<usize>()
    }

    pub(super) fn append_to(&self, output: &mut Vec<u8>) {
        output.extend_from_slice(&self.climate);
        for section in &self.chunks {
            output.extend_from_slice(section);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{AIR, EMPTY_SLOT, LAST_BLOCK_ID, STONE};

    #[test]
    fn only_touched_sections_are_reencoded_and_repeated_writes_keep_order() {
        let a = encode(&vec![0; SIZE], &ExtendedBlocks::default(), 0);
        let base = SaveSections {
            chunks: vec![a.clone(), a.clone(), a],
            climate: Arc::from([]),
        };
        let next = base
            .patched(&[(65535, STONE), (65536, LAST_BLOCK_ID), (65535, 255)])
            .unwrap();
        assert!(Arc::ptr_eq(&next.chunks[2], &base.chunks[2]));
        let mut ext = ExtendedBlocks::default();
        for (i, section) in next.chunks[..2].iter().enumerate() {
            let _ = decode(&mut section.as_ref(), &mut ext, SIZE * i).unwrap();
        }
        assert_eq!((ext.get(65535), ext.get(65536)), (255, LAST_BLOCK_ID));
        let cleared = next.patched(&[(65535, AIR)]).unwrap();
        assert_eq!(cleared.chunks[0], base.chunks[0]);
        assert!(next.patched(&[(0, EMPTY_SLOT)]).is_err());
        assert!(next.patched(&[(u32::MAX, STONE)]).is_err());
        let mut bad = next.chunks[0].to_vec();
        bad.pop();
        assert!(decode(&mut bad.as_slice(), &mut ext, 0).is_err());
    }
}

#[cfg(test)]
mod model_roundtrip {
    use super::*;
    use crate::block::*;

    #[test]
    fn shape_states_are_world_data_but_pick_items_are_canonical() {
        let ids = [
            with_state(OAK_STAIRS, 7),
            with_state(OAK_DOOR, 23),
            with_state(OAK_DOOR, 31),
            with_state(GLASS_PANE, 1),
            with_state(OAK_TRAPDOOR, 15),
            with_state(OAK_SLAB, 1),
            with_state(OAK_FENCE_GATE, 5),
            OAK_FENCE,
            COBBLESTONE_WALL,
        ];
        let base = SaveSections {
            chunks: vec![encode(&vec![0; SIZE], &ExtendedBlocks::default(), 0)],
            climate: Arc::from([]),
        };
        let edits: Vec<_> = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (i as u32, id))
            .collect();
        let changed = base.patched(&edits).unwrap();
        let mut extra = ExtendedBlocks::default();
        let cells = decode(&mut changed.chunks[0].as_ref(), &mut extra, 0).unwrap();
        for (i, id) in ids.into_iter().enumerate() {
            assert_eq!(cells[i], EXTENDED);
            assert_eq!(extra.get(i), id);
            assert!(is_selectable(canonical(id)));
            assert_eq!(is_selectable(id), state(id) == 0);
        }
        assert!(base.patched(&[(0, OAK_FENCE | 1024)]).is_err());
    }
}
