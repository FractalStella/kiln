use super::sfx::{self, SfxParams};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

pub fn uid(p: &str) -> String {
    static C: AtomicU64 = AtomicU64::new(1);
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
        ^ C.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E3779B97F4A7C15);
    let mut x = n;
    let mut s = String::new();
    for _ in 0..6 {
        s.push(char::from_digit((x % 36) as u32, 36).unwrap());
        x /= 36;
    }
    format!("{p}{s}")
}
pub fn hash_bytes(b: &[u8]) -> String {
    let (mut h1, mut h2) = (0xcbf29ce484222325u64, 0x84222325cbf29ce4u64);
    for &c in b {
        h1 = (h1 ^ c as u64).wrapping_mul(0x100000001b3);
        h2 = (h2.rotate_left(5) ^ c as u64).wrapping_mul(0x9E3779B97F4A7C15);
    }
    format!("{h1:016x}{h2:016x}")
}

pub const NOTE_NAMES: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
pub fn note_name(m: i32) -> String {
    if m < 0 { "===".into() } else { format!("{}{}", NOTE_NAMES[(m % 12) as usize], m / 12 - 1) }
}
pub fn mtof(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum InstType {
    Pulse,
    Tri,
    Saw,
    Sine,
    Noise,
    Fm,
    Drums,
    Sf2,
    Sample,
    Sfx,
}
impl InstType {
    pub const ALL: [InstType; 10] =
        [Self::Pulse, Self::Tri, Self::Saw, Self::Sine, Self::Noise, Self::Fm, Self::Drums, Self::Sf2, Self::Sample, Self::Sfx];
    pub fn label(self) -> &'static str {
        match self {
            Self::Pulse => "Pulse / square",
            Self::Tri => "Triangle",
            Self::Saw => "Sawtooth",
            Self::Sine => "Sine",
            Self::Noise => "Noise",
            Self::Fm => "FM (2-op)",
            Self::Drums => "Chip drum kit",
            Self::Sf2 => "SoundFont (SF2)",
            Self::Sample => "Sample",
            Self::Sfx => "Generated SFX (pitched)",
        }
    }
    pub fn tag(self) -> &'static str {
        match self {
            Self::Drums => "DRM",
            Self::Pulse => "PUL",
            Self::Tri => "TRI",
            Self::Saw => "SAW",
            Self::Sine => "SIN",
            Self::Noise => "NOI",
            Self::Fm => "FM",
            Self::Sf2 => "SF2",
            Self::Sample => "SMP",
            Self::Sfx => "SFX",
        }
    }
    pub fn is_osc(self) -> bool {
        matches!(self, Self::Pulse | Self::Tri | Self::Saw | Self::Sine | Self::Noise | Self::Fm)
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Vib {
    pub rate: f32,
    pub depth: f32,
    pub delay: f32,
}
impl Default for Vib {
    fn default() -> Self {
        Self { rate: 5.5, depth: 0.0, delay: 0.15 }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Pe {
    pub cents: f32,
    pub time: f32,
}
impl Default for Pe {
    fn default() -> Self {
        Self { cents: 0.0, time: 0.06 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Params {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
    pub gain: f32,
    pub vib: Vib,
    pub pe: Pe,
    pub duty: f32,
    pub ratio: f32,
    pub index: f32,
    pub idecay: f32,
    pub hash: Option<String>,
    pub file: String,
    pub preset: usize,
    pub pname: String,
    pub gm_program: u8,
    pub root: i32,
    #[serde(rename = "loop")]
    pub looping: bool,
    pub loop_start: f32,
    pub loop_end: f32,
    pub sfx: Option<String>,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            a: 0.005,
            d: 0.1,
            s: 0.6,
            r: 0.1,
            gain: 0.3,
            vib: Vib::default(),
            pe: Pe::default(),
            duty: 0.5,
            ratio: 2.0,
            index: 2.5,
            idecay: 0.25,
            hash: None,
            file: String::new(),
            preset: 0,
            pname: String::new(),
            gm_program: 0,
            root: 60,
            looping: false,
            loop_start: 0.0,
            loop_end: 0.0,
            sfx: None,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Instrument {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub ty: InstType,
    pub p: Params,
}
pub fn default_inst(ty: InstType, name: Option<&str>) -> Instrument {
    let mut p = Params::default();
    match ty {
        InstType::Pulse => {}
        InstType::Tri => p.gain = 0.45,
        InstType::Saw => p.gain = 0.22,
        InstType::Sine => p.gain = 0.4,
        InstType::Noise => {
            p.a = 0.002;
            p.d = 0.12;
            p.s = 0.0;
            p.r = 0.05;
            p.gain = 0.3
        }
        InstType::Fm => {
            p.ratio = 2.0;
            p.index = 2.5;
            p.idecay = 0.25;
            p.gain = 0.3
        }
        InstType::Drums => p.gain = 0.9,
        InstType::Sf2 => p.gain = 1.0,
        InstType::Sample => {
            p.a = 0.002;
            p.r = 0.08;
            p.gain = 0.8
        }
        InstType::Sfx => p.gain = 0.8,
    }
    Instrument { id: uid("i"), name: name.unwrap_or(ty.label()).to_string(), ty, p }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Mix {
    pub vol: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub send: f32,
    pub dsend: f32,
}
impl Default for Mix {
    fn default() -> Self {
        Self { vol: 0.8, pan: 0.0, mute: false, solo: false, send: 0.0, dsend: 0.0 }
    }
}
fn mix(vol: f32, pan: f32, send: f32) -> Mix {
    Mix { vol, pan, send, ..Default::default() }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct OnMix {
    pub on: bool,
    pub mix: f32,
}
impl Default for OnMix {
    fn default() -> Self {
        Self { on: true, mix: 0.25 }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Delay {
    pub on: bool,
    pub time: f32,
    pub fb: f32,
    pub mix: f32,
}
impl Default for Delay {
    fn default() -> Self {
        Self { on: true, time: 0.3, fb: 0.3, mix: 0.2 }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Master {
    pub vol: f32,
    pub reverb: OnMix,
    pub delay: Delay,
}
impl Default for Master {
    fn default() -> Self {
        Self { vol: 0.8, reverb: OnMix::default(), delay: Delay::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Cell {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub i: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx: Option<char>,
    pub fp: u8,
}
#[cfg(test)]
impl Cell {
    pub fn is_empty(&self) -> bool {
        self.n.is_none() && self.i.is_none() && self.v.is_none() && self.fx.is_none()
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pattern {
    pub rows: usize,
    pub ch: Vec<Vec<Cell>>,
}
impl Pattern {
    pub fn blank(rows: usize, chans: usize) -> Pattern {
        Pattern { rows, ch: vec![vec![Cell::default(); rows]; chans] }
    }
    pub fn fit(&mut self, chans: usize) {
        self.ch.resize(chans, vec![]);
        for c in self.ch.iter_mut() {
            c.resize(self.rows, Cell::default());
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrackerData {
    pub rpb: u32,
    pub patterns: Vec<Pattern>,
    pub order: Vec<usize>,
    pub chan: Vec<Mix>,
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub t: f32,
    pub d: f32,
    pub p: i32,
    pub v: f32,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RollTrack {
    pub id: String,
    pub name: String,
    pub inst: String,
    #[serde(flatten)]
    pub mix: Mix,
    pub notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub audio: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<AClip>,
}
fn one() -> f32 {
    1.0
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AClip {
    pub sound: u32,
    pub t: f32,
    #[serde(default)]
    pub off: f32,
    #[serde(default)]
    pub len: f32,
    #[serde(default = "one")]
    pub gain: f32,
    #[serde(default)]
    pub name: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct LoopRegion {
    pub on: bool,
    pub start: f32,
    pub end: f32,
}
impl Default for LoopRegion {
    fn default() -> Self {
        Self { on: false, start: 0.0, end: 16.0 }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RollData {
    pub tracks: Vec<RollTrack>,
    pub ts: [u32; 2],
    pub bars: u32,
    #[serde(rename = "loop")]
    pub loop_: LoopRegion,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Tracker,
    Roll,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Song {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    pub bpm: f32,
    pub master: Master,
    pub tr: Option<TrackerData>,
    pub roll: Option<RollData>,
}
impl Song {
    pub fn mixes(&self) -> Vec<(String, &Mix)> {
        match (&self.tr, &self.roll) {
            (Some(t), _) if self.mode == Mode::Tracker => t.chan.iter().enumerate().map(|(i, c)| (format!("CH {}", i + 1), c)).collect(),
            (_, Some(r)) => r.tracks.iter().map(|t| (t.name.clone(), &t.mix)).collect(),
            _ => vec![],
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SfxEntry {
    pub id: String,
    pub name: String,
    pub params: SfxParams,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Asset {
    pub hash: String,
    pub name: String,
    pub size: usize,
    pub kind: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct MusicData {
    pub songs: Vec<Song>,
    pub instruments: Vec<Instrument>,
    pub sfx: Vec<SfxEntry>,
    pub assets: Vec<Asset>,
}

pub fn starter_instruments() -> Vec<Instrument> {
    let mk = |ty, name: &str, id: &str, f: &dyn Fn(&mut Params)| {
        let mut i = default_inst(ty, Some(name));
        i.id = id.into();
        f(&mut i.p);
        i
    };
    vec![
        mk(InstType::Pulse, "Lead (pulse 50%)", "i_lead", &|p| {
            p.duty = 0.5;
            p.vib = Vib { rate: 5.5, depth: 14.0, delay: 0.2 };
        }),
        mk(InstType::Pulse, "Arp (pulse 25%)", "i_arp", &|p| {
            p.duty = 0.25;
            p.a = 0.002;
            p.d = 0.06;
            p.s = 0.4;
            p.r = 0.05;
            p.gain = 0.22;
        }),
        mk(InstType::Tri, "Bass (triangle)", "i_bass", &|p| {
            p.a = 0.003;
            p.d = 0.05;
            p.s = 0.9;
            p.r = 0.06;
        }),
        mk(InstType::Saw, "Pad (saw)", "i_pad", &|p| {
            p.a = 0.25;
            p.d = 0.3;
            p.s = 0.7;
            p.r = 0.6;
            p.gain = 0.14;
        }),
        mk(InstType::Fm, "Bell (FM)", "i_bell", &|p| {
            p.ratio = 3.5;
            p.index = 2.2;
            p.idecay = 0.6;
            p.a = 0.002;
            p.d = 0.6;
            p.s = 0.0;
            p.r = 0.5;
            p.gain = 0.28;
        }),
        mk(InstType::Noise, "Noise hit", "i_noise", &|_| {}),
        mk(InstType::Drums, "Drum kit", "i_drums", &|_| {}),
    ]
}
pub fn starter_sfx() -> Vec<SfxEntry> {
    [
        ("Coin", "pickup", 3),
        ("Laser", "laser", 5),
        ("Explosion", "explosion", 7),
        ("Power-up", "powerup", 11),
        ("Hurt", "hit", 13),
        ("Jump", "jump", 17),
        ("Blip", "blip", 19),
    ]
    .iter()
    .map(|(n, k, s)| SfxEntry { id: uid("s"), name: n.to_string(), params: sfx::preset(k, *s) })
    .collect()
}
pub fn new_tracker_song(name: &str, channels: usize) -> Song {
    Song {
        id: uid("g"),
        name: name.into(),
        mode: Mode::Tracker,
        bpm: 125.0,
        master: Master::default(),
        roll: None,
        tr: Some(TrackerData {
            rpb: 4,
            patterns: vec![Pattern::blank(64, channels)],
            order: vec![0],
            chan: vec![mix(0.8, 0.0, 0.1); channels],
        }),
    }
}
pub fn new_roll_song(name: &str, inst: &str) -> Song {
    Song {
        id: uid("g"),
        name: name.into(),
        mode: Mode::Roll,
        bpm: 120.0,
        master: Master::default(),
        tr: None,
        roll: Some(RollData {
            tracks: vec![RollTrack {
                id: uid("t"),
                name: "Track 1".into(),
                inst: inst.into(),
                mix: mix(0.8, 0.0, 0.1),
                notes: vec![],
                audio: false,
                clips: vec![],
            }],
            ts: [4, 4],
            bars: 8,
            loop_: LoopRegion { on: false, start: 0.0, end: 16.0 },
        }),
    }
}
fn midi_of(s: &str) -> i32 {
    let b = s.as_bytes();
    let base = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        _ => 11,
    };
    let (sharp, o) = if b[1] == b'#' { (1, b[2]) } else { (0, b[1]) };
    base + sharp + (o - b'0') as i32 * 12 + 12
}

pub fn demo_tracker(insts: &[Instrument]) -> Song {
    let mut s = new_tracker_song("Demo - Chiptune loop (tracker)", 8);
    s.bpm = 140.0;
    let ix = |id: &str| insts.iter().position(|i| i.id == id).unwrap_or(0);
    let (lead, arp, bass, dr, bell) = (ix("i_lead"), ix("i_arp"), ix("i_bass"), ix("i_drums"), ix("i_bell"));
    let prog = [["A", "C", "E"], ["F", "A", "C"], ["C", "E", "G"], ["G", "B", "D"]];
    let roots = [45, 41, 48, 43];
    let mel: [[Option<&str>; 8]; 4] = [
        [Some("A5"), Some("C6"), Some("E6"), Some("C6"), Some("A5"), Some("E5"), Some("A5"), None],
        [Some("C6"), Some("A5"), Some("F5"), Some("A5"), Some("C6"), Some("F6"), Some("E6"), Some("C6")],
        [Some("E6"), Some("G6"), Some("E6"), Some("C6"), Some("G5"), Some("C6"), Some("E6"), None],
        [Some("D6"), Some("B5"), Some("G5"), Some("B5"), Some("D6"), Some("G6"), Some("F6"), Some("D6")],
    ];
    let mk = |variant: usize| {
        let mut p = Pattern::blank(64, 8);
        for bar in 0..4 {
            let r0 = bar * 16;
            let ch = prog[bar];
            for k in 0..8 {
                p.ch[2][r0 + k * 2] = Cell {
                    n: Some(roots[bar] + if k % 4 == 3 { 12 } else { 0 }),
                    i: Some(bass),
                    v: Some(if k % 2 == 1 { 44 } else { 60 }),
                    ..Default::default()
                };
            }
            let base = midi_of(&format!("{}4", ch[0]));
            let iv = |n: &str| (((midi_of(&format!("{n}4")) - base) % 12) + 12) % 12;
            let fp = ((iv(ch[1]) << 4) | iv(ch[2])) as u8;
            p.ch[1][r0] = Cell { n: Some(base), i: Some(arp), v: Some(36), fx: Some('0'), fp };
            for k in 1..16 {
                p.ch[1][r0 + k] = Cell { fx: Some('0'), fp, ..Default::default() };
            }
            for (k, n) in mel[bar].iter().enumerate() {
                match n {
                    Some(n) if variant == 0 || k % 2 == 0 => {
                        p.ch[0][r0 + k * 2] = Cell { n: Some(midi_of(n)), i: Some(lead), v: Some(56), ..Default::default() }
                    }
                    None => p.ch[0][r0 + k * 2] = Cell { n: Some(-1), ..Default::default() },
                    _ => {}
                }
            }
            if variant == 1 {
                p.ch[4][r0] = Cell { n: Some(midi_of(&format!("{}6", ch[2]))), i: Some(bell), v: Some(40), ..Default::default() };
            }
            for k in 0..16 {
                if k % 8 == 0 || (variant == 1 && k == 10) {
                    p.ch[3][r0 + k] = Cell { n: Some(36), i: Some(dr), v: Some(64), ..Default::default() };
                } else if k % 8 == 4 {
                    p.ch[3][r0 + k] = Cell { n: Some(38), i: Some(dr), v: Some(60), ..Default::default() };
                } else if k % 2 == 0 {
                    p.ch[5][r0 + k] = Cell { n: Some(42), i: Some(dr), v: Some(34), ..Default::default() };
                }
            }
            if bar == 3 && variant == 1 {
                p.ch[3][r0 + 14] = Cell { n: Some(38), i: Some(dr), v: Some(60), ..Default::default() };
                p.ch[3][r0 + 15] = Cell { n: Some(38), i: Some(dr), v: Some(52), ..Default::default() };
            }
        }
        p
    };
    let t = s.tr.as_mut().unwrap();
    t.patterns = vec![mk(0), mk(1)];
    t.order = vec![0, 0, 1, 1];
    t.chan = vec![
        mix(0.7, -0.2, 0.15),
        mix(0.5, 0.3, 0.25),
        mix(0.85, 0.0, 0.05),
        mix(0.8, 0.0, 0.05),
        mix(0.5, 0.2, 0.3),
        mix(0.6, 0.1, 0.05),
        mix(0.8, 0.0, 0.1),
        mix(0.8, 0.0, 0.1),
    ];
    s
}
pub fn demo_roll(_insts: &[Instrument]) -> Song {
    let mut s = new_roll_song("Demo - Night drive (piano roll)", "i_lead");
    s.bpm = 104.0;
    let r = s.roll.as_mut().unwrap();
    r.bars = 8;
    r.loop_ = LoopRegion { on: true, start: 0.0, end: 32.0 };
    let t = |name: &str, inst: &str, vol, pan, send, dsend| RollTrack {
        id: uid("t"),
        name: name.into(),
        inst: inst.into(),
        mix: Mix { vol, pan, send, dsend, ..Default::default() },
        notes: vec![],
        audio: false,
        clips: vec![],
    };
    let (mut pad, mut bass, mut lead, mut drums) = (
        t("Pad", "i_pad", 0.55, -0.15, 0.4, 0.0),
        t("Bass", "i_bass", 0.85, 0.0, 0.02, 0.0),
        t("Lead", "i_lead", 0.6, 0.15, 0.2, 0.25),
        t("Drums", "i_drums", 0.85, 0.0, 0.05, 0.0),
    );
    let chords = [[57, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]];
    let n = |t: f32, d: f32, p: i32, v: f32| Note { t, d, p, v };
    for bar in 0..8 {
        let b0 = bar as f32 * 4.0;
        let ch = chords[bar % 4];
        for p in ch {
            pad.notes.push(n(b0, 3.75, p, 70.0));
        }
        for k in 0..8 {
            bass.notes.push(n(
                b0 + k as f32 * 0.5,
                0.4,
                ch[0] - 24 + if k % 4 == 3 { 12 } else { 0 },
                if k % 2 == 1 { 80.0 } else { 105.0 },
            ));
        }
        if bar >= 2 {
            for (tt, iv) in [(0.0, 12), (0.5, 7), (1.0, 4), (1.75, 7), (2.5, 12), (3.0, 14)] {
                lead.notes.push(n(b0 + tt, 0.45, ch[2] + 12 + (iv - 12), 95.0));
            }
        }
        for k in 0..4 {
            drums.notes.push(n(b0 + k as f32, 0.1, if k % 2 == 1 { 38 } else { 36 }, 110.0));
        }
        for k in 0..8 {
            drums.notes.push(n(b0 + k as f32 * 0.5, 0.05, 42, if k % 2 == 1 { 60.0 } else { 85.0 }));
        }
    }
    r.tracks = vec![pad, bass, lead, drums];
    s
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/music/model/tests.rs"]
mod tests;
