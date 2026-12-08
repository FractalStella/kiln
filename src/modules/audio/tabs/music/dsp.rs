use super::{model::*, sf2::*};
use rayon::prelude::*;
use std::sync::{Arc, OnceLock, atomic::*};

pub const CHUNK: usize = 32;
pub const MAX_TRACKS: usize = 32;
const TAU: f32 = std::f32::consts::TAU;
const MONO_GAIN: f32 = 0.70710677;

#[derive(Clone, Debug, Default)]
pub struct Curve {
    pts: Vec<(f32, f32)>,
}
impl Curve {
    pub fn new(v0: f32) -> Self {
        Curve { pts: vec![(0.0, v0)] }
    }
    fn last(&self) -> (f32, f32) {
        *self.pts.last().unwrap()
    }
    pub fn step(&mut self, t: f32, v: f32) {
        let (lt, lv) = self.last();
        let t = t.max(lt);
        if t > lt {
            self.pts.push((t, lv));
        }
        self.pts.push((t, v));
    }
    pub fn ramp(&mut self, t: f32, v: f32) {
        let (lt, _) = self.last();
        self.pts.push((t.max(lt), v));
    }
    #[inline]
    pub fn eval(&self, cur: &mut usize, t: f32) -> f32 {
        let p = &self.pts;
        if p.is_empty() {
            return 0.0;
        }
        while *cur + 1 < p.len() && p[*cur + 1].0 <= t {
            *cur += 1;
        }
        if *cur + 1 >= p.len() {
            return p[*cur].1;
        }
        let (t0, v0) = p[*cur];
        let (t1, v1) = p[*cur + 1];
        if t1 <= t0 { v1 } else { v0 + (v1 - v0) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0) }
    }
}
#[derive(Clone, Debug)]
pub enum Seg {
    Arp { t0: f32, t1: f32, steps: [f32; 3], tick: f32 },
    Slide { t0: f32, t1: f32, cps: f32 },
    Vib { t0: f32, t1: f32, hz: f32, depth: f32 },
    Vol { t0: f32, t1: f32, rate: f32 },
    SetVol { t0: f32, v: f32 },
}

pub struct SampleData {
    pub pcm: Arc<Vec<f32>>,
    pub rate: f32,
}
pub struct InstRt {
    pub ty: InstType,
    pub p: Params,
    pub sample: Option<SampleData>,
    pub zones: Vec<Zone>,
}
impl InstRt {}
pub fn vel_curve(v: f32) -> f32 {
    0.25 + 0.75 * v * v
}

#[derive(Clone)]
pub struct NoteEv {
    pub t: f64,
    pub dur: f32,
    pub midi: i32,
    pub vel: f32,
    pub vol: f32,
    pub inst: Arc<InstRt>,
    pub track: usize,
    pitch: Curve,
    volc: Curve,
    vib_rate: Curve,
    vib_depth: Curve,
    has_vib: bool,
    fm: Curve,
    zones: Vec<Zone>,
}
impl NoteEv {
    pub fn with_t(&self, t: f64) -> Arc<NoteEv> {
        Arc::new(NoteEv { t, ..self.clone() })
    }
    pub fn new(t: f64, dur: f32, midi: i32, vel: f32, vol: f32, segs: &[Seg], inst: Arc<InstRt>, track: usize) -> Arc<NoteEv> {
        let p = &inst.p;
        let dur1 = dur.max(0.02);
        let mut pitch = Curve::new(0.0);
        let mut cum = 0.0;
        let mut volc = Curve::new(vol);
        let mut v = vol;
        let ivib = if inst.ty.is_osc() && inst.ty != InstType::Noise { Some(&p.vib) } else { None };
        let mut vib_rate = Curve::new(ivib.map_or(5.0, |v| if v.rate > 0.0 { v.rate } else { 5.0 }));
        let idepth = ivib.map_or(0.0, |v| v.depth);
        let mut vib_depth = Curve::new(0.0);
        if idepth > 0.0 {
            vib_depth.ramp(ivib.unwrap().delay + 0.05, idepth);
        }
        let mut has_vib = idepth > 0.0;
        for s in segs {
            match s {
                Seg::Arp { t0, t1, steps, tick } => {
                    let tick = tick.max(1e-4);
                    let mut tt = *t0;
                    let mut k = 0;
                    while tt < *t1 - 1e-6 {
                        pitch.step(tt, cum + steps[k % 3] * 100.0);
                        tt += tick;
                        k += 1;
                    }
                    pitch.step(*t1, cum);
                }
                Seg::Slide { t0, t1, cps } => {
                    pitch.step(*t0, cum);
                    cum += cps * (t1 - t0);
                    pitch.ramp(*t1, cum);
                }
                Seg::Vol { t0, t1, rate } => {
                    volc.step(*t0, v);
                    v = (v + rate * (t1 - t0)).clamp(0.0, 2.0);
                    volc.ramp(*t1, v);
                }
                Seg::SetVol { t0, v: nv } => {
                    v = *nv;
                    volc.step(*t0, v);
                }
                Seg::Vib { t0, t1, hz, depth } => {
                    has_vib = true;
                    vib_rate.step(*t0, *hz);
                    vib_depth.step(*t0, *depth);
                    vib_depth.step(*t1, idepth);
                }
            }
        }
        let mut fm = Curve::new(p.index);
        if inst.ty == InstType::Fm {
            let rel = p.r.max(0.005);
            let stop = dur1 + rel + 0.05;
            fm.ramp(dur1.min(0.3), p.index * (1.0 - p.idecay));
            fm.ramp(if stop - 0.03 > 0.0 { stop - 0.03 } else { stop }, 0.0);
        }
        let zones = if inst.ty == InstType::Sf2 {
            let k = midi.clamp(0, 127) as u8;
            let vv = (vel * 127.0).round() as u8;
            inst.zones
                .iter()
                .filter(|z| k >= z.key_range.0 && k <= z.key_range.1 && vv >= z.vel_range.0 && vv <= z.vel_range.1)
                .take(4)
                .cloned()
                .collect()
        } else {
            vec![]
        };
        Arc::new(NoteEv { t, dur, midi, vel, vol, inst, track, pitch, volc, vib_rate, vib_depth, has_vib, fm, zones })
    }
}

#[derive(Clone, Copy, Default)]
pub struct Env {
    stage: u8,
    level: f32,
    n: u32,
    a_inc: f32,
    hold_n: u32,
    d_dec: f32,
    sus: f32,
    rel_n: f32,
    r_dec: f32,
}
impl Env {
    pub fn dahdsr(delay: f32, a: f32, hold: f32, d: f32, sus: f32, r: f32, sr: f32) -> Env {
        let a = a.max(0.0005);
        Env {
            stage: 0,
            level: 0.0,
            n: (delay * sr) as u32,
            a_inc: 1.0 / (a * sr),
            hold_n: (hold * sr) as u32,
            d_dec: if d <= 0.0 { 1.0 } else { (1.0 - sus).max(0.0) / (d * sr) },
            sus,
            rel_n: (r * sr).max(1.0),
            r_dec: 0.0,
        }
    }
    pub fn adsr(a: f32, d: f32, s: f32, r: f32, sr: f32) -> Env {
        Self::dahdsr(0.0, a.max(0.0005), 0.0, d.max(0.001), s, r.max(0.005), sr)
    }
    pub fn release(&mut self) {
        if self.stage >= 5 {
            return;
        }
        if self.level <= 1e-6 {
            self.stage = 6;
            self.level = 0.0;
        } else {
            self.r_dec = self.level / self.rel_n;
            self.stage = 5;
        }
    }
    pub fn done(&self) -> bool {
        self.stage >= 6
    }
    #[inline]
    pub fn tick(&mut self) -> f32 {
        loop {
            match self.stage {
                0 => {
                    if self.n == 0 {
                        self.stage = 1;
                    } else {
                        self.n -= 1;
                        return 0.0;
                    }
                }
                1 => {
                    self.level += self.a_inc;
                    if self.level >= 1.0 {
                        self.level = 1.0;
                        self.stage = 2;
                        self.n = self.hold_n;
                    }
                    return self.level;
                }
                2 => {
                    if self.n == 0 {
                        self.stage = 3;
                    } else {
                        self.n -= 1;
                        return 1.0;
                    }
                }
                3 => {
                    self.level -= self.d_dec;
                    if self.level <= self.sus {
                        self.level = self.sus;
                        self.stage = 4;
                    }
                    return self.level;
                }
                4 => return self.level,
                5 => {
                    self.level -= self.r_dec;
                    if self.level <= 0.0 {
                        self.level = 0.0;
                        self.stage = 6;
                    }
                    return self.level;
                }
                _ => return 0.0,
            }
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}
impl Biquad {
    pub fn set(&mut self, ty: u8, f: f32, q: f32, sr: f32) {
        let w0 = TAU * f.clamp(10.0, sr * 0.45) / sr;
        let (s, c) = w0.sin_cos();
        let al = s / (2.0 * q.max(0.05));
        let (b0, b1, b2) = match ty {
            0 => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0),
            1 => (al, 0.0, -al),
            _ => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0),
        };
        let a0 = 1.0 + al;
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al) / a0;
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

fn noise_buf() -> &'static [f32] {
    static N: OnceLock<Vec<f32>> = OnceLock::new();
    N.get_or_init(|| {
        let mut s: u32 = 12345;
        (0..88200)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s as f32 / 4294967296.0) * 2.0 - 1.0
            })
            .collect()
    })
}
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}
fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Free,
    Osc,
    Noise,
    Smp,
    Tone,
    Burst,
}
pub struct Voice {
    kind: Kind,
    delay: u32,
    age: u32,
    gate_off: u32,
    released: bool,
    ev: Option<Arc<NoteEv>>,
    c_pitch: usize,
    c_vol: usize,
    c_vr: usize,
    c_vd: usize,
    c_fm: usize,
    level: f32,
    prev_vol: f32,
    gl: f32,
    gr: f32,
    env: Env,
    phase: f32,
    mod_phase: f32,
    lfo: f32,
    osc: InstType,
    base_f: f32,
    hard_stop: u32,
    pcm: Option<Pcm>,
    pos: f64,
    end: f64,
    loop_start: f64,
    loop_end: f64,
    looping: bool,
    src_ratio: f64,
    base_cents: f32,
    bq: Biquad,
    use_bq: bool,
    f0: f32,
    f1: f32,
    sweep: f32,
    k: f32,
    peak: f32,
    att_n: u32,
    amp: f32,
    wave: u8,
    npos: f64,
    nrate: f64,
}
impl Voice {
    fn free() -> Voice {
        Voice {
            kind: Kind::Free,
            delay: 0,
            age: 0,
            gate_off: 0,
            released: false,
            ev: None,
            c_pitch: 0,
            c_vol: 0,
            c_vr: 0,
            c_vd: 0,
            c_fm: 0,
            level: 0.0,
            prev_vol: -1.0,
            gl: 1.0,
            gr: 1.0,
            env: Env::default(),
            phase: 0.0,
            mod_phase: 0.0,
            lfo: 0.0,
            osc: InstType::Sine,
            base_f: 440.0,
            hard_stop: u32::MAX,
            pcm: None,
            pos: 0.0,
            end: 0.0,
            loop_start: 0.0,
            loop_end: 0.0,
            looping: false,
            src_ratio: 1.0,
            base_cents: 0.0,
            bq: Biquad::default(),
            use_bq: false,
            f0: 0.0,
            f1: 0.0,
            sweep: 0.0,
            k: 1.0,
            peak: 0.0,
            att_n: 0,
            amp: 0.0,
            wave: 0,
            npos: 0.0,
            nrate: 1.0,
        }
    }
    pub fn active(&self) -> bool {
        self.kind != Kind::Free
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32], sr: f32) {
        let n = l.len();
        let skip = (self.delay as usize).min(n);
        self.delay -= skip as u32;
        if skip == n {
            return;
        }
        let mut i = skip;
        while i < n && self.kind != Kind::Free {
            let m = CHUNK.min(n - i);
            match self.kind {
                Kind::Osc | Kind::Noise | Kind::Smp => self.chunk_note(&mut l[i..i + m], &mut r[i..i + m], sr),
                _ => self.chunk_drum(&mut l[i..i + m], &mut r[i..i + m], sr),
            }
            self.age += m as u32;
            i += m;
            if self.age >= self.hard_stop || (matches!(self.kind, Kind::Osc | Kind::Noise | Kind::Smp) && self.env.done()) {
                self.kind = Kind::Free;
                self.ev = None;
                self.pcm = None;
            }
        }
    }
    fn gate(&mut self) {
        if !self.released && self.age >= self.gate_off {
            self.released = true;
            self.env.release();
        }
    }
    fn chunk_note(&mut self, l: &mut [f32], r: &mut [f32], sr: f32) {
        self.gate();
        let Some(ev) = self.ev.take() else {
            self.kind = Kind::Free;
            return;
        };
        let t = self.age as f32 / sr;
        let m = l.len();
        let vol = ev.volc.eval(&mut self.c_vol, t) * self.level;
        if self.prev_vol < 0.0 {
            self.prev_vol = vol;
        }
        let dv = (vol - self.prev_vol) / m as f32;
        let mut v = self.prev_vol;
        self.prev_vol = vol;
        let seg_c = ev.pitch.eval(&mut self.c_pitch, t);
        let mut cents = seg_c;
        if ev.has_vib {
            let rate = ev.vib_rate.eval(&mut self.c_vr, t);
            let depth = ev.vib_depth.eval(&mut self.c_vd, t);
            cents += depth * (self.lfo * TAU).sin();
            self.lfo = (self.lfo + rate * m as f32 / sr).fract();
        }
        match self.kind {
            Kind::Osc => {
                let p = &ev.inst.p;
                if p.pe.cents != 0.0 {
                    let d = p.pe.time.max(0.005);
                    if t < d {
                        cents += p.pe.cents * (1.0 - t / d);
                    }
                }
                let f = self.base_f * 2f32.powf(cents / 1200.0);
                let dt = (f / sr).min(0.49);
                let fm = self.osc == InstType::Fm;
                let (mut mdt, mut mg) = (0.0, 0.0);
                if fm {
                    let mf = self.base_f * p.ratio * 2f32.powf(seg_c / 1200.0);
                    mdt = mf / sr;
                    mg = ev.fm.eval(&mut self.c_fm, t) * self.base_f * p.ratio;
                }
                let duty = p.duty.clamp(0.02, 0.98);
                for k in 0..m {
                    let e = self.env.tick();
                    let inc = if fm {
                        self.mod_phase += mdt;
                        if self.mod_phase >= 1.0 {
                            self.mod_phase -= 1.0;
                        }
                        (f + mg * (self.mod_phase * TAU).sin()) / sr
                    } else {
                        dt
                    };
                    self.phase += inc;
                    if self.phase >= 1.0 {
                        self.phase -= 1.0;
                    }
                    if self.phase < 0.0 {
                        self.phase += 1.0;
                    }
                    let ph = self.phase;
                    let s = match self.osc {
                        InstType::Pulse => {
                            let mut s = if ph < duty { 1.0 } else { 0.0 };
                            s += poly_blep(ph, dt);
                            s -= poly_blep((ph + 1.0 - duty).fract(), dt);
                            (s - duty) / duty.max(1.0 - duty)
                        }
                        InstType::Saw => 2.0 * ph - 1.0 - poly_blep(ph, dt),
                        InstType::Tri => 4.0 * (ph - 0.5).abs() - 1.0,
                        _ => (ph * TAU).sin(),
                    };
                    v += dv;
                    let o = s * e * v * MONO_GAIN;
                    l[k] += o;
                    r[k] += o;
                }
            }
            Kind::Noise => {
                let nb = noise_buf();
                let nl = nb.len() as f64;
                for k in 0..m {
                    let e = self.env.tick();
                    let i0 = self.npos as usize;
                    let fr = (self.npos - i0 as f64) as f32;
                    let s = nb[i0] * (1.0 - fr) + nb[(i0 + 1) % nb.len()] * fr;
                    self.npos += self.nrate;
                    if self.npos >= nl {
                        self.npos -= nl;
                    }
                    v += dv;
                    let o = s * e * v * MONO_GAIN;
                    l[k] += o;
                    r[k] += o;
                }
            }
            _ => {
                let inc = self.src_ratio * 2f64.powf(((self.base_cents + cents) / 1200.0) as f64);
                let pcm = self.pcm.as_ref().unwrap();
                for k in 0..m {
                    let e = self.env.tick();
                    if self.looping {
                        while self.pos >= self.loop_end {
                            self.pos -= self.loop_end - self.loop_start;
                        }
                    }
                    let s = if self.pos + 1.0 < self.end {
                        let i0 = self.pos as usize;
                        let fr = (self.pos - i0 as f64) as f32;
                        pcm.at(i0) * (1.0 - fr) + pcm.at(i0 + 1) * fr
                    } else {
                        0.0
                    };
                    self.pos += inc;
                    let s = if self.use_bq { self.bq.tick(s) } else { s };
                    v += dv;
                    let o = s * e * v;
                    l[k] += o * self.gl;
                    r[k] += o * self.gr;
                }
                if self.pos + 1.0 >= self.end && !self.looping {
                    self.env.stage = 6;
                }
            }
        }
        self.ev = Some(ev);
    }
    fn chunk_drum(&mut self, l: &mut [f32], r: &mut [f32], sr: f32) {
        let t = self.age as f32 / sr;
        let m = l.len();
        match self.kind {
            Kind::Tone => {
                let f = if self.sweep > 0.0 { self.f0 * (self.f1 / self.f0).powf((t / self.sweep).min(1.0)) } else { self.f1 };
                let inc = f / sr;
                for k in 0..m {
                    self.phase += inc;
                    if self.phase >= 1.0 {
                        self.phase -= 1.0;
                    }
                    let s = match self.wave {
                        1 => 4.0 * (self.phase - 0.5).abs() - 1.0,
                        2 => {
                            if self.phase < 0.5 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        _ => (self.phase * TAU).sin(),
                    };
                    let a = self.amp_tick();
                    let o = s * a * self.level * MONO_GAIN;
                    l[k] += o;
                    r[k] += o;
                }
            }
            _ => {
                let nb = noise_buf();
                let nl = nb.len() as f64;
                for k in 0..m {
                    let i0 = self.npos as usize;
                    let s = nb[i0 % nb.len()];
                    self.npos += self.nrate;
                    if self.npos >= nl {
                        self.npos -= nl;
                    }
                    let s = self.bq.tick(s);
                    let a = self.amp_tick();
                    let o = s * a * self.level * MONO_GAIN;
                    l[k] += o;
                    r[k] += o;
                }
            }
        }
    }
    #[inline]
    fn amp_tick(&mut self) -> f32 {
        if self.att_n > 0 {
            self.att_n -= 1;
            self.amp += self.peak / 44.0;
            if self.att_n == 0 {
                self.amp = self.peak;
            }
        } else {
            self.amp *= self.k;
        }
        self.amp
    }
}

pub struct TrackSynth {
    pub voices: Vec<Voice>,
    events: Vec<(u64, Arc<NoteEv>)>,
    idx: usize,
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}
impl TrackSynth {
    pub fn new(events: Vec<(u64, Arc<NoteEv>)>, nvoices: usize, cap: usize) -> Self {
        TrackSynth { voices: (0..nvoices).map(|_| Voice::free()).collect(), events, idx: 0, l: vec![0.0; cap], r: vec![0.0; cap] }
    }
    pub fn seek(&mut self, frame: u64) {
        self.idx = self.events.partition_point(|e| e.0 < frame);
    }
    fn slot(&mut self) -> &mut Voice {
        let i = match self.voices.iter().position(|v| !v.active()) {
            Some(i) => i,
            None => self
                .voices
                .iter()
                .enumerate()
                .max_by_key(|(_, v)| if v.released { v.age as u64 + (1 << 40) } else { v.age as u64 })
                .map(|(i, _)| i)
                .unwrap_or(0),
        };
        self.voices[i] = Voice::free();
        &mut self.voices[i]
    }
    pub fn trigger(&mut self, ev: &Arc<NoteEv>, delay: u32, sr: f32) {
        let inst = ev.inst.clone();
        let p = &inst.p;
        let dur = ev.dur.max(0.02);
        let gate = (dur * sr) as u32;
        let base_level = vel_curve(ev.vel);
        match inst.ty {
            InstType::Drums => spawn_drum(self, ev, delay, sr),
            InstType::Sf2 => {
                for z in ev.zones.iter() {
                    let (gl, gr) = pan_gains(z.pan / 500.0);
                    let rel = z.env.release.min(4.0);
                    let v = self.slot();
                    v.kind = Kind::Smp;
                    v.delay = delay;
                    v.gate_off = gate;
                    v.ev = Some(ev.clone());
                    v.level = p.gain * base_level * 10f32.powf(-z.attenuation_cb / 200.0) * MONO_GAIN;
                    v.gl = gl;
                    v.gr = gr;
                    v.pcm = Some(z.pcm.clone());
                    v.pos = z.start as f64;
                    v.end = z.end as f64;
                    v.looping = z.looping && z.loop_end > z.loop_start + 1 && z.loop_end <= z.end;
                    v.loop_start = z.loop_start as f64;
                    v.loop_end = z.loop_end as f64;
                    v.src_ratio = z.rate as f64 / sr as f64;
                    v.base_cents = (ev.midi - z.root) as f32 * z.scale + z.tune;
                    let sus = 10f32.powf(-z.env.sustain_cb / 200.0);
                    v.env = Env::dahdsr(z.env.delay, z.env.attack, z.env.hold, z.env.decay, sus, rel.max(0.005), sr);
                    if z.fc > 0.0 && z.fc < sr * 0.45 {
                        v.use_bq = true;
                        v.bq.set(0, z.fc, 10f32.powf(z.q_db / 20.0) * 0.7071, sr);
                    }
                }
            }
            InstType::Sample | InstType::Sfx => {
                if let Some(sd) = &inst.sample {
                    let looping = inst.ty == InstType::Sample && p.looping;
                    let (rel, att) = if inst.ty == InstType::Sample { (p.r, p.a) } else { (0.04, 0.0005) };
                    let len = sd.pcm.len() as f64;
                    let ls = (p.loop_start * sd.rate) as f64;
                    let le = if p.loop_end > 0.0 { (p.loop_end * sd.rate) as f64 } else { len };
                    let v = self.slot();
                    v.kind = Kind::Smp;
                    v.delay = delay;
                    v.gate_off = gate;
                    v.ev = Some(ev.clone());
                    v.level = p.gain * base_level * MONO_GAIN;
                    v.gl = 1.0;
                    v.gr = 1.0;
                    v.pcm = Some(Pcm::F32(sd.pcm.clone()));
                    v.pos = 0.0;
                    v.end = len;
                    v.looping = looping;
                    v.loop_start = ls;
                    v.loop_end = le.max(ls + 1.0).min(len);
                    v.src_ratio = sd.rate as f64 / sr as f64;
                    v.base_cents = (ev.midi - p.root) as f32 * 100.0;
                    v.env = Env::adsr(att, 0.001, 1.0, rel, sr);
                }
            }
            InstType::Noise => {
                let v = self.slot();
                v.kind = Kind::Noise;
                v.delay = delay;
                v.gate_off = gate;
                v.ev = Some(ev.clone());
                v.level = p.gain * base_level;
                v.env = Env::adsr(p.a, p.d, p.s, p.r, sr);
                v.nrate = (mtof(ev.midi as f32) / 440.0).clamp(0.05, 6.0) as f64 * 44100.0 / sr as f64;
                v.npos = 0.0;
                v.hard_stop = gate + ((p.r.max(0.005) + 0.05) * sr) as u32 + 1;
            }
            ty => {
                let v = self.slot();
                v.kind = Kind::Osc;
                v.osc = ty;
                v.delay = delay;
                v.gate_off = gate;
                v.ev = Some(ev.clone());
                v.level = p.gain * base_level;
                v.env = Env::adsr(p.a, p.d, p.s, p.r, sr);
                v.base_f = mtof(ev.midi as f32);
                v.hard_stop = gate + ((p.r.max(0.005) + 0.05) * sr) as u32 + 1;
            }
        }
    }
    pub fn render(&mut self, pos: u64, n: usize, sr: f32) {
        self.l[..n].fill(0.0);
        self.r[..n].fill(0.0);
        while self.idx < self.events.len() && self.events[self.idx].0 < pos + n as u64 {
            let (f, ev) = (self.events[self.idx].0, self.events[self.idx].1.clone());
            self.idx += 1;
            if f >= pos {
                self.trigger(&ev, (f - pos) as u32, sr);
            }
        }
        let (l, r) = (&mut self.l[..n], &mut self.r[..n]);
        for v in self.voices.iter_mut() {
            if v.kind != Kind::Free {
                v.render(l, r, sr);
            }
        }
    }
    pub fn click(&mut self, accent: bool, delay: u32, sr: f32) {
        tone(self, if accent { 1500.0 } else { 1000.0 }, if accent { 1500.0 } else { 1000.0 }, 0.25, 0.04, 0, delay, 0.0, 1.0, sr);
    }
}
#[allow(clippy::too_many_arguments)]
fn tone(ts: &mut TrackSynth, f0: f32, f1: f32, peak: f32, dec: f32, wave: u8, delay: u32, level_extra: f32, gain: f32, sr: f32) {
    let _ = level_extra;
    let v = ts.slot();
    v.kind = Kind::Tone;
    v.delay = delay;
    v.f0 = f0;
    v.f1 = f1.max(20.0);
    v.sweep = if (f0 - f1).abs() < 1e-3 { 0.0 } else { dec * 0.6 };
    v.wave = wave;
    v.peak = peak;
    v.att_n = 44;
    v.amp = 0.0;
    v.level = gain;
    v.k = (0.0008f32 / peak).powf(1.0 / ((dec - 0.001).max(0.001) * sr));
    v.hard_stop = ((dec + 0.05) * sr) as u32;
}
#[allow(clippy::too_many_arguments)]
fn noise_part(ts: &mut TrackSynth, filt: u8, f: f32, q: f32, peak: f32, dec: f32, delay: u32, gain: f32, seed: u32, sr: f32) {
    let v = ts.slot();
    v.kind = Kind::Burst;
    v.delay = delay;
    v.bq.set(filt, f, q, sr);
    v.peak = peak;
    v.att_n = 44;
    v.amp = 0.0;
    v.level = gain;
    v.nrate = 44100.0 / sr as f64;
    v.npos = (seed % 44100) as f64;
    v.k = (0.0008f32 / peak).powf(1.0 / ((dec - 0.001).max(0.001) * sr));
    v.hard_stop = ((dec + 0.05) * sr) as u32;
}
fn spawn_drum(ts: &mut TrackSynth, ev: &Arc<NoteEv>, delay: u32, sr: f32) {
    let g = ev.inst.p.gain * vel_curve(ev.vel) * ev.vol;
    let m = ev.midi;
    let d = delay;
    let seed = (ev.t * 1000.0) as u32 ^ (m as u32 * 7919);
    let off = |s: f32| d + (s * sr) as u32;
    match m {
        35 | 36 => {
            tone(ts, 160.0, 42.0, 1.0, 0.38, 0, d, 0.0, g, sr);
            noise_part(ts, 0, 900.0, 0.7, 0.35, 0.025, d, g, seed, sr);
        }
        38 | 40 => {
            tone(ts, 210.0, 140.0, 0.5, 0.14, 1, d, 0.0, g, sr);
            noise_part(ts, 1, 2100.0, 0.8, 0.8, 0.2, d, g, seed, sr);
        }
        37 => tone(ts, 900.0, 600.0, 0.5, 0.04, 2, d, 0.0, g, sr),
        39 => {
            for i in 0..3 {
                noise_part(ts, 1, 1500.0, 1.2, 0.6, 0.03, off(i as f32 * 0.011), g, seed.wrapping_add(i * 977), sr);
            }
            noise_part(ts, 1, 1500.0, 1.2, 0.6, 0.18, off(0.033), g, seed.wrapping_add(31), sr);
        }
        42 | 44 => noise_part(ts, 2, 7500.0, 0.7, 0.45, 0.045, d, g, seed, sr),
        46 => noise_part(ts, 2, 7000.0, 0.7, 0.45, 0.3, d, g, seed, sr),
        41 | 43 | 45 | 47 | 48 | 50 => {
            let f = mtof(m as f32) * 1.1;
            tone(ts, f * 1.6, f, 0.8, 0.3, 0, d, 0.0, g, sr);
        }
        49 | 57 => noise_part(ts, 2, 5200.0, 0.6, 0.5, 1.4, d, g, seed, sr),
        51 | 59 => {
            noise_part(ts, 2, 7800.0, 0.8, 0.3, 0.55, d, g, seed, sr);
            tone(ts, 5400.0, 5300.0, 0.12, 0.4, 2, d, 0.0, g, sr);
        }
        56 => {
            tone(ts, 560.0, 540.0, 0.4, 0.25, 2, d, 0.0, g, sr);
            tone(ts, 840.0, 800.0, 0.4, 0.25, 2, d, 0.0, g, sr);
        }
        _ => noise_part(ts, 2, 7500.0, 0.7, 0.45, 0.045, d, g, seed, sr),
    }
}

pub struct Shared {
    pub playing: AtomicBool,
    pub metro: AtomicBool,
    pos: AtomicU64,
    peak_l: AtomicU32,
    peak_r: AtomicU32,
    pub callbacks: AtomicU64,
    pub anchor_pos: AtomicU64,
    pub anchor_ns: AtomicU64,
    pub anchor_seq: AtomicU64,
    gain: Vec<AtomicU32>,
    pan: Vec<AtomicU32>,
    send: Vec<AtomicU32>,
    dsend: Vec<AtomicU32>,
    master: AtomicU32,
    rev_mix: AtomicU32,
    dly_time: AtomicU32,
    dly_fb: AtomicU32,
    dly_mix: AtomicU32,
}
fn af(v: f32) -> AtomicU32 {
    AtomicU32::new(v.to_bits())
}
fn lf(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}
fn sf(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed)
}
impl Shared {
    pub fn new() -> Arc<Shared> {
        let v = |x: f32| (0..MAX_TRACKS).map(|_| af(x)).collect::<Vec<_>>();
        Arc::new(Shared {
            playing: AtomicBool::new(false),
            metro: AtomicBool::new(false),
            pos: AtomicU64::new(0),
            peak_l: af(0.0),
            peak_r: af(0.0),
            callbacks: AtomicU64::new(0),
            anchor_pos: AtomicU64::new(0),
            anchor_ns: AtomicU64::new(0),
            anchor_seq: AtomicU64::new(0),
            gain: v(0.8),
            pan: v(0.0),
            send: v(0.0),
            dsend: v(0.0),
            master: af(0.8),
            rev_mix: af(0.25),
            dly_time: af(0.3),
            dly_fb: af(0.3),
            dly_mix: af(0.2),
        })
    }
    pub fn position(&self) -> f64 {
        f64::from_bits(self.pos.load(Ordering::Relaxed))
    }
    pub fn anchor(&self) -> (u64, f64, u64) {
        let q = self.anchor_seq.load(Ordering::Acquire);
        (q, f64::from_bits(self.anchor_pos.load(Ordering::Relaxed)), self.anchor_ns.load(Ordering::Relaxed))
    }
    pub fn peaks(&self) -> (f32, f32) {
        (lf(&self.peak_l), lf(&self.peak_r))
    }
    pub fn set_mix(&self, song: &Song) {
        let mixes = song.mixes();
        let any = mixes.iter().any(|m| m.1.solo);
        for (i, (_, m)) in mixes.iter().enumerate().take(MAX_TRACKS) {
            let muted = m.mute || (any && !m.solo);
            sf(&self.gain[i], if muted { 0.0 } else { m.vol });
            sf(&self.pan[i], m.pan);
            sf(&self.send[i], m.send);
            sf(&self.dsend[i], m.dsend);
        }
        let ms = &song.master;
        sf(&self.master, ms.vol);
        sf(&self.rev_mix, if ms.reverb.on { ms.reverb.mix } else { 0.0 });
        sf(&self.dly_time, ms.delay.time);
        sf(&self.dly_fb, ms.delay.fb);
        sf(&self.dly_mix, if ms.delay.on { ms.delay.mix } else { 0.0 });
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}
impl Comb {
    fn new(n: usize) -> Self {
        Comb { buf: vec![0.0; n.max(1)], i: 0, store: 0.0 }
    }
    #[inline]
    fn tick(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let o = self.buf[self.i];
        self.store = o * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * fb;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        o
    }
}
struct Allpass {
    buf: Vec<f32>,
    i: usize,
}
impl Allpass {
    fn new(n: usize) -> Self {
        Allpass { buf: vec![0.0; n.max(1)], i: 0 }
    }
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let o = b - x;
        self.buf[self.i] = x + b * 0.5;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        o
    }
}
struct Reverb {
    cl: Vec<Comb>,
    cr: Vec<Comb>,
    al: Vec<Allpass>,
    ar: Vec<Allpass>,
}
impl Reverb {
    fn new(sr: f32) -> Self {
        let sc = |n: usize| ((n as f32) * sr / 44100.0) as usize;
        let ct = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let at = [556, 441, 341, 225];
        Reverb {
            cl: ct.iter().map(|&n| Comb::new(sc(n))).collect(),
            cr: ct.iter().map(|&n| Comb::new(sc(n + 23))).collect(),
            al: at.iter().map(|&n| Allpass::new(sc(n))).collect(),
            ar: at.iter().map(|&n| Allpass::new(sc(n + 23))).collect(),
        }
    }
    #[inline]
    fn tick(&mut self, xl: f32, xr: f32) -> (f32, f32) {
        let inp = (xl + xr) * 0.015;
        let (mut ol, mut or) = (0.0, 0.0);
        for c in self.cl.iter_mut() {
            ol += c.tick(inp, 0.86, 0.25);
        }
        for c in self.cr.iter_mut() {
            or += c.tick(inp, 0.86, 0.25);
        }
        for a in self.al.iter_mut() {
            ol = a.tick(ol);
        }
        for a in self.ar.iter_mut() {
            or = a.tick(or);
        }
        (ol * 3.0, or * 3.0)
    }
}
struct StereoDelay {
    bl: Vec<f32>,
    br: Vec<f32>,
    w: usize,
    time: f32,
}
impl StereoDelay {
    fn new(sr: f32) -> Self {
        let n = (sr * 2.1) as usize + 4;
        StereoDelay { bl: vec![0.0; n], br: vec![0.0; n], w: 0, time: 0.3 * sr }
    }
    #[inline]
    fn tick(&mut self, xl: f32, xr: f32, target: f32, fb: f32) -> (f32, f32) {
        self.time += (target - self.time) * 0.0005;
        let n = self.bl.len();
        let rp = self.w as f32 - self.time + n as f32;
        let i0 = rp.floor() as usize;
        let fr = rp - i0 as f32;
        let (a, b) = (i0 % n, (i0 + 1) % n);
        let yl = self.bl[a] * (1.0 - fr) + self.bl[b] * fr;
        let yr = self.br[a] * (1.0 - fr) + self.br[b] * fr;
        self.bl[self.w] = xl + yl * fb;
        self.br[self.w] = xr + yr * fb;
        self.w = (self.w + 1) % n;
        (yl, yr)
    }
}
struct Compressor {
    gr_db: f32,
    att: f32,
    rel: f32,
}
impl Compressor {
    fn new(sr: f32) -> Self {
        Compressor { gr_db: 0.0, att: 1.0 - (-1.0 / (0.003 * sr)).exp(), rel: 1.0 - (-1.0 / (0.15 * sr)).exp() }
    }
    #[inline]
    fn gain(&mut self, l: f32, r: f32) -> f32 {
        let lvl = l.abs().max(r.abs()).max(1e-6);
        let db = 20.0 * lvl.log10();
        let (thr, knee, ratio) = (-6.0f32, 10.0f32, 6.0f32);
        let over = db - thr;
        let sl = 1.0 / ratio - 1.0;
        let target = if 2.0 * over < -knee {
            0.0
        } else if 2.0 * over.abs() <= knee {
            sl * (over + knee / 2.0).powi(2) / (2.0 * knee)
        } else {
            sl * over
        };
        let c = if target < self.gr_db { self.att } else { self.rel };
        self.gr_db += (target - self.gr_db) * c;
        10f32.powf(self.gr_db / 20.0)
    }
}

struct TrackSmooth {
    g: f32,
    pl: f32,
    pr: f32,
    send: f32,
    dsend: f32,
    init: bool,
}

pub struct SongPlayer {
    pub sr: f32,
    tracks: Vec<TrackSynth>,
    shared: Arc<Shared>,
    pos: u64,
    loop_: Option<(u64, u64)>,
    end_frames: u64,
    tail_frames: u64,
    pub done: bool,
    parallel: bool,
    aux: TrackSynth,
    beat_frames: f64,
    next_beat: i64,
    sm: Vec<TrackSmooth>,
    ml: Vec<f32>,
    mr: Vec<f32>,
    rl: Vec<f32>,
    rr: Vec<f32>,
    dl: Vec<f32>,
    dr: Vec<f32>,
    rev: Reverb,
    dly: StereoDelay,
    comp: Compressor,
    mg: f32,
    ph: f32,
    pk_l: f32,
    pk_r: f32,
}
pub struct PlayOpts {
    pub from: f64,
    pub looping: bool,
    pub parallel: bool,
    pub voices_per_track: usize,
    pub block: usize,
    pub tail: f64,
}
impl SongPlayer {
    pub fn new(
        sr: f32,
        events: Vec<Vec<Arc<NoteEv>>>,
        length: f64,
        loop_: Option<(f64, f64)>,
        beat_len: f64,
        shared: Arc<Shared>,
        o: &PlayOpts,
    ) -> Box<SongPlayer> {
        let fr = |t: f64| (t * sr as f64).round().max(0.0) as u64;
        let tracks: Vec<TrackSynth> = events
            .into_iter()
            .take(MAX_TRACKS)
            .map(|evs| {
                let mut v: Vec<(u64, Arc<NoteEv>)> = evs.into_iter().map(|e| (fr(e.t), e)).collect();
                v.sort_by_key(|e| e.0);
                TrackSynth::new(v, o.voices_per_track, o.block)
            })
            .collect();
        let n = tracks.len();
        let loop_f = loop_.map(|(a, b)| (fr(a), fr(b))).filter(|(a, b)| o.looping && *b as f64 > *a as f64 + 0.05 * sr as f64);
        let mut p = Box::new(SongPlayer {
            sr,
            tracks,
            shared,
            pos: 0,
            loop_: loop_f,
            end_frames: fr(length),
            tail_frames: fr(o.tail),
            done: false,
            parallel: o.parallel,
            aux: TrackSynth::new(vec![], 8, o.block),
            beat_frames: beat_len * sr as f64,
            next_beat: 0,
            sm: (0..n).map(|_| TrackSmooth { g: 0.0, pl: 1.0, pr: 1.0, send: 0.0, dsend: 0.0, init: false }).collect(),
            ml: vec![0.0; o.block],
            mr: vec![0.0; o.block],
            rl: vec![0.0; o.block],
            rr: vec![0.0; o.block],
            dl: vec![0.0; o.block],
            dr: vec![0.0; o.block],
            rev: Reverb::new(sr),
            dly: StereoDelay::new(sr),
            comp: Compressor::new(sr),
            mg: 0.8,
            ph: 0.0,
            pk_l: 0.0,
            pk_r: 0.0,
        });
        p.seek(fr(o.from));
        p
    }
    pub fn seek(&mut self, frame: u64) {
        self.pos = frame;
        for t in self.tracks.iter_mut() {
            t.seek(frame);
        }
        self.next_beat = (frame as f64 / self.beat_frames.max(1.0) - 1e-6).ceil() as i64;
    }
    pub fn position(&self) -> f64 {
        self.pos as f64 / self.sr as f64
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let mut done = 0;
        while done < n {
            let mut take = n - done;
            if let Some((ls, le)) = self.loop_ {
                if self.pos >= le {
                    self.seek(ls);
                }
                take = take.min((le - self.pos) as usize);
            }
            let take = take.max(1);
            self.sub(&mut l[done..done + take], &mut r[done..done + take]);
            self.pos += take as u64;
            done += take;
        }
        let peak = |a: &[f32]| a.iter().fold(0f32, |m, x| m.max(x.abs()));
        self.pk_l = (self.pk_l * 0.92).max(peak(l));
        self.pk_r = (self.pk_r * 0.92).max(peak(r));
        sf(&self.shared.peak_l, self.pk_l);
        sf(&self.shared.peak_r, self.pk_r);
        self.shared.pos.store(self.position().to_bits(), Ordering::Relaxed);
        if self.loop_.is_none() && self.pos >= self.end_frames + self.tail_frames {
            self.done = true;
        }
    }
    fn sub(&mut self, ol: &mut [f32], or: &mut [f32]) {
        let n = ol.len();
        let (sr, pos) = (self.sr, self.pos);
        let sh = self.shared.clone();
        if self.parallel {
            self.tracks.par_iter_mut().for_each(|t| t.render(pos, n, sr));
        } else {
            for t in self.tracks.iter_mut() {
                t.render(pos, n, sr);
            }
        }
        for b in [&mut self.ml, &mut self.mr, &mut self.rl, &mut self.rr, &mut self.dl, &mut self.dr] {
            b[..n].fill(0.0);
        }
        for (i, t) in self.tracks.iter().enumerate() {
            let s = &mut self.sm[i];
            let (tg, tp, ts, td) = (lf(&sh.gain[i]), lf(&sh.pan[i]), lf(&sh.send[i]), lf(&sh.dsend[i]));
            let (tl, tr) = pan_gains(tp);
            if !s.init {
                s.init = true;
                s.g = tg;
                s.pl = tl;
                s.pr = tr;
                s.send = ts;
                s.dsend = td;
            }
            let inv = 1.0 / n as f32;
            let (dg, dpl, dpr, dsn, dds) =
                ((tg - s.g) * inv, (tl - s.pl) * inv, (tr - s.pr) * inv, (ts - s.send) * inv, (td - s.dsend) * inv);
            let (mut g, mut pl, mut pr, mut sn, mut ds) = (s.g, s.pl, s.pr, s.send, s.dsend);
            for k in 0..n {
                g += dg;
                pl += dpl;
                pr += dpr;
                sn += dsn;
                ds += dds;
                let (a, b) = (t.l[k] * g * pl, t.r[k] * g * pr);
                self.ml[k] += a;
                self.mr[k] += b;
                if sn > 1e-5 {
                    self.rl[k] += a * sn;
                    self.rr[k] += b * sn;
                }
                if ds > 1e-5 {
                    self.dl[k] += a * ds;
                    self.dr[k] += b * ds;
                }
            }
            s.g = tg;
            s.pl = tl;
            s.pr = tr;
            s.send = ts;
            s.dsend = td;
        }
        let (tm, rmix, dmix, dfb, dtime) =
            (lf(&sh.master), lf(&sh.rev_mix), lf(&sh.dly_mix), lf(&sh.dly_fb).min(0.92), lf(&sh.dly_time).clamp(0.02, 2.0) * self.sr);
        let dm = (tm - self.mg) / n as f32;
        for k in 0..n {
            let (rv_l, rv_r) = self.rev.tick(self.rl[k], self.rr[k]);
            let (d_l, d_r) = self.dly.tick(self.dl[k], self.dr[k], dtime, dfb);
            self.mg += dm;
            let (mut a, mut b) = ((self.ml[k] + rv_l * rmix + d_l * dmix) * self.mg, (self.mr[k] + rv_r * rmix + d_r * dmix) * self.mg);
            if !a.is_finite() {
                a = 0.0;
            }
            if !b.is_finite() {
                b = 0.0;
            }
            let g = self.comp.gain(a, b);
            ol[k] = (a * g).clamp(-1.0, 1.0);
            or[k] = (b * g).clamp(-1.0, 1.0);
        }
        if sh.metro.load(Ordering::Relaxed) {
            loop {
                let bt = self.next_beat as f64 * self.beat_frames;
                if bt >= (pos + n as u64) as f64 {
                    break;
                }
                if bt >= pos as f64 {
                    self.aux.click(self.next_beat % 4 == 0, (bt - pos as f64) as u32, sr);
                }
                self.next_beat += 1;
            }
        } else {
            self.next_beat = ((pos + n as u64) as f64 / self.beat_frames.max(1.0)).ceil() as i64;
        }
        self.aux.render(pos, n, sr);
        for k in 0..n {
            ol[k] = (ol[k] + self.aux.l[k]).clamp(-1.0, 1.0);
            or[k] = (or[k] + self.aux.r[k]).clamp(-1.0, 1.0);
        }
        let _ = self.ph;
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/music/dsp/tests.rs"]
mod tests;
