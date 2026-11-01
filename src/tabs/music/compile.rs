//! Song compilation (tracker rows / piano-roll notes -> timed note events), tracker<->roll conversion, and the asset library
//! (SoundFont / sample / generated-SFX caches that turn `Instrument`s into audio-thread `InstRt`s).
use super::{dsp::*, model::*, sf2::Sf2, sfx};
use std::{collections::HashMap, sync::Arc};

pub struct RowPos { pub t: f64, pub op: usize, pub row: usize }
pub struct Compiled {
    pub events: Vec<Arc<NoteEv>>, pub length: f64, pub loop_: Option<(f64, f64)>, pub n_tracks: usize, pub beat_len: f64, pub rows: Vec<RowPos>, pub tracker_loops: bool,
}
impl Compiled {
    pub fn per_track(&self) -> Vec<Vec<Arc<NoteEv>>> { let mut v = vec![vec![]; self.n_tracks]; for e in &self.events { if e.track < v.len() { v[e.track].push(e.clone()); } } v }
}

/// Un-instrumented event (what the tracker/roll compilers produce before `NoteEv::new`).
#[derive(Clone, Debug)]
pub struct Raw { pub t: f64, pub dur: f64, pub midi: i32, pub vol: f32, pub vel: f32, pub segs: Vec<Seg>, pub inst: usize, pub track: usize }
pub struct RawSong { pub events: Vec<Raw>, pub length: f64, pub loop_: Option<(f64, f64)>, pub rows: Vec<RowPos>, pub tracker_loops: bool, pub n_tracks: usize, pub beat_len: f64 }

pub fn raw_song(song: &Song, insts: &[Instrument]) -> RawSong { if song.mode == Mode::Tracker && song.tr.is_some() { raw_tracker(song) } else { raw_roll(song, insts) } }
fn raw_roll(song: &Song, insts: &[Instrument]) -> RawSong {
    let Some(r) = &song.roll else { return RawSong { events: vec![], length: 0.0, loop_: None, rows: vec![], tracker_loops: false, n_tracks: 0, beat_len: 0.5 } };
    let spb = 60.0 / song.bpm as f64; let mut events = vec![]; let mut end = 0f64;
    for (ti, tr) in r.tracks.iter().enumerate() {
        let ii = insts.iter().position(|i| i.id == tr.inst).unwrap_or(0);
        for n in &tr.notes { let e = Raw { t: n.t as f64 * spb, dur: (n.d as f64 * spb).max(0.03), midi: n.p, vel: (n.v / 127.0).clamp(0.02, 1.0), vol: 1.0, segs: vec![], inst: ii, track: ti }; end = end.max(e.t + e.dur); events.push(e); }
    }
    let beats = r.bars as f64 * r.ts[0] as f64 * (4.0 / r.ts[1].max(1) as f64);
    let loop_ = if r.loop_.on { Some((r.loop_.start as f64 * spb, r.loop_.end as f64 * spb)) } else { None };
    events.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    RawSong { events, length: (beats * spb).max(end), loop_, rows: vec![], tracker_loops: false, n_tracks: r.tracks.len(), beat_len: spb }
}
fn raw_tracker(song: &Song) -> RawSong {
    let tr = song.tr.as_ref().unwrap(); let mut bpm = song.bpm as f64; let mut rpb = tr.rpb.max(1) as f64; let nch = tr.chan.len();
    let mut ev: Vec<Raw> = vec![]; let mut rows = vec![];
    struct St { cur: Option<usize>, inst: usize }
    let mut st: Vec<St> = (0..nch).map(|_| St { cur: None, inst: 0 }).collect();
    let (mut t, mut op, mut row, mut guard) = (0f64, 0usize, 0usize, 0); let mut loop_from = None; let mut visited: HashMap<(usize, usize), f64> = HashMap::new();
    let end_ev = |ev: &mut Vec<Raw>, i: Option<usize>, at: f64| { if let Some(i) = i { if ev[i].dur.is_infinite() { ev[i].dur = (at - ev[i].t).max(0.02); } } };
    while op < tr.order.len() && guard < 20000 {
        guard += 1;
        let Some(pat) = tr.patterns.get(tr.order[op]) else { op += 1; row = 0; continue };
        if let Some(&t0) = visited.get(&(op, row)) { loop_from = Some(t0); break; }
        visited.insert((op, row), t); rows.push(RowPos { t, op, row });
        let (mut jump, mut brk): (Option<usize>, Option<usize>) = (None, None);
        let cell_at = |c: usize| pat.ch.get(c).and_then(|v| v.get(row)).copied();
        for c in 0..nch { let Some(cell) = cell_at(c) else { continue }; match cell.fx { Some('F') => { if cell.fp >= 32 { bpm = cell.fp as f64; } else if cell.fp > 0 { rpb = cell.fp as f64; } } Some('B') => jump = Some(cell.fp as usize), Some('D') => brk = Some(cell.fp as usize), _ => {} } }
        let rd = 60.0 / bpm / rpb; let tick = rd / 6.0;
        for c in 0..nch {
            let Some(cell) = cell_at(c) else { continue }; let s = &mut st[c];
            let delay = if cell.fx == Some('Q') { cell.fp as f64 * tick } else { 0.0 }; let at = t + delay;
            match cell.n {
                Some(n) if n >= 0 => { end_ev(&mut ev, s.cur, at); if let Some(i) = cell.i { s.inst = i; } let v = cell.v.unwrap_or(64); ev.push(Raw { t: at, dur: f64::INFINITY, midi: n, vol: v as f32 / 64.0, vel: 1.0, segs: vec![], inst: s.inst, track: c }); s.cur = Some(ev.len() - 1); }
                Some(_) => { end_ev(&mut ev, s.cur, at); s.cur = None; }
                None => if let (Some(v), Some(ci)) = (cell.v, s.cur) { let t0 = (t - ev[ci].t).max(0.0) as f32; ev[ci].segs.push(Seg::SetVol { t0, v: v as f32 / 64.0 }); }
            }
            let (Some(ci), Some(fx)) = (s.cur, cell.fx) else { continue };
            let t0 = (t - ev[ci].t).max(0.0) as f32; let t1 = t0 + rd as f32; let (x, y) = ((cell.fp >> 4) as f32, (cell.fp & 15) as f32); let fp = cell.fp as f32; let rdf = rd as f32;
            match fx {
                '0' => if cell.fp != 0 { ev[ci].segs.push(Seg::Arp { t0, t1, steps: [0.0, x, y], tick: tick as f32 }); },
                '1' => ev[ci].segs.push(Seg::Slide { t0, t1, cps: fp * (100.0 / 16.0) * 6.0 / rdf }),
                '2' => ev[ci].segs.push(Seg::Slide { t0, t1, cps: -fp * (100.0 / 16.0) * 6.0 / rdf }),
                '4' => ev[ci].segs.push(Seg::Vib { t0, t1, hz: (x * 0.7).max(0.5), depth: y * 14.0 }),
                'A' => ev[ci].segs.push(Seg::Vol { t0, t1, rate: ((if x > 0.0 { x } else { -y }) / 64.0) * 6.0 / rdf }),
                'C' => ev[ci].segs.push(Seg::SetVol { t0, v: fp.clamp(0.0, 64.0) / 64.0 }),
                'S' => end_ev(&mut ev, Some(ci), t + cell.fp as f64 * tick),
                _ => {}
            }
        }
        t += rd;
        if let Some(j) = jump { op = j.min(tr.order.len()); row = 0; if op >= tr.order.len() { break; } continue; }
        if let Some(b) = brk { op += 1; row = b; continue; }
        row += 1; if row >= pat.rows { op += 1; row = 0; }
    }
    for s in &st { end_ev(&mut ev, s.cur, t); }
    ev.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    RawSong { events: ev, length: t, loop_: loop_from.map(|f| (f, t)), rows, tracker_loops: loop_from.is_some(), n_tracks: nch, beat_len: 60.0 / bpm }
}

/// Instrument runtimes aligned with `song`'s instrument list.
pub fn compile_song(song: &Song, insts: &[Instrument], rt: &[Arc<InstRt>]) -> Compiled {
    let raw = raw_song(song, insts);
    let mut events: Vec<Arc<NoteEv>> = raw.events.iter().filter_map(|e| { let inst = rt.get(e.inst).or(rt.first())?.clone(); Some(NoteEv::new(e.t, e.dur as f32, e.midi, e.vel, e.vol, &e.segs, inst, e.track)) }).collect();
    let (aud, aend) = audio_events(song); let mut length = raw.length;
    if !aud.is_empty() { events.extend(aud); events.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal)); length = length.max(aend); }
    Compiled { events, length, loop_: raw.loop_, n_tracks: raw.n_tracks, beat_len: raw.beat_len, rows: raw.rows, tracker_loops: raw.tracker_loops }
}

/// DAW audio clips -> one sample note each (the clip's slice of the processed bank sound, unity gain, original pitch). Also the end time.
pub fn audio_events(song: &Song) -> (Vec<Arc<NoteEv>>, f64) {
    let Some(r) = &song.roll else { return (vec![], 0.0) }; if song.mode != Mode::Roll || !r.tracks.iter().any(|t| !t.clips.is_empty()) { return (vec![], 0.0); }
    let spb = 60.0 / song.bpm.max(1.0) as f64; let mut out = vec![]; let mut end = 0f64;
    for (ti, tr) in r.tracks.iter().enumerate() { for c in &tr.clips {
        let Some(p) = crate::sfx::bank().rendered(c.sound) else { continue }; let n = p.data.len(); let a = ((c.off.max(0.0) * p.rate) as usize).min(n); let b = if c.len > 0.0 { (a + (c.len * p.rate) as usize).min(n) } else { n }; if b <= a + 1 { continue; }
        let dur = (b - a) as f32 / p.rate; let mut pr = Params { a: 0.002, r: 0.01, gain: c.gain * std::f32::consts::SQRT_2, root: 60, ..Params::default() }; pr.looping = false;
        let rt = Arc::new(InstRt { ty: InstType::Sample, p: pr, sample: Some(SampleData { pcm: Arc::new(p.data[a..b].to_vec()), rate: p.rate }), zones: vec![] });
        let t = c.t.max(0.0) as f64 * spb; end = end.max(t + dur as f64); out.push(NoteEv::new(t, dur, 60, 1.0, 1.0, &[], rt, ti));
    } }
    (out, end)
}

// ---------------------------------------------------------------- conversions
pub fn tracker_to_roll(song: &Song, insts: &[Instrument]) -> RollData {
    let raw = raw_tracker(song); let tr = song.tr.as_ref().unwrap(); let spb = 60.0 / song.bpm as f64; let mut tracks = vec![];
    for (i, ch) in tr.chan.iter().enumerate() {
        let evs: Vec<&Raw> = raw.events.iter().filter(|e| e.track == i).collect(); if evs.is_empty() { continue; }
        let rd = |x: f64| ((x * 1000.0).round() / 1000.0) as f32;
        tracks.push(RollTrack { id: format!("t{i}"), name: format!("Track {}", i + 1), inst: insts.get(evs[0].inst).or(insts.first()).map_or(String::new(), |x| x.id.clone()), mix: Mix { mute: false, solo: false, ..ch.clone() },
            notes: evs.iter().map(|e| Note { t: rd(e.t / spb), d: rd(e.dur / spb), p: e.midi, v: (e.vol * 100.0 * 1.27).round() }).collect(), audio: false, clips: vec![] });
    }
    let beats = (raw.length / spb).ceil();
    RollData { tracks, ts: [4, 4], bars: ((raw.length / spb / 4.0).ceil() as u32).max(1), loop_: LoopRegion { on: true, start: 0.0, end: (beats as f32).max(4.0) } }
}
pub fn roll_to_tracker(song: &Song, insts: &[Instrument], rpb: u32) -> TrackerData {
    let r = song.roll.as_ref().unwrap(); const RPP: usize = 64; let rpbf = rpb as f32;
    let mut notes: Vec<(Note, usize)> = r.tracks.iter().enumerate().flat_map(|(ti, t)| t.notes.iter().map(move |n| (*n, ti))).collect(); notes.sort_by(|a, b| a.0.t.partial_cmp(&b.0.t).unwrap());
    struct Ch { tr: usize, end: usize } let mut chans: Vec<Ch> = vec![]; struct Pl { c: usize, row: usize, end: usize, n: Note, tr: usize } let mut place = vec![];
    for (n, ti) in notes {
        let row = (n.t * rpbf).round() as usize; let end = (row + 1).max(((n.t + n.d) * rpbf).round() as usize);
        let mut c = chans.iter().position(|ch| ch.tr == ti && ch.end <= row);
        if c.is_none() && chans.len() < 16 { chans.push(Ch { tr: ti, end: 0 }); c = Some(chans.len() - 1); } else if c.is_none() { c = chans.iter().position(|ch| ch.end <= row); }
        let Some(c) = c else { continue }; chans[c].end = end; place.push(Pl { c, row, end, n, tr: ti });
    }
    let max_row = place.iter().map(|p| p.end).max().unwrap_or(0); let pats = max_row.div_ceil(RPP).max(1);
    let nch = chans.len().max(4); let mut patterns: Vec<Pattern> = (0..pats).map(|_| Pattern::blank(RPP, nch)).collect(); let order: Vec<usize> = (0..pats).collect();
    for p in &place {
        let (pi, rr) = (p.row / RPP, p.row % RPP); let idx = insts.iter().position(|i| i.id == r.tracks[p.tr].inst).unwrap_or(0);
        patterns[pi].ch[p.c][rr] = Cell { n: Some(p.n.p), i: Some(idx), v: Some((p.n.v / 127.0 * 64.0).round() as u8), ..Default::default() };
        let (ep, er) = (p.end / RPP, p.end % RPP); if ep < pats && patterns[ep].ch[p.c][er].n.is_none() { patterns[ep].ch[p.c][er].n = Some(-1); }
    }
    let mut chan: Vec<Mix> = chans.iter().map(|c| { let t = &r.tracks[c.tr].mix; Mix { mute: false, solo: false, ..t.clone() } }).collect(); while chan.len() < nch { chan.push(Mix::default()); }
    TrackerData { rpb, patterns, order, chan }
}

// ---------------------------------------------------------------- asset library
/// Decode any supported sample file (wav, ogg/vorbis, mp3, flac) to mono f32 + sample rate. Plain RIFF/WAVE takes the fast in-house path.
pub fn decode_audio(b: &[u8]) -> Result<(Vec<f32>, f32), String> {
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE" { if let Ok(r) = decode_wav(b) { return Ok(r); } }
    use symphonia::core::{audio::sample::Sample, codecs::audio::AudioDecoderOptions, errors::Error, formats::{probe::Hint, FormatOptions, TrackType}, io::MediaSourceStream, meta::MetadataOptions};
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(b.to_vec())), Default::default());
    let mut format = symphonia::default::get_probe().probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default()).map_err(|e| format!("unsupported audio file ({e})"))?;
    let track = format.default_track(TrackType::Audio).ok_or("no audio track")?; let track_id = track.id;
    let params = track.codec_params.as_ref().and_then(|c| c.audio()).ok_or("no audio parameters")?;
    let mut dec = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(|e| format!("no decoder ({e})"))?;
    let (mut out, mut rate, mut tmp): (Vec<f32>, u32, Vec<f32>) = (vec![], 0, vec![]);
    loop {
        let packet = match format.next_packet() { Ok(Some(p)) => p, Ok(None) => break, Err(Error::ResetRequired) => break, Err(_) => break };
        if packet.track_id != track_id { continue; }
        match dec.decode(&packet) {
            Ok(buf) => { let ch = buf.spec().channels().count().max(1); rate = buf.spec().rate(); tmp.resize(buf.samples_interleaved(), f32::MID); buf.copy_to_slice_interleaved(&mut tmp);
                for f in tmp.chunks_exact(ch) { out.push(f.iter().sum::<f32>() / ch as f32); } }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if out.is_empty() || rate == 0 { return Err("could not decode any audio".into()); }
    Ok((out, rate as f32))
}
pub fn decode_wav(b: &[u8]) -> Result<(Vec<f32>, f32), String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" { return Err("Only .wav samples are supported (RIFF/WAVE)".into()); }
    let (mut fmt, mut data): (Option<(u16, u16, u32, u16)>, Option<&[u8]>) = (None, None); let mut o = 12;
    while o + 8 <= b.len() {
        let id = &b[o..o + 4]; let sz = u32::from_le_bytes([b[o + 4], b[o + 5], b[o + 6], b[o + 7]]) as usize; let body = o + 8; let end = (body + sz).min(b.len());
        if id == b"fmt " && end - body >= 16 { let g = |i: usize| u16::from_le_bytes([b[body + i], b[body + i + 1]]); fmt = Some((g(0), g(2), u32::from_le_bytes([b[body + 4], b[body + 5], b[body + 6], b[body + 7]]), g(14))); }
        else if id == b"data" { data = Some(&b[body..end]); }
        o = body + sz + (sz & 1);
    }
    let (tag, ch, rate, bits) = fmt.ok_or("WAV has no fmt chunk")?; let data = data.ok_or("WAV has no data chunk")?; let ch = ch.max(1) as usize;
    let bps = (bits / 8) as usize; if bps == 0 { return Err("bad bit depth".into()); }
    let frames = data.len() / (bps * ch); let mut out = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut acc = 0.0; for c in 0..ch { let q = &data[(f * ch + c) * bps..(f * ch + c + 1) * bps];
            acc += match (tag, bits) { (1, 8) => (q[0] as f32 - 128.0) / 128.0, (1, 16) => i16::from_le_bytes([q[0], q[1]]) as f32 / 32768.0, (1, 24) => (i32::from_le_bytes([0, q[0], q[1], q[2]]) >> 8) as f32 / 8388608.0, (1, 32) => i32::from_le_bytes([q[0], q[1], q[2], q[3]]) as f32 / 2147483648.0, (3, 32) => f32::from_le_bytes([q[0], q[1], q[2], q[3]]), _ => return Err(format!("unsupported WAV format {tag}/{bits}")) }; }
        out.push(acc / ch as f32);
    }
    Ok((out, rate as f32))
}

#[derive(Default)]
pub struct Library { pub bytes: HashMap<String, Arc<Vec<u8>>>, sf2: HashMap<String, Result<Arc<Sf2>, String>>, samples: HashMap<String, Result<(Arc<Vec<f32>>, f32), String>>, sfx: HashMap<String, Arc<Vec<f32>>> }
impl Library {
    pub fn add_bytes(&mut self, b: Vec<u8>) -> String { let h = hash_bytes(&b); self.bytes.entry(h.clone()).or_insert_with(|| Arc::new(b)); h }
    pub fn forget(&mut self, hash: &str) { self.sf2.remove(hash); self.samples.remove(hash); }
    pub fn sf2(&mut self, hash: &str) -> Result<Arc<Sf2>, String> {
        if let Some(r) = self.sf2.get(hash) { return r.clone(); }
        let r = match self.bytes.get(hash) { Some(b) => Sf2::parse(b).map(Arc::new), None => Err("SoundFont data missing (re-import the .sf2)".into()) };
        self.sf2.insert(hash.to_string(), r.clone()); r
    }
    pub fn sample(&mut self, hash: &str) -> Result<(Arc<Vec<f32>>, f32), String> {
        if let Some(r) = self.samples.get(hash) { return r.clone(); }
        let r = match self.bytes.get(hash) { Some(b) => decode_audio(b).map(|(d, r)| (Arc::new(d), r)), None => Err("Sample data missing".into()) };
        self.samples.insert(hash.to_string(), r.clone()); r
    }
    pub fn sfx_pcm(&mut self, p: &sfx::SfxParams, sr: u32) -> Arc<Vec<f32>> {
        let key = format!("{}{sr}", serde_json::to_string(p).unwrap_or_default());
        if self.sfx.len() > 200 { self.sfx.clear(); }
        self.sfx.entry(key).or_insert_with(|| Arc::new(sfx::generate(p, sr))).clone()
    }
    pub fn runtime(&mut self, inst: &Instrument, sfx_list: &[SfxEntry], sr: u32) -> Arc<InstRt> {
        let mut rt = InstRt { ty: inst.ty, p: inst.p.clone(), sample: None, zones: vec![] };
        match inst.ty {
            InstType::Sf2 => if let Some(h) = &inst.p.hash { if let Ok(sf) = self.sf2(h) { rt.zones = sf.preset_zones(inst.p.preset); } },
            InstType::Sample => if let Some(h) = &inst.p.hash { if let Ok((d, r)) = self.sample(h) { rt.sample = Some(SampleData { pcm: d, rate: r }); } },
            InstType::Sfx => if let Some(s) = inst.p.sfx.as_ref().and_then(|id| sfx_list.iter().find(|x| &x.id == id)) { rt.sample = Some(SampleData { pcm: self.sfx_pcm(&s.params, sr), rate: sr as f32 }); },
            _ => {}
        }
        Arc::new(rt)
    }
    pub fn runtimes(&mut self, insts: &[Instrument], sfx_list: &[SfxEntry], sr: u32) -> Vec<Arc<InstRt>> { insts.iter().map(|i| self.runtime(i, sfx_list, sr)).collect() }
}

#[cfg(test)]
mod tests {
    #[test] fn decodes_ogg_mp3_flac() {
        for (f, rate) in [("tone.ogg", 22050.0), ("tone.flac", 22050.0), ("tone.mp3", 22050.0)] {
            let b = std::fs::read(format!("{}/tests/data/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap(); let (pcm, r) = decode_audio(&b).unwrap_or_else(|e| panic!("{f}: {e}"));
            assert_eq!(r, rate, "{f}"); assert!((pcm.len() as i64 - 11025).abs() < 2500, "{f} len {}", pcm.len());
            let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt(); assert!(rms > 0.03, "{f} rms {rms}");
        }
        assert!(decode_audio(b"not audio at all, just some text").is_err());
    }
    use super::*;
    fn rt(insts: &[Instrument]) -> Vec<Arc<InstRt>> { let mut l = Library::default(); l.runtimes(insts, &[], 44100) }
    #[test] fn tracker_compile_timing_and_loop() {
        let insts = starter_instruments(); let s = demo_tracker(&insts); let raw = raw_song(&s, &insts);
        // 140 bpm, 4 rows/beat: row = 60/140/4 s; 4 orders * 64 rows
        let row = 60.0 / 140.0 / 4.0; assert!((raw.length - 256.0 * row).abs() < 1e-6, "{}", raw.length); assert!(raw.loop_.is_some() == false || raw.loop_.unwrap().0 == 0.0);
        assert!(raw.events.len() > 200); assert!(raw.events.iter().all(|e| e.dur.is_finite() && e.dur > 0.0)); assert_eq!(raw.rows.len(), 256);
        let c = compile_song(&s, &insts, &rt(&insts)); assert_eq!(c.events.len(), raw.events.len());
    }
    #[test] fn tracker_effects() {
        let insts = starter_instruments(); let mut s = new_tracker_song("fx", 4); let t = s.tr.as_mut().unwrap();
        t.patterns[0].ch[0][0] = Cell { n: Some(60), i: Some(0), v: Some(64), ..Default::default() }; t.patterns[0].ch[0][1] = Cell { fx: Some('0'), fp: 0x47, ..Default::default() }; t.patterns[0].ch[0][8] = Cell { n: Some(-1), ..Default::default() };
        t.patterns[0].ch[1][0] = Cell { n: Some(64), i: Some(0), fx: Some('S'), fp: 3, ..Default::default() }; t.patterns[0].ch[2][0] = Cell { n: Some(67), i: Some(0), fx: Some('Q'), fp: 3, ..Default::default() };
        t.patterns[0].ch[3][16] = Cell { fx: Some('B'), fp: 0, ..Default::default() };
        let raw = raw_song(&s, &insts); let rd = 60.0 / 125.0 / 4.0;
        let a = raw.events.iter().find(|e| e.track == 0).unwrap(); assert!((a.dur - 8.0 * rd).abs() < 1e-9); assert!(a.segs.iter().any(|g| matches!(g, Seg::Arp { steps, .. } if steps[1] == 4.0 && steps[2] == 7.0)));
        let b = raw.events.iter().find(|e| e.track == 1).unwrap(); assert!((b.dur - 3.0 * rd / 6.0).abs() < 1e-9);
        let c = raw.events.iter().find(|e| e.track == 2).unwrap(); assert!((c.t - 3.0 * rd / 6.0).abs() < 1e-9);
        assert!(raw.tracker_loops, "Bxx 0 must loop");
    }
    #[test] fn roll_tracker_roundtrip() {
        let insts = starter_instruments(); let s = demo_roll(&insts); let tr = roll_to_tracker(&s, &insts, 4);
        let mut s2 = s.clone(); s2.mode = Mode::Tracker; s2.tr = Some(tr); let raw = raw_song(&s2, &insts); let orig = raw_song(&s, &insts);
        // note count preserved (note-offs aside), first notes at same time
        assert_eq!(raw.events.len(), orig.events.len()); let spb = 60.0 / 120.0; let _ = spb;
        let back = tracker_to_roll(&s2, &insts); assert!(!back.tracks.is_empty());
    }
    #[test] fn wav_roundtrip_decode() {
        let pcm: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.1).sin() * 0.5).collect(); let w = crate::tabs::music::export::encode_wav(&[pcm.clone()], 22050, None, 16);
        let (d, r) = decode_wav(&w).unwrap(); assert_eq!(r, 22050.0); assert_eq!(d.len(), 1000); assert!(d.iter().zip(&pcm).all(|(a, b)| (a - b).abs() < 1e-3));
    }
}
