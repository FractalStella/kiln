use super::{compile::*, dsp::*, model::*, sfx};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

pub struct RenderOpts {
    pub sr: u32,
    pub tail: f64,
    pub normalize: bool,
    pub loop_trim: bool,
}
impl Default for RenderOpts {
    fn default() -> Self {
        Self { sr: 44100, tail: 2.0, normalize: true, loop_trim: false }
    }
}
pub struct Rendered {
    pub channels: Vec<Vec<f32>>,
    pub sr: u32,
    pub loop_: Option<(u32, u32)>,
    pub seconds: f64,
}

pub fn render_song(song: &Song, insts: &[Instrument], rt: &[Arc<InstRt>], o: &RenderOpts, progress: Option<&AtomicU32>) -> Rendered {
    let sr = o.sr as f32;
    let comp = compile_song(song, insts, rt);
    let mut events = comp.events.clone();
    let mut length = comp.length;
    let (out_start, out_len);
    let mut loop_info = None;
    let has_loop = comp.loop_.is_some_and(|(a, b)| b > a);
    if o.loop_trim && has_loop {
        let (ls, le) = comp.loop_.unwrap();
        let l = le - ls;
        let extra: Vec<Arc<NoteEv>> = events.iter().filter(|e| e.t >= ls && e.t < le).map(|e| e.with_t(e.t - ls + le)).collect();
        events.retain(|e| e.t < le);
        events.extend(extra);
        out_start = le;
        out_len = l;
        length = le + l;
        loop_info = Some((0u32, (l * o.sr as f64).round() as u32 - 1));
    } else {
        out_start = 0.0;
        out_len = length + o.tail;
    }
    let total = (if o.loop_trim && has_loop { length + 0.01 } else { out_len } * o.sr as f64).ceil().max(1.0) as usize;
    let mut per: Vec<Vec<Arc<NoteEv>>> = vec![vec![]; comp.n_tracks];
    for e in events {
        if e.track < per.len() {
            per[e.track].push(e);
        }
    }
    let shared = Shared::new();
    shared.set_mix(song);
    const BLOCK: usize = 16384;
    let mut p = SongPlayer::new(
        sr,
        per,
        length,
        None,
        comp.beat_len,
        shared,
        &PlayOpts { from: 0.0, looping: false, parallel: true, voices_per_track: 160, block: BLOCK, tail: 0.0 },
    );
    let (mut l, mut r) = (vec![0f32; total], vec![0f32; total]);
    let mut pos = 0;
    while pos < total {
        let n = BLOCK.min(total - pos);
        p.render(&mut l[pos..pos + n], &mut r[pos..pos + n]);
        pos += n;
        if let Some(pr) = progress {
            pr.store((pos * 1000 / total) as u32, Ordering::Relaxed);
        }
    }
    let s0 = (out_start * o.sr as f64).round() as usize;
    let n = (out_len * o.sr as f64).round() as usize;
    let e = (s0 + n).min(total);
    let s0 = s0.min(e);
    let mut ch = vec![l[s0..e].to_vec(), r[s0..e].to_vec()];
    if o.normalize {
        normalize(&mut ch, 0.95);
    }
    let seconds = ch[0].len() as f64 / o.sr as f64;
    Rendered { channels: ch, sr: o.sr, loop_: loop_info, seconds }
}
pub fn normalize(ch: &mut [Vec<f32>], target: f32) {
    let pk = ch.iter().flat_map(|c| c.iter()).fold(0f32, |m, x| m.max(x.abs()));
    if pk > 1e-5 && pk != target {
        let g = target / pk;
        for c in ch.iter_mut() {
            for x in c.iter_mut() {
                *x *= g;
            }
        }
    }
}

pub fn encode_wav(channels: &[Vec<f32>], sr: u32, loop_: Option<(u32, u32)>, bits: u16) -> Vec<u8> {
    let n = channels[0].len();
    let nc = channels.len() as u16;
    let bytes = (bits / 8) as usize;
    let data_len = n * nc as usize * bytes;
    let smpl = if loop_.is_some() { 8 + 60 } else { 0 };
    let total = 12 + 24 + 8 + data_len + (data_len & 1) + smpl;
    let mut o = Vec::with_capacity(total);
    o.extend(b"RIFF");
    o.extend(((total - 8) as u32).to_le_bytes());
    o.extend(b"WAVE");
    o.extend(b"fmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(nc.to_le_bytes());
    o.extend(sr.to_le_bytes());
    o.extend((sr * nc as u32 * bytes as u32).to_le_bytes());
    o.extend((nc * bytes as u16).to_le_bytes());
    o.extend(bits.to_le_bytes());
    o.extend(b"data");
    o.extend((data_len as u32).to_le_bytes());
    for i in 0..n {
        for c in channels {
            let x = c[i].clamp(-1.0, 1.0);
            if bits == 16 {
                o.extend(((if x < 0.0 { x * 32768.0 } else { x * 32767.0 }).round() as i16).to_le_bytes());
            } else {
                o.push(((x * 0.5 + 0.5) * 255.0).round() as u8);
            }
        }
    }
    if data_len & 1 == 1 {
        o.push(0);
    }
    if let Some((s, e)) = loop_ {
        o.extend(b"smpl");
        o.extend(60u32.to_le_bytes());
        let e = (e + 1).min(n as u32);
        for v in [0u32, 0, (1e9 / sr as f64).round() as u32, 60, 0, 0, 0, 1, 0, 0, 0, s, e, 0, 0] {
            o.extend(v.to_le_bytes());
        }
    }
    o
}

fn vlq(mut n: u32) -> Vec<u8> {
    let mut out = vec![(n & 0x7f) as u8];
    n >>= 7;
    while n > 0 {
        out.insert(0, ((n & 0x7f) | 0x80) as u8);
        n >>= 7;
    }
    out
}
fn gm_program(inst: Option<&Instrument>) -> u8 {
    let Some(i) = inst else { return 0 };
    (match i.ty {
        InstType::Pulse => 80,
        InstType::Tri => 71,
        InstType::Saw => 81,
        InstType::Sine => 79,
        InstType::Noise => 120,
        InstType::Fm => 98,
        InstType::Drums => 0,
        InstType::Sfx => 120,
        InstType::Sample => 0,
        InstType::Sf2 => i.p.gm_program,
    }) & 127
}
pub fn encode_midi(song: &Song, insts: &[Instrument]) -> Vec<u8> {
    const PPQ: f32 = 480.0;
    let roll = if song.mode == Mode::Tracker && song.tr.is_some() {
        let mut r = tracker_to_roll(song, insts);
        r.ts = [4, 4];
        r
    } else {
        song.roll.clone().unwrap_or(RollData { tracks: vec![], ts: [4, 4], bars: 1, loop_: LoopRegion::default() })
    };
    let mut tracks: Vec<Vec<u8>> = vec![];
    let mut meta = vec![];
    let us = (60_000_000.0 / song.bpm.max(1.0)).round() as u32;
    meta.extend([0, 0xFF, 0x51, 3, (us >> 16) as u8, (us >> 8) as u8, us as u8]);
    meta.extend([0, 0xFF, 0x58, 4, roll.ts[0] as u8, (roll.ts[1].max(1) as f32).log2() as u8, 24, 8]);
    let nm = song.name.as_bytes();
    let nm = &nm[..nm.len().min(120)];
    meta.extend([0, 0xFF, 0x03, nm.len() as u8]);
    meta.extend(nm);
    meta.extend([0, 0xFF, 0x2F, 0]);
    tracks.push(meta);
    let mut ch = 0usize;
    for tr in &roll.tracks {
        let inst = insts.iter().find(|i| i.id == tr.inst).or(insts.first());
        let drum = inst.is_some_and(|i| i.ty == InstType::Drums);
        let channel = if drum {
            9
        } else if ch == 9 {
            ch += 1;
            ch % 16
        } else {
            let c = ch;
            ch += 1;
            c % 16
        };
        let name = tr.name.as_bytes();
        let name = &name[..name.len().min(120)];
        let mut data = vec![0, 0xFF, 0x03, name.len() as u8];
        data.extend(name);
        if !drum {
            data.extend([0, 0xC0 | channel as u8, gm_program(inst)]);
        }
        let mut ev: Vec<(u32, u8, [u8; 3])> = vec![];
        for n in &tr.notes {
            let on = (n.t * PPQ).round() as u32;
            let off = (on + 1).max(((n.t + n.d) * PPQ).round() as u32);
            ev.push((on, 1, [0x90 | channel as u8, (n.p & 127) as u8, (n.v.round() as i32).clamp(1, 127) as u8]));
            ev.push((off, 0, [0x80 | channel as u8, (n.p & 127) as u8, 0]));
        }
        ev.sort_by_key(|e| (e.0, e.1));
        let mut last = 0;
        for (t, _, b) in ev {
            data.extend(vlq(t - last));
            data.extend(b);
            last = t;
        }
        data.extend([0, 0xFF, 0x2F, 0]);
        tracks.push(data);
    }
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend(480u16.to_be_bytes());
    for t in tracks {
        out.extend(b"MTrk");
        out.extend((t.len() as u32).to_be_bytes());
        out.extend(t);
    }
    out
}
pub fn sfx_wav(p: &sfx::SfxParams) -> Vec<u8> {
    encode_wav(&[sfx::generate(p, 44100)], 44100, None, 16)
}
pub fn slug(s: &str) -> String {
    let r: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let mut o = String::new();
    for c in r.trim_matches('_').chars() {
        if !(c == '_' && o.ends_with('_')) {
            o.push(c);
        }
    }
    if o.is_empty() { "untitled".into() } else { o }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/music/export/tests.rs"]
mod tests;
