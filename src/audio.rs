use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

use crate::block::*;

pub const SAMPLE_RATE: u32 = 48_000;
const BUFFER_FRAMES: usize = 256;
const BUFFER_COUNT: usize = 4;
const MAX_VOICES: usize = 24;
const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Sound {
    UiMove,
    UiOpen,
    UiBack,
    UiConfirm,
    Page,
    UiToggle,
    CommandSuccess,
    CommandError,
    Deny,
    Save,
    WorldNew,
    TimeSkip,
    BreakEarth,
    BreakStone,
    BreakWood,
    BreakLeaf,
    BreakSand,
    BreakSnow,
    BreakGlass,
    PlaceEarth,
    PlaceStone,
    PlaceWood,
    PlaceLeaf,
    PlaceSand,
    PlaceSnow,
    PlaceGlass,
    StepEarth,
    StepStone,
    StepWood,
    StepLeaf,
    StepSand,
    StepSnow,
    StepGlass,
    Jump,
    Land,
    FlyOn,
    FlyOff,
    Splash,
}

const ALL_SOUNDS: [Sound; 38] = [
    Sound::UiMove,
    Sound::UiOpen,
    Sound::UiBack,
    Sound::UiConfirm,
    Sound::Page,
    Sound::UiToggle,
    Sound::CommandSuccess,
    Sound::CommandError,
    Sound::Deny,
    Sound::Save,
    Sound::WorldNew,
    Sound::TimeSkip,
    Sound::BreakEarth,
    Sound::BreakStone,
    Sound::BreakWood,
    Sound::BreakLeaf,
    Sound::BreakSand,
    Sound::BreakSnow,
    Sound::BreakGlass,
    Sound::PlaceEarth,
    Sound::PlaceStone,
    Sound::PlaceWood,
    Sound::PlaceLeaf,
    Sound::PlaceSand,
    Sound::PlaceSnow,
    Sound::PlaceGlass,
    Sound::StepEarth,
    Sound::StepStone,
    Sound::StepWood,
    Sound::StepLeaf,
    Sound::StepSand,
    Sound::StepSnow,
    Sound::StepGlass,
    Sound::Jump,
    Sound::Land,
    Sound::FlyOn,
    Sound::FlyOff,
    Sound::Splash,
];
const SOUND_COUNT: usize = ALL_SOUNDS.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Material {
    Earth,
    Stone,
    Wood,
    Leaf,
    Sand,
    Snow,
    Glass,
}

fn material_of(block_id: BlockId) -> Material {
    let block_id = base_material(block_id);
    let id = beam(block_id).map_or(block_id, |(upright, _)| upright);
    match id {
        COARSE_DIRT | ROOTED_DIRT | MYCELIUM | MUDDY_MANGROVE_ROOTS | CRIMSON_NYLIUM
        | WARPED_NYLIUM | SNOWY_GRASS_BLOCK | SNOWY_PODZOL | SNOWY_MYCELIUM => Material::Earth,
        OAK_WOOD..=STRIPPED_BAMBOO_BLOCK
        | POPLAR_LOG..=POPLAR_PLANKS
        | BEE_NEST
        | FULL_BEE_NEST
        | FULL_BEEHIVE
        | CREAKING_HEART
        | AWAKE_CREAKING_HEART
        | CARVED_PUMPKIN
        | CARTOGRAPHY_TABLE..=LOOM
        | FULL_CHISELED_BOOKSHELF
        | OPEN_BARREL
        | PISTON
        | STICKY_PISTON => Material::Wood,
        PALE_MOSS_BLOCK
        | BROWN_MUSHROOM_BLOCK..=MUSHROOM_STEM
        | NETHER_WART_BLOCK
        | WARPED_WART_BLOCK
        | SCULK
        | SCULK_CATALYST
        | BLOOMING_SCULK_CATALYST
        | TNT => Material::Leaf,
        SUSPICIOUS_SAND | SUSPICIOUS_GRAVEL => Material::Sand,
        SNOW_BRICKS => Material::Snow,
        BUDDING_AMETHYST
        | PACKED_ICE_BRICKS
        | CHISELED_PACKED_ICE
        | UNLIT_REDSTONE_LAMP..=UNLIT_OXIDIZED_COPPER_BULB => Material::Glass,
        GRASS | DIRT | PODZOL | MUD | PACKED_MUD | SOUL_SOIL => Material::Earth,
        LOG
        | SPRUCE_LOG
        | BIRCH_LOG
        | JUNGLE_LOG
        | ACACIA_LOG
        | DARK_OAK_LOG
        | PLANKS
        | SPRUCE_PLANKS
        | BIRCH_PLANKS
        | BOOKSHELF
        | CRAFTING_TABLE
        | PUMPKIN
        | JUNGLE_PLANKS..=MANGROVE_LOG
        | STRIPPED_OAK_LOG..=STRIPPED_WARPED_STEM
        | CHISELED_BOOKSHELF
        | PALE_OAK_PLANKS
        | PALE_OAK_LOG
        | STRIPPED_PALE_OAK_LOG
        | BARREL
        | BEEHIVE
        | NOTE_BLOCK
        | JUKEBOX
        | MELON
        | JACK_O_LANTERN => Material::Wood,
        LEAVES | PINE_LEAVES | BIRCH_LEAVES | JUNGLE_LEAVES | ACACIA_LEAVES | DARK_OAK_LEAVES
        | CACTUS | MOSS_BLOCK | HAY_BLOCK | DRIED_KELP_BLOCK | TARGET => Material::Leaf,
        SAND
        | RED_SAND
        | GRAVEL
        | CLAY
        | SOUL_SAND
        | WHITE_CONCRETE_POWDER..=BLACK_CONCRETE_POWDER => Material::Sand,
        SNOW
        | WHITE_WOOL..=BLUE_WOOL
        | ORANGE_WOOL..=BLACK_WOOL
        | SPONGE
        | WET_SPONGE
        | HONEYCOMB_BLOCK => Material::Snow,
        GLASS
        | GLOWSTONE
        | ICE
        | BLUE_ICE
        | SEA_LANTERN
        | WHITE_STAINED_GLASS..=BLACK_STAINED_GLASS
        | SHROOMLIGHT
        | OCHRE_FROGLIGHT
        | VERDANT_FROGLIGHT
        | PEARLESCENT_FROGLIGHT
        | REDSTONE_LAMP
        | COPPER_BULB..=OXIDIZED_COPPER_BULB => Material::Glass,
        id if is_environment_plant(id) => Material::Leaf,
        AIR | WATER => Material::Earth,
        // The remaining materials are ores, stone, metal, ceramics and masonry.
        _ => Material::Stone,
    }
}

fn break_sound_for(material: Material) -> Sound {
    match material {
        Material::Earth => Sound::BreakEarth,
        Material::Stone => Sound::BreakStone,
        Material::Wood => Sound::BreakWood,
        Material::Leaf => Sound::BreakLeaf,
        Material::Sand => Sound::BreakSand,
        Material::Snow => Sound::BreakSnow,
        Material::Glass => Sound::BreakGlass,
    }
}

fn place_sound_for(material: Material) -> Sound {
    match material {
        Material::Earth => Sound::PlaceEarth,
        Material::Stone => Sound::PlaceStone,
        Material::Wood => Sound::PlaceWood,
        Material::Leaf => Sound::PlaceLeaf,
        Material::Sand => Sound::PlaceSand,
        Material::Snow => Sound::PlaceSnow,
        Material::Glass => Sound::PlaceGlass,
    }
}

fn step_sound_for(material: Material) -> Sound {
    match material {
        Material::Earth => Sound::StepEarth,
        Material::Stone => Sound::StepStone,
        Material::Wood => Sound::StepWood,
        Material::Leaf => Sound::StepLeaf,
        Material::Sand => Sound::StepSand,
        Material::Snow => Sound::StepSnow,
        Material::Glass => Sound::StepGlass,
    }
}

#[derive(Clone, Copy, Debug)]
struct SoundEvent {
    sound: Sound,
    gain: f32,
    pitch: f32,
}

static ENABLED: AtomicBool = AtomicBool::new(true);
static VOLUME: AtomicU32 = AtomicU32::new(0x3f80_0000);
static STOP: AtomicBool = AtomicBool::new(false);
static STREAM: OnceLock<Sender<SoundEvent>> = OnceLock::new();
static AUDIO_THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn volume() -> f32 {
    f32::from_bits(VOLUME.load(Ordering::Relaxed)).clamp(0.0, 1.0)
}

pub fn set_volume(volume: f32) {
    let value = if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        1.0
    };
    VOLUME.store(value.to_bits(), Ordering::Relaxed);
}

pub fn init(enabled: bool) {
    set_enabled(enabled);
    STOP.store(false, Ordering::SeqCst);
    #[cfg(target_os = "windows")]
    {
        if STREAM.get().is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        if STREAM.set(sender).is_ok() {
            let spawned = std::thread::Builder::new()
                .name("octopus-audio".to_string())
                .spawn(move || output::run(receiver));
            if let Ok(handle) = spawned {
                if let Ok(mut slot) = AUDIO_THREAD.lock() {
                    *slot = Some(handle);
                }
            }
        }
    }
}

pub fn shutdown() {
    STOP.store(true, Ordering::SeqCst);
    if let Ok(mut slot) = AUDIO_THREAD.lock() {
        if let Some(handle) = slot.take() {
            let _ = handle.join();
        }
    }
}

pub fn play(sound: Sound) {
    play_with(sound, 1.0, 1.0);
}

pub fn play_with(sound: Sound, gain: f32, pitch: f32) {
    let master = volume();
    if !ENABLED.load(Ordering::Relaxed) || gain <= 0.0 || master <= 0.0 {
        return;
    }
    let Some(sender) = STREAM.get() else {
        return;
    };
    let _ = sender.send(SoundEvent {
        sound,
        gain: effective_gain(gain, master),
        pitch: pitch.clamp(0.25, 4.0),
    });
}

#[inline]
fn effective_gain(gain: f32, master: f32) -> f32 {
    (gain * master.clamp(0.0, 1.0)).clamp(0.0, 2.0)
}

pub fn block_break(block_id: BlockId) {
    play(break_sound_for(material_of(block_id)));
}

pub fn block_place(block_id: BlockId) {
    play(place_sound_for(material_of(block_id)));
}

pub fn block_step(block_id: BlockId, gain: f32) {
    play_with(step_sound_for(material_of(block_id)), gain, 1.0);
}

impl Sound {
    fn level(self) -> f32 {
        match self {
            Sound::UiMove => 0.15,
            Sound::UiOpen => 0.20,
            Sound::UiBack => 0.18,
            Sound::UiConfirm => 0.24,
            Sound::Page => 0.18,
            Sound::UiToggle => 0.18,
            Sound::CommandSuccess => 0.32,
            Sound::CommandError => 0.28,
            Sound::Deny => 0.24,
            Sound::Save => 0.34,
            Sound::WorldNew => 0.36,
            Sound::TimeSkip => 0.26,
            Sound::BreakEarth => 0.40,
            Sound::BreakStone => 0.40,
            Sound::BreakWood => 0.38,
            Sound::BreakLeaf => 0.28,
            Sound::BreakSand => 0.32,
            Sound::BreakSnow => 0.30,
            Sound::BreakGlass => 0.34,
            Sound::PlaceEarth => 0.36,
            Sound::PlaceStone => 0.36,
            Sound::PlaceWood => 0.34,
            Sound::PlaceLeaf => 0.24,
            Sound::PlaceSand => 0.28,
            Sound::PlaceSnow => 0.26,
            Sound::PlaceGlass => 0.30,
            Sound::StepEarth
            | Sound::StepStone
            | Sound::StepWood
            | Sound::StepLeaf
            | Sound::StepSand
            | Sound::StepSnow
            | Sound::StepGlass => 0.21,
            Sound::Jump => 0.18,
            Sound::Land => 0.34,
            Sound::FlyOn | Sound::FlyOff => 0.24,
            Sound::Splash => 0.28,
        }
    }

    fn pitch_jitter(self) -> f32 {
        match self {
            Sound::StepEarth
            | Sound::StepStone
            | Sound::StepWood
            | Sound::StepLeaf
            | Sound::StepSand
            | Sound::StepSnow
            | Sound::StepGlass => 0.065,
            Sound::BreakEarth
            | Sound::BreakStone
            | Sound::BreakWood
            | Sound::BreakLeaf
            | Sound::BreakSand
            | Sound::BreakSnow
            | Sound::BreakGlass
            | Sound::PlaceEarth
            | Sound::PlaceStone
            | Sound::PlaceWood
            | Sound::PlaceLeaf
            | Sound::PlaceSand
            | Sound::PlaceSnow
            | Sound::PlaceGlass => 0.035,
            Sound::UiMove | Sound::Page | Sound::UiToggle => 0.02,
            _ => 0.0,
        }
    }

    fn min_gap_secs(self) -> f32 {
        match self {
            Sound::UiMove => 0.028,
            Sound::Page => 0.032,
            Sound::StepEarth
            | Sound::StepStone
            | Sound::StepWood
            | Sound::StepLeaf
            | Sound::StepSand
            | Sound::StepSnow
            | Sound::StepGlass => 0.07,
            Sound::BreakEarth
            | Sound::BreakStone
            | Sound::BreakWood
            | Sound::BreakLeaf
            | Sound::BreakSand
            | Sound::BreakSnow
            | Sound::BreakGlass
            | Sound::PlaceEarth
            | Sound::PlaceStone
            | Sound::PlaceWood
            | Sound::PlaceLeaf
            | Sound::PlaceSand
            | Sound::PlaceSnow
            | Sound::PlaceGlass => 0.035,
            _ => 0.015,
        }
    }
}

struct SoundBank {
    samples: Vec<Vec<f32>>,
}

impl SoundBank {
    fn build() -> Self {
        let mut samples: Vec<Vec<f32>> = (0..SOUND_COUNT).map(|_| Vec::new()).collect();
        for sound in ALL_SOUNDS {
            samples[sound as usize] = synthesize(sound);
        }
        Self { samples }
    }

    fn get(&self, sound: Sound) -> &[f32] {
        &self.samples[sound as usize]
    }
}

struct Voice {
    sound: Sound,
    pos: f32,
    step: f32,
    gain: f32,
}

struct Mixer {
    voices: Vec<Voice>,
    scratch: Vec<f32>,
    clock: u64,
    last_start: [u64; SOUND_COUNT],
    rng: Noise,
}

impl Mixer {
    fn new() -> Self {
        Self {
            voices: Vec::with_capacity(MAX_VOICES),
            scratch: vec![0.0; BUFFER_FRAMES],
            clock: 1_000_000,
            last_start: [0; SOUND_COUNT],
            rng: Noise::new(0x0c70_9055),
        }
    }

    fn submit(&mut self, event: SoundEvent) {
        let index = event.sound as usize;
        let gap = (event.sound.min_gap_secs() * SAMPLE_RATE as f32) as u64;
        let last = self.last_start[index];
        if last != 0 && self.clock.saturating_sub(last) < gap {
            return;
        }
        self.last_start[index] = self.clock;
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        let spread = event.sound.pitch_jitter();
        let pitch = event.pitch * (1.0 + self.rng.next() * spread);
        let gain = event.gain * event.sound.level() * (1.0 + self.rng.next() * 0.05);
        self.voices.push(Voice {
            sound: event.sound,
            pos: 0.0,
            step: pitch.max(0.1),
            gain,
        });
    }

    fn clear(&mut self) {
        self.voices.clear();
    }

    fn render(&mut self, bank: &SoundBank, out: &mut [u8]) {
        let frames = out.len() / 2;
        let Self {
            voices,
            scratch,
            clock,
            ..
        } = self;
        scratch.clear();
        scratch.resize(frames, 0.0);
        for voice in voices.iter_mut() {
            let data = bank.get(voice.sound);
            let len = data.len();
            let mut pos = voice.pos;
            let step = voice.step;
            let gain = voice.gain;
            for slot in scratch.iter_mut() {
                let index = pos as usize;
                if index >= len {
                    break;
                }
                let frac = pos - index as f32;
                let a = data[index];
                let b = if index + 1 < len {
                    data[index + 1]
                } else {
                    0.0
                };
                *slot += (a + (b - a) * frac) * gain;
                pos += step;
            }
            voice.pos = pos;
        }
        voices.retain(|voice| (voice.pos as usize) < bank.get(voice.sound).len());
        for (index, slot) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let sample = scratch.get(index).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            let value = (sample * i16::MAX as f32) as i16;
            let bytes = value.to_le_bytes();
            slot[0] = bytes[0];
            slot[1] = bytes[1];
        }
        *clock += frames as u64;
    }
}

struct Noise {
    state: u32,
}

impl Noise {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x9e37_79b9 } else { seed },
        }
    }

    fn next(&mut self) -> f32 {
        let mut value = self.state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.state = value;
        (value as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn sample_len(seconds: f32) -> usize {
    ((seconds * SAMPLE_RATE as f32).round() as usize).max(1)
}

fn offset(seconds: f32) -> usize {
    (seconds * SAMPLE_RATE as f32).round() as usize
}

fn blank(seconds: f32) -> Vec<f32> {
    vec![0.0; sample_len(seconds)]
}

fn envelope(t: f32, duration: f32, attack: f32, decay: f32) -> f32 {
    let attack = attack.max(0.0005);
    let rise = (t / attack).min(1.0);
    let fall = (-decay * (t - attack).max(0.0)).exp();
    let tail = ((duration - t) / 0.005).clamp(0.0, 1.0);
    rise * fall * tail
}

#[allow(clippy::too_many_arguments)]
fn add_sine(
    buffer: &mut [f32],
    start: f32,
    duration: f32,
    f0: f32,
    f1: f32,
    amp: f32,
    attack: f32,
    decay: f32,
) {
    let start_index = offset(start);
    let len = sample_len(duration);
    let mut phase = 0.0f32;
    for index in 0..len {
        let Some(slot) = buffer.get_mut(start_index + index) else {
            break;
        };
        let progress = index as f32 / len as f32;
        let frequency = f0 * (f1 / f0).powf(progress);
        phase += TAU * frequency / SAMPLE_RATE as f32;
        let t = index as f32 / SAMPLE_RATE as f32;
        *slot += phase.sin() * amp * envelope(t, duration, attack, decay);
    }
}

#[allow(clippy::too_many_arguments)]
fn add_hollow(
    buffer: &mut [f32],
    start: f32,
    duration: f32,
    f0: f32,
    f1: f32,
    amp: f32,
    attack: f32,
    decay: f32,
) {
    add_sine(buffer, start, duration, f0, f1, amp, attack, decay);
    add_sine(
        buffer,
        start,
        duration * 0.85,
        f0 * 2.02,
        f1 * 2.02,
        amp * 0.26,
        attack,
        decay * 1.45,
    );
    add_sine(
        buffer,
        start,
        duration * 0.6,
        f0 * 3.08,
        f1 * 3.08,
        amp * 0.09,
        attack,
        decay * 2.1,
    );
}

fn add_bell(buffer: &mut [f32], start: f32, frequency: f32, amp: f32, decay: f32, duration: f32) {
    add_sine(
        buffer, start, duration, frequency, frequency, amp, 0.0015, decay,
    );
    add_sine(
        buffer,
        start,
        duration * 0.8,
        frequency * 2.01,
        frequency * 2.01,
        amp * 0.22,
        0.001,
        decay * 1.7,
    );
    add_sine(
        buffer,
        start,
        duration * 0.6,
        frequency * 3.0,
        frequency * 3.0,
        amp * 0.07,
        0.001,
        decay * 2.4,
    );
}

#[allow(clippy::too_many_arguments)]
fn add_noise(
    buffer: &mut [f32],
    start: f32,
    duration: f32,
    amp: f32,
    attack: f32,
    decay: f32,
    cutoff_start: f32,
    cutoff_end: f32,
    highpass: bool,
    seed: u32,
) {
    let start_index = offset(start);
    let len = sample_len(duration);
    let mut noise = Noise::new(seed);
    let mut low = 0.0f32;
    let mut high = 0.0f32;
    let mut previous = 0.0f32;
    for index in 0..len {
        let Some(slot) = buffer.get_mut(start_index + index) else {
            break;
        };
        let progress = index as f32 / len as f32;
        let cutoff = cutoff_start * (cutoff_end / cutoff_start).powf(progress);
        let alpha = 1.0 - (-TAU * cutoff / SAMPLE_RATE as f32).exp();
        let white = noise.next();
        low += alpha * (white - low);
        let retention = (-TAU * cutoff / SAMPLE_RATE as f32).exp();
        high = retention * (high + white - previous);
        previous = white;
        let filtered = if highpass { high } else { low };
        let t = index as f32 / SAMPLE_RATE as f32;
        *slot += filtered * amp * envelope(t, duration, attack, decay);
    }
}

fn finish(mut samples: Vec<f32>) -> Vec<f32> {
    let len = samples.len();
    let fade = offset(0.0012).min(len / 3);
    if fade > 0 {
        for index in 0..fade {
            let gain = index as f32 / fade as f32;
            samples[index] *= gain;
            let reverse = len - 1 - index;
            samples[reverse] *= gain;
        }
    }
    let peak = samples
        .iter()
        .fold(0.0f32, |max, value| max.max(value.abs()));
    if peak > 1e-6 {
        let scale = 1.0 / peak;
        for sample in &mut samples {
            *sample *= scale;
        }
    }
    samples
}

fn break_material(material: Material) -> Vec<f32> {
    match material {
        Material::Earth => {
            let mut b = blank(0.22);
            add_sine(&mut b, 0.0, 0.16, 115.0, 55.0, 0.65, 0.003, 25.0);
            add_noise(
                &mut b, 0.0, 0.18, 0.85, 0.004, 24.0, 1100.0, 420.0, false, 11,
            );
            add_noise(
                &mut b, 0.045, 0.11, 0.30, 0.005, 38.0, 1700.0, 700.0, false, 12,
            );
            b
        }
        Material::Stone => {
            let mut b = blank(0.20);
            add_noise(
                &mut b, 0.0, 0.16, 0.90, 0.0008, 70.0, 3200.0, 1200.0, true, 21,
            );
            add_noise(
                &mut b, 0.0, 0.19, 0.55, 0.002, 34.0, 2400.0, 700.0, false, 22,
            );
            add_sine(&mut b, 0.0, 0.15, 165.0, 78.0, 0.55, 0.002, 32.0);
            add_noise(
                &mut b, 0.035, 0.08, 0.28, 0.001, 80.0, 3800.0, 1700.0, true, 23,
            );
            b
        }
        Material::Wood => {
            let mut b = blank(0.22);
            add_hollow(&mut b, 0.0, 0.18, 240.0, 165.0, 0.60, 0.002, 30.0);
            add_hollow(&mut b, 0.0, 0.15, 420.0, 300.0, 0.25, 0.002, 48.0);
            add_noise(
                &mut b, 0.0, 0.20, 0.35, 0.002, 50.0, 1400.0, 500.0, false, 31,
            );
            add_noise(
                &mut b, 0.06, 0.10, 0.25, 0.002, 70.0, 2400.0, 900.0, true, 32,
            );
            b
        }
        Material::Leaf => {
            let mut b = blank(0.22);
            add_noise(
                &mut b, 0.0, 0.20, 0.85, 0.008, 19.0, 5200.0, 2200.0, true, 41,
            );
            add_noise(
                &mut b, 0.05, 0.14, 0.45, 0.010, 26.0, 2400.0, 1100.0, true, 42,
            );
            add_noise(
                &mut b, 0.0, 0.15, 0.20, 0.010, 28.0, 800.0, 450.0, false, 43,
            );
            b
        }
        Material::Sand => {
            let mut b = blank(0.22);
            add_noise(
                &mut b, 0.0, 0.20, 0.90, 0.020, 14.0, 1800.0, 650.0, false, 51,
            );
            add_sine(&mut b, 0.0, 0.14, 95.0, 65.0, 0.25, 0.004, 20.0);
            b
        }
        Material::Snow => {
            let mut b = blank(0.18);
            add_noise(
                &mut b, 0.0, 0.16, 0.80, 0.010, 22.0, 1050.0, 480.0, false, 61,
            );
            add_noise(
                &mut b, 0.015, 0.07, 0.28, 0.004, 42.0, 3100.0, 1800.0, true, 62,
            );
            add_sine(&mut b, 0.0, 0.12, 95.0, 62.0, 0.18, 0.004, 26.0);
            b
        }
        Material::Glass => {
            let mut b = blank(0.30);
            add_noise(
                &mut b, 0.0, 0.20, 0.60, 0.001, 26.0, 5200.0, 1800.0, true, 71,
            );
            add_bell(&mut b, 0.0, 2480.0, 0.42, 32.0, 0.22);
            add_bell(&mut b, 0.012, 3320.0, 0.26, 46.0, 0.18);
            add_bell(&mut b, 0.06, 2920.0, 0.22, 38.0, 0.16);
            add_bell(&mut b, 0.11, 3980.0, 0.16, 55.0, 0.12);
            add_sine(&mut b, 0.0, 0.12, 180.0, 90.0, 0.25, 0.002, 35.0);
            b
        }
    }
}

fn place_material(material: Material) -> Vec<f32> {
    match material {
        Material::Earth => {
            let mut b = blank(0.15);
            add_sine(&mut b, 0.0, 0.11, 125.0, 68.0, 0.60, 0.002, 42.0);
            add_noise(
                &mut b, 0.0, 0.13, 0.50, 0.002, 52.0, 850.0, 450.0, false, 111,
            );
            b
        }
        Material::Stone => {
            let mut b = blank(0.13);
            add_noise(
                &mut b, 0.0, 0.09, 0.60, 0.001, 95.0, 3000.0, 1400.0, true, 121,
            );
            add_sine(&mut b, 0.0, 0.09, 210.0, 110.0, 0.55, 0.002, 48.0);
            add_noise(
                &mut b, 0.0, 0.10, 0.25, 0.002, 70.0, 1700.0, 700.0, false, 122,
            );
            b
        }
        Material::Wood => {
            let mut b = blank(0.15);
            add_hollow(&mut b, 0.0, 0.12, 320.0, 230.0, 0.55, 0.002, 42.0);
            add_hollow(&mut b, 0.0, 0.10, 510.0, 370.0, 0.20, 0.002, 58.0);
            add_noise(
                &mut b, 0.0, 0.10, 0.22, 0.002, 75.0, 1500.0, 650.0, false, 131,
            );
            b
        }
        Material::Leaf => {
            let mut b = blank(0.14);
            add_noise(
                &mut b, 0.0, 0.12, 0.65, 0.004, 30.0, 4500.0, 2000.0, true, 141,
            );
            add_noise(
                &mut b, 0.0, 0.10, 0.20, 0.006, 35.0, 1000.0, 500.0, false, 142,
            );
            b
        }
        Material::Sand => {
            let mut b = blank(0.14);
            add_noise(
                &mut b, 0.0, 0.13, 0.70, 0.008, 32.0, 1600.0, 700.0, false, 151,
            );
            add_sine(&mut b, 0.0, 0.09, 105.0, 72.0, 0.25, 0.003, 42.0);
            b
        }
        Material::Snow => {
            let mut b = blank(0.14);
            add_noise(
                &mut b, 0.0, 0.12, 0.60, 0.006, 36.0, 950.0, 500.0, false, 161,
            );
            add_sine(&mut b, 0.0, 0.09, 130.0, 75.0, 0.20, 0.003, 42.0);
            b
        }
        Material::Glass => {
            let mut b = blank(0.19);
            add_bell(&mut b, 0.0, 2150.0, 0.40, 44.0, 0.16);
            add_bell(&mut b, 0.008, 3220.0, 0.20, 58.0, 0.13);
            add_noise(
                &mut b, 0.0, 0.08, 0.25, 0.001, 85.0, 4800.0, 2200.0, true, 171,
            );
            b
        }
    }
}

fn step_material(material: Material) -> Vec<f32> {
    match material {
        Material::Earth => {
            let mut b = blank(0.12);
            add_sine(&mut b, 0.0, 0.09, 92.0, 58.0, 0.55, 0.003, 38.0);
            add_noise(
                &mut b, 0.0, 0.11, 0.50, 0.005, 30.0, 850.0, 450.0, false, 211,
            );
            add_noise(
                &mut b, 0.02, 0.06, 0.14, 0.004, 45.0, 2600.0, 1300.0, true, 212,
            );
            b
        }
        Material::Stone => {
            let mut b = blank(0.10);
            add_sine(&mut b, 0.0, 0.08, 165.0, 95.0, 0.48, 0.002, 55.0);
            add_noise(
                &mut b, 0.0, 0.07, 0.38, 0.001, 95.0, 3000.0, 1400.0, true, 221,
            );
            add_noise(
                &mut b, 0.0, 0.09, 0.22, 0.002, 58.0, 1400.0, 600.0, false, 222,
            );
            b
        }
        Material::Wood => {
            let mut b = blank(0.11);
            add_hollow(&mut b, 0.0, 0.09, 265.0, 185.0, 0.50, 0.002, 50.0);
            add_hollow(&mut b, 0.0, 0.08, 430.0, 320.0, 0.16, 0.002, 68.0);
            add_noise(
                &mut b, 0.0, 0.07, 0.18, 0.002, 80.0, 1300.0, 600.0, false, 231,
            );
            b
        }
        Material::Leaf => {
            let mut b = blank(0.12);
            add_noise(
                &mut b, 0.0, 0.11, 0.50, 0.005, 32.0, 4600.0, 2200.0, true, 241,
            );
            add_noise(
                &mut b, 0.0, 0.08, 0.18, 0.006, 36.0, 1000.0, 500.0, false, 242,
            );
            b
        }
        Material::Sand => {
            let mut b = blank(0.14);
            add_noise(
                &mut b, 0.0, 0.13, 0.65, 0.010, 25.0, 1550.0, 650.0, false, 251,
            );
            add_sine(&mut b, 0.0, 0.08, 88.0, 60.0, 0.15, 0.003, 45.0);
            b
        }
        Material::Snow => {
            let mut b = blank(0.13);
            add_noise(
                &mut b, 0.0, 0.12, 0.55, 0.006, 30.0, 1000.0, 480.0, false, 261,
            );
            add_noise(
                &mut b, 0.018, 0.055, 0.18, 0.004, 52.0, 3000.0, 1700.0, true, 262,
            );
            b
        }
        Material::Glass => {
            let mut b = blank(0.10);
            add_sine(&mut b, 0.0, 0.08, 1550.0, 1380.0, 0.28, 0.001, 78.0);
            add_noise(
                &mut b, 0.0, 0.06, 0.30, 0.001, 95.0, 5200.0, 2800.0, true, 271,
            );
            add_sine(&mut b, 0.0, 0.07, 135.0, 90.0, 0.28, 0.002, 60.0);
            b
        }
    }
}

fn synthesize(sound: Sound) -> Vec<f32> {
    let samples = match sound {
        Sound::UiMove => {
            let mut b = blank(0.05);
            add_sine(&mut b, 0.0, 0.035, 760.0, 610.0, 0.50, 0.001, 120.0);
            add_noise(
                &mut b, 0.0, 0.025, 0.16, 0.001, 160.0, 2200.0, 1600.0, true, 411,
            );
            b
        }
        Sound::UiOpen => {
            let mut b = blank(0.10);
            add_sine(&mut b, 0.0, 0.09, 430.0, 640.0, 0.40, 0.008, 36.0);
            add_noise(
                &mut b, 0.0, 0.08, 0.20, 0.020, 42.0, 1200.0, 2600.0, false, 421,
            );
            b
        }
        Sound::UiBack => {
            let mut b = blank(0.10);
            add_sine(&mut b, 0.0, 0.09, 540.0, 330.0, 0.40, 0.004, 42.0);
            add_noise(
                &mut b, 0.0, 0.06, 0.12, 0.004, 70.0, 1400.0, 800.0, false, 431,
            );
            b
        }
        Sound::UiConfirm => {
            let mut b = blank(0.18);
            add_bell(&mut b, 0.0, 523.25, 0.35, 32.0, 0.085);
            add_bell(&mut b, 0.055, 783.99, 0.32, 30.0, 0.11);
            b
        }
        Sound::Page => {
            let mut b = blank(0.11);
            add_noise(
                &mut b, 0.0, 0.085, 0.55, 0.010, 40.0, 3600.0, 1800.0, true, 451,
            );
            add_noise(
                &mut b, 0.035, 0.065, 0.35, 0.006, 45.0, 4800.0, 2400.0, true, 452,
            );
            add_noise(
                &mut b, 0.0, 0.08, 0.12, 0.012, 50.0, 600.0, 450.0, false, 453,
            );
            b
        }
        Sound::UiToggle => {
            let mut b = blank(0.11);
            add_sine(&mut b, 0.0, 0.04, 580.0, 640.0, 0.34, 0.001, 95.0);
            add_sine(&mut b, 0.045, 0.05, 720.0, 780.0, 0.32, 0.001, 90.0);
            b
        }
        Sound::CommandSuccess => {
            let mut b = blank(0.26);
            add_bell(&mut b, 0.0, 523.25, 0.34, 24.0, 0.11);
            add_bell(&mut b, 0.058, 659.25, 0.32, 24.0, 0.11);
            add_bell(&mut b, 0.116, 783.99, 0.34, 22.0, 0.14);
            b
        }
        Sound::CommandError => {
            let mut b = blank(0.22);
            add_hollow(&mut b, 0.0, 0.09, 196.0, 160.0, 0.50, 0.003, 32.0);
            add_hollow(&mut b, 0.09, 0.11, 155.0, 118.0, 0.45, 0.003, 28.0);
            add_noise(
                &mut b, 0.0, 0.16, 0.15, 0.004, 38.0, 650.0, 380.0, false, 481,
            );
            b
        }
        Sound::Deny => {
            let mut b = blank(0.12);
            add_hollow(&mut b, 0.0, 0.10, 180.0, 120.0, 0.50, 0.002, 46.0);
            add_noise(
                &mut b, 0.0, 0.08, 0.15, 0.002, 85.0, 1100.0, 650.0, false, 491,
            );
            b
        }
        Sound::Save => {
            let mut b = blank(0.38);
            add_bell(&mut b, 0.0, 587.33, 0.36, 22.0, 0.16);
            add_bell(&mut b, 0.10, 880.0, 0.34, 20.0, 0.22);
            add_sine(&mut b, 0.0, 0.30, 293.66, 293.66, 0.12, 0.06, 10.0);
            b
        }
        Sound::WorldNew => {
            let mut b = blank(0.55);
            add_bell(&mut b, 0.0, 523.25, 0.28, 20.0, 0.14);
            add_bell(&mut b, 0.085, 659.25, 0.28, 20.0, 0.15);
            add_bell(&mut b, 0.17, 783.99, 0.30, 18.0, 0.16);
            add_bell(&mut b, 0.255, 1046.5, 0.26, 18.0, 0.24);
            add_sine(&mut b, 0.0, 0.50, 130.81, 196.0, 0.14, 0.08, 5.0);
            b
        }
        Sound::TimeSkip => {
            let mut b = blank(0.30);
            add_sine(&mut b, 0.0, 0.26, 280.0, 560.0, 0.28, 0.04, 12.0);
            add_noise(
                &mut b, 0.0, 0.26, 0.32, 0.07, 11.0, 700.0, 2400.0, false, 541,
            );
            add_sine(&mut b, 0.02, 0.035, 1400.0, 1400.0, 0.16, 0.001, 90.0);
            add_sine(&mut b, 0.12, 0.035, 1800.0, 1800.0, 0.13, 0.001, 95.0);
            b
        }
        Sound::BreakEarth => break_material(Material::Earth),
        Sound::BreakStone => break_material(Material::Stone),
        Sound::BreakWood => break_material(Material::Wood),
        Sound::BreakLeaf => break_material(Material::Leaf),
        Sound::BreakSand => break_material(Material::Sand),
        Sound::BreakSnow => break_material(Material::Snow),
        Sound::BreakGlass => break_material(Material::Glass),
        Sound::PlaceEarth => place_material(Material::Earth),
        Sound::PlaceStone => place_material(Material::Stone),
        Sound::PlaceWood => place_material(Material::Wood),
        Sound::PlaceLeaf => place_material(Material::Leaf),
        Sound::PlaceSand => place_material(Material::Sand),
        Sound::PlaceSnow => place_material(Material::Snow),
        Sound::PlaceGlass => place_material(Material::Glass),
        Sound::StepEarth => step_material(Material::Earth),
        Sound::StepStone => step_material(Material::Stone),
        Sound::StepWood => step_material(Material::Wood),
        Sound::StepLeaf => step_material(Material::Leaf),
        Sound::StepSand => step_material(Material::Sand),
        Sound::StepSnow => step_material(Material::Snow),
        Sound::StepGlass => step_material(Material::Glass),
        Sound::Jump => {
            let mut b = blank(0.16);
            add_sine(&mut b, 0.0, 0.13, 170.0, 280.0, 0.25, 0.012, 22.0);
            add_noise(
                &mut b, 0.0, 0.14, 0.40, 0.025, 16.0, 520.0, 2200.0, false, 311,
            );
            b
        }
        Sound::Land => {
            let mut b = blank(0.18);
            add_sine(&mut b, 0.0, 0.15, 128.0, 54.0, 0.85, 0.002, 25.0);
            add_noise(
                &mut b, 0.0, 0.16, 0.55, 0.002, 34.0, 750.0, 420.0, false, 321,
            );
            b
        }
        Sound::FlyOn => {
            let mut b = blank(0.30);
            add_sine(&mut b, 0.0, 0.26, 320.0, 700.0, 0.28, 0.045, 9.0);
            add_sine(&mut b, 0.0, 0.24, 640.0, 1050.0, 0.12, 0.055, 12.0);
            add_noise(
                &mut b, 0.0, 0.26, 0.38, 0.060, 9.0, 700.0, 3000.0, false, 331,
            );
            b
        }
        Sound::FlyOff => {
            let mut b = blank(0.27);
            add_sine(&mut b, 0.0, 0.24, 560.0, 250.0, 0.28, 0.030, 11.0);
            add_noise(
                &mut b, 0.0, 0.23, 0.34, 0.025, 12.0, 2600.0, 600.0, false, 341,
            );
            b
        }
        Sound::Splash => {
            let mut b = blank(0.32);
            add_noise(
                &mut b, 0.0, 0.26, 0.75, 0.004, 14.0, 1600.0, 480.0, false, 351,
            );
            add_noise(
                &mut b, 0.0, 0.20, 0.35, 0.020, 18.0, 4200.0, 1600.0, true, 352,
            );
            add_sine(&mut b, 0.0, 0.20, 150.0, 68.0, 0.30, 0.004, 20.0);
            add_bell(&mut b, 0.05, 1200.0, 0.12, 60.0, 0.08);
            add_bell(&mut b, 0.11, 1650.0, 0.09, 75.0, 0.06);
            b
        }
    };
    finish(samples)
}

#[cfg(target_os = "windows")]
mod output {
    use super::*;
    use core::ffi::c_void;
    use core::ptr;

    type Handle = *mut c_void;

    #[repr(C)]
    struct WaveFormatEx {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHeader {
        data: *mut c_void,
        buffer_length: u32,
        bytes_recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut WaveHeader,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            handle: *mut Handle,
            device: u32,
            format: *const WaveFormatEx,
            callback: usize,
            instance: usize,
            flags: u32,
        ) -> u32;
        fn waveOutPrepareHeader(handle: Handle, header: *mut WaveHeader, size: u32) -> u32;
        fn waveOutWrite(handle: Handle, header: *mut WaveHeader, size: u32) -> u32;
        fn waveOutUnprepareHeader(handle: Handle, header: *mut WaveHeader, size: u32) -> u32;
        fn waveOutReset(handle: Handle) -> u32;
        fn waveOutClose(handle: Handle) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(
            attributes: *mut c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> Handle;
        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    const WAVE_MAPPER: u32 = 0xffff_ffff;
    const CALLBACK_EVENT: u32 = 0x0005_0000;
    const WHDR_DONE: u32 = 0x0000_0001;
    const WAIT_FAILED: u32 = 0xffff_ffff;
    const HEADER_SIZE: u32 = std::mem::size_of::<WaveHeader>() as u32;

    fn wave_format() -> WaveFormatEx {
        WaveFormatEx {
            format_tag: 1,
            channels: 1,
            samples_per_sec: SAMPLE_RATE,
            avg_bytes_per_sec: SAMPLE_RATE * 2,
            block_align: 2,
            bits_per_sample: 16,
            cb_size: 0,
        }
    }

    fn new_header(data: *mut u8, length: usize) -> WaveHeader {
        WaveHeader {
            data: data as *mut c_void,
            buffer_length: length as u32,
            bytes_recorded: 0,
            user: 0,
            flags: 0,
            loops: 0,
            next: ptr::null_mut(),
            reserved: 0,
        }
    }

    fn header_done(header: &WaveHeader) -> bool {
        // SAFETY: `header` is a live WaveHeader owned by the audio thread (its
        // address is stable inside the `headers` Vec). The driver may update
        // `flags` asynchronously, so a volatile read is used to observe the
        // completion bit without caching assumptions.
        let flags = unsafe { ptr::read_volatile(&header.flags) };
        (flags & WHDR_DONE) != 0
    }

    fn submit(handle: Handle, header: &mut WaveHeader) -> Result<(), ()> {
        header.bytes_recorded = 0;
        header.user = 0;
        header.flags = 0;
        header.loops = 0;
        header.next = ptr::null_mut();
        header.reserved = 0;
        // SAFETY: `handle` is an open waveOut handle from waveOutOpen and
        // `header` is a valid, properly aligned WaveHeader of HEADER_SIZE
        // bytes; its data pointer refers to a buffer that stays alive and is
        // not written until the header is reported done/unprepared.
        let prepared = unsafe { waveOutPrepareHeader(handle, header, HEADER_SIZE) };
        if prepared != 0 {
            return Err(());
        }
        // SAFETY: The header was successfully prepared above and remains valid
        // for the duration of the asynchronous waveOut playback.
        let written = unsafe { waveOutWrite(handle, header, HEADER_SIZE) };
        if written != 0 {
            // SAFETY: Preparing succeeded, so the header must be unprepared
            // even when waveOutWrite fails; the header is still live here.
            unsafe {
                let _ = waveOutUnprepareHeader(handle, header, HEADER_SIZE);
            }
            return Err(());
        }
        Ok(())
    }

    pub fn run(receiver: Receiver<SoundEvent>) {
        let bank = SoundBank::build();
        let mut mixer = Mixer::new();
        // SAFETY: CreateEventW takes optional null attributes/name pointers and
        // returns a new kernel handle; null is checked right below.
        let event = unsafe { CreateEventW(ptr::null_mut(), 0, 0, ptr::null()) };
        if event.is_null() {
            return;
        }
        let mut handle: Handle = ptr::null_mut();
        let format = wave_format();
        // SAFETY: `&mut handle` is a valid out-parameter, `format` is a live
        // #[repr(C)] WaveFormatEx for the call, and the event handle from
        // CreateEventW is passed as the CALLBACK_EVENT callback target. The
        // success/error code and handle are both validated below.
        let opened = unsafe {
            waveOutOpen(
                &mut handle,
                WAVE_MAPPER,
                &format,
                event as usize,
                0,
                CALLBACK_EVENT,
            )
        };
        if opened != 0 || handle.is_null() {
            // SAFETY: `event` was successfully created and has not been closed;
            // closing it here avoids leaking the kernel handle.
            unsafe {
                CloseHandle(event);
            }
            return;
        }

        let bytes_per_buffer = BUFFER_FRAMES * 2;
        let mut buffers: Vec<Vec<u8>> = (0..BUFFER_COUNT)
            .map(|_| vec![0u8; bytes_per_buffer])
            .collect();
        let mut headers: Vec<WaveHeader> = buffers
            .iter_mut()
            .map(|buffer| new_header(buffer.as_mut_ptr(), buffer.len()))
            .collect();
        let mut in_flight = [false; BUFFER_COUNT];
        let mut prepared = [false; BUFFER_COUNT];

        for index in 0..BUFFER_COUNT {
            mixer.render(&bank, &mut buffers[index]);
            if submit(handle, &mut headers[index]).is_ok() {
                in_flight[index] = true;
                prepared[index] = true;
            }
        }

        while !STOP.load(Ordering::Relaxed) && in_flight.iter().any(|queued| *queued) {
            while let Ok(event) = receiver.try_recv() {
                mixer.submit(event);
            }
            if !ENABLED.load(Ordering::Relaxed) {
                mixer.clear();
            }
            for index in 0..BUFFER_COUNT {
                if !in_flight[index] || !header_done(&headers[index]) {
                    continue;
                }
                // SAFETY: The driver signalled WHDR_DONE for this header, so
                // it is safe to unprepare; the header still points at the
                // matching live `buffers[index]` allocation.
                unsafe {
                    let _ = waveOutUnprepareHeader(handle, &mut headers[index], HEADER_SIZE);
                }
                prepared[index] = false;
                in_flight[index] = false;
                mixer.render(&bank, &mut buffers[index]);
                if submit(handle, &mut headers[index]).is_ok() {
                    in_flight[index] = true;
                    prepared[index] = true;
                }
            }
            if !in_flight.iter().any(|queued| *queued) {
                break;
            }
            // SAFETY: `event` is the live event handle created above; waiting
            // for it with a 10 ms timeout only reads its signaled state.
            let wait = unsafe { WaitForSingleObject(event, 10) };
            if wait == WAIT_FAILED {
                break;
            }
        }

        // SAFETY: `handle` and `event` are open; every buffer header still
        // marked prepared/in-flight is unprepared after waveOutReset, and both
        // handles are closed exactly once before returning.
        unsafe {
            let _ = waveOutReset(handle);
            for index in 0..BUFFER_COUNT {
                if prepared[index] || in_flight[index] {
                    let _ = waveOutUnprepareHeader(handle, &mut headers[index], HEADER_SIZE);
                }
            }
            let _ = waveOutClose(handle);
            CloseHandle(event);
        }
    }

    #[cfg(test)]
    pub fn probe_silence() -> Result<bool, &'static str> {
        // SAFETY: CreateEventW takes optional null pointers and returns a new
        // handle which is checked for null immediately below.
        let event = unsafe { CreateEventW(ptr::null_mut(), 0, 0, ptr::null()) };
        if event.is_null() {
            return Err("CreateEventW failed");
        }
        let mut handle: Handle = ptr::null_mut();
        let format = wave_format();
        // SAFETY: `&mut handle` and `&format` are valid for the duration of the
        // call, `event` is the live callback event handle, and returned status
        // and handle are validated immediately afterwards.
        let opened = unsafe {
            waveOutOpen(
                &mut handle,
                WAVE_MAPPER,
                &format,
                event as usize,
                0,
                CALLBACK_EVENT,
            )
        };
        if opened != 0 || handle.is_null() {
            // SAFETY: `event` was created above and is closed once on this
            // error path; it is not used again afterwards.
            unsafe {
                CloseHandle(event);
            }
            return Ok(false);
        }
        let mut data = vec![0u8; BUFFER_FRAMES * 2];
        let mut header = new_header(data.as_mut_ptr(), data.len());
        if submit(handle, &mut header).is_err() {
            // SAFETY: Open succeeded, so both the waveOut handle and event
            // handle are live and must be released once on this error path.
            unsafe {
                let _ = waveOutClose(handle);
                CloseHandle(event);
            }
            return Err("waveOut prepare/write failed");
        }
        let mut done = false;
        for _ in 0..60 {
            if header_done(&header) {
                done = true;
                break;
            }
            // SAFETY: `event` is a live kernel handle and the 10 ms timeout
            // bounds the wait; no pointers are involved.
            unsafe {
                WaitForSingleObject(event, 10);
            }
        }
        // SAFETY: Both handles are still open here and every prepared header is
        // reset/unprepared before the waveOut handle and event are closed once.
        unsafe {
            let _ = waveOutReset(handle);
            let _ = waveOutUnprepareHeader(handle, &mut header, HEADER_SIZE);
            let _ = waveOutClose(handle);
            CloseHandle(event);
        }
        if done {
            Ok(true)
        } else {
            Err("waveOut buffer never completed")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_finite_bounded_and_click_free() {
        let bank = SoundBank::build();
        assert_eq!(bank.samples.len(), Sound::Splash as usize + 1);
        assert_eq!(ALL_SOUNDS.len(), SOUND_COUNT);
        for (index, sound) in ALL_SOUNDS.iter().enumerate() {
            assert_eq!(*sound as usize, index, "sound table order mismatch");
            let samples = bank.get(*sound);
            assert!(
                samples.len() >= sample_len(0.045) && samples.len() <= sample_len(0.60),
                "{sound:?} has unexpected length {}",
                samples.len()
            );
            let peak = samples
                .iter()
                .fold(0.0f32, |max, value| max.max(value.abs()));
            assert!(samples.iter().all(|value| value.is_finite()));
            assert!((peak - 1.0).abs() < 1e-4, "{sound:?} peak was {peak}");
            assert!(samples[0].abs() < 1e-4, "{sound:?} starts with a click");
            assert!(
                samples[samples.len() - 1].abs() < 1e-4,
                "{sound:?} ends with a click"
            );
        }
    }

    #[test]
    fn block_materials_cover_every_block_definition() {
        assert_eq!(material_of(GRASS), Material::Earth);
        assert_eq!(material_of(STONE), Material::Stone);
        assert_eq!(material_of(LOG), Material::Wood);
        assert_eq!(material_of(LEAVES), Material::Leaf);
        assert_eq!(material_of(SAND), Material::Sand);
        assert_eq!(material_of(SNOW), Material::Snow);
        assert_eq!(material_of(GLASS), Material::Glass);
        assert_eq!(material_of(WHITE_WOOL), Material::Snow);
        assert_eq!(material_of(RED_WOOL), Material::Snow);
        assert_eq!(material_of(BLUE_WOOL), Material::Snow);
        for id in [
            ORANGE_WOOL,
            MAGENTA_WOOL,
            LIGHT_BLUE_WOOL,
            YELLOW_WOOL,
            LIME_WOOL,
            PINK_WOOL,
            GRAY_WOOL,
            LIGHT_GRAY_WOOL,
            CYAN_WOOL,
            PURPLE_WOOL,
            BROWN_WOOL,
            GREEN_WOOL,
            BLACK_WOOL,
        ] {
            assert_eq!(material_of(id), Material::Snow, "wool block {id}");
        }
        for id in [
            WHITE_STAINED_GLASS,
            ORANGE_STAINED_GLASS,
            MAGENTA_STAINED_GLASS,
            LIGHT_BLUE_STAINED_GLASS,
            YELLOW_STAINED_GLASS,
            LIME_STAINED_GLASS,
            PINK_STAINED_GLASS,
            GRAY_STAINED_GLASS,
            LIGHT_GRAY_STAINED_GLASS,
            CYAN_STAINED_GLASS,
            PURPLE_STAINED_GLASS,
            BLUE_STAINED_GLASS,
            BROWN_STAINED_GLASS,
            GREEN_STAINED_GLASS,
            RED_STAINED_GLASS,
            BLACK_STAINED_GLASS,
        ] {
            assert_eq!(material_of(id), Material::Glass, "stained glass block {id}");
        }
        assert_eq!(material_of(COAL_ORE), Material::Stone);
        assert_eq!(material_of(JUNGLE_LOG), Material::Wood);
        assert_eq!(material_of(ACACIA_LOG), Material::Wood);
        assert_eq!(material_of(DARK_OAK_LOG), Material::Wood);
        assert_eq!(material_of(JUNGLE_LEAVES), Material::Leaf);
        assert_eq!(material_of(ACACIA_LEAVES), Material::Leaf);
        assert_eq!(material_of(DARK_OAK_LEAVES), Material::Leaf);
        assert_eq!(material_of(SHORT_GRASS), Material::Leaf);
        assert_eq!(material_of(POPPY), Material::Leaf);
        assert_eq!(material_of(DEAD_BUSH), Material::Leaf);
        for id in WHITE_CONCRETE_POWDER..=BLACK_CONCRETE_POWDER {
            assert_eq!(material_of(id), Material::Sand, "concrete powder {id}");
        }
        for id in COPPER_BULB..=OXIDIZED_COPPER_BULB {
            assert_eq!(material_of(id), Material::Glass, "lit bulb {id}");
        }
        assert_eq!(material_of(COPPER_ORE), Material::Stone);
        assert_eq!(material_of(REDSTONE_ORE), Material::Stone);
        assert_eq!(material_of(SOUL_SOIL), Material::Earth);
        assert_eq!(material_of(WET_SPONGE), Material::Snow);
        assert_eq!(material_of(TARGET), Material::Leaf);
        assert_eq!(material_of(PALE_OAK_LOG), Material::Wood);
        assert_eq!(material_of(BARREL), Material::Wood);
        assert_eq!(material_of(POPLAR_LOG_X), Material::Wood);
        assert_eq!(material_of(STRIPPED_CRIMSON_STEM_Z), Material::Wood);
        assert_eq!(material_of(QUARTZ_PILLAR_Z), Material::Stone);
        assert_eq!(material_of(HAY_BLOCK_X), Material::Leaf);
        assert_eq!(material_of(SNOW_BRICKS), Material::Snow);
        assert_eq!(material_of(with_state(OAK_DOOR, 31)), Material::Wood);
        assert_eq!(
            material_of(with_state(BLUE_STAINED_GLASS_PANE, 1)),
            Material::Glass
        );
        assert_eq!(
            material_of(with_state(COBBLESTONE_STAIRS, 7)),
            Material::Stone
        );
        for id in 0..BLOCK_COUNT {
            let material = material_of(id);
            let break_sound = break_sound_for(material) as usize;
            assert!(
                (Sound::BreakEarth as usize..=Sound::BreakGlass as usize).contains(&break_sound)
            );
            let place_sound = place_sound_for(material) as usize;
            assert!(
                (Sound::PlaceEarth as usize..=Sound::PlaceGlass as usize).contains(&place_sound)
            );
            let step_sound = step_sound_for(material) as usize;
            assert!((Sound::StepEarth as usize..=Sound::StepGlass as usize).contains(&step_sound));
        }
    }

    #[test]
    fn mixer_plays_interpolates_and_retires_voices() {
        let bank = SoundBank::build();
        let mut mixer = Mixer::new();
        mixer.clock = 1_000_000;
        mixer.submit(SoundEvent {
            sound: Sound::UiMove,
            gain: 1.0,
            pitch: 1.0,
        });
        assert_eq!(mixer.voices.len(), 1);
        let mut output = vec![0u8; BUFFER_FRAMES * 2];
        mixer.render(&bank, &mut output);
        assert!(output.iter().any(|byte| *byte != 0));
        for _ in 0..300 {
            mixer.render(&bank, &mut output);
            if mixer.voices.is_empty() {
                break;
            }
        }
        assert!(mixer.voices.is_empty(), "short UI tick should retire");
        mixer.render(&bank, &mut output);
        assert!(
            output.iter().all(|byte| *byte == 0),
            "idle mixer should output silence"
        );
    }

    #[test]
    fn mixer_throttles_rapid_duplicate_ticks_and_caps_voices() {
        let mut mixer = Mixer::new();
        let event = SoundEvent {
            sound: Sound::UiMove,
            gain: 1.0,
            pitch: 1.0,
        };
        mixer.submit(event);
        mixer.submit(event);
        assert_eq!(
            mixer.voices.len(),
            1,
            "same-frame duplicate should coalesce"
        );
        mixer.clock += (SAMPLE_RATE as u64) / 10;
        for _ in 0..(MAX_VOICES + 12) {
            mixer.submit(SoundEvent {
                sound: Sound::Land,
                gain: 1.0,
                pitch: 1.0,
            });
            mixer.clock += (SAMPLE_RATE as u64) / 50;
        }
        assert!(mixer.voices.len() <= MAX_VOICES);
    }

    #[test]
    fn master_volume_scales_gain_and_restores_default() {
        set_volume(1.0);
        assert!((volume() - 1.0).abs() < 1e-6);
        assert!((effective_gain(0.8, volume()) - 0.8).abs() < 1e-6);
        set_volume(0.5);
        assert!((volume() - 0.5).abs() < 1e-6);
        assert!((effective_gain(0.8, volume()) - 0.4).abs() < 1e-6);
        set_volume(0.0);
        assert_eq!(volume(), 0.0);
        assert_eq!(effective_gain(0.8, volume()), 0.0);
        set_volume(f32::NAN);
        assert_eq!(volume(), 1.0);
        set_volume(1.0);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_wave_out_accepts_a_silent_buffer() {
        match output::probe_silence() {
            Ok(true) => println!("waveOut silent probe: buffer completed"),
            Ok(false) => println!("waveOut silent probe: no output device available"),
            Err(err) => panic!("waveOut silent probe failed: {err}"),
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "opens the system audio device; run explicitly to verify the audio thread"]
    fn windows_audio_thread_starts_and_stops_cleanly() {
        init(false);
        std::thread::sleep(std::time::Duration::from_millis(80));
        let started = STREAM.get().is_some();
        shutdown();
        assert!(started, "audio stream should have been initialized");
    }
}
