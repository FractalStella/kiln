//! SoundFont 2 (.sf2) parser: presets -> resolved sample zones (port of sf2.js, plus filter generators). 16-bit samples only.
use std::{collections::HashMap, sync::Arc};

#[derive(Clone)]
pub enum Pcm { I16(Arc<Vec<i16>>), F32(Arc<Vec<f32>>) }
impl Pcm {
    #[inline] pub fn at(&self, i: usize) -> f32 { match self { Pcm::I16(v) => v.get(i).map_or(0.0, |x| *x as f32 * (1.0 / 32768.0)), Pcm::F32(v) => v.get(i).copied().unwrap_or(0.0) } }
    #[cfg(test)] pub fn len(&self) -> usize { match self { Pcm::I16(v) => v.len(), Pcm::F32(v) => v.len() } }
}

#[derive(Clone, Debug, Default)]
pub struct Env { pub delay: f32, pub attack: f32, pub hold: f32, pub decay: f32, pub sustain_cb: f32, pub release: f32 }
#[derive(Clone)]
pub struct Zone {
    pub pcm: Pcm, pub start: usize, pub end: usize, pub loop_start: usize, pub loop_end: usize, pub rate: f32, pub root: i32, pub tune: f32, pub scale: f32,
    pub key_range: (u8, u8), pub vel_range: (u8, u8), pub looping: bool, pub attenuation_cb: f32, pub pan: f32, pub env: Env,
    /// low-pass cutoff in Hz (0 = open) and resonance in dB
    pub fc: f32, pub q_db: f32,
}

#[derive(Clone, Debug)] pub struct PresetInfo { pub name: String, pub preset: u16, pub bank: u16, bag_from: usize, bag_to: usize }
struct Gen { op: u16, lo: u8, hi: u8, s: i16, u: u16 }
struct Bag { gn: usize }
struct Shdr { start: u32, end: u32, loop_start: u32, loop_end: u32, rate: u32, pitch: u8, correction: i8, ty: u16 }
struct InstH { bag_from: usize, bag_to: usize }

pub struct Sf2 {
    pub info: HashMap<String, String>, pub presets: Vec<PresetInfo>, pub n_samples: usize, pub n_instruments: usize,
    pcm: Arc<Vec<i16>>, pbag: Vec<Bag>, pgen: Vec<Gen>, ibag: Vec<Bag>, igen: Vec<Gen>, shdr: Vec<Shdr>, insts: Vec<InstH>,
}

const KEY_RANGE: u16 = 43; const VEL_RANGE: u16 = 44; const SAMPLE_MODES: u16 = 54; const SAMPLE_ID: u16 = 53; const INSTRUMENT: u16 = 41;
fn default_gen(op: u16) -> f32 { match op { 33..=36 | 38 => -12000.0, 56 => 100.0, 58 => -1.0, 8 => 13500.0, _ => 0.0 } }
fn tc(v: f32) -> f32 { 2f32.powf(v / 1200.0) }
fn u16le(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn u32le(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn cstr(b: &[u8], o: usize, n: usize) -> String { let s = &b[o..(o + n).min(b.len())]; let e = s.iter().position(|c| *c == 0).unwrap_or(s.len()); String::from_utf8_lossy(&s[..e]).to_string() }

impl Sf2 {
    pub fn parse(b: &[u8]) -> Result<Sf2, String> {
        if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"sfbk" { return Err("Not a SoundFont (sfbk) file".into()); }
        let mut chunks: HashMap<String, (usize, usize)> = HashMap::new(); let mut smpl: Option<(usize, usize)> = None; let mut info = HashMap::new();
        fn walk(b: &[u8], mut o: usize, end: usize, scope: &str, chunks: &mut HashMap<String, (usize, usize)>, smpl: &mut Option<(usize, usize)>, info: &mut HashMap<String, String>) {
            while o + 8 <= end {
                let id = cstr(b, o, 4); let size = u32le(b, o + 4) as usize; let body = o + 8; let size_c = size.min(b.len().saturating_sub(body));
                if id == "LIST" { if body + 4 <= b.len() { let ty = cstr(b, body, 4); walk(b, body + 4, body + size_c, &ty, chunks, smpl, info); } }
                else if scope == "pdta" { chunks.insert(id, (body, size_c)); }
                else if scope == "sdta" && id == "smpl" { *smpl = Some((body, size_c)); }
                else if scope == "INFO" { let v = if (id == "ifil" || id == "iver") && size >= 4 { format!("{}.{}", u16le(b, body), u16le(b, body + 2)) } else { cstr(b, body, size_c) }; info.insert(id, v); }
                o = body + size + (size & 1);
            }
        }
        walk(b, 12, (8 + u32le(b, 4) as usize).min(b.len()), "root", &mut chunks, &mut smpl, &mut info);
        for k in ["phdr", "pbag", "pgen", "inst", "ibag", "igen", "shdr"] { if !chunks.contains_key(k) { return Err(format!("SoundFont is missing chunk {k}")); } }
        let smpl = smpl.ok_or("SoundFont has no sample data (smpl)")?;
        let rd = |k: &str, rec: usize| -> Vec<usize> { let (o, n) = chunks[k]; (0..n / rec).map(|i| o + i * rec).collect() };
        let phdr: Vec<_> = rd("phdr", 38).into_iter().map(|o| (cstr(b, o, 20), u16le(b, o + 20), u16le(b, o + 22), u16le(b, o + 24) as usize)).collect();
        let bags = |k: &str| -> Vec<Bag> { rd(k, 4).into_iter().map(|o| Bag { gn: u16le(b, o) as usize }).collect() };
        let gens = |k: &str| -> Vec<Gen> { rd(k, 4).into_iter().map(|o| Gen { op: u16le(b, o), lo: b[o + 2], hi: b[o + 3], s: u16le(b, o + 2) as i16, u: u16le(b, o + 2) }).collect() };
        let inst: Vec<_> = rd("inst", 22).into_iter().map(|o| u16le(b, o + 20) as usize).collect();
        let shdr: Vec<Shdr> = rd("shdr", 46).into_iter().map(|o| Shdr { start: u32le(b, o + 20), end: u32le(b, o + 24), loop_start: u32le(b, o + 28), loop_end: u32le(b, o + 32), rate: u32le(b, o + 36), pitch: b[o + 40], correction: b[o + 41] as i8, ty: u16le(b, o + 44) }).collect();
        let n = smpl.1 / 2; let pcm: Vec<i16> = (0..n).map(|i| i16::from_le_bytes([b[smpl.0 + i * 2], b[smpl.0 + i * 2 + 1]])).collect();
        let presets: Vec<PresetInfo> = (0..phdr.len().saturating_sub(1)).map(|i| PresetInfo { name: phdr[i].0.clone(), preset: phdr[i].1, bank: phdr[i].2, bag_from: phdr[i].3, bag_to: phdr[i + 1].3 }).collect();
        let insts: Vec<InstH> = (0..inst.len().saturating_sub(1)).map(|i| InstH { bag_from: inst[i], bag_to: inst[i + 1] }).collect();
        Ok(Sf2 { info, presets, n_samples: shdr.len().saturating_sub(1), n_instruments: insts.len(), pcm: Arc::new(pcm), pbag: bags("pbag"), pgen: gens("pgen"), ibag: bags("ibag"), igen: gens("igen"), shdr, insts })
    }

    fn zones_of(bags: &[Bag], gn: &[Gen], first: usize, last: usize) -> Vec<HashMap<u16, f32>> {
        let mut zs = vec![];
        for bi in first..last.min(bags.len().saturating_sub(1).max(first)) {
            let mut g = HashMap::new(); let from = bags[bi].gn; let to = bags.get(bi + 1).map_or(gn.len(), |b| b.gn);
            for e in gn.iter().take(to.min(gn.len())).skip(from) {
                if e.op == KEY_RANGE || e.op == VEL_RANGE { g.insert(e.op, e.lo as f32); g.insert(e.op + 1000, e.hi as f32); }
                else if matches!(e.op, SAMPLE_MODES | SAMPLE_ID | INSTRUMENT) { g.insert(e.op, e.u as f32); } else { g.insert(e.op, e.s as f32); }
            }
            zs.push(g);
        }
        zs
    }
    fn inst_zones(&self, n: usize) -> Vec<HashMap<u16, f32>> {
        let Some(i) = self.insts.get(n) else { return vec![] };
        let mut zs = Self::zones_of(&self.ibag, &self.igen, i.bag_from, i.bag_to); let mut glob = HashMap::new();
        if !zs.is_empty() && !zs[0].contains_key(&SAMPLE_ID) { glob = zs.remove(0); }
        zs.into_iter().filter(|z| z.contains_key(&SAMPLE_ID)).map(|z| { let mut m = glob.clone(); m.extend(z); m }).collect()
    }
    /// All playable zones of a preset, generators merged (instrument absolute + preset additive).
    pub fn preset_zones(&self, pi: usize) -> Vec<Zone> {
        let Some(p) = self.presets.get(pi) else { return vec![] }; let mut out = vec![];
        let mut pz = Self::zones_of(&self.pbag, &self.pgen, p.bag_from, p.bag_to); let mut pglob = HashMap::new();
        if !pz.is_empty() && !pz[0].contains_key(&INSTRUMENT) { pglob = pz.remove(0); }
        let range = |m: &HashMap<u16, f32>, op: u16| (m.get(&op).map_or(0, |v| *v as i32), m.get(&(op + 1000)).map_or(127, |v| *v as i32));
        for z in pz.into_iter().filter(|z| z.contains_key(&INSTRUMENT)) {
            let mut pg = pglob.clone(); pg.extend(z);
            for iz in self.inst_zones(pg[&INSTRUMENT] as usize) {
                let g = |k: u16| iz.get(&k).copied().unwrap_or_else(|| default_gen(k)); let add = |k: u16| g(k) + pg.get(&k).copied().unwrap_or(0.0);
                let (ik, pk, iv, pv) = (range(&iz, KEY_RANGE), range(&pg, KEY_RANGE), range(&iz, VEL_RANGE), range(&pg, VEL_RANGE));
                let kr = (ik.0.max(pk.0), ik.1.min(pk.1)); let vr = (iv.0.max(pv.0), iv.1.min(pv.1)); if kr.0 > kr.1 || vr.0 > vr.1 { continue; }
                let Some(sh) = self.shdr.get(iz[&SAMPLE_ID] as usize) else { continue }; if sh.ty & 0x8000 != 0 { continue; }
                let off = |base: u32, a: u16, c: u16| (base as i64 + g(a) as i64 + g(c) as i64 * 32768).max(0) as usize;
                let (start, end) = (off(sh.start, 0, 4), off(sh.end, 1, 12)); let (ls, le) = (off(sh.loop_start, 2, 45), off(sh.loop_end, 3, 50));
                let root = if g(58) >= 0.0 && g(58) <= 127.0 { g(58) as i32 } else { sh.pitch as i32 }; let mode = (g(SAMPLE_MODES) as i32) & 3;
                let fc_c = add(8).clamp(1500.0, 13500.0);
                out.push(Zone { pcm: Pcm::I16(self.pcm.clone()), start: start.min(self.pcm.len()), end: end.min(self.pcm.len()).max(start + 1), loop_start: ls, loop_end: le, rate: if sh.rate == 0 { 44100.0 } else { sh.rate as f32 }, root,
                    tune: add(51) * 100.0 + add(52) + sh.correction as f32, scale: g(56) + pg.get(&56).copied().unwrap_or(0.0), key_range: (kr.0 as u8, kr.1 as u8), vel_range: (vr.0 as u8, vr.1 as u8), looping: mode == 1 || mode == 3,
                    attenuation_cb: add(48).max(0.0), pan: add(17).clamp(-500.0, 500.0), fc: if fc_c >= 13400.0 { 0.0 } else { 8.176 * 2f32.powf(fc_c / 1200.0) }, q_db: (add(9) / 10.0).clamp(0.0, 40.0),
                    env: Env { delay: tc(add(33)), attack: tc(add(34)), hold: tc(add(35)), decay: tc(add(36)), sustain_cb: add(37).max(0.0), release: tc(add(38)) } });
            }
        }
        out
    }
}

#[cfg(test)]
pub mod testing {
    //! Tiny SF2 writer used by tests (port of buildSF2).
    pub struct ZoneSpec { pub pcm: Vec<i16>, pub rate: u32, pub root: u8, pub key_lo: u8, pub key_hi: u8, pub looped: Option<(usize, usize)>, pub attack: Option<f32>, pub release: Option<f32> }
    pub struct PresetSpec { pub name: String, pub bank: u16, pub preset: u16, pub zones: Vec<ZoneSpec> }
    fn chunk(id: &str, data: &[u8]) -> Vec<u8> { let mut o = id.as_bytes().to_vec(); o.extend((data.len() as u32).to_le_bytes()); o.extend(data); if data.len() & 1 == 1 { o.push(0); } o }
    fn list(ty: &str, parts: Vec<Vec<u8>>) -> Vec<u8> { let mut d = ty.as_bytes().to_vec(); for p in parts { d.extend(p); } chunk("LIST", &d) }
    fn name20(s: &str) -> Vec<u8> { let mut b = vec![0u8; 20]; for (i, c) in s.bytes().take(19).enumerate() { b[i] = c; } b }
    fn gn(v: &mut Vec<u8>, op: u16, lo: u8, hi: u8) { v.extend(op.to_le_bytes()); v.push(lo); v.push(hi); }
    fn gens(v: &mut Vec<u8>, op: u16, s: i16) { v.extend(op.to_le_bytes()); v.extend(s.to_le_bytes()); }
    pub fn build(presets: &[PresetSpec]) -> Vec<u8> {
        let (mut smpl, mut shdr, mut inst, mut ibag, mut igen, mut pbag, mut pgen, mut phdr) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        let (mut cursor, mut n_ibag, mut n_shdr, mut n_pbag) = (0u32, 0u16, 0u16, 0u16);
        for (pi, p) in presets.iter().enumerate() {
            inst.extend(name20(&format!("{} inst", p.name))); inst.extend(n_ibag.to_le_bytes());
            for z in &p.zones {
                let n = z.pcm.len() as u32; let start = cursor; for s in &z.pcm { smpl.extend(s.to_le_bytes()); } smpl.extend(vec![0u8; 92]); cursor += n + 46;
                let (ls, le) = z.looped.map_or((start, start + n - 1), |(a, b)| (start + a as u32, start + b as u32));
                shdr.extend(name20("s")); for v in [start, start + n, ls, le, z.rate] { shdr.extend(v.to_le_bytes()); } shdr.push(z.root); shdr.push(0); shdr.extend(0u16.to_le_bytes()); shdr.extend(1u16.to_le_bytes());
                let sid = n_shdr; n_shdr += 1;
                ibag.extend((igen.len() as u16 / 4).to_le_bytes()); ibag.extend(0u16.to_le_bytes()); n_ibag += 1;
                gn(&mut igen, 43, z.key_lo, z.key_hi);
                if let Some(a) = z.attack { gens(&mut igen, 34, (1200.0 * a.max(0.001).log2()).round() as i16); }
                if let Some(r) = z.release { gens(&mut igen, 38, (1200.0 * r.max(0.001).log2()).round() as i16); }
                if z.looped.is_some() { gens(&mut igen, 54, 1); }
                gens(&mut igen, 53, sid as i16);
            }
            pbag.extend((pgen.len() as u16 / 4).to_le_bytes()); pbag.extend(0u16.to_le_bytes()); n_pbag += 1;
            gens(&mut pgen, 41, pi as i16);
            phdr.extend(name20(&p.name)); phdr.extend(p.preset.to_le_bytes()); phdr.extend(p.bank.to_le_bytes()); phdr.extend((n_pbag - 1).to_le_bytes()); phdr.extend([0u8; 12]);
        }
        shdr.extend(name20("EOS")); shdr.extend([0u8; 26]);
        inst.extend(name20("EOI")); inst.extend(n_ibag.to_le_bytes());
        ibag.extend((igen.len() as u16 / 4).to_le_bytes()); ibag.extend(0u16.to_le_bytes()); gn(&mut igen, 0, 0, 0);
        pbag.extend((pgen.len() as u16 / 4).to_le_bytes()); pbag.extend(0u16.to_le_bytes()); gn(&mut pgen, 0, 0, 0);
        phdr.extend(name20("EOP")); phdr.extend([0u8; 4]); phdr.extend((n_pbag).to_le_bytes()); phdr.extend([0u8; 12]);
        let info = list("INFO", vec![chunk("ifil", &[2, 0, 1, 0]), chunk("isng", b"EMU8000\0\0"), chunk("INAM", b"KILN test\0\0")]);
        let sdta = list("sdta", vec![chunk("smpl", &smpl)]);
        let pdta = list("pdta", vec![chunk("phdr", &phdr), chunk("pbag", &pbag), chunk("pmod", &[0; 10]), chunk("pgen", &pgen), chunk("inst", &inst), chunk("ibag", &ibag), chunk("imod", &[0; 10]), chunk("igen", &igen), chunk("shdr", &shdr)]);
        let mut body = b"sfbk".to_vec(); body.extend(info); body.extend(sdta); body.extend(pdta);
        let mut out = b"RIFF".to_vec(); out.extend((body.len() as u32).to_le_bytes()); out.extend(body); out
    }
    /// A looped sine "SoundFont" with two presets.
    pub fn sine_font() -> Vec<u8> {
        let sine: Vec<i16> = (0..441).map(|i| ((i as f32 / 441.0 * std::f32::consts::TAU * 4.0).sin() * 16000.0) as i16).collect();
        build(&[PresetSpec { name: "Sine Pad".into(), bank: 0, preset: 5, zones: vec![ZoneSpec { pcm: sine.clone(), rate: 44100, root: 69, key_lo: 0, key_hi: 127, looped: Some((0, 440)), attack: Some(0.01), release: Some(0.2) }] },
            PresetSpec { name: "Split".into(), bank: 0, preset: 6, zones: vec![ZoneSpec { pcm: sine.clone(), rate: 44100, root: 48, key_lo: 0, key_hi: 59, looped: Some((0, 440)), attack: None, release: None }, ZoneSpec { pcm: sine, rate: 44100, root: 72, key_lo: 60, key_hi: 127, looped: None, attack: None, release: None }] }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parses_built_font() {
        let sf = Sf2::parse(&testing::sine_font()).expect("parse");
        assert_eq!(sf.presets.len(), 2); assert_eq!(sf.presets[0].name, "Sine Pad"); assert_eq!(sf.presets[0].preset, 5); assert_eq!(sf.n_samples, 3);
        let z = sf.preset_zones(0); assert_eq!(z.len(), 1); assert!(z[0].looping); assert_eq!(z[0].root, 69); assert!((z[0].env.attack - 0.01).abs() < 0.001); assert!((z[0].env.release - 0.2).abs() < 0.01);
        let z = sf.preset_zones(1); assert_eq!(z.len(), 2); assert_eq!(z[0].key_range, (0, 59)); assert_eq!(z[1].key_range, (60, 127)); assert!(!z[1].looping);
        assert_eq!(z[0].end - z[0].start, 441);
    }
    #[test] fn rejects_garbage() { assert!(Sf2::parse(b"hello world, definitely not riff").is_err()); assert!(Sf2::parse(&[]).is_err()); }
}
