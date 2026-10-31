//! One-shot sound playback for the animation workspaces and the sound editor: its own small output stream (the Music engine stays
//! untouched), up to 32 voices mixed on the audio thread, fed by a lock-free queue. Silent (no-op) when there is no device or KILN_AUDIO=off.
use super::{bank, Pcm, SfxEvent};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rtrb::{Producer, RingBuffer};
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex, OnceLock};

struct Voice { pcm: Arc<Pcm>, pos: f64, step: f64, gain: f32, tag: u64 }
struct Out { tx: Mutex<Producer<Voice>>, rate: f32 }
static OUT: OnceLock<Option<Out>> = OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);
/// Position of the newest voice with a tag (the editor's playhead): tag << 40 | sample index.
static POS: AtomicU64 = AtomicU64::new(0);

fn out() -> Option<&'static Out> {
    OUT.get_or_init(|| {
        if std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off") { return None; }
        let (ptx, prx) = RingBuffer::<Voice>::new(64); let (rtx, rrx) = std::sync::mpsc::channel::<Option<f32>>();
        // the stream lives and dies on this thread (cpal streams are not Send everywhere)
        std::thread::Builder::new().name("kiln-sfx".into()).spawn(move || {
            let mut rx = prx; let host = cpal::default_host();
            let Some(dev) = host.default_output_device() else { let _ = rtx.send(None); return };
            let Ok(cfg) = dev.default_output_config() else { let _ = rtx.send(None); return };
            if cfg.sample_format() != cpal::SampleFormat::F32 { let _ = rtx.send(None); return; }
            let sc: cpal::StreamConfig = cfg.into(); let (ch, sr) = (sc.channels as usize, sc.sample_rate as f32);
            let mut voices: Vec<Voice> = Vec::with_capacity(32);
            let stream = dev.build_output_stream(sc, move |data: &mut [f32], _| {
                while let Ok(v) = rx.pop() { if voices.len() < 32 { voices.push(v); } }
                if STOP.swap(false, Ordering::Relaxed) { voices.clear(); }
                for f in data.chunks_mut(ch) { let mut s = 0f32;
                    for v in voices.iter_mut() { let i = v.pos as usize; if i + 1 < v.pcm.data.len() { let fr = (v.pos - i as f64) as f32; s += (v.pcm.data[i] + (v.pcm.data[i + 1] - v.pcm.data[i]) * fr) * v.gain; } v.pos += v.step; }
                    let s = s.clamp(-1.0, 1.0); for o in f.iter_mut() { *o = s; } }
                if let Some(v) = voices.iter().rev().find(|v| v.tag != 0) { POS.store(v.tag << 40 | (v.pos as u64 & 0xff_ffff_ffff), Ordering::Relaxed); }
                voices.retain(|v| (v.pos as usize) + 1 < v.pcm.data.len());
            }, |e| eprintln!("sfx stream error: {e}"), None);
            match stream { Ok(s) if s.play().is_ok() => { let _ = rtx.send(Some(sr)); loop { std::thread::park(); } } _ => { let _ = rtx.send(None); } }
        }).ok()?;
        let rate = rrx.recv_timeout(std::time::Duration::from_secs(5)).ok().flatten()?;
        Some(Out { tx: Mutex::new(ptx), rate })
    }).as_ref()
}

/// Play samples now. `pitch` in semitones; `tag` != 0 lets the editor follow the playhead (see `position`).
pub fn pcm(p: Arc<Pcm>, vol: f32, pitch: f32, tag: u64) {
    let Some(o) = out() else { return }; let step = p.rate as f64 / o.rate as f64 * 2f64.powf(pitch as f64 / 12.0);
    if let Ok(mut tx) = o.tx.lock() { let _ = tx.push(Voice { pcm: p, pos: 0.0, step, gain: vol, tag }); }
}
/// Play a bank sound (with its edit).
pub fn sound(id: u32, vol: f32, pitch: f32) { let p = bank().rendered(id); if let Some(p) = p { pcm(p, vol, pitch, 0); } }
/// Play an animation event (its random pitch spread drawn per play).
pub fn event(e: &SfxEvent) {
    let r = if e.rand > 0.0 { let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()); ((n % 10007) as f32 / 10007.0 * 2.0 - 1.0) * e.rand } else { 0.0 };
    sound(e.sound, e.vol, e.pitch + r);
}
pub fn stop() { STOP.store(true, Ordering::Relaxed); }
/// Playhead (seconds into the source samples) of the newest playing voice with `tag`, if any.
pub fn position(tag: u64, rate: f32) -> Option<f32> { let v = POS.load(Ordering::Relaxed); if v >> 40 == tag && tag != 0 { Some((v & 0xff_ffff_ffff) as f32 / rate) } else { None } }
