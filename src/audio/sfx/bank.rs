use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

pub struct Pcm {
    pub data: Vec<f32>,
    pub rate: f32,
}
impl Pcm {
    pub fn secs(&self) -> f32 {
        self.data.len() as f32 / self.rate.max(1.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub start: f32,
    pub end: f32,
    pub gain_db: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub reverse: bool,
    pub normalize: bool,
    pub pitch: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<super::fx::Fx>,
}
impl Default for Edit {
    fn default() -> Self {
        Edit { start: 0.0, end: 0.0, gain_db: 0.0, fade_in: 0.0, fade_out: 0.0, reverse: false, normalize: false, pitch: 0.0, fx: vec![] }
    }
}

#[derive(Clone, PartialEq)]
pub struct Sound {
    pub id: u32,
    pub name: String,
    pub ext: String,
    pub key: String,
    pub edit: Edit,
    pub folder: String,
    pub tags: Vec<String>,
    pub origin: String,
    pub note: String,
    pub star: bool,
}
#[derive(Default)]
pub struct Bank {
    pub sounds: Vec<Sound>,
    pub next_id: u32,
    pub rev: u64,
    src: HashMap<String, Arc<Vec<u8>>>,
    pcm: HashMap<String, Arc<Pcm>>,
    cache: HashMap<u32, (Edit, Arc<Pcm>)>,
}
static BANK: Mutex<Option<Bank>> = Mutex::new(None);
pub fn bank() -> BankGuard {
    let mut g = BANK.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(Bank::default());
    }
    BankGuard(g)
}
pub struct BankGuard(MutexGuard<'static, Option<Bank>>);
impl std::ops::Deref for BankGuard {
    type Target = Bank;
    fn deref(&self) -> &Bank {
        self.0.as_ref().unwrap()
    }
}
impl std::ops::DerefMut for BankGuard {
    fn deref_mut(&mut self) -> &mut Bank {
        self.0.as_mut().unwrap()
    }
}

fn key_of(b: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for x in b {
        h = (h ^ *x as u64).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}{:x}", b.len())
}
pub fn decode(b: &[u8]) -> Result<Pcm, String> {
    crate::tabs::music::compile::decode_audio(b).map(|(data, rate)| Pcm { data, rate })
}

impl Bank {
    pub fn get(&self, id: u32) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Sound> {
        self.rev += 1;
        self.sounds.iter_mut().find(|s| s.id == id)
    }
    pub fn names(&self) -> Vec<(u32, String)> {
        self.sounds.iter().map(|s| (s.id, s.name.clone())).collect()
    }
    fn store(&mut self, bytes: Vec<u8>) -> String {
        let k = key_of(&bytes);
        self.src.entry(k.clone()).or_insert_with(|| Arc::new(bytes));
        k
    }
    fn push(&mut self, name: &str, ext: &str, key: String, edit: Edit) -> u32 {
        self.next_id = self.next_id.max(self.sounds.iter().map(|s| s.id).max().unwrap_or(0)) + 1;
        let id = self.next_id;
        self.sounds.push(Sound {
            id,
            name: name.to_string(),
            ext: ext.to_string(),
            key,
            edit,
            folder: String::new(),
            tags: vec![],
            origin: String::new(),
            note: String::new(),
            star: false,
        });
        self.rev += 1;
        id
    }
    pub fn file_as(&mut self, id: u32, origin: &str, folder: &str) {
        if let Some(s) = self.get_mut(id) {
            s.origin = origin.to_string();
            s.folder = folder.to_string();
        }
    }
    pub fn add_take(&mut self, name: &str, p: &Pcm, origin: &str, folder: &str) -> u32 {
        let k = self.store(wav_f32(p));
        self.pcm.insert(k.clone(), Arc::new(Pcm { data: p.data.clone(), rate: p.rate }));
        let id = self.push(name, "wav", k, Edit::default());
        self.file_as(id, origin, folder);
        id
    }
    pub fn folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self.sounds.iter().filter(|s| !s.folder.is_empty()).map(|s| s.folder.clone()).collect();
        v.sort();
        v.dedup();
        v
    }
    pub fn add_file(&mut self, name: &str, ext: &str, bytes: Vec<u8>) -> Result<u32, String> {
        let p = decode(&bytes)?;
        let k = self.store(bytes);
        self.pcm.insert(k.clone(), Arc::new(p));
        Ok(self.push(name, ext, k, Edit::default()))
    }
    pub fn add_path(&mut self, p: &std::path::Path) -> Result<u32, String> {
        let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("wav").to_lowercase();
        self.add_file(&p.file_stem().map_or("sound".into(), |s| s.to_string_lossy().into_owned()), &ext, bytes)
    }
    pub fn add_pcm(&mut self, name: &str, p: &Pcm) -> u32 {
        let k = self.store(wav(p));
        self.push(name, "wav", k, Edit::default())
    }
    pub fn derive(&mut self, id: u32, name: &str, edit: Edit) -> Option<u32> {
        let s = self.get(id)?;
        let (k, ext, o, f, t) = (s.key.clone(), s.ext.clone(), s.origin.clone(), s.folder.clone(), s.tags.clone());
        let n = self.push(name, &ext, k, edit);
        if let Some(d) = self.sounds.last_mut() {
            d.origin = o;
            d.folder = f;
            d.tags = t;
        }
        Some(n)
    }
    pub fn put_back(&mut self, sound: Sound) {
        let id = sound.id;
        self.sounds.retain(|s| s.id != id);
        let at = self.sounds.iter().position(|s| s.id > id).unwrap_or(self.sounds.len());
        self.sounds.insert(at, sound);
        self.cache.remove(&id);
        self.rev += 1;
    }
    pub fn remove(&mut self, id: u32) {
        self.sounds.retain(|s| s.id != id);
        self.cache.remove(&id);
        self.rev += 1;
    }
    pub fn source(&mut self, id: u32) -> Option<Arc<Pcm>> {
        let k = self.get(id)?.key.clone();
        if let Some(p) = self.pcm.get(&k) {
            return Some(p.clone());
        }
        let p = Arc::new(decode(self.src.get(&k)?).ok()?);
        self.pcm.insert(k, p.clone());
        Some(p)
    }
    pub fn rendered(&mut self, id: u32) -> Option<Arc<Pcm>> {
        let e = self.get(id)?.edit.clone();
        if let Some((ce, p)) = self.cache.get(&id) {
            if *ce == e {
                return Some(p.clone());
            }
        }
        let src = self.source(id)?;
        let p = Arc::new(render(&src, &e));
        self.cache.insert(id, (e, p.clone()));
        Some(p)
    }
    pub fn reset(&mut self) {
        *self = Bank { rev: self.rev + 1, ..Default::default() };
    }
    pub fn save_entries(&self) -> Vec<(String, Vec<u8>)> {
        if self.sounds.is_empty() {
            return vec![];
        }
        let meta: Vec<serde_json::Value> = self.sounds.iter().map(|s| serde_json::json!({"id": s.id, "name": s.name, "ext": s.ext, "key": s.key, "edit": s.edit, "folder": s.folder, "tags": s.tags, "origin": s.origin, "note": s.note, "star": s.star})).collect();
        let mut out = vec![(
            "sounds.json".to_string(),
            serde_json::to_vec(&serde_json::json!({"next_id": self.next_id, "sounds": meta})).unwrap_or_default(),
        )];
        let mut done = std::collections::HashSet::new();
        for s in &self.sounds {
            if done.insert(s.key.clone()) {
                if let Some(b) = self.src.get(&s.key) {
                    out.push((format!("sounds/{}.{}", s.key, s.ext), b.to_vec()));
                }
            }
        }
        out
    }
    pub fn load_entries(&mut self, all: &HashMap<String, Vec<u8>>) {
        self.reset();
        let Some(m) = all.get("sounds.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) else { return };
        for s in m["sounds"].as_array().cloned().unwrap_or_default() {
            let (id, key, ext) = (
                s["id"].as_u64().unwrap_or(0) as u32,
                s["key"].as_str().unwrap_or("").to_string(),
                s["ext"].as_str().unwrap_or("wav").to_string(),
            );
            let Some(b) = all.get(&format!("sounds/{key}.{ext}")) else {
                crate::project::note_damage(format!("sounds/{key}.{ext}"));
                continue;
            };
            if key.len() > 16 && key.bytes().all(|c| c.is_ascii_hexdigit()) && key_of(b) != key {
                crate::project::note_damage(format!("sounds/{key}.{ext}"));
                continue;
            }
            self.src.entry(key.clone()).or_insert_with(|| Arc::new(b.clone()));
            let st = |k: &str| s[k].as_str().unwrap_or("").to_string();
            self.sounds.push(Sound {
                id,
                name: s["name"].as_str().unwrap_or("sound").into(),
                ext,
                key,
                edit: serde_json::from_value(s["edit"].clone()).unwrap_or_default(),
                folder: st("folder"),
                tags: s["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default(),
                origin: st("origin"),
                note: st("note"),
                star: s["star"].as_bool().unwrap_or(false),
            });
        }
        self.next_id = (m["next_id"].as_u64().unwrap_or(0) as u32).max(self.sounds.iter().map(|s| s.id).max().unwrap_or(0));
        self.rev += 1;
    }
}

pub fn render(src: &Pcm, e: &Edit) -> Pcm {
    let n = src.data.len();
    let a = ((e.start.max(0.0) * src.rate) as usize).min(n);
    let b = if e.end > 0.0 { ((e.end * src.rate) as usize).clamp(a, n) } else { n };
    let mut d: Vec<f32> = src.data[a..b].to_vec();
    if e.reverse {
        d.reverse();
    }
    if e.pitch.abs() > 0.01 {
        let f = 2f32.powf(e.pitch / 12.0) as f64;
        let m = ((d.len() as f64) / f) as usize;
        d = (0..m)
            .map(|i| {
                let x = i as f64 * f;
                let j = x as usize;
                let fr = (x - j as f64) as f32;
                let s0 = d.get(j).copied().unwrap_or(0.0);
                let s1 = d.get(j + 1).copied().unwrap_or(s0);
                s0 + (s1 - s0) * fr
            })
            .collect();
    }
    super::fx::apply_chain(&mut d, src.rate, &e.fx);
    let g = 10f32.powf(e.gain_db / 20.0);
    for v in d.iter_mut() {
        *v *= g;
    }
    if e.normalize {
        let pk = d.iter().fold(0f32, |m, v| m.max(v.abs()));
        if pk > 1e-6 {
            let k = 0.98 / pk;
            for v in d.iter_mut() {
                *v *= k;
            }
        }
    }
    let (fi, fo) = ((e.fade_in * src.rate) as usize, (e.fade_out * src.rate) as usize);
    let len = d.len();
    for i in 0..fi.min(len) {
        d[i] *= i as f32 / fi as f32;
    }
    for i in 0..fo.min(len) {
        d[len - 1 - i] *= i as f32 / fo as f32;
    }
    for v in d.iter_mut() {
        *v = v.clamp(-1.0, 1.0);
    }
    Pcm { data: d, rate: src.rate }
}
pub fn wav(p: &Pcm) -> Vec<u8> {
    let n = p.data.len();
    let rate = p.rate.round() as u32;
    let mut o = Vec::with_capacity(44 + n * 2);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&((36 + n * 2) as u32).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes());
    o.extend_from_slice(&(rate * 2).to_le_bytes());
    o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&((n * 2) as u32).to_le_bytes());
    for v in &p.data {
        o.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    o
}
pub fn wav_f32(p: &Pcm) -> Vec<u8> {
    let n = p.data.len();
    let rate = p.rate.round() as u32;
    let mut o = Vec::with_capacity(44 + n * 4);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&((36 + n * 4) as u32).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&3u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes());
    o.extend_from_slice(&(rate * 4).to_le_bytes());
    o.extend_from_slice(&4u16.to_le_bytes());
    o.extend_from_slice(&32u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&((n * 4) as u32).to_le_bytes());
    for v in &p.data {
        o.extend_from_slice(&v.to_le_bytes());
    }
    o
}
pub fn wav24(p: &Pcm) -> Vec<u8> {
    let n = p.data.len();
    let rate = p.rate.round() as u32;
    let mut o = Vec::with_capacity(44 + n * 3);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&((36 + n * 3) as u32).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes());
    o.extend_from_slice(&(rate * 3).to_le_bytes());
    o.extend_from_slice(&3u16.to_le_bytes());
    o.extend_from_slice(&24u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&((n * 3) as u32).to_le_bytes());
    for v in &p.data {
        let q = (v.clamp(-1.0, 1.0) * 8388607.0) as i32;
        o.extend_from_slice(&q.to_le_bytes()[..3]);
    }
    o
}
pub fn split(p: &Pcm, thresh_db: f32, min_gap: f32, min_len: f32, pad: f32) -> Vec<(f32, f32)> {
    let win = ((p.rate * 0.01) as usize).max(1);
    let pk = p.data.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-6);
    let th = pk * 10f32.powf(thresh_db / 20.0);
    let loud: Vec<bool> = p.data.chunks(win).map(|c| c.iter().fold(0f32, |m, v| m.max(v.abs())) > th).collect();
    let (gap_w, min_w) = (((min_gap * p.rate) as usize / win).max(1), ((min_len * p.rate) as usize / win).max(1));
    let mut out = vec![];
    let mut i = 0;
    let n = loud.len();
    while i < n {
        if !loud[i] {
            i += 1;
            continue;
        }
        let s = i;
        let mut e = i;
        let mut quiet = 0;
        i += 1;
        while i < n {
            if loud[i] {
                e = i;
                quiet = 0;
            } else {
                quiet += 1;
                if quiet >= gap_w {
                    break;
                }
            }
            i += 1;
        }
        if e + 1 - s >= min_w {
            let w = win as f32 / p.rate;
            out.push(((s as f32 * w - pad).max(0.0), ((e + 1) as f32 * w + pad).min(p.secs())));
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/audio/sfx/bank/tests.rs"]
mod tests;
