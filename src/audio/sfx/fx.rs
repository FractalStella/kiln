use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FxKind {
    HighPass,
    LowPass,
    Denoise,
    Gate,
    DeEss,
    Eq,
    Comp,
    NormPeak,
    NormLoud,
    Limiter,
    Reverb,
    Trim,
}

pub struct Param {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub unit: &'static str,
}
macro_rules! pr {
    ($n:expr, $a:expr, $b:expr, $d:expr, $u:expr) => {
        Param { name: $n, min: $a, max: $b, def: $d, unit: $u }
    };
}

impl FxKind {
    pub const ALL: [FxKind; 12] = [
        Self::Trim,
        Self::HighPass,
        Self::Denoise,
        Self::Gate,
        Self::DeEss,
        Self::Eq,
        Self::Comp,
        Self::LowPass,
        Self::Reverb,
        Self::NormPeak,
        Self::NormLoud,
        Self::Limiter,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::HighPass => "High-pass (rumble cut)",
            Self::LowPass => "Low-pass",
            Self::Denoise => "Noise reduction",
            Self::Gate => "Noise gate",
            Self::DeEss => "De-esser",
            Self::Eq => "EQ (3 band)",
            Self::Comp => "Compressor",
            Self::NormPeak => "Normalise (peak)",
            Self::NormLoud => "Normalise (loudness)",
            Self::Limiter => "Limiter",
            Self::Reverb => "Room reverb",
            Self::Trim => "Trim silence",
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Self::HighPass => {
                "Removes low rumble, desk bumps and mic-stand thumps below the cutoff. 80 Hz suits most voices; go higher for small or telephone voices."
            }
            Self::LowPass => "Removes very high hiss / sizzle above the cutoff.",
            Self::Denoise => {
                "Spectral noise reduction. Best: record a few seconds of room tone (silence) and press 'Learn noise' on it. Without a profile it guesses the noise from the quietest moments."
            }
            Self::Gate => "Turns the level down between phrases (breaths, room noise). Range = how far it turns down.",
            Self::DeEss => "Tames harsh S / SH / T sounds. Lower the threshold until the esses stop stinging.",
            Self::Eq => "Low shelf (120 Hz) for body, a mid bell for presence / boxiness, high shelf (8 kHz) for air.",
            Self::Comp => "Evens out loud and quiet words. Ratio 2-4 is natural; more sounds 'radio'.",
            Self::NormPeak => "Turns the whole clip up / down so its loudest sample hits the target.",
            Self::NormLoud => {
                "Makes every clip sound equally loud (integrated LUFS, like games / streaming specs). -16 LUFS for game dialogue, -23 for broadcast. Peaks are held under the ceiling."
            }
            Self::Limiter => "Stops peaks from going over the ceiling (no clipping).",
            Self::Reverb => "Adds a small room around a dry recording.",
            Self::Trim => "Cuts silence at the start and end, keeping a little padding.",
        }
    }
    pub fn params(self) -> &'static [Param] {
        match self {
            Self::HighPass => &[pr!("cutoff", 20.0, 400.0, 80.0, "Hz")],
            Self::LowPass => &[pr!("cutoff", 2000.0, 20000.0, 12000.0, "Hz")],
            Self::Denoise => {
                &[pr!("reduction", 0.0, 40.0, 18.0, "dB"), pr!("sensitivity", -6.0, 12.0, 3.0, "dB"), pr!("smoothing", 0.0, 0.95, 0.6, "")]
            }
            Self::Gate => &[
                pr!("threshold", -80.0, -20.0, -50.0, "dB"),
                pr!("range", 0.0, 80.0, 25.0, "dB"),
                pr!("release", 10.0, 500.0, 150.0, "ms"),
            ],
            Self::DeEss => &[
                pr!("frequency", 3000.0, 10000.0, 6000.0, "Hz"),
                pr!("threshold", -50.0, 0.0, -28.0, "dB"),
                pr!("max cut", 0.0, 20.0, 8.0, "dB"),
            ],
            Self::Eq => &[
                pr!("low", -12.0, 12.0, 0.0, "dB"),
                pr!("mid", -12.0, 12.0, 0.0, "dB"),
                pr!("mid freq", 200.0, 5000.0, 2500.0, "Hz"),
                pr!("high", -12.0, 12.0, 0.0, "dB"),
            ],
            Self::Comp => &[
                pr!("threshold", -40.0, 0.0, -18.0, "dB"),
                pr!("ratio", 1.0, 20.0, 3.0, ":1"),
                pr!("attack", 1.0, 100.0, 8.0, "ms"),
                pr!("release", 20.0, 500.0, 120.0, "ms"),
                pr!("makeup", 0.0, 24.0, 3.0, "dB"),
            ],
            Self::NormPeak => &[pr!("target", -12.0, 0.0, -1.0, "dBFS")],
            Self::NormLoud => &[pr!("target", -30.0, -10.0, -16.0, "LUFS"), pr!("ceiling", -6.0, 0.0, -1.0, "dBFS")],
            Self::Limiter => &[pr!("ceiling", -12.0, 0.0, -1.0, "dBFS"), pr!("release", 10.0, 300.0, 60.0, "ms")],
            Self::Reverb => &[pr!("room", 0.0, 1.0, 0.35, ""), pr!("mix", 0.0, 1.0, 0.15, "")],
            Self::Trim => &[pr!("threshold", -70.0, -20.0, -45.0, "dBFS"), pr!("padding", 0.0, 500.0, 80.0, "ms")],
        }
    }
}

fn yes() -> bool {
    true
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fx {
    pub kind: FxKind,
    #[serde(default = "yes")]
    pub on: bool,
    #[serde(default)]
    pub p: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profile: Vec<f32>,
}
impl Fx {
    pub fn new(kind: FxKind) -> Fx {
        Fx { kind, on: true, p: kind.params().iter().map(|p| p.def).collect(), profile: vec![] }
    }
    pub fn with(kind: FxKind, vals: &[f32]) -> Fx {
        let mut f = Fx::new(kind);
        for (i, v) in vals.iter().enumerate() {
            if i < f.p.len() {
                f.p[i] = *v;
            }
        }
        f
    }
    pub fn v(&self, i: usize) -> f32 {
        let ps = self.kind.params();
        self.p.get(i).copied().unwrap_or_else(|| ps.get(i).map_or(0.0, |p| p.def))
    }
    pub fn fix(&mut self) {
        let ps = self.kind.params();
        self.p.resize(ps.len(), 0.0);
        for (i, p) in ps.iter().enumerate() {
            if !self.p[i].is_finite() {
                self.p[i] = p.def;
            }
            self.p[i] = self.p[i].clamp(p.min, p.max);
        }
    }
}

pub fn presets() -> Vec<(&'static str, &'static str, Vec<Fx>)> {
    use FxKind::*;
    vec![
        (
            "Clean dialogue",
            "rumble cut, light noise reduction, de-ess, gentle compression, -16 LUFS",
            vec![
                Fx::new(Trim),
                Fx::new(HighPass),
                Fx::with(Denoise, &[12.0, 3.0, 0.6]),
                Fx::new(DeEss),
                Fx::with(Comp, &[-20.0, 2.5, 8.0, 120.0, 2.0]),
                Fx::with(NormLoud, &[-16.0, -1.0]),
            ],
        ),
        (
            "Game-ready (loud)",
            "punchier: more compression, presence boost, -14 LUFS",
            vec![
                Fx::new(Trim),
                Fx::with(HighPass, &[90.0]),
                Fx::with(Denoise, &[15.0, 3.0, 0.6]),
                Fx::new(DeEss),
                Fx::with(Eq, &[1.0, 2.5, 3000.0, 2.0]),
                Fx::with(Comp, &[-22.0, 4.0, 5.0, 100.0, 4.0]),
                Fx::with(NormLoud, &[-14.0, -1.0]),
            ],
        ),
        (
            "Broadcast (-23 LUFS)",
            "EBU R128 style level",
            vec![
                Fx::new(Trim),
                Fx::new(HighPass),
                Fx::with(Denoise, &[12.0, 3.0, 0.6]),
                Fx::new(DeEss),
                Fx::new(Comp),
                Fx::with(NormLoud, &[-23.0, -1.0]),
            ],
        ),
        (
            "Noisy room rescue",
            "strong noise reduction + gate",
            vec![
                Fx::new(Trim),
                Fx::with(HighPass, &[100.0]),
                Fx::with(Denoise, &[28.0, 5.0, 0.7]),
                Fx::with(Gate, &[-45.0, 30.0, 150.0]),
                Fx::new(DeEss),
                Fx::new(Comp),
                Fx::with(NormLoud, &[-16.0, -1.0]),
            ],
        ),
        (
            "Telephone / radio",
            "band-limited, crunchy",
            vec![
                Fx::with(HighPass, &[350.0]),
                Fx::with(LowPass, &[3400.0]),
                Fx::with(Eq, &[-6.0, 6.0, 1500.0, -6.0]),
                Fx::with(Comp, &[-25.0, 8.0, 3.0, 80.0, 6.0]),
                Fx::with(NormLoud, &[-16.0, -1.0]),
            ],
        ),
        (
            "Big monster",
            "low and roomy (pair with the pitch slider)",
            vec![
                Fx::new(HighPass),
                Fx::with(Eq, &[6.0, -3.0, 800.0, -4.0]),
                Fx::with(Comp, &[-24.0, 4.0, 10.0, 150.0, 4.0]),
                Fx::with(Reverb, &[0.7, 0.25]),
                Fx::with(NormLoud, &[-16.0, -1.0]),
            ],
        ),
        ("Peak only (-1 dB)", "no colouring, just level", vec![Fx::new(NormPeak)]),
    ]
}

pub fn apply_chain(d: &mut Vec<f32>, rate: f32, chain: &[Fx]) {
    for f in chain {
        if f.on && !d.is_empty() {
            apply(d, rate, f);
        }
    }
}

pub fn apply(d: &mut Vec<f32>, rate: f32, f: &Fx) {
    let sr = rate.max(1000.0);
    let v = |i| f.v(i);
    match f.kind {
        FxKind::HighPass => {
            let mut a = Bq::new(1, v(0), 0.7071, 0.0, sr);
            let mut b = Bq::new(1, v(0), 0.7071, 0.0, sr);
            for x in d.iter_mut() {
                *x = b.tick(a.tick(*x));
            }
        }
        FxKind::LowPass => {
            let mut a = Bq::new(0, v(0), 0.7071, 0.0, sr);
            let mut b = Bq::new(0, v(0), 0.7071, 0.0, sr);
            for x in d.iter_mut() {
                *x = b.tick(a.tick(*x));
            }
        }
        FxKind::Eq => {
            let mut l = Bq::new(3, 120.0, 0.7071, v(0), sr);
            let mut m = Bq::new(2, v(2), 1.0, v(1), sr);
            let mut h = Bq::new(4, 8000.0, 0.7071, v(3), sr);
            for x in d.iter_mut() {
                *x = h.tick(m.tick(l.tick(*x)));
            }
        }
        FxKind::Denoise => {
            let prof = if f.profile.len() == BINS { f.profile.clone() } else { auto_profile(d) };
            denoise(d, &prof, v(0), v(1), v(2));
        }
        FxKind::Gate => gate(d, sr, v(0), v(1), v(2)),
        FxKind::DeEss => deess(d, sr, v(0), v(1), v(2)),
        FxKind::Comp => comp(d, sr, v(0), v(1), v(2), v(3), v(4)),
        FxKind::NormPeak => {
            let pk = peak(d);
            if pk > 1e-6 {
                let g = db2a(v(0)) / pk;
                for x in d.iter_mut() {
                    *x *= g;
                }
            }
        }
        FxKind::NormLoud => {
            let l = lufs(d, sr);
            if l > -69.0 {
                let g = db2a(v(0) - l);
                for x in d.iter_mut() {
                    *x *= g;
                }
            }
            if peak(d) > db2a(v(1)) {
                limit(d, sr, v(1), 60.0);
            }
        }
        FxKind::Limiter => limit(d, sr, v(0), v(1)),
        FxKind::Reverb => reverb(d, sr, v(0), v(1)),
        FxKind::Trim => trim(d, sr, v(0), v(1)),
    }
}

pub fn db2a(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
pub fn a2db(a: f32) -> f32 {
    if a <= 1e-9 { -180.0 } else { 20.0 * a.log10() }
}
pub fn peak(d: &[f32]) -> f32 {
    d.iter().fold(0f32, |m, x| m.max(x.abs()))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub peak_db: f32,
    pub rms_db: f32,
    pub lufs: f32,
    pub floor_db: f32,
    pub clipped: usize,
    pub secs: f32,
}
pub fn stats(d: &[f32], rate: f32) -> Stats {
    if d.is_empty() {
        return Stats { peak_db: -180.0, rms_db: -180.0, lufs: -70.0, floor_db: -180.0, ..Default::default() };
    }
    let ms = d.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / d.len() as f64;
    let w = ((rate * 0.05) as usize).max(1);
    let mut rms: Vec<f32> = d.chunks(w).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    rms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let floor = rms[(rms.len() / 10).min(rms.len() - 1)];
    Stats {
        peak_db: a2db(peak(d)),
        rms_db: a2db(ms.sqrt() as f32),
        lufs: lufs(d, rate),
        floor_db: a2db(floor),
        clipped: d.iter().filter(|x| x.abs() >= 0.999).count(),
        secs: d.len() as f32 / rate.max(1.0),
    }
}

#[derive(Clone, Copy, Default)]
pub struct Bq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}
impl Bq {
    pub fn new(kind: u8, f: f32, q: f32, gain_db: f32, sr: f32) -> Bq {
        let w = 2.0 * PI * f.clamp(5.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q.max(0.05));
        let a = 10f32.powf(gain_db / 40.0);
        let sq = 2.0 * a.sqrt() * al;
        let (b0, b1, b2, a0, a1, a2) = match kind {
            0 => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al),
            1 => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al),
            2 => (1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a),
            3 => (
                a * ((a + 1.0) - (a - 1.0) * c + sq),
                2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                a * ((a + 1.0) - (a - 1.0) * c - sq),
                (a + 1.0) + (a - 1.0) * c + sq,
                -2.0 * ((a - 1.0) + (a + 1.0) * c),
                (a + 1.0) + (a - 1.0) * c - sq,
            ),
            4 => (
                a * ((a + 1.0) + (a - 1.0) * c + sq),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                a * ((a + 1.0) + (a - 1.0) * c - sq),
                (a + 1.0) - (a - 1.0) * c + sq,
                2.0 * ((a - 1.0) - (a + 1.0) * c),
                (a + 1.0) - (a - 1.0) * c - sq,
            ),
            _ => (al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al),
        };
        Bq { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}
fn coef(ms: f32, sr: f32) -> f32 {
    (-1.0 / (ms.max(0.01) * 0.001 * sr)).exp()
}

pub fn lufs(d: &[f32], sr: f32) -> f32 {
    let mut hs = Bq::new(4, 1681.97, 0.7071, 4.0, sr);
    let mut hp = Bq::new(1, 38.13, 0.5, 0.0, sr);
    let k: Vec<f32> = d.iter().map(|&x| hp.tick(hs.tick(x))).collect();
    let blk = ((0.4 * sr) as usize).max(1);
    let hop = (blk / 4).max(1);
    let mut ms = vec![];
    if k.len() < blk {
        ms.push(k.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / k.len().max(1) as f64);
    }
    let mut i = 0;
    while i + blk <= k.len() {
        ms.push(k[i..i + blk].iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / blk as f64);
        i += hop;
    }
    let lu = |m: f64| -0.691 + 10.0 * m.max(1e-20).log10();
    let a: Vec<f64> = ms.into_iter().filter(|m| lu(*m) > -70.0).collect();
    if a.is_empty() {
        return -70.0;
    }
    let rel = lu(a.iter().sum::<f64>() / a.len() as f64) - 10.0;
    let g: Vec<f64> = a.into_iter().filter(|m| lu(*m) > rel).collect();
    if g.is_empty() {
        return -70.0;
    }
    lu(g.iter().sum::<f64>() / g.len() as f64) as f32
}

fn gate(d: &mut [f32], sr: f32, thr_db: f32, range_db: f32, rel_ms: f32) {
    let thr = db2a(thr_db);
    let floor = db2a(-range_db);
    let (ea, er) = (coef(1.0, sr), coef(40.0, sr));
    let (ga, gr) = (coef(2.0, sr), coef(rel_ms, sr));
    let hold = (0.05 * sr) as u32;
    let (mut env, mut g, mut held) = (0f32, 1f32, 0u32);
    for x in d.iter_mut() {
        let a = x.abs();
        env = if a > env { ea * env + (1.0 - ea) * a } else { er * env + (1.0 - er) * a };
        let open = env > thr;
        if open {
            held = hold;
        } else if held > 0 {
            held -= 1;
        }
        let tgt = if open || held > 0 { 1.0 } else { floor };
        let c = if tgt > g { ga } else { gr };
        g = c * g + (1.0 - c) * tgt;
        *x *= g;
    }
}
fn deess(d: &mut [f32], sr: f32, hz: f32, thr_db: f32, max_db: f32) {
    let mut hp = Bq::new(1, hz, 0.7071, 0.0, sr);
    let (ea, er) = (coef(0.5, sr), coef(60.0, sr));
    let mut env = 0f32;
    let mut g = 1f32;
    let gs = coef(2.0, sr);
    for x in d.iter_mut() {
        let h = hp.tick(*x);
        let a = h.abs();
        env = if a > env { ea * env + (1.0 - ea) * a } else { er * env + (1.0 - er) * a };
        let over = a2db(env) - thr_db;
        let tgt = if over > 0.0 { db2a(-(over * 0.7).min(max_db)) } else { 1.0 };
        g = gs * g + (1.0 - gs) * tgt;
        *x = (*x - h) + h * g;
    }
}
fn comp(d: &mut [f32], sr: f32, thr: f32, ratio: f32, att: f32, rel: f32, makeup: f32) {
    let (ca, cr) = (coef(att, sr), coef(rel, sr));
    let knee = 6.0;
    let mut env_db = -120f32;
    let mk = db2a(makeup);
    let slope = 1.0 - 1.0 / ratio.max(1.0);
    for x in d.iter_mut() {
        let lv = a2db(x.abs()).max(-120.0);
        let c = if lv > env_db { ca } else { cr };
        env_db = c * env_db + (1.0 - c) * lv;
        let o = env_db - thr;
        let gr = if o <= -knee / 2.0 {
            0.0
        } else if o >= knee / 2.0 {
            o * slope
        } else {
            slope * (o + knee / 2.0).powi(2) / (2.0 * knee)
        };
        *x *= db2a(-gr) * mk;
    }
}
pub fn limit(d: &mut [f32], sr: f32, ceil_db: f32, rel_ms: f32) {
    let c = db2a(ceil_db);
    let n = d.len();
    if n == 0 {
        return;
    }
    let mut g: Vec<f32> = d.iter().map(|x| if x.abs() > c { c / x.abs() } else { 1.0 }).collect();
    let ka = 1.0 - coef(1.5, sr);
    for i in (0..n - 1).rev() {
        let b = g[i + 1] + (1.0 - g[i + 1]) * ka;
        if b < g[i] {
            g[i] = b;
        }
    }
    let kr = 1.0 - coef(rel_ms, sr);
    for i in 1..n {
        let b = g[i - 1] + (1.0 - g[i - 1]) * kr;
        if b < g[i] {
            g[i] = b;
        }
    }
    for (x, k) in d.iter_mut().zip(g) {
        *x = (*x * k).clamp(-c, c);
    }
}
fn reverb(d: &mut Vec<f32>, sr: f32, room: f32, mix: f32) {
    let sc = 0.6 + room * 0.8;
    let tail = ((0.3 + room * 1.4) * sr) as usize;
    let dry: Vec<f32> = d.clone();
    d.resize(d.len() + tail, 0.0);
    let mut combs: Vec<(Vec<f32>, usize, f32)> =
        [29.7f32, 37.1, 41.1, 43.7].iter().map(|ms| (vec![0.0; ((ms * sc * 0.001 * sr) as usize).max(1)], 0, 0.0)).collect();
    let mut aps: Vec<(Vec<f32>, usize)> = [5.0f32, 1.7].iter().map(|ms| (vec![0.0; ((ms * 0.001 * sr) as usize).max(1)], 0)).collect();
    let fb = 0.7 + room * 0.25;
    let damp = 0.3;
    for (i, out) in d.iter_mut().enumerate() {
        let x = dry.get(i).copied().unwrap_or(0.0);
        let mut s = 0.0;
        for (b, p, st) in combs.iter_mut() {
            let o = b[*p];
            *st = o * (1.0 - damp) + *st * damp;
            b[*p] = x + *st * fb;
            *p = (*p + 1) % b.len();
            s += o;
        }
        s *= 0.25;
        for (b, p) in aps.iter_mut() {
            let bo = b[*p];
            let o = bo - s;
            b[*p] = s + bo * 0.5;
            *p = (*p + 1) % b.len();
            s = o;
        }
        *out = x * (1.0 - mix * 0.5) + s * mix;
    }
    let th = db2a(-70.0);
    while d.len() > dry.len() && d.last().is_some_and(|x| x.abs() < th) {
        d.pop();
    }
}
fn trim(d: &mut Vec<f32>, sr: f32, thr_db: f32, pad_ms: f32) {
    let w = ((sr * 0.01) as usize).max(1);
    let th = db2a(thr_db);
    let loud: Vec<bool> = d.chunks(w).map(|c| peak(c) > th).collect();
    let (Some(a), Some(b)) = (loud.iter().position(|x| *x), loud.iter().rposition(|x| *x)) else { return };
    let pad = (pad_ms * 0.001 * sr) as usize;
    let s = (a * w).saturating_sub(pad);
    let e = ((b + 1) * w + pad).min(d.len());
    if s >= e {
        return;
    }
    let mut v = d[s..e].to_vec();
    let f = ((sr * 0.005) as usize).min(v.len() / 2);
    let n = v.len();
    for i in 0..f {
        let k = i as f32 / f as f32;
        v[i] *= k;
        v[n - 1 - i] *= k;
    }
    *d = v;
}

const N: usize = 1024;
const HOP: usize = 256;
pub const BINS: usize = N / 2 + 1;
fn fft(re: &mut [f32], im: &mut [f32], inv: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = 2.0 * std::f64::consts::PI / len as f64 * if inv { 1.0 } else { -1.0 };
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f64, 0f64);
            for k in 0..len / 2 {
                let (a, b) = (i + k, i + k + len / 2);
                let tr = re[b] * cr as f32 - im[b] * ci as f32;
                let ti = re[b] * ci as f32 + im[b] * cr as f32;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
    if inv {
        let s = 1.0 / n as f32;
        for v in re.iter_mut() {
            *v *= s;
        }
        for v in im.iter_mut() {
            *v *= s;
        }
    }
}
fn hann() -> Vec<f32> {
    (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()).collect()
}
fn frame_mag(d: &[f32], at: usize, w: &[f32], re: &mut [f32], im: &mut [f32]) {
    for i in 0..N {
        re[i] = d.get(at + i).copied().unwrap_or(0.0) * w[i];
        im[i] = 0.0;
    }
    fft(re, im, false);
}
pub fn noise_profile(d: &[f32]) -> Vec<f32> {
    let w = hann();
    let (mut re, mut im) = (vec![0f32; N], vec![0f32; N]);
    let mut acc = vec![0f32; BINS];
    let mut n = 0;
    let mut at = 0;
    while at + N <= d.len().max(N) {
        frame_mag(d, at, &w, &mut re, &mut im);
        for k in 0..BINS {
            acc[k] += (re[k] * re[k] + im[k] * im[k]).sqrt();
        }
        n += 1;
        at += HOP;
        if d.len() < N {
            break;
        }
    }
    for a in acc.iter_mut() {
        *a /= n.max(1) as f32;
    }
    acc
}
fn auto_profile(d: &[f32]) -> Vec<f32> {
    let mut e: Vec<(f32, usize)> = vec![];
    let mut at = 0;
    while at + N <= d.len() {
        e.push((d[at..at + N].iter().map(|x| x * x).sum(), at));
        at += HOP;
    }
    if e.is_empty() {
        return noise_profile(d);
    }
    e.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let take = (e.len() / 10).max(1);
    let w = hann();
    let (mut re, mut im) = (vec![0f32; N], vec![0f32; N]);
    let mut acc = vec![0f32; BINS];
    for (_, at) in &e[..take] {
        frame_mag(d, *at, &w, &mut re, &mut im);
        for k in 0..BINS {
            acc[k] += (re[k] * re[k] + im[k] * im[k]).sqrt();
        }
    }
    for a in acc.iter_mut() {
        *a /= take as f32;
    }
    acc
}
fn denoise(d: &mut Vec<f32>, prof: &[f32], red_db: f32, sens_db: f32, smooth: f32) {
    if prof.len() != BINS || d.is_empty() {
        return;
    }
    let w = hann();
    let floor = db2a(-red_db);
    let k = db2a(sens_db);
    let n0 = d.len();
    let mut x = vec![0f32; N];
    x.extend_from_slice(d);
    x.resize(x.len() + 2 * N, 0.0);
    let mut out = vec![0f32; x.len()];
    let (mut re, mut im) = (vec![0f32; N], vec![0f32; N]);
    let mut prev = vec![1f32; BINS];
    let mut g = vec![1f32; BINS];
    let mut ps = vec![0f32; BINS];
    let nf = 4.0 / std::f32::consts::PI * k * k;
    let mut at = 0;
    while at + N <= x.len() {
        for i in 0..N {
            re[i] = x[at + i] * w[i];
            im[i] = 0.0;
        }
        fft(&mut re, &mut im, false);
        for b in 0..BINS {
            let p = re[b] * re[b] + im[b] * im[b];
            let nn = prof[b] * prof[b] * nf;
            let a = if p > ps[b] * 4.0 { 0.2 } else { 0.7 };
            ps[b] = a * ps[b] + (1.0 - a) * p;
            let raw = if ps[b] > 1e-20 { ((ps[b] - nn) / ps[b]).max(0.0) } else { 0.0 };
            let v = raw.max(floor);
            let s = if v < prev[b] { smooth * prev[b] + (1.0 - smooth) * v } else { v };
            g[b] = s;
            prev[b] = s;
        }
        for b in 0..BINS {
            let gs = (g[b.saturating_sub(1)] + 2.0 * g[b] + g[(b + 1).min(BINS - 1)]) * 0.25;
            re[b] *= gs;
            im[b] *= gs;
            if b > 0 && b < N / 2 {
                re[N - b] *= gs;
                im[N - b] *= gs;
            }
        }
        fft(&mut re, &mut im, true);
        for i in 0..N {
            out[at + i] += re[i] * w[i] / 1.5;
        }
        at += HOP;
    }
    *d = out[N..N + n0].to_vec();
}

#[cfg(test)]
#[path = "../../../tests/unit/audio/sfx/fx/tests.rs"]
mod tests;
