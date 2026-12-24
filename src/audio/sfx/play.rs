use super::{Pcm, SfxEvent, bank};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rtrb::{Producer, RingBuffer};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

struct Voice {
    pcm: Arc<Pcm>,
    pos: f64,
    step: f64,
    gain: f32,
    tag: u64,
    order: u64,
    sides: [f32; 2],
}
struct Out {
    tx: Mutex<Producer<Voice>>,
    rate: f32,
}
static OUT: OnceLock<Option<Out>> = OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);
static POS: AtomicU64 = AtomicU64::new(0);
static ORDER: AtomicU64 = AtomicU64::new(0);
// Kiln's own volume and mute (Settings > Sound); the shell saves them with its preferences.
static VOLUME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
static MUTED: AtomicBool = AtomicBool::new(false);
pub fn set_volume(v: f32) {
    VOLUME.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}
pub fn volume() -> f32 {
    f32::from_bits(VOLUME.load(Ordering::Relaxed))
}
pub fn set_muted(on: bool) {
    MUTED.store(on, Ordering::Relaxed);
}
pub fn muted() -> bool {
    MUTED.load(Ordering::Relaxed)
}
/// What every sound is multiplied with.
pub fn master() -> f32 {
    if muted() { 0.0 } else { volume() }
}
static AFTER_STOP: AtomicU64 = AtomicU64::new(0);

fn take_new(voices: &mut Vec<Voice>, rx: &mut rtrb::Consumer<Voice>) {
    if STOP.swap(false, Ordering::AcqRel) {
        let after = AFTER_STOP.load(Ordering::Acquire);
        while let Ok(v) = rx.pop() {
            if v.order > after && voices.len() < 32 {
                voices.push(v);
            }
        }
        voices.retain(|v| v.order > after);
        return;
    }
    while let Ok(v) = rx.pop() {
        if voices.len() < 32 {
            voices.push(v);
        }
    }
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    dev: &cpal::Device,
    sc: cpal::StreamConfig,
    mut mix: impl FnMut(&mut [f32]) + Send + 'static,
) -> Option<cpal::Stream> {
    let mut scratch: Vec<f32> = Vec::with_capacity(1 << 14);
    dev.build_output_stream(
        sc,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            scratch.resize(data.len(), 0.0);
            mix(&mut scratch);
            let level = master();
            for (o, s) in data.iter_mut().zip(&scratch) {
                *o = T::from_sample(*s * level);
            }
        },
        |e| eprintln!("sfx stream error: {e}"),
        None,
    )
    .ok()
}

fn out() -> Option<&'static Out> {
    OUT.get_or_init(|| {
        if std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off") {
            return None;
        }
        let (ptx, prx) = RingBuffer::<Voice>::new(64);
        let (rtx, rrx) = std::sync::mpsc::channel::<Option<f32>>();
        std::thread::Builder::new()
            .name("kiln-sfx".into())
            .spawn(move || {
                let mut rx = prx;
                let host = cpal::default_host();
                let Some(dev) = host.default_output_device() else {
                    let _ = rtx.send(None);
                    return;
                };
                let Ok(cfg) = dev.default_output_config() else {
                    let _ = rtx.send(None);
                    return;
                };
                let format = cfg.sample_format();
                let sc: cpal::StreamConfig = cfg.into();
                let (ch, sr) = (sc.channels as usize, sc.sample_rate as f32);
                let mut voices: Vec<Voice> = Vec::with_capacity(32);
                let mix = move |data: &mut [f32]| {
                    take_new(&mut voices, &mut rx);
                    for f in data.chunks_mut(ch) {
                        let (mut left, mut right) = (0f32, 0f32);
                        for v in voices.iter_mut() {
                            let i = v.pos as usize;
                            if i + 1 < v.pcm.data.len() {
                                let fr = (v.pos - i as f64) as f32;
                                let s = (v.pcm.data[i] + (v.pcm.data[i + 1] - v.pcm.data[i]) * fr) * v.gain;
                                left += s * v.sides[0];
                                right += s * v.sides[1];
                            }
                            v.pos += v.step;
                        }
                        let (left, right) = (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0));
                        let count = f.len();
                        for (channel, o) in f.iter_mut().enumerate() {
                            *o = match (count, channel) {
                                (1, _) => (left + right) * 0.5,
                                (_, 0) => left,
                                (_, 1) => right,
                                _ => (left + right) * 0.5,
                            };
                        }
                    }
                    if let Some(v) = voices.iter().rev().find(|v| v.tag != 0) {
                        POS.store(v.tag << 40 | (v.pos as u64 & 0xff_ffff_ffff), Ordering::Relaxed);
                    }
                    voices.retain(|v| (v.pos as usize) + 1 < v.pcm.data.len());
                };
                let stream = match format {
                    cpal::SampleFormat::F32 => build::<f32>(&dev, sc, mix),
                    cpal::SampleFormat::F64 => build::<f64>(&dev, sc, mix),
                    cpal::SampleFormat::I16 => build::<i16>(&dev, sc, mix),
                    cpal::SampleFormat::U16 => build::<u16>(&dev, sc, mix),
                    cpal::SampleFormat::I32 => build::<i32>(&dev, sc, mix),
                    _ => None,
                };
                match stream {
                    Some(s) if s.play().is_ok() => {
                        let _ = rtx.send(Some(sr));
                        loop {
                            std::thread::park();
                        }
                    }
                    _ => {
                        let _ = rtx.send(None);
                    }
                }
            })
            .ok()?;
        let rate = rrx.recv_timeout(std::time::Duration::from_secs(5)).ok().flatten()?;
        Some(Out { tx: Mutex::new(ptx), rate })
    })
    .as_ref()
}

pub fn pcm(p: Arc<Pcm>, vol: f32, pitch: f32, tag: u64) {
    pcm_on(p, vol, pitch, tag, [1.0, 1.0]);
}
pub fn pcm_on(p: Arc<Pcm>, vol: f32, pitch: f32, tag: u64, sides: [f32; 2]) {
    let Some(o) = out() else { return };
    let step = p.rate as f64 / o.rate as f64 * 2f64.powf(pitch as f64 / 12.0);
    if let Ok(mut tx) = o.tx.lock() {
        let order = ORDER.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = tx.push(Voice { pcm: p, pos: 0.0, step, gain: vol, tag, order, sides });
    }
}
pub fn sound(id: u32, vol: f32, pitch: f32) {
    let p = bank().rendered(id);
    if let Some(p) = p {
        pcm(p, vol, pitch, 0);
    }
}
pub fn event(e: &SfxEvent) {
    let r = if e.rand > 0.0 {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        ((n % 10007) as f32 / 10007.0 * 2.0 - 1.0) * e.rand
    } else {
        0.0
    };
    sound(e.sound, e.vol, e.pitch + r);
}
pub fn stop() {
    AFTER_STOP.store(ORDER.load(Ordering::Acquire), Ordering::Release);
    STOP.store(true, Ordering::Release);
}
pub fn position(tag: u64, rate: f32) -> Option<f32> {
    let v = POS.load(Ordering::Relaxed);
    if v >> 40 == tag && tag != 0 { Some((v & 0xff_ffff_ffff) as f32 / rate) } else { None }
}

#[cfg(test)]
#[path = "../../../tests/unit/audio/sfx/play/tests.rs"]
mod tests;
