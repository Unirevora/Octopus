use super::*;

#[inline]
pub(super) fn rgb_hex(hex: u32) -> Vec3 {
    Vec3::new(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}

#[inline]
pub fn to_linear(v: Vec3) -> Vec3 {
    Vec3::new(pow22(v.x), pow22(v.y), pow22(v.z))
}

const POW22_CACHE_SIZE: usize = 2048;
const POW22_CACHE_SHIFT: u32 = 32 - POW22_CACHE_SIZE.trailing_zeros();

thread_local! {
    static POW22_CACHE: std::cell::UnsafeCell<[(u32, u32); POW22_CACHE_SIZE]> =
        const { std::cell::UnsafeCell::new([(0, 0); POW22_CACHE_SIZE]) };
}

#[inline]
pub(super) fn pow22(value: f32) -> f32 {
    let x = value.max(0.0);
    let bits = x.to_bits();
    let slot = (bits.wrapping_mul(0x9e37_79b1) >> POW22_CACHE_SHIFT) as usize;
    // SAFETY: `POW22_CACHE` is a thread-local `UnsafeCell` and the closure only
    // exposes it to the current thread; no code re-enters `pow22` while the
    // reference is live, so this is the only mutable borrow of the cache.
    let cache = unsafe { &mut *POW22_CACHE.with(|cell| cell.get()) };
    let (key, cached) = cache[slot];
    if key == bits {
        return f32::from_bits(cached);
    }
    let computed = x.powf(2.2);
    cache[slot] = (bits, computed.to_bits());
    computed
}

#[inline]
pub(super) fn aces_tonemap(x: f32) -> f32 {
    let v = x.max(0.0) * 0.84;
    ((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0)
}

#[inline]
pub(super) fn linear_to_srgb_channel(x: f32) -> f32 {
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
pub(super) fn encode_pixel(color: Vec3, px: i32, py: i32) -> [u8; 3] {
    let dither = (hash_unit(hash2_i(px, py, 0x0d17_4e12)) - 0.5) / 255.0;
    let mut out = [0u8; 3];
    let channels = [color.x, color.y, color.z];
    for (i, channel) in channels.into_iter().enumerate() {
        let encoded = linear_to_srgb_channel(aces_tonemap(channel)) + dither;
        out[i] = (encoded.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }
    out
}
