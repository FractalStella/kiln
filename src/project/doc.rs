//! A document's entries as one JSON value (docs/file-formats.md 2.3): JSON
//! entries inline, text inline, plain RGBA pictures cut into tiles, and other
//! bytes as chunks. Tiles and chunks are blobs named by a hash of their content,
//! kept in the project store or, for a single file, inside the file.

use anyhow::Result;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

pub type Hash = [u8; 16];

pub const ENC_PNG: u8 = 1;
pub const ENC_RAW: u8 = 2;
/// Store tiles are a multiple of Paint's 64 px edit tiles (gfx/picture/buf.rs TILE).
pub const TILE: u32 = 256;
/// Bigger blobs are cut in chunks so no store record comes near a pack's size.
pub const CHUNK: usize = 8 << 20;
/// JSON or text above this goes to a blob instead of the document text.
const INLINE_MAX: usize = 4 << 20;
/// Encoded tiles kept between saves, so unchanged pictures are not encoded again.
const TILE_CACHE_MAX: usize = 256 << 20;
const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Where blobs are kept: the project store, or the blobs of one single file.
pub trait Blobs: Sync {
    fn has(&self, h: &Hash) -> bool;
    fn put(&mut self, h: Hash, enc: u8, bytes: &[u8]) -> Result<()>;
    fn get(&self, h: &Hash) -> Option<(u8, Vec<u8>)>;
}

/// The blobs of a single file, in memory.
#[derive(Default)]
pub struct Collected(HashMap<Hash, (u8, Vec<u8>)>);

impl Collected {
    pub fn insert(&mut self, h: Hash, enc: u8, b: Vec<u8>) {
        self.0.insert(h, (enc, b));
    }
    pub fn sorted(&self) -> Vec<(Hash, &(u8, Vec<u8>))> {
        let mut v: Vec<(Hash, &(u8, Vec<u8>))> = self.0.iter().map(|(h, x)| (*h, x)).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v.into_iter().map(|(h, x)| (h, x)).collect()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl Blobs for Collected {
    fn has(&self, h: &Hash) -> bool {
        self.0.contains_key(h)
    }
    fn put(&mut self, h: Hash, enc: u8, bytes: &[u8]) -> Result<()> {
        self.0.entry(h).or_insert_with(|| (enc, bytes.to_vec()));
        Ok(())
    }
    fn get(&self, h: &Hash) -> Option<(u8, Vec<u8>)> {
        self.0.get(h).cloned()
    }
}

pub fn hex(h: &Hash) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn parse_hex(s: &str) -> Option<Hash> {
    if s.len() != 32 {
        return None;
    }
    let mut h = [0u8; 16];
    for (i, b) in h.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(h)
}

pub fn enc_ext(enc: u8) -> &'static str {
    if enc == ENC_PNG { "png" } else { "bin" }
}

pub fn ext_enc(ext: &str) -> u8 {
    if ext == "png" { ENC_PNG } else { ENC_RAW }
}

/// The hash covers what the bytes are, not only the bytes, so a tile and a sound
/// with the same bytes, or two tile shapes, never share a name.
pub fn hash_of(what: &str, w: u32, h: u32, bytes: &[u8]) -> Hash {
    let mut d = Sha256::new();
    d.update(what.as_bytes());
    d.update([0]);
    d.update(w.to_le_bytes());
    d.update(h.to_le_bytes());
    d.update(bytes);
    let full = d.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&full[..16]);
    out
}

// A blob waiting to be stored: its bytes are only made when the store lacks it.
struct Pending {
    hash: Hash,
    enc: u8,
    bytes: Arc<Vec<u8>>,
}

static TILE_CACHE: Mutex<(usize, Option<HashMap<Hash, Arc<Vec<u8>>>>)> = Mutex::new((0, None));
// A picture entry seen before (by the hash of its PNG bytes): its tile table, so
// an unchanged layer is neither decoded nor cut again.
// With it, the tiles that were missing when the picture was read: saving it
// unchanged keeps their names instead of storing the checkerboard.
static PICTURE_CACHE: Mutex<Option<HashMap<[u8; 32], (Value, Vec<Hash>)>>> = Mutex::new(None);

fn cached_tile(h: &Hash) -> Option<Arc<Vec<u8>>> {
    TILE_CACHE.lock().ok()?.1.as_ref()?.get(h).cloned()
}

fn keep_tile(h: Hash, b: Arc<Vec<u8>>) {
    let Ok(mut c) = TILE_CACHE.lock() else { return };
    if c.0 + b.len() > TILE_CACHE_MAX {
        c.1 = None;
        c.0 = 0;
    }
    c.0 += b.len();
    c.1.get_or_insert_with(HashMap::new).insert(h, b);
}

/// The document for a tab's entries. Blobs the destination lacks are put there.
pub fn to_doc(kind: &str, project: Option<&str>, entries: &[(String, Vec<u8>)], blobs: &mut dyn Blobs) -> Result<Value> {
    let done: Vec<(String, Result<(Value, Vec<Pending>)>)> =
        entries.par_iter().map(|(name, b)| (name.clone(), entry(b, &*blobs))).collect();
    let mut map = Map::new();
    for (name, r) in done {
        let (v, pending) = r?;
        for p in pending {
            if !blobs.has(&p.hash) {
                blobs.put(p.hash, p.enc, &p.bytes)?;
            }
        }
        map.insert(name, v);
    }
    let mut doc = json!({"kiln": kind, "format": super::pack::FORMAT, "version": crate::update::VERSION});
    if let Some(p) = project {
        doc["project"] = json!(p);
    }
    doc["entries"] = Value::Object(map);
    Ok(doc)
}

fn entry(b: &[u8], blobs: &dyn Blobs) -> Result<(Value, Vec<Pending>)> {
    if b.len() <= INLINE_MAX {
        if let Ok(v) = serde_json::from_slice::<Value>(b)
            && (v.is_object() || v.is_array())
        {
            return Ok((json!({ "json": v }), vec![]));
        }
        if let Some(t) = plain_text(b) {
            return Ok((json!({ "text": t }), vec![]));
        }
    }
    if plain_png(b) {
        if let Some(r) = picture(b, blobs) {
            return Ok(r);
        }
    }
    Ok(chunks(b))
}

fn plain_text(b: &[u8]) -> Option<&str> {
    let s = std::str::from_utf8(b).ok()?;
    s.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\t' | '\r')).then_some(s)
}

// Only 8-bit RGBA PNGs with no extra chunks are cut into tiles: anything else
// (print size, colour space, 16-bit) is kept as the exact bytes.
fn plain_png(b: &[u8]) -> bool {
    if b.len() < 33 || b[..8] != PNG_SIG || &b[12..16] != b"IHDR" || b[24] != 8 || b[25] != 6 {
        return false;
    }
    let mut at = 8;
    while at + 8 <= b.len() {
        let len = u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
        let ty = &b[at + 4..at + 8];
        if !matches!(ty, b"IHDR" | b"IDAT" | b"IEND") {
            return false;
        }
        if ty == b"IEND" {
            return true;
        }
        at += 12 + len;
    }
    false
}

fn picture(png: &[u8], blobs: &dyn Blobs) -> Option<(Value, Vec<Pending>)> {
    let key: [u8; 32] = Sha256::digest(png).into();
    let known = PICTURE_CACHE.lock().ok().and_then(|c| c.as_ref().and_then(|m| m.get(&key).cloned()));
    if let Some((v, lost)) = known {
        let mut pending = vec![];
        let mut complete = true;
        for h in tile_hashes(&v) {
            if blobs.has(&h) {
                continue;
            }
            match cached_tile(&h) {
                Some(bytes) => pending.push(Pending { hash: h, enc: ENC_PNG, bytes }),
                None if lost.contains(&h) => {}
                None => complete = false,
            }
        }
        if complete {
            return Some((v, pending));
        }
    }
    let (w, h, rgba) = crate::imgfmt::decode_rgba(png)?;
    let cols = w.div_ceil(TILE);
    let rows = h.div_ceil(TILE);
    let cells: Vec<(u32, u32)> = (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y))).collect();
    // Outer None: blank paper. Inner None: a tile that could not be encoded, which
    // makes the whole picture fall back to its exact bytes rather than lose it.
    type Cell = Option<Option<(u32, u32, Hash, Option<Arc<Vec<u8>>>)>>;
    let made: Vec<Cell> = cells
        .par_iter()
        .map(|&(cx, cy)| {
            let (tw, th) = ((w - cx * TILE).min(TILE), (h - cy * TILE).min(TILE));
            let mut raw = Vec::with_capacity((tw * th * 4) as usize);
            for y in 0..th {
                let at = (((cy * TILE + y) * w + cx * TILE) * 4) as usize;
                raw.extend_from_slice(&rgba[at..at + (tw * 4) as usize]);
            }
            // Empty paper is not stored: a missing tile reads back as zeros.
            if raw.iter().all(|&b| b == 0) {
                return None;
            }
            let encoded = |raw: &[u8]| crate::imgfmt::png(tw, th, raw, image::ExtendedColorType::Rgba8).ok().map(Arc::new);
            let hash = hash_of("tile/rgba8", tw, th, &raw);
            let bytes = if blobs.has(&hash) {
                None
            } else {
                let Some(b) = cached_tile(&hash).or_else(|| encoded(&raw)) else { return Some(None) };
                keep_tile(hash, b.clone());
                Some(b)
            };
            Some(Some((cx, cy, hash, bytes)))
        })
        .collect();
    let mut tiles = vec![];
    let mut pending = vec![];
    for cell in made.into_iter().flatten() {
        let (cx, cy, hash, bytes) = cell?;
        tiles.push(json!([cx * TILE, cy * TILE, hex(&hash)]));
        if let Some(bytes) = bytes {
            pending.push(Pending { hash, enc: ENC_PNG, bytes });
        }
    }
    let v = json!({"picture": {"w": w, "h": h, "tile": TILE, "tiles": tiles}});
    remember_picture(key, v.clone(), vec![]);
    Some((v, pending))
}

fn remember_picture(key: [u8; 32], v: Value, lost: Vec<Hash>) {
    if let Ok(mut c) = PICTURE_CACHE.lock() {
        let m = c.get_or_insert_with(HashMap::new);
        // Old layers' tables are small; a bound keeps a long session from piling them up.
        if m.len() > 4096 {
            m.clear();
        }
        m.insert(key, (v, lost));
    }
}

fn chunks(b: &[u8]) -> (Value, Vec<Pending>) {
    let mut names = vec![];
    let mut pending = vec![];
    for part in b.chunks(CHUNK) {
        let hash = hash_of("raw", part.len() as u32, 0, part);
        names.push(json!(hex(&hash)));
        pending.push(Pending { hash, enc: ENC_RAW, bytes: Arc::new(part.to_vec()) });
    }
    (json!({"blob": names, "size": b.len()}), pending)
}

fn tile_hashes(v: &Value) -> Vec<Hash> {
    v["picture"]["tiles"].as_array().map(|t| t.iter().filter_map(|x| x[2].as_str().and_then(parse_hex)).collect()).unwrap_or_default()
}

/// Every blob a document refers to.
pub fn hashes(doc: &Value) -> Vec<Hash> {
    let mut out = vec![];
    if let Some(m) = doc["entries"].as_object() {
        for v in m.values() {
            out.extend(tile_hashes(v));
            if let Some(b) = v["blob"].as_array() {
                out.extend(b.iter().filter_map(|x| x.as_str().and_then(parse_hex)));
            }
        }
    }
    out
}

/// The entries back, as the tabs wrote them (pictures as PNG). Missing data is
/// reported as damage; a missing tile reads as a checkerboard.
pub fn from_doc(doc: &Value, blobs: &dyn Blobs) -> HashMap<String, Vec<u8>> {
    let Some(m) = doc["entries"].as_object() else { return HashMap::new() };
    let list: Vec<(&String, &Value)> = m.iter().collect();
    list.par_iter().filter_map(|(name, v)| back(name, v, blobs).map(|b| ((*name).clone(), b))).collect()
}

fn back(name: &str, v: &Value, blobs: &dyn Blobs) -> Option<Vec<u8>> {
    if let Some(j) = v.get("json") {
        return serde_json::to_vec(j).ok();
    }
    if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
        return Some(t.as_bytes().to_vec());
    }
    if let Some(p) = v.get("picture") {
        return assemble(name, p, blobs);
    }
    if let Some(list) = v.get("blob").and_then(|b| b.as_array()) {
        let mut out = Vec::with_capacity(v["size"].as_u64().unwrap_or(0) as usize);
        for h in list.iter().filter_map(|x| x.as_str().and_then(parse_hex)) {
            match blobs.get(&h) {
                Some((_, b)) => out.extend_from_slice(&b),
                None => {
                    super::note_damage(format!("{name} (data {} is missing)", hex(&h)));
                    return None;
                }
            }
        }
        return Some(out);
    }
    None
}

fn assemble(name: &str, p: &Value, blobs: &dyn Blobs) -> Option<Vec<u8>> {
    let (w, h) = (p["w"].as_u64()? as u32, p["h"].as_u64()? as u32);
    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut lost = vec![];
    let tiles: BTreeMap<(u32, u32), Hash> = p["tiles"]
        .as_array()?
        .iter()
        .filter_map(|t| Some(((t[0].as_u64()? as u32, t[1].as_u64()? as u32), parse_hex(t[2].as_str()?)?)))
        .collect();
    for ((x0, y0), hash) in tiles {
        if x0 >= w || y0 >= h {
            continue;
        }
        let (tw, th) = ((w - x0).min(TILE), (h - y0).min(TILE));
        let px = blobs.get(&hash).and_then(|(_, b)| {
            let d = crate::imgfmt::decode_rgba(&b).filter(|d| d.0 == tw && d.1 == th)?;
            keep_tile(hash, Arc::new(b));
            Some(d)
        });
        for y in 0..th {
            let at = (((y0 + y) * w + x0) * 4) as usize;
            let row = &mut rgba[at..at + (tw * 4) as usize];
            match &px {
                Some((_, _, src)) => row.copy_from_slice(&src[(y * tw * 4) as usize..((y + 1) * tw * 4) as usize]),
                None => {
                    for (i, c) in row.chunks_mut(4).enumerate() {
                        let dark = ((i as u32 / 8) + (y / 8)) % 2 == 0;
                        c.copy_from_slice(if dark { &[96, 96, 96, 255] } else { &[160, 160, 160, 255] });
                    }
                }
            }
        }
        if px.is_none() {
            lost.push(hash);
        }
    }
    if !lost.is_empty() {
        super::note_damage(crate::util::text::pl(format!(
            "{name} ({} picture tile(s) are missing and show as a checkerboard)",
            lost.len()
        )));
    }
    let png = crate::imgfmt::png(w, h, &rgba, image::ExtendedColorType::Rgba8).ok()?;
    // Saving this picture unchanged then needs no decoding, and keeps missing tiles' names.
    remember_picture(Sha256::digest(&png).into(), json!({ "picture": p }), lost);
    Some(png)
}

#[cfg(test)]
#[path = "../../tests/unit/project/doc/tests.rs"]
mod tests;
