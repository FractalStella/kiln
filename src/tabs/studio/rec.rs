use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct Input {
    pub id: String,
    pub name: String,
    pub channels: u16,
    pub rate: u32,
}

pub fn list_inputs() -> Vec<Input> {
    if std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off") {
        return vec![];
    }
    let host = cpal::default_host();
    host.input_devices()
        .map(|it| {
            it.filter_map(|d| {
                let id = d.id().ok()?.to_string();
                let name = d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| id.clone());
                let (channels, rate) = d.default_input_config().map(|c| (c.channels(), c.sample_rate())).unwrap_or((1, 48000));
                Some(Input { id, name, channels, rate })
            })
            .collect()
        })
        .unwrap_or_default()
}

#[derive(Default)]
pub struct Shared {
    peak: AtomicU32,
    rms: AtomicU32,
    pub clipped: AtomicBool,
    pub recording: AtomicBool,
    stop: AtomicBool,
    gain: AtomicU32,
    pub take: Mutex<Vec<f32>>,
    pre: Mutex<VecDeque<f32>>,
    pre_len: AtomicU32,
    pub frames: AtomicU64,
    pub error: Mutex<Option<String>>,
    starting: AtomicBool,
    t0_ns: AtomicU64,
    t0_ok: AtomicBool,
}

pub struct Recorder {
    pub sh: Arc<Shared>,
    pub name: String,
    pub id: String,
    pub rate: u32,
    pub channels: u16,
    pub chan: usize,
}
impl Recorder {
    pub fn open(dev_id: Option<&str>, chan: usize, gain_db: f32, pre_secs: f32) -> Result<Recorder, String> {
        if std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off") {
            return Err("Audio is turned off".into());
        }
        let sh = Arc::new(Shared::default());
        sh.gain.store(10f32.powf(gain_db / 20.0).to_bits(), Ordering::Relaxed);
        let (tx, rx) = mpsc::channel::<Result<(String, String, u32, u16), String>>();
        let want = dev_id.map(String::from);
        let sh2 = sh.clone();
        std::thread::Builder::new()
            .name("kiln-mic".into())
            .spawn(move || {
                let host = cpal::default_host();
                let chosen =
                    want.as_ref().and_then(|w| host.input_devices().ok()?.find(|d| d.id().map(|i| i.to_string() == *w).unwrap_or(false)));
                let Some(dev) = chosen.or_else(|| host.default_input_device()) else {
                    let _ = tx.send(Err("no microphone / input device found".into()));
                    return;
                };
                let cfg = match dev.default_input_config() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = tx.send(Err(e.to_string()));
                        return;
                    }
                };
                let fmt = cfg.sample_format();
                let small = match cfg.buffer_size() {
                    cpal::SupportedBufferSize::Range { min, max } => Some(256u32.clamp(*min, *max)),
                    _ => None,
                };
                let sc: cpal::StreamConfig = cfg.into();
                let (ch, rate) = (sc.channels.max(1), sc.sample_rate);
                let mut tries = vec![];
                if let Some(b) = small {
                    let mut c = sc.clone();
                    c.buffer_size = cpal::BufferSize::Fixed(b);
                    tries.push(c);
                }
                tries.push(sc);
                let mut opened = Err(String::new());
                for sc in tries {
                    opened = open_input(&dev, sc, fmt, rate, &sh2);
                    if opened.is_ok() {
                        break;
                    }
                }
                let (stream, mut cons, mut stamps) = match opened {
                    Ok(o) => o,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let id = dev.id().map(|i| i.to_string()).unwrap_or_default();
                let name = dev.description().map(|x| x.name().to_string()).unwrap_or_else(|_| id.clone());
                let _ = tx.send(Ok((id, name, rate, ch)));
                sh2.pre_len.store((pre_secs.max(0.0) * rate as f32) as u32, Ordering::Relaxed);
                let ch = ch as usize;
                let mut frame = vec![0f32; ch];
                let mut fill = 0;
                let mut mono: Vec<f32> = Vec::with_capacity(4096);
                let mut done: u64 = 0;
                let mut stamp: Option<(u64, u64)> = None;
                let ns_per = 1e9 / rate.max(1) as f64;
                while !sh2.stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(4));
                    while let Ok(st) = stamps.pop() {
                        stamp = Some(st);
                    }
                    let g = f32::from_bits(sh2.gain.load(Ordering::Relaxed));
                    mono.clear();
                    while let Ok(x) = cons.pop() {
                        frame[fill] = x;
                        fill += 1;
                        if fill == ch {
                            fill = 0;
                            let c = sh2_chan(&sh2, ch);
                            let v = if c == 0 || c > ch { frame.iter().sum::<f32>() / ch as f32 } else { frame[c - 1] };
                            mono.push(v * g);
                        }
                    }
                    if mono.is_empty() {
                        continue;
                    }
                    let pk = mono.iter().fold(0f32, |m, v| m.max(v.abs()));
                    let rms = (mono.iter().map(|v| v * v).sum::<f32>() / mono.len() as f32).sqrt();
                    sh2.peak.fetch_max(pk.to_bits(), Ordering::Relaxed);
                    sh2.rms.store(rms.to_bits(), Ordering::Relaxed);
                    if pk >= 0.999 {
                        sh2.clipped.store(true, Ordering::Relaxed);
                    }
                    sh2.frames.fetch_add(mono.len() as u64, Ordering::Relaxed);
                    if sh2.recording.load(Ordering::Relaxed) && sh2.starting.swap(false, Ordering::Relaxed) {
                        let pre: Vec<f32> = sh2.pre.lock().map(|mut p| p.drain(..).collect()).unwrap_or_default();
                        let first = done - pre.len() as u64;
                        if let Ok(mut t) = sh2.take.lock() {
                            *t = pre;
                        }
                        if let Some((f, ns)) = stamp {
                            sh2.t0_ns.store((ns as f64 + (first as f64 - f as f64) * ns_per).max(0.0) as u64, Ordering::Relaxed);
                            sh2.t0_ok.store(true, Ordering::Relaxed);
                        }
                    }
                    done += mono.len() as u64;
                    if sh2.recording.load(Ordering::Relaxed) {
                        if let Ok(mut t) = sh2.take.lock() {
                            t.extend_from_slice(&mono);
                        }
                    } else {
                        let cap = sh2.pre_len.load(Ordering::Relaxed) as usize;
                        if let Ok(mut p) = sh2.pre.lock() {
                            p.extend(mono.iter().copied());
                            while p.len() > cap {
                                p.pop_front();
                            }
                        }
                    }
                }
                drop(stream);
            })
            .map_err(|e| e.to_string())?;
        let (id, name, rate, channels) =
            rx.recv_timeout(Duration::from_secs(6)).map_err(|_| "the input device did not answer".to_string())??;
        let r = Recorder { sh, name, id, rate, channels, chan };
        r.set_chan(chan);
        Ok(r)
    }
    pub fn set_gain_db(&self, db: f32) {
        self.sh.gain.store(10f32.powf(db / 20.0).to_bits(), Ordering::Relaxed);
    }
    pub fn set_chan(&self, c: usize) {
        CHAN.store(c as u32, Ordering::Relaxed);
    }
    pub fn set_preroll(&self, secs: f32) {
        self.sh.pre_len.store((secs.max(0.0) * self.rate as f32) as u32, Ordering::Relaxed);
    }
    pub fn start(&self) {
        if let Ok(mut t) = self.sh.take.lock() {
            t.clear();
        }
        self.sh.t0_ok.store(false, Ordering::Relaxed);
        self.sh.clipped.store(false, Ordering::Relaxed);
        self.sh.starting.store(true, Ordering::Relaxed);
        self.sh.recording.store(true, Ordering::Relaxed);
    }
    pub fn take_t0_ns(&self) -> Option<u64> {
        self.sh.t0_ok.load(Ordering::Relaxed).then(|| self.sh.t0_ns.load(Ordering::Relaxed))
    }
    pub fn stop(&self) -> Vec<f32> {
        self.sh.recording.store(false, Ordering::Relaxed);
        self.sh.starting.store(false, Ordering::Relaxed);
        self.sh.take.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default()
    }
    pub fn recording(&self) -> bool {
        self.sh.recording.load(Ordering::Relaxed)
    }
    pub fn take_secs(&self) -> f32 {
        self.sh.take.lock().map_or(0.0, |t| t.len() as f32) / self.rate.max(1) as f32
    }
    pub fn level(&self) -> (f32, f32) {
        (f32::from_bits(self.sh.peak.swap(0, Ordering::Relaxed)), f32::from_bits(self.sh.rms.load(Ordering::Relaxed)))
    }
    pub fn tail(&self, n: usize) -> Vec<f32> {
        self.sh.take.lock().map(|t| t[t.len().saturating_sub(n)..].to_vec()).unwrap_or_default()
    }
    pub fn take_error(&self) -> Option<String> {
        self.sh.error.lock().ok().and_then(|mut e| e.take())
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.sh.stop.store(true, Ordering::Relaxed);
    }
}
static CHAN: AtomicU32 = AtomicU32::new(0);
fn sh2_chan(_sh: &Shared, _ch: usize) -> usize {
    CHAN.load(Ordering::Relaxed) as usize
}

type Opened = (cpal::Stream, rtrb::Consumer<f32>, rtrb::Consumer<(u64, u64)>);
fn open_input(dev: &cpal::Device, sc: cpal::StreamConfig, fmt: cpal::SampleFormat, rate: u32, sh: &Arc<Shared>) -> Result<Opened, String> {
    let ch = sc.channels.max(1) as usize;
    let (prod, cons) = rtrb::RingBuffer::<f32>::new((rate as usize * ch * 2).max(8192));
    let (sprod, scons) = rtrb::RingBuffer::<(u64, u64)>::new(1024);
    let err_sh = sh.clone();
    let on_err = move |e: cpal::Error| {
        if let Ok(mut g) = err_sh.error.lock() {
            *g = Some(e.to_string());
        }
    };
    let stream = match fmt {
        cpal::SampleFormat::F32 => build::<f32>(dev, sc, prod, sprod, on_err),
        cpal::SampleFormat::I16 => build::<i16>(dev, sc, prod, sprod, on_err),
        cpal::SampleFormat::I32 => build::<i32>(dev, sc, prod, sprod, on_err),
        cpal::SampleFormat::U16 => build::<u16>(dev, sc, prod, sprod, on_err),
        f => Err(format!("unsupported input sample format {f}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, cons, scons))
}
fn build<T: cpal::SizedSample + Send + 'static>(
    dev: &cpal::Device,
    sc: cpal::StreamConfig,
    mut prod: rtrb::Producer<f32>,
    mut stamps: rtrb::Producer<(u64, u64)>,
    on_err: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    f32: cpal::FromSample<T>,
{
    let ch = sc.channels.max(1) as u64;
    let mut frames: u64 = 0;
    dev.build_input_stream(
        sc,
        move |data: &[T], info: &cpal::InputCallbackInfo| {
            let ts = info.timestamp();
            let delay = ts.callback.checked_duration_since(ts.capture).map_or(0, |d| d.as_nanos() as u64);
            let _ = stamps.push((frames, crate::sfx::now_ns().saturating_sub(delay)));
            let n = data.len() as u64 / ch;
            if prod.slots() < data.len() {
                return;
            }
            for &x in data {
                let _ = prod.push(<f32 as cpal::FromSample<T>>::from_sample_(x));
            }
            frames += n;
        },
        on_err,
        None,
    )
    .map_err(|e| e.to_string())
}
