use super::dsp::*;
use anyhow::Context as _;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

pub enum Cmd {
    Play(Box<SongPlayer>),
    Stop,
    Audition(Arc<NoteEv>),
}
enum Garbage {
    Player(Box<SongPlayer>),
}

const CAP: usize = 2048;
const HELD: usize = 64;
struct Audio {
    rx: Consumer<Cmd>,
    garb: Producer<Garbage>,
    held: Vec<Box<SongPlayer>>,
    player: Option<Box<SongPlayer>>,
    aud: TrackSynth,
    shared: Arc<Shared>,
    l: Vec<f32>,
    r: Vec<f32>,
    sr: f32,
    heard_ns: u64,
}
impl Audio {
    fn new(rx: Consumer<Cmd>, garb: Producer<Garbage>, shared: Arc<Shared>, sr: f32) -> Audio {
        Audio {
            rx,
            garb,
            held: Vec::with_capacity(HELD),
            player: None,
            aud: TrackSynth::new(vec![], 32, CAP),
            shared,
            l: vec![0.0; CAP],
            r: vec![0.0; CAP],
            sr,
            heard_ns: 0,
        }
    }
    fn trash(&mut self, p: Box<SongPlayer>) {
        if let Err(rtrb::PushError::Full(Garbage::Player(p))) = self.garb.push(Garbage::Player(p)) {
            if self.held.len() < HELD {
                self.held.push(p);
            } else {
                drop(p);
            }
        }
    }
    fn retry_trash(&mut self) {
        while let Some(p) = self.held.pop() {
            if let Err(rtrb::PushError::Full(Garbage::Player(p))) = self.garb.push(Garbage::Player(p)) {
                self.held.push(p);
                break;
            }
        }
    }
    fn drain(&mut self) {
        self.retry_trash();
        while let Ok(c) = self.rx.pop() {
            match c {
                Cmd::Play(p) => {
                    let sh = &self.shared;
                    sh.anchor_pos.store(p.position().to_bits(), Ordering::Relaxed);
                    sh.anchor_ns.store(self.heard_ns, Ordering::Relaxed);
                    sh.anchor_seq.fetch_add(1, Ordering::Release);
                    if let Some(old) = self.player.replace(p) {
                        self.trash(old);
                    }
                    self.shared.playing.store(true, Ordering::Relaxed);
                }
                Cmd::Stop => {
                    if let Some(old) = self.player.take() {
                        self.trash(old);
                    }
                    self.shared.playing.store(false, Ordering::Relaxed);
                }
                Cmd::Audition(ev) => self.aud.trigger(&ev, 0, self.sr),
            }
        }
    }
    fn process(&mut self, n: usize) {
        self.drain();
        self.l[..n].fill(0.0);
        self.r[..n].fill(0.0);
        let mut finished = false;
        if let Some(p) = self.player.as_mut() {
            p.render(&mut self.l[..n], &mut self.r[..n]);
            finished = p.done;
        }
        if finished {
            if let Some(old) = self.player.take() {
                self.trash(old);
            }
            self.shared.playing.store(false, Ordering::Relaxed);
        }
        self.aud.render(0, n, self.sr);
        let (l, r) = (&mut self.l[..n], &mut self.r[..n]);
        for k in 0..n {
            l[k] = (l[k] + self.aud.l[k] * 0.9).clamp(-1.0, 1.0);
            r[k] = (r[k] + self.aud.r[k] * 0.9).clamp(-1.0, 1.0);
        }
        self.shared.callbacks.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AudioPrefs {
    pub device: Option<String>,
    pub buffer: u32,
}
pub fn list_devices() -> Vec<(String, String)> {
    let host = cpal::default_host();
    host.output_devices()
        .map(|it| {
            it.filter_map(|d| {
                let id = d.id().ok()?.to_string();
                let name = d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| id.clone());
                Some((id, name))
            })
            .collect()
        })
        .unwrap_or_default()
}
pub struct Engine {
    tx: Producer<Cmd>,
    garb: Consumer<Garbage>,
    pub shared: Arc<Shared>,
    pub sample_rate: u32,
    pub device: Option<String>,
    pub note: String,
    stop: Arc<AtomicBool>,
    fault: Arc<Mutex<Option<String>>>,
}
impl Engine {
    pub fn spawn(prefs: &AudioPrefs) -> mpsc::Receiver<Engine> {
        let (tx, rx) = mpsc::channel();
        let p = prefs.clone();
        std::thread::Builder::new()
            .name("kiln-audio-init".into())
            .spawn(move || {
                let _ = tx.send(Engine::with_prefs(&p));
            })
            .ok();
        rx
    }
    pub fn take_fault(&self) -> Option<String> {
        self.fault.try_lock().ok().and_then(|mut f| f.take())
    }
    #[cfg(test)]
    pub fn new() -> Engine {
        Engine::with_prefs(&AudioPrefs::default())
    }
    pub fn with_prefs(prefs: &AudioPrefs) -> Engine {
        let prefs = prefs.clone();
        let (tx, rx) = RingBuffer::<Cmd>::new(64);
        let (gtx, grx) = RingBuffer::<Garbage>::new(32);
        let shared = Shared::new();
        let stop = Arc::new(AtomicBool::new(false));
        let fault = Arc::new(Mutex::new(None::<String>));
        let fault2 = fault.clone();
        let (rtx, rrx) = mpsc::channel::<anyhow::Result<(u32, String)>>();
        let (sh2, stop2) = (shared.clone(), stop.clone());
        let force_null = std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off");
        let h = std::thread::Builder::new().name("kiln-audio".into()).spawn(move || {
            let mut rx = Some(rx);
            let mut gtx = Some(gtx);
            if !force_null {
                match open_stream(&mut rx, &mut gtx, &sh2, &prefs, fault2) {
                    Ok((stream, sr, name)) => {
                        let _ = rtx.send(Ok((sr, name)));
                        while !stop2.load(Ordering::Relaxed) {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                        drop(stream);
                        return;
                    }
                    Err(e) => {
                        let _ = rtx.send(Err(e));
                    }
                }
            } else {
                let _ = rtx.send(Err(anyhow::anyhow!("KILN_AUDIO=off")));
            }
            let (Some(rx), Some(gtx)) = (rx.take(), gtx.take()) else { return };
            let mut a = Audio::new(rx, gtx, sh2, 44100.0);
            let mut next = std::time::Instant::now();
            let step = std::time::Duration::from_secs_f64(512.0 / 44100.0);
            while !stop2.load(Ordering::Relaxed) {
                a.heard_ns = crate::sfx::now_ns();
                a.process(512);
                next += step;
                let now = std::time::Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else {
                    next = now;
                }
            }
        });
        let (sample_rate, device, note) = match (h, rrx.recv_timeout(std::time::Duration::from_secs(5))) {
            (Ok(_), Ok(Ok((sr, name)))) => (sr, Some(name.clone()), format!("Audio: {name} @ {sr} Hz")),
            (_, Ok(Err(e))) => (44100, None, format!("No audio device ({e}) - silent mode")),
            _ => (44100, None, "Audio thread failed to start - silent mode".to_string()),
        };
        Engine { tx, garb: grx, shared, sample_rate, device, note, stop, fault }
    }
    pub fn send(&mut self, c: Cmd) -> bool {
        self.collect_garbage();
        self.tx.push(c).is_ok()
    }
    pub fn collect_garbage(&mut self) {
        while let Ok(Garbage::Player(p)) = self.garb.pop() {
            drop(p);
        }
    }
    pub fn playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }
    pub fn set_metronome(&self, on: bool) {
        self.shared.metro.store(on, Ordering::Relaxed);
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

type StreamOk = (cpal::Stream, u32, String);
fn open_stream(
    rx: &mut Option<Consumer<Cmd>>,
    gtx: &mut Option<Producer<Garbage>>,
    shared: &Arc<Shared>,
    prefs: &AudioPrefs,
    fault: Arc<Mutex<Option<String>>>,
) -> anyhow::Result<StreamOk> {
    let host = cpal::default_host();
    let chosen = prefs
        .device
        .as_ref()
        .and_then(|want| host.output_devices().ok()?.find(|d| d.id().map(|i| i.to_string() == *want).unwrap_or(false)));
    let dev = chosen.or_else(|| host.default_output_device()).context("no default output device")?;
    let cfg = dev.default_output_config()?;
    let fmt = cfg.sample_format();
    let want_buf = match cfg.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } if prefs.buffer >= *min && prefs.buffer <= *max => prefs.buffer,
        cpal::SupportedBufferSize::Unknown => prefs.buffer,
        _ => 0,
    };
    let mut sc: cpal::StreamConfig = cfg.into();
    let name = dev.id().map(|i| i.to_string()).unwrap_or_else(|_| "default".into());
    let sr = sc.sample_rate;
    let (Some(crx), Some(cgtx)) = (rx.take(), gtx.take()) else { return Err(anyhow::anyhow!("audio queues already taken")) };
    let audio = Audio::new(crx, cgtx, shared.clone(), sr as f32);
    if want_buf > 0 {
        sc.buffer_size = cpal::BufferSize::Fixed(want_buf);
    }
    let stream = match fmt {
        cpal::SampleFormat::F32 => build::<f32>(&dev, sc, audio, fault),
        cpal::SampleFormat::I16 => build::<i16>(&dev, sc, audio, fault),
        cpal::SampleFormat::I32 => build::<i32>(&dev, sc, audio, fault),
        cpal::SampleFormat::U16 => build::<u16>(&dev, sc, audio, fault),
        f => Err(anyhow::anyhow!("unsupported sample format {f}")),
    }?;
    stream.play()?;
    Ok((stream, sr, name))
}
fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    dev: &cpal::Device,
    sc: cpal::StreamConfig,
    mut a: Audio,
    fault: Arc<Mutex<Option<String>>>,
) -> anyhow::Result<cpal::Stream> {
    let ch = sc.channels as usize;
    let sr = sc.sample_rate as f64;
    dev.build_output_stream(
        sc,
        move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            let ts = info.timestamp();
            let delay = ts.playback.checked_duration_since(ts.callback).map_or(0, |d| d.as_nanos() as u64);
            let now = crate::sfx::now_ns();
            let frames = data.len() / ch;
            let mut done = 0;
            while done < frames {
                let n = (frames - done).min(CAP);
                a.heard_ns = now + delay + (done as f64 / sr * 1e9) as u64;
                a.process(n);
                let level = crate::sfx::play::master();
                for k in 0..n {
                    let o = (done + k) * ch;
                    data[o] = T::from_sample(a.l[k] * level);
                    if ch > 1 {
                        data[o + 1] = T::from_sample(a.r[k] * level);
                        for c in 2..ch {
                            data[o + c] = T::from_sample(0.0f32);
                        }
                    }
                }
                done += n;
            }
        },
        move |e| {
            eprintln!("audio stream error: {e}");
            if let Ok(mut f) = fault.lock() {
                *f = Some(e.to_string());
            }
        },
        None,
    )
    .map_err(anyhow::Error::from)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/music/engine/tests.rs"]
mod tests;
