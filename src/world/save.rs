use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::block::{is_valid_id, PALETTE_PAGES};
use crate::math::Vec3;

use super::{SaveMeta, World, SAVE_MAGIC, SAVE_VERSION, WORLD_X, WORLD_Y, WORLD_Z};

pub(super) fn fnv1a32(bytes: &[u8]) -> u32 {
    let mut hash = 0x811c_9dc5u32;
    for byte in bytes {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn encode_blocks(blocks: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < blocks.len() {
        let value = blocks[index];
        let mut run = 1usize;
        while index + run < blocks.len() && blocks[index + run] == value && run < u16::MAX as usize
        {
            run += 1;
        }
        out.push(value);
        out.extend_from_slice(&(run as u16).to_le_bytes());
        index += run;
    }
    out
}

fn decode_blocks(encoded: &[u8], expected: usize) -> io::Result<Vec<u8>> {
    if !encoded.len().is_multiple_of(3) {
        return Err(invalid_data("方块压缩流损坏"));
    }
    let mut blocks = Vec::with_capacity(expected);
    let mut cursor = 0usize;
    while cursor < encoded.len() {
        let value = encoded[cursor];
        let run = u16::from_le_bytes([encoded[cursor + 1], encoded[cursor + 2]]) as usize;
        cursor += 3;
        if run == 0 || blocks.len() + run > expected {
            return Err(invalid_data("方块压缩长度无效"));
        }
        blocks.resize(blocks.len() + run, value);
    }
    if blocks.len() != expected {
        return Err(invalid_data("存档方块数量不正确"));
    }
    Ok(blocks)
}

pub fn encode_save_blocks(blocks: &[u8]) -> (u8, Vec<u8>) {
    let compressed = encode_blocks(blocks);
    if compressed.len() < blocks.len() {
        (1, compressed)
    } else {
        (0, blocks.to_vec())
    }
}

pub fn decode_save_blocks(encoding: u8, payload: &[u8], expected: usize) -> io::Result<Vec<u8>> {
    match encoding {
        0 if payload.len() == expected => Ok(payload.to_vec()),
        0 => Err(invalid_data("存档方块数量不正确")),
        1 => decode_blocks(payload, expected),
        _ => Err(invalid_data("未知方块编码")),
    }
}

pub fn build_save_file(
    seed: u64,
    block_count: usize,
    encoding: u8,
    payload: &[u8],
    meta: &SaveMeta,
) -> Vec<u8> {
    let mut data = Vec::with_capacity(payload.len() + 160);
    data.extend_from_slice(SAVE_MAGIC);
    data.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    data.extend_from_slice(&seed.to_le_bytes());
    data.extend_from_slice(&(WORLD_X as u32).to_le_bytes());
    data.extend_from_slice(&(WORLD_Y as u32).to_le_bytes());
    data.extend_from_slice(&(WORLD_Z as u32).to_le_bytes());
    data.extend_from_slice(&(block_count as u32).to_le_bytes());
    data.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    data.push(encoding);
    data.extend_from_slice(payload);
    data.extend_from_slice(&meta.player_pos.x.to_le_bytes());
    data.extend_from_slice(&meta.player_pos.y.to_le_bytes());
    data.extend_from_slice(&meta.player_pos.z.to_le_bytes());
    data.extend_from_slice(&meta.yaw.to_le_bytes());
    data.extend_from_slice(&meta.pitch.to_le_bytes());
    data.push(meta.flying as u8);
    data.extend_from_slice(&meta.hour.to_le_bytes());
    data.push(meta.time_frozen as u8);
    data.push(meta.page as u8);
    data.push(meta.slot as u8);
    data.extend_from_slice(&meta.mined.to_le_bytes());
    data.extend_from_slice(&meta.placed.to_le_bytes());
    data.extend_from_slice(&meta.play_seconds.to_le_bytes());
    let checksum = fnv1a32(&data);
    data.extend_from_slice(&checksum.to_le_bytes());
    data
}

pub fn write_save_file_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    replace_file(path, |file| file.write_all(data))
}

#[allow(dead_code)]
pub fn save_world(path: &Path, world: &World, meta: &SaveMeta) -> io::Result<()> {
    let (encoding, payload) = encode_save_blocks(&world.blocks);
    let data = build_save_file(world.seed, world.blocks.len(), encoding, &payload, meta);
    write_save_file_atomic(path, &data)
}

pub fn backup_world(source: &Path, destination: &Path) -> io::Result<()> {
    let mut input = File::open(source)?;
    replace_file(destination, |file| io::copy(&mut input, file).map(|_| ()))
}

// Keep the previous file intact until the complete replacement is on disk.
pub(super) fn replace_file(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (tmp, mut file) = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!(".octopus-{}-{id}.tmp", std::process::id()));
        if tmp == path {
            continue;
        }
        match File::options().write(true).create_new(true).open(&tmp) {
            Ok(file) => break (tmp, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };
    let result = write(&mut file).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn load_world(path: &Path) -> io::Result<(World, SaveMeta)> {
    let file = File::open(path)?;
    // Saves choose raw encoding when RLE would be larger, so payload never
    // exceeds the block buffer; leave a small allowance for metadata.
    const MAX_SIZE: u64 = (WORLD_X * WORLD_Y * WORLD_Z + 4096) as u64;
    let mut data = Vec::new();
    file.take(MAX_SIZE + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_SIZE {
        return Err(invalid_data("存档过大"));
    }
    if data.len() < 4 + 2 + 4 {
        return Err(invalid_data("存档过短"));
    }
    let payload_len = data.len() - 4;
    let stored_checksum = u32::from_le_bytes(data[payload_len..].try_into().unwrap());
    if fnv1a32(&data[..payload_len]) != stored_checksum {
        return Err(invalid_data("存档校验失败"));
    }
    if &data[0..4] != SAVE_MAGIC {
        return Err(invalid_data("不是 OCTOPUS 存档"));
    }
    let version = u16::from_le_bytes(data[4..6].try_into().unwrap());
    if version != SAVE_VERSION {
        return Err(invalid_data(format!(
            "不支持的存档版本 {version}（当前仅支持 v{SAVE_VERSION}，旧版存档不再迁移）"
        )));
    }

    let mut cursor = 6usize;
    let take = |cursor: &mut usize, count: usize| -> io::Result<&[u8]> {
        if count > payload_len - *cursor {
            return Err(invalid_data("存档内容不完整"));
        }
        let slice = &data[*cursor..*cursor + count];
        *cursor += count;
        Ok(slice)
    };
    let read_u32 = |cursor: &mut usize| -> io::Result<u32> {
        Ok(u32::from_le_bytes(take(cursor, 4)?.try_into().unwrap()))
    };
    let read_u64 = |cursor: &mut usize| -> io::Result<u64> {
        Ok(u64::from_le_bytes(take(cursor, 8)?.try_into().unwrap()))
    };
    let read_f32 = |cursor: &mut usize| -> io::Result<f32> {
        Ok(f32::from_le_bytes(take(cursor, 4)?.try_into().unwrap()))
    };
    let read_f64 = |cursor: &mut usize| -> io::Result<f64> {
        Ok(f64::from_le_bytes(take(cursor, 8)?.try_into().unwrap()))
    };

    let seed = read_u64(&mut cursor)?;
    let sx = read_u32(&mut cursor)? as usize;
    let sy = read_u32(&mut cursor)? as usize;
    let sz = read_u32(&mut cursor)? as usize;
    if sx != WORLD_X || sy != WORLD_Y || sz != WORLD_Z {
        return Err(invalid_data(format!(
            "旧版存档尺寸 {sx}x{sy}x{sz} 不再支持（当前为 {WORLD_X}x{WORLD_Y}x{WORLD_Z}）"
        )));
    }
    let block_len = read_u32(&mut cursor)? as usize;
    if block_len != sx * sy * sz {
        return Err(invalid_data("存档方块数量不正确"));
    }
    let encoded_len = read_u32(&mut cursor)? as usize;
    let encoding = take(&mut cursor, 1)?[0];
    let payload = take(&mut cursor, encoded_len)?;
    let blocks = decode_save_blocks(encoding, payload, block_len)?;
    if blocks.iter().any(|id| !is_valid_id(*id)) {
        return Err(invalid_data("存档包含未知方块"));
    }
    let px = read_f32(&mut cursor)?;
    let py = read_f32(&mut cursor)?;
    let pz = read_f32(&mut cursor)?;
    let yaw = read_f32(&mut cursor)?;
    let pitch = read_f32(&mut cursor)?;
    let flying = take(&mut cursor, 1)?[0] != 0;
    let hour = read_f32(&mut cursor)?;
    let time_frozen = take(&mut cursor, 1)?[0] != 0;
    let page = take(&mut cursor, 1)?[0] as usize;
    let slot = take(&mut cursor, 1)?[0] as usize;
    let mined = read_u64(&mut cursor)?;
    let placed = read_u64(&mut cursor)?;
    let play_seconds = read_f64(&mut cursor)?;
    if cursor != payload_len {
        return Err(invalid_data("存档包含多余数据"));
    }
    if !px.is_finite()
        || !py.is_finite()
        || !pz.is_finite()
        || !yaw.is_finite()
        || !pitch.is_finite()
        || !hour.is_finite()
        || !play_seconds.is_finite()
        || page >= PALETTE_PAGES
        || slot >= 9
    {
        return Err(invalid_data("存档玩家状态无效"));
    }
    let world = World::from_parts(seed, blocks).ok_or_else(|| invalid_data("世界数据无效"))?;
    let meta = SaveMeta {
        player_pos: Vec3::new(px, py, pz),
        yaw,
        pitch,
        flying,
        hour: hour.rem_euclid(24.0),
        time_frozen,
        page,
        slot,
        mined,
        placed,
        play_seconds,
    };
    Ok((world, meta))
}
