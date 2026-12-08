use serde::{Deserialize, Serialize};

macro_rules! sfx_params { ($($f:ident),*) => {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
    pub struct SfxParams { $(pub $f: f32),* }
    impl SfxParams {
        pub fn get(&self, k: &str) -> f32 { match k { $(stringify!($f) => self.$f,)* _ => 0.0 } }
        pub fn set(&mut self, k: &str, v: f32) { match k { $(stringify!($f) => self.$f = v,)* _ => {} } }
    }
} }
sfx_params!(
    wave, attack, sustain, punch, decay, base_freq, freq_limit, slide, dslide, vib_depth, vib_speed, arp_mod, arp_speed, duty, duty_ramp,
    repeat, pha_offset, pha_ramp, lpf, lpf_ramp, lpf_res, hpf, hpf_ramp, volume, bits, crush
);

impl Default for SfxParams {
    fn default() -> Self {
        Self {
            wave: 0.0,
            attack: 0.0,
            sustain: 0.3,
            punch: 0.0,
            decay: 0.4,
            base_freq: 0.3,
            freq_limit: 0.0,
            slide: 0.0,
            dslide: 0.0,
            vib_depth: 0.0,
            vib_speed: 0.0,
            arp_mod: 0.0,
            arp_speed: 0.0,
            duty: 0.0,
            duty_ramp: 0.0,
            repeat: 0.0,
            pha_offset: 0.0,
            pha_ramp: 0.0,
            lpf: 1.0,
            lpf_ramp: 0.0,
            lpf_res: 0.0,
            hpf: 0.0,
            hpf_ramp: 0.0,
            volume: 0.5,
            bits: 16.0,
            crush: 1.0,
        }
    }
}
pub const WAVES: [&str; 4] = ["square", "saw", "sine", "noise"];
pub const RANGES: &[(&str, f32, f32, f32, &str)] = &[
    ("attack", 0.0, 1.0, 0.01, "Attack"),
    ("sustain", 0.0, 1.0, 0.01, "Sustain"),
    ("punch", 0.0, 1.0, 0.01, "Punch"),
    ("decay", 0.0, 1.0, 0.01, "Decay"),
    ("base_freq", 0.0, 1.0, 0.005, "Start frequency"),
    ("freq_limit", 0.0, 1.0, 0.01, "Min frequency cutoff"),
    ("slide", -1.0, 1.0, 0.01, "Slide"),
    ("dslide", -1.0, 1.0, 0.01, "Delta slide"),
    ("vib_depth", 0.0, 1.0, 0.01, "Vibrato depth"),
    ("vib_speed", 0.0, 1.0, 0.01, "Vibrato speed"),
    ("arp_mod", -1.0, 1.0, 0.01, "Arpeggio change"),
    ("arp_speed", 0.0, 1.0, 0.01, "Arpeggio speed"),
    ("duty", 0.0, 1.0, 0.01, "Square duty"),
    ("duty_ramp", -1.0, 1.0, 0.01, "Duty sweep"),
    ("repeat", 0.0, 1.0, 0.01, "Repeat speed"),
    ("pha_offset", -1.0, 1.0, 0.01, "Phaser offset"),
    ("pha_ramp", -1.0, 1.0, 0.01, "Phaser sweep"),
    ("lpf", 0.0, 1.0, 0.01, "Low-pass cutoff"),
    ("lpf_ramp", -1.0, 1.0, 0.01, "Low-pass sweep"),
    ("lpf_res", 0.0, 1.0, 0.01, "Low-pass resonance"),
    ("hpf", 0.0, 1.0, 0.01, "High-pass cutoff"),
    ("hpf_ramp", -1.0, 1.0, 0.01, "High-pass sweep"),
    ("volume", 0.0, 1.0, 0.01, "Volume"),
    ("bits", 2.0, 16.0, 1.0, "Bit depth (lo-fi)"),
    ("crush", 1.0, 16.0, 1.0, "Sample-rate divide"),
];
pub fn range(k: &str) -> Option<(f32, f32, f32, &'static str)> {
    RANGES.iter().find(|r| r.0 == k).map(|r| (r.1, r.2, r.3, r.4))
}

pub struct Rng(i32);
impl Rng {
    pub fn new(seed: i64) -> Self {
        let s = seed as i32;
        Rng(if s == 0 { 1 } else { s })
    }
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B79F5u32 as i32);
        let s = self.0;
        let mut t = (s ^ (((s as u32) >> 15) as i32)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (((t as u32) >> 7) as i32)).wrapping_mul(61 | t)) ^ t;
        (((t ^ (((t as u32) >> 14) as i32)) as u32) as f64 / 4294967296.0) as f32
    }
}

pub fn generate(p: &SfxParams, sample_rate: u32) -> Vec<f32> {
    let mut r = Rng::new(12345);
    let (pow, abs) = (|a: f32, b: f32| a.powf(b), |a: f32| a.abs());
    let wave = p.wave.round() as i32;
    let env_len = [p.attack * p.attack * 100000.0, p.sustain * p.sustain * 100000.0, p.decay * p.decay * 100000.0];
    let mut fphase = pow(p.pha_offset, 2.0) * 1020.0;
    if p.pha_offset < 0.0 {
        fphase = -fphase;
    }
    let mut fdphase = pow(p.pha_ramp, 2.0);
    if p.pha_ramp < 0.0 {
        fdphase = -fdphase;
    }
    let mut iphase: usize;
    let mut ipp = 0usize;
    let mut phaser = [0f32; 1024];
    let (mut fltp, mut fltdp, mut fltphp) = (0f32, 0f32, 0f32);
    let mut fltw = pow(p.lpf, 3.0) * 0.1;
    let flt_wd = 1.0 + p.lpf_ramp * 0.0001;
    let mut fltdmp = 5.0 / (1.0 + pow(p.lpf_res, 2.0) * 20.0) * (0.01 + fltw);
    if fltdmp > 0.8 {
        fltdmp = 0.8;
    }
    let mut flthp = pow(p.hpf, 2.0) * 0.1;
    let flthp_d = 1.0 + p.hpf_ramp * 0.0003;
    let mut vib_phase = 0f32;
    let vib_speed = pow(p.vib_speed, 2.0) * 0.01;
    let vib_amp = p.vib_depth * 0.5;
    let rep_limit: i64 = if p.repeat == 0.0 { 0 } else { (pow(1.0 - p.repeat, 2.0) * 20000.0).floor() as i64 + 32 };
    let mut rep_time: i64 = 0;
    let mut noise = [0f32; 32];
    for n in noise.iter_mut() {
        *n = r.next() * 2.0 - 1.0;
    }
    let (mut phase, mut fperiod, mut fmaxperiod, mut fslide, mut fdslide, mut square_duty, mut square_slide) =
        (0f32, 0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
    let (mut arp_mod, mut arp_time, mut arp_limit) = (0f32, 0i64, 0i64);
    let reset = |restart: bool,
                 phase: &mut f32,
                 fperiod: &mut f32,
                 fmaxperiod: &mut f32,
                 fslide: &mut f32,
                 fdslide: &mut f32,
                 sd: &mut f32,
                 ss: &mut f32,
                 arp_mod: &mut f32,
                 arp_time: &mut i64,
                 arp_limit: &mut i64| {
        *fperiod = 100.0 / (p.base_freq * p.base_freq + 0.001);
        *fmaxperiod = 100.0 / (p.freq_limit * p.freq_limit + 0.001);
        *fslide = 1.0 - pow(p.slide, 3.0) * 0.01;
        *fdslide = -pow(p.dslide, 3.0) * 0.000001;
        *sd = 0.5 - p.duty * 0.5;
        *ss = -p.duty_ramp * 0.00005;
        *arp_mod = if p.arp_mod >= 0.0 { 1.0 - pow(p.arp_mod, 2.0) * 0.9 } else { 1.0 + pow(p.arp_mod, 2.0) * 10.0 };
        *arp_time = 0;
        *arp_limit = if p.arp_speed == 1.0 { 0 } else { (pow(1.0 - p.arp_speed, 2.0) * 20000.0).floor() as i64 + 32 };
        if !restart {
            *phase = 0.0;
        }
    };
    reset(
        false,
        &mut phase,
        &mut fperiod,
        &mut fmaxperiod,
        &mut fslide,
        &mut fdslide,
        &mut square_duty,
        &mut square_slide,
        &mut arp_mod,
        &mut arp_time,
        &mut arp_limit,
    );
    let mut out: Vec<f32> = Vec::with_capacity(44100);
    let max_samples = 44100 * 6;
    let (mut env_stage, mut env_time) = (0usize, 0f32);
    let mut playing = true;
    while playing && out.len() < max_samples {
        rep_time += 1;
        if rep_limit != 0 && rep_time >= rep_limit {
            rep_time = 0;
            reset(
                true,
                &mut phase,
                &mut fperiod,
                &mut fmaxperiod,
                &mut fslide,
                &mut fdslide,
                &mut square_duty,
                &mut square_slide,
                &mut arp_mod,
                &mut arp_time,
                &mut arp_limit,
            );
        }
        arp_time += 1;
        if arp_limit != 0 && arp_time >= arp_limit {
            arp_limit = 0;
            fperiod *= arp_mod;
        }
        fslide += fdslide;
        fperiod *= fslide;
        if fperiod > fmaxperiod {
            fperiod = fmaxperiod;
            if p.freq_limit > 0.0 {
                playing = false;
            }
        }
        let mut rfperiod = fperiod;
        if vib_amp > 0.0 {
            vib_phase += vib_speed;
            rfperiod = fperiod * (1.0 + vib_phase.sin() * vib_amp);
        }
        let mut period = rfperiod.floor();
        if period < 8.0 {
            period = 8.0;
        }
        square_duty += square_slide;
        square_duty = square_duty.clamp(0.0, 0.5);
        env_time += 1.0;
        if env_time > env_len[env_stage] {
            env_time = 0.0;
            env_stage += 1;
            if env_stage == 3 {
                playing = false;
            }
        }
        let mut env_vol = 0.0;
        if env_stage < 3 {
            let nz = |x: f32| if x == 0.0 { 1.0 } else { x };
            env_vol = match env_stage {
                0 => env_time / nz(env_len[0]),
                1 => 1.0 + (1.0 - env_time / nz(env_len[1])) * 2.0 * p.punch,
                _ => 1.0 - env_time / nz(env_len[2]),
            };
        }
        fphase += fdphase;
        iphase = (abs(fphase.floor()) as usize).min(1023);
        if flthp_d != 0.0 {
            flthp *= flthp_d;
            flthp = flthp.clamp(0.00001, 0.1);
        }
        let mut ss = 0.0;
        for _ in 0..8 {
            phase += 1.0;
            if phase >= period {
                phase %= period;
                if wave == 3 {
                    for n in noise.iter_mut() {
                        *n = r.next() * 2.0 - 1.0;
                    }
                }
            }
            let fp = phase / period;
            let mut s = match wave {
                0 => {
                    if fp < square_duty {
                        0.5
                    } else {
                        -0.5
                    }
                }
                1 => 1.0 - fp * 2.0,
                2 => (fp * 2.0 * std::f32::consts::PI).sin(),
                _ => noise[((phase * 32.0 / period).floor() as usize).min(31)],
            };
            let pp = fltp;
            fltw *= flt_wd;
            fltw = fltw.clamp(0.0, 0.1);
            if p.lpf != 1.0 {
                fltdp += (s - fltp) * fltw;
                fltdp -= fltdp * fltdmp;
            } else {
                fltp = s;
                fltdp = 0.0;
            }
            fltp += fltdp;
            fltphp += fltp - pp;
            fltphp -= fltphp * flthp;
            s = fltphp;
            phaser[ipp & 1023] = s;
            s += phaser[(ipp + 1024 - iphase) & 1023];
            ipp = (ipp + 1) & 1023;
            ss += s * env_vol;
        }
        ss = (ss / 8.0 * 2.0 * p.volume).clamp(-1.0, 1.0);
        out.push(if ss.is_finite() { ss } else { 0.0 });
    }
    let pcm = if sample_rate != 44100 { resample(&out, 44100.0, sample_rate as f32) } else { out };
    lofi(&pcm, p.bits, p.crush)
}
fn resample(src: &[f32], from: f32, to: f32) -> Vec<f32> {
    let n = (src.len() as f32 * to / from).floor() as usize;
    (0..n)
        .map(|i| {
            let x = i as f32 * from / to;
            let a = x.floor() as usize;
            let f = x - a as f32;
            src[a.min(src.len() - 1)] * (1.0 - f) + src.get(a + 1).copied().unwrap_or(0.0) * f
        })
        .collect()
}
pub fn lofi(pcm: &[f32], bits: f32, crush: f32) -> Vec<f32> {
    if bits >= 16.0 && crush <= 1.0 {
        return pcm.to_vec();
    }
    let q = 2f32.powf(bits - 1.0);
    let step = crush.round().max(1.0) as usize;
    let mut hold = 0.0;
    pcm.iter()
        .enumerate()
        .map(|(i, &v)| {
            if i % step == 0 {
                hold = if bits >= 16.0 { v } else { (v * q).round() / q };
            }
            hold
        })
        .collect()
}

pub const PRESET_LABELS: &[(&str, &str)] = &[
    ("pickup", "Coin"),
    ("laser", "Laser"),
    ("explosion", "Explosion"),
    ("powerup", "Power-up"),
    ("hit", "Hit"),
    ("jump", "Jump"),
    ("blip", "Blip"),
    ("random", "Random"),
];
fn cube(x: f32) -> f32 {
    x * x * x
}
fn sqr(x: f32) -> f32 {
    x * x
}
pub fn preset(kind: &str, seed: i64) -> SfxParams {
    let mut r = Rng::new(seed);
    let mut p = SfxParams::default();
    macro_rules! rr {
        ($a:expr, $b:expr) => {{
            let a: f32 = $a;
            let b: f32 = $b;
            a + r.next() * (b - a)
        }};
    }
    match kind {
        "pickup" => {
            p.base_freq = 0.4 + r.next() * 0.5;
            p.attack = 0.0;
            p.sustain = r.next() * 0.1;
            p.decay = 0.1 + r.next() * 0.4;
            p.punch = 0.3 + r.next() * 0.3;
            if r.next() < 0.5 {
                p.arp_speed = 0.5 + r.next() * 0.2;
                p.arp_mod = 0.2 + r.next() * 0.4;
            }
        }
        "laser" => {
            p.wave = (r.next() * 3.0).floor();
            if p.wave == 2.0 && r.next() < 0.5 {
                p.wave = (r.next() * 2.0).floor();
            }
            p.base_freq = 0.5 + r.next() * 0.5;
            p.freq_limit = (p.base_freq - 0.2 - r.next() * 0.6).max(0.2);
            p.slide = -0.15 - r.next() * 0.2;
            if r.next() < 0.33 {
                p.base_freq = 0.3 + r.next() * 0.6;
                p.freq_limit = r.next() * 0.1;
                p.slide = -0.35 - r.next() * 0.3;
            }
            if r.next() < 0.5 {
                p.duty = r.next() * 0.5;
                p.duty_ramp = r.next() * 0.2;
            } else {
                p.duty = 0.4 + r.next() * 0.5;
                p.duty_ramp = -r.next() * 0.7;
            }
            p.attack = 0.0;
            p.sustain = 0.1 + r.next() * 0.2;
            p.decay = r.next() * 0.4;
            if r.next() < 0.5 {
                p.punch = r.next() * 0.3;
            }
            if r.next() < 0.33 {
                p.pha_offset = r.next() * 0.2;
                p.pha_ramp = -r.next() * 0.2;
            }
            if r.next() < 0.5 {
                p.hpf = r.next() * 0.3;
            }
        }
        "explosion" => {
            p.wave = 3.0;
            if r.next() < 0.5 {
                p.base_freq = 0.1 + r.next() * 0.4;
                p.slide = -0.1 + r.next() * 0.4;
            } else {
                p.base_freq = 0.2 + r.next() * 0.7;
                p.slide = -0.2 - r.next() * 0.2;
            }
            p.base_freq = sqr(p.base_freq);
            if r.next() < 0.2 {
                p.slide = 0.0;
            }
            if r.next() < 0.33 {
                p.repeat = 0.3 + r.next() * 0.5;
            }
            p.attack = 0.0;
            p.sustain = 0.1 + r.next() * 0.3;
            p.decay = r.next() * 0.5;
            p.punch = 0.2 + r.next() * 0.6;
            if r.next() < 0.5 {
                p.pha_offset = -0.3 + r.next() * 0.9;
                p.pha_ramp = -r.next() * 0.3;
            }
            if r.next() < 0.33 {
                p.vib_depth = r.next() * 0.7;
                p.vib_speed = r.next() * 0.6;
            }
            if r.next() < 0.33 {
                p.arp_speed = 0.6 + r.next() * 0.3;
                p.arp_mod = 0.8 - r.next() * 1.6;
            }
        }
        "powerup" => {
            if r.next() < 0.5 {
                p.wave = 1.0;
            } else {
                p.duty = r.next() * 0.6;
            }
            if r.next() < 0.5 {
                p.base_freq = 0.2 + r.next() * 0.3;
                p.slide = 0.1 + r.next() * 0.4;
                p.repeat = 0.4 + r.next() * 0.4;
            } else {
                p.base_freq = 0.2 + r.next() * 0.3;
                p.slide = 0.05 + r.next() * 0.2;
                if r.next() < 0.5 {
                    p.vib_depth = r.next() * 0.7;
                    p.vib_speed = r.next() * 0.6;
                }
            }
            p.attack = 0.0;
            p.sustain = r.next() * 0.4;
            p.decay = 0.1 + r.next() * 0.4;
        }
        "hit" => {
            p.wave = (r.next() * 3.0).floor();
            if p.wave == 2.0 {
                p.wave = 3.0;
            }
            if p.wave == 0.0 {
                p.duty = r.next() * 0.6;
            }
            p.base_freq = 0.2 + r.next() * 0.6;
            p.slide = -0.3 - r.next() * 0.4;
            p.attack = 0.0;
            p.sustain = r.next() * 0.1;
            p.decay = 0.1 + r.next() * 0.2;
            if r.next() < 0.5 {
                p.hpf = r.next() * 0.3;
            }
        }
        "jump" => {
            p.wave = 0.0;
            p.duty = r.next() * 0.6;
            p.base_freq = 0.3 + r.next() * 0.3;
            p.slide = 0.1 + r.next() * 0.2;
            p.attack = 0.0;
            p.sustain = 0.1 + r.next() * 0.3;
            p.decay = 0.1 + r.next() * 0.2;
            if r.next() < 0.5 {
                p.hpf = r.next() * 0.3;
            }
            if r.next() < 0.5 {
                p.lpf = 1.0 - r.next() * 0.6;
            }
        }
        "blip" => {
            p.wave = (r.next() * 2.0).floor();
            if p.wave == 0.0 {
                p.duty = r.next() * 0.6;
            }
            p.base_freq = 0.2 + r.next() * 0.4;
            p.attack = 0.0;
            p.sustain = 0.1 + r.next() * 0.1;
            p.decay = r.next() * 0.2;
            p.hpf = 0.1;
        }
        _ => {
            p.wave = (r.next() * 4.0).floor();
            p.base_freq = cube(rr!(-1.0, 1.0)) + 0.5;
            p.freq_limit = 0.0;
            p.slide = cube(rr!(-1.0, 1.0));
            if p.base_freq > 0.7 && p.slide > 0.2 {
                p.slide = -p.slide;
            }
            if p.base_freq < 0.2 && p.slide < -0.05 {
                p.slide = -p.slide;
            }
            p.dslide = cube(rr!(-1.0, 1.0));
            p.duty = rr!(-1.0, 1.0) * 0.5 + 0.5;
            p.duty_ramp = cube(rr!(-1.0, 1.0));
            p.vib_depth = cube(rr!(-1.0, 1.0));
            p.vib_speed = rr!(-1.0, 1.0) * 0.5 + 0.5;
            p.attack = cube(rr!(-1.0, 1.0)) * 0.5 + 0.5;
            p.sustain = sqr(rr!(-1.0, 1.0));
            p.decay = rr!(-1.0, 1.0) * 0.5 + 0.5;
            p.punch = cube(rr!(0.0, 1.0)) * 0.6;
            if p.attack + p.sustain + p.decay < 0.2 {
                p.sustain += 0.2 + r.next() * 0.3;
                p.decay += 0.2 + r.next() * 0.3;
            }
            p.lpf_res = rr!(-1.0, 1.0);
            p.lpf = 1.0 - cube(rr!(0.0, 1.0));
            p.lpf_ramp = cube(rr!(-1.0, 1.0));
            if p.lpf < 0.1 && p.lpf_ramp < -0.05 {
                p.lpf_ramp = -p.lpf_ramp;
            }
            p.hpf = cube(rr!(0.0, 1.0));
            p.hpf_ramp = cube(rr!(-1.0, 1.0));
            p.pha_offset = cube(rr!(-1.0, 1.0));
            p.pha_ramp = cube(rr!(-1.0, 1.0));
            p.repeat = rr!(-1.0, 1.0) * 0.5 + 0.5;
            p.arp_speed = rr!(-1.0, 1.0) * 0.5 + 0.5;
            p.arp_mod = rr!(-1.0, 1.0);
            clamp_all(&mut p);
        }
    }
    p
}
pub fn clamp_all(p: &mut SfxParams) {
    for (k, a, b, _, _) in RANGES {
        let v = p.get(k).clamp(*a, *b);
        p.set(k, v);
    }
}
pub fn mutate(p: &SfxParams, amount: f32, seed: i64) -> SfxParams {
    let mut r = Rng::new(seed);
    let mut q = p.clone();
    for (k, a, b, _, _) in RANGES {
        if matches!(*k, "bits" | "crush" | "volume") {
            continue;
        }
        if r.next() < 0.6 {
            let v = p.get(k) + (r.next() * 2.0 - 1.0) * (b - a) * amount;
            q.set(k, v);
        }
    }
    clamp_all(&mut q);
    q
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/music/sfx/tests.rs"]
mod tests;
