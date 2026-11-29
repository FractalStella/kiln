use super::{bank, Pcm, SfxEvent};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rtrb::{Producer, RingBuffer};
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex, OnceLock};

struct Voice { pcm: Arc<Pcm>, pos: f64, step: f64, gain: f32, tag: u64 }
struct Out { tx: Mutex<Producer<Voice>>, rate: f32 }
static OUT: OnceLock<Option<Out>> = OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);
static POS: AtomicU64 = AtomicU64::new(0);

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(dev: &cpal::Device, sc: cpal::StreamConfig, mut mix: impl FnMut(&mut [f32]) + Send + 'static) -> Option<cpal::Stream> {
    let mut scratch: Vec<f32> = Vec::with_capacity(1 << 14);
    dev.build_output_stream(sc, move |data: &mut [T], _: &cpal::OutputCallbackInfo| { scratch.resize(data.len(), 0.0); mix(&mut scratch); for (o, s) in data.iter_mut().zip(&scratch) { *o = T::from_sample(*s); } }, |e| eprintln!("sfx stream error: {e}"), None).ok()
}

fn out() -> Option<&'static Out> {
    OUT.get_or_init(|| {
        if std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off") { return None; }
        let (ptx, prx) = RingBuffer::<Voice>::new(64); let (rtx, rrx) = std::sync::mpsc::channel::<Option<f32>>();
        std::thread::Builder::new().name("kiln-sfx".into()).spawn(move || {
            let mut rx = prx; let host = cpal::default_host();
            let Some(dev) = host.default_output_device() else { let _ = rtx.send(None); return };
            let Ok(cfg) = dev.default_output_config() else { let _ = rtx.send(None); return };
            let format = cfg.sample_format(); let sc: cpal::StreamConfig = cfg.into(); let (ch, sr) = (sc.channels as usize, sc.sample_rate as f32);
            let mut voices: Vec<Voice> = Vec::with_capacity(32);
            let mix = move |data: &mut [f32]| {
                while let Ok(v) = rx.pop() { if voices.len() < 32 { voices.push(v); } }
                if STOP.swap(false, Ordering::Relaxed) { voices.clear(); }
                for f in data.chunks_mut(ch) { let mut s = 0f32;
                    for v in voices.iter_mut() { let i = v.pos as usize; if i + 1 < v.pcm.data.len() { let fr = (v.pos - i as f64) as f32; s += (v.pcm.data[i] + (v.pcm.data[i + 1] - v.pcm.data[i]) * fr) * v.gain; } v.pos += v.step; }
                    let s = s.clamp(-1.0, 1.0); for o in f.iter_mut() { *o = s; } }
                if let Some(v) = voices.iter().rev().find(|v| v.tag != 0) { POS.store(v.tag << 40 | (v.pos as u64 & 0xff_ffff_ffff), Ordering::Relaxed); }
                voices.retain(|v| (v.pos as usize) + 1 < v.pcm.data.len());
            };
            let stream = match format {
                cpal::SampleFormat::F32 => build::<f32>(&dev, sc, mix), cpal::SampleFormat::F64 => build::<f64>(&dev, sc, mix), cpal::SampleFormat::I16 => build::<i16>(&dev, sc, mix),
                cpal::SampleFormat::U16 => build::<u16>(&dev, sc, mix), cpal::SampleFormat::I32 => build::<i32>(&dev, sc, mix), _ => None,
            };
            match stream { Some(s) if s.play().is_ok() => { let _ = rtx.send(Some(sr)); loop { std::thread::park(); } } _ => { let _ = rtx.send(None); } }
        }).ok()?;
        let rate = rrx.recv_timeout(std::time::Duration::from_secs(5)).ok().flatten()?;
        Some(Out { tx: Mutex::new(ptx), rate })
    }).as_ref()
}

pub fn pcm(p: Arc<Pcm>, vol: f32, pitch: f32, tag: u64) {
    let Some(o) = out() else { return }; let step = p.rate as f64 / o.rate as f64 * 2f64.powf(pitch as f64 / 12.0);
    if let Ok(mut tx) = o.tx.lock() { let _ = tx.push(Voice { pcm: p, pos: 0.0, step, gain: vol, tag }); }
}
pub fn sound(id: u32, vol: f32, pitch: f32) { let p = bank().rendered(id); if let Some(p) = p { pcm(p, vol, pitch, 0); } }
pub fn event(e: &SfxEvent) {
    let r = if e.rand > 0.0 { let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()); ((n % 10007) as f32 / 10007.0 * 2.0 - 1.0) * e.rand } else { 0.0 };
    sound(e.sound, e.vol, e.pitch + r);
}
pub fn stop() { STOP.store(true, Ordering::Relaxed); }
pub fn position(tag: u64, rate: f32) -> Option<f32> { let v = POS.load(Ordering::Relaxed); if v >> 40 == tag && tag != 0 { Some((v & 0xff_ffff_ffff) as f32 / rate) } else { None } }
