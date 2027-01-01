//! Cuts the entries of a document into pieces, and puts them together again. Small data stays in the text of the document.
//! A picture becomes squares, and other big data becomes chunks. Each piece is named after what is in it, so the same one is
//! stored once, and a changed picture stores only the squares that changed.

use std::collections::{BTreeMap, HashMap};
use std::io::{Error, ErrorKind, Result};
use std::sync::{Arc, Mutex, PoisonError};

use image::ExtendedColorType;
use kiln_pictures::{open::decode_rgba, save::png};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::entries::Entries;

/// The name of a piece: the start of the SHA-256 of what is in it.
pub type Name = [u8; 16];

/// How a piece is stored: as a PNG, or as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Png = 1,
    Raw = 2,
}

/// Where pieces are kept.
pub trait Pieces: Sync {
    fn has(&self, name: &Name) -> bool;
    fn get(&self, name: &Name) -> Option<Vec<u8>>;
    fn put(&mut self, name: Name, kind: Kind, bytes: &[u8]) -> Result<()>;
}

/// An entry that could not be put together, and the pieces that are not there.
pub struct Lost {
    pub entry: String,
    pub pieces: Vec<Name>,
}

/// The width and height of a square, in pixels.
const SQUARE: u32 = 256;
/// The most bytes in a chunk, so that every piece fits well into a file of `project-data/`.
const CHUNK: usize = 8 << 20;
/// Data with more bytes than this is not written into the text.
const MOST_IN_TEXT: usize = 4 << 20;
/// How deep the lists and objects of data in the text can go. `serde_json` reads no more than 127, and the document adds some.
const DEEPEST: usize = 100;
/// The most bytes of encoded squares that stay in memory.
const MOST_CACHED: usize = 256 << 20;
/// The most pictures whose list of squares stays in memory.
const MOST_PICTURES: usize = 4096;
/// The two greys of a missing square. Even numbers: see `missing_square`.
const GREYS: [u8; 2] = [96, 160];

/// What was encoded before, so that saving a picture that did not change takes no time.
#[derive(Default)]
struct Cache {
    squares: HashMap<Name, Arc<Vec<u8>>>,
    /// The bytes that `squares` holds.
    size: usize,
    /// The text form of whole pictures, by the SHA-256 of their PNG.
    pictures: HashMap<[u8; 32], Value>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// Uses the cache. It holds nothing that cannot be made again, so a crash while it was used does not matter.
fn cached<T>(job: impl FnOnce(&mut Cache) -> T) -> T {
    job(CACHE.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default())
}

/// Keeps an encoded square for the next save.
fn remember_square(name: Name, bytes: &Arc<Vec<u8>>) {
    cached(|cache| {
        if cache.size + bytes.len() > MOST_CACHED {
            cache.squares.clear();
            cache.size = 0;
        }
        if cache.squares.insert(name, bytes.clone()).is_none() {
            cache.size += bytes.len();
        }
    });
}

/// Keeps the text form of a picture for the next save.
fn remember_picture(png: &[u8], text: &Value) {
    cached(|cache| {
        if cache.pictures.len() >= MOST_PICTURES {
            cache.pictures.clear();
        }
        cache.pictures.insert(Sha256::digest(png).into(), text.clone());
    });
}

/// Names a piece. `what` and the size are part of the name, so that a sound never gets the name of a square.
pub fn name_of(what: &str, w: u32, h: u32, bytes: &[u8]) -> Name {
    let hash = Sha256::new().chain_update(what).chain_update([0]).chain_update(w.to_le_bytes()).chain_update(h.to_le_bytes());
    let hash: [u8; 32] = hash.chain_update(bytes).finalize().into();
    std::array::from_fn(|n| hash[n])
}

/// Reads the name of a piece as a document writes it.
fn read_name(text: &Value) -> Option<Name> {
    let mut name = Name::default();
    hex::decode_to_slice(text.as_str()?, &mut name).ok()?;
    Some(name)
}

/// The names of all pieces that the text of a document uses. It looks for anything that can be a name instead of reading the
/// JSON, so it also finds them in a file with the marks of a clash in git. It can find too many, never too few.
pub fn names_in(text: &[u8]) -> impl Iterator<Item = Name> {
    let mut before: &[u8] = b"";
    text.split(|byte| *byte == b'"').filter_map(move |part| {
        // Pieces are only in lists. What a key is followed by, as in `"id": "..."`, looks the same and is something else: each
        // of those would be searched in all that git ever had.
        let is_field = std::mem::replace(&mut before, part).trim_ascii() == b":";
        let mut name = Name::default();
        (!is_field && part.len() == 32 && hex::decode_to_slice(part, &mut name).is_ok()).then_some(name)
    })
}

/// A piece that has no place yet.
struct New {
    name: Name,
    kind: Kind,
    bytes: Arc<Vec<u8>>,
}

/// Turns entries into what the text of a document holds. Pieces that are not in `pieces` yet are put there.
pub fn take_apart(entries: &Entries, pieces: &mut dyn Pieces) -> Result<Value> {
    let done: Vec<_> = entries.0.par_iter().map(|(name, bytes)| (name, take_entry_apart(bytes, &*pieces))).collect();
    let mut texts = Map::new();
    for (name, (text, new)) in done {
        for piece in new {
            pieces.put(piece.name, piece.kind, &piece.bytes)?;
        }
        texts.insert(name.clone(), text);
    }
    Ok(Value::Object(texts))
}

/// The text form of one entry, and its pieces that are not stored yet.
fn take_entry_apart(bytes: &[u8], pieces: &dyn Pieces) -> (Value, Vec<New>) {
    if bytes.len() <= MOST_IN_TEXT {
        if let Ok(data @ (Value::Object(_) | Value::Array(_))) = serde_json::from_slice(bytes)
            && is_flat_enough(&data, DEEPEST)
        {
            return (json!({ "json": data }), vec![]);
        }
        let is_plain = |text: &&str| !text.contains(|c: char| c.is_control() && !matches!(c, '\n' | '\t' | '\r'));
        if let Some(text) = std::str::from_utf8(bytes).ok().filter(is_plain) {
            return (json!({ "text": text }), vec![]);
        }
    }
    let picture = is_only_pixels(bytes).then(|| cut_picture(bytes, pieces)).flatten();
    picture.unwrap_or_else(|| cut_bytes(bytes))
}

/// Whether at most `depth` lists and objects are inside each other.
fn is_flat_enough(data: &Value, depth: usize) -> bool {
    match data {
        Value::Object(map) => depth > 0 && map.values().all(|value| is_flat_enough(value, depth - 1)),
        Value::Array(list) => depth > 0 && list.iter().all(|value| is_flat_enough(value, depth - 1)),
        _ => true,
    }
}

/// Whether a file is a PNG with 8-bit red, green, blue and opacity, and nothing else. Others, with a colour profile or a
/// print size, are kept byte for byte.
fn is_only_pixels(bytes: &[u8]) -> bool {
    let Some(mut rest) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") else { return false };
    if rest.get(4..8) != Some(b"IHDR") || rest.get(16..18) != Some(&[8, 6]) {
        return false;
    }
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        match after.get(..4) {
            Some(b"IEND") => return true,
            Some(b"IHDR" | b"IDAT") => {}
            _ => return false,
        }
        // The kind of the part and its checksum are 4 bytes each.
        let Some(next) = after.get(u32::from_be_bytes(*length) as usize + 8..) else { return false };
        rest = next;
    }
    false
}

/// Cuts a picture into squares. None when it cannot be read.
fn cut_picture(bytes: &[u8], pieces: &dyn Pieces) -> Option<(Value, Vec<New>)> {
    let key: [u8; 32] = Sha256::digest(bytes).into();
    if let Some(text) = cached(|cache| cache.pictures.get(&key).cloned()) {
        let wanted: Vec<_> = squares(&text["picture"]).flatten().map(|(_, _, name)| name).filter(|name| !pieces.has(name)).collect();
        let new = cached(|cache| {
            wanted.into_iter().map(|name| Some(New { name, kind: Kind::Png, bytes: cache.squares.get(&name)?.clone() })).collect()
        });
        if let Some(new) = new {
            return Some((text, new));
        }
    }
    let (w, h, rgba) = decode_rgba(bytes)?;
    let corners: Vec<_> = (0..h).step_by(SQUARE as usize).flat_map(|y| (0..w).step_by(SQUARE as usize).map(move |x| (x, y))).collect();
    let cut = |(x, y): (u32, u32)| -> Option<Option<(Value, Option<New>)>> {
        let (square_w, square_h) = (SQUARE.min(w - x), SQUARE.min(h - y));
        let mut pixels = Vec::with_capacity((square_w * square_h * 4) as usize);
        for row in 0..square_h {
            let start = pixel(w, x, y + row);
            pixels.extend_from_slice(&rgba[start..start + square_w as usize * 4]);
        }
        // Empty paper is not stored.
        if pixels.iter().all(|byte| *byte == 0) {
            return Some(None);
        }
        let missing = name_of_missing(square_w, &pixels);
        let name = missing.unwrap_or_else(|| name_of("tile/rgba8", square_w, square_h, &pixels));
        let text = json!([x, y, hex::encode(name)]);
        let known = cached(|cache| cache.squares.get(&name).cloned());
        if pieces.has(&name) || (missing.is_some() && known.is_none()) {
            return Some(Some((text, None)));
        }
        let bytes = known.or_else(|| Some(Arc::new(png(square_w, square_h, &pixels, ExtendedColorType::Rgba8).ok()?)))?;
        remember_square(name, &bytes);
        Some(Some((text, Some(New { name, kind: Kind::Png, bytes }))))
    };
    let cut: Option<Vec<_>> = corners.into_par_iter().map(cut).collect();
    let (list, new): (Vec<_>, Vec<_>) = cut?.into_iter().flatten().unzip();
    let text = json!({ "picture": { "w": w, "h": h, "tile": SQUARE, "tiles": list } });
    remember_picture(bytes, &text);
    Some((text, new.into_iter().flatten().collect()))
}

/// Cuts any bytes into chunks.
fn cut_bytes(bytes: &[u8]) -> (Value, Vec<New>) {
    let new = |chunk: &[u8]| New { name: name_of("raw", chunk.len() as u32, 0, chunk), kind: Kind::Raw, bytes: Arc::new(chunk.to_vec()) };
    let new: Vec<_> = bytes.chunks(CHUNK).map(new).collect();
    let names: Vec<_> = new.iter().map(|piece| hex::encode(piece.name)).collect();
    (json!({ "blob": names, "size": bytes.len() }), new)
}

/// Puts the entries of a document together again. A square that is missing shows as a checkerboard. An entry with another
/// piece missing is left out.
pub fn put_together(texts: &Map<String, Value>, pieces: &dyn Pieces) -> (Entries, Vec<Lost>) {
    let texts: Vec<_> = texts.iter().collect();
    let done: Vec<_> = texts.into_par_iter().map(|(name, text)| (name, put_entry_together(text, pieces))).collect();
    let mut entries = Entries::default();
    let mut lost = vec![];
    for (entry, (bytes, missing)) in done {
        if bytes.is_none() || !missing.is_empty() {
            lost.push(Lost { entry: entry.clone(), pieces: missing });
        }
        if let Some(bytes) = bytes {
            entries.add(entry, bytes);
        }
    }
    (entries, lost)
}

/// The bytes of one entry, if it can be read, and the names of its pieces that are missing.
fn put_entry_together(text: &Value, pieces: &dyn Pieces) -> (Option<Vec<u8>>, Vec<Name>) {
    let mut missing = vec![];
    let bytes = if let Some(data) = text.get("json") {
        serde_json::to_vec(data).ok()
    } else if let Some(plain) = text["text"].as_str() {
        Some(plain.into())
    } else if let Some(picture) = text.get("picture") {
        put_picture_together(picture, pieces, &mut missing)
    } else {
        put_bytes_together(text, pieces, &mut missing)
    };
    (bytes, missing)
}

/// Joins the chunks of an entry. None when one is missing.
fn put_bytes_together(text: &Value, pieces: &dyn Pieces, missing: &mut Vec<Name>) -> Option<Vec<u8>> {
    let mut bytes = vec![];
    for name in text["blob"].as_array()? {
        let name = read_name(name)?;
        match pieces.get(&name) {
            Some(chunk) => bytes.extend(chunk),
            None => missing.push(name),
        }
    }
    (missing.is_empty() && text["size"] == bytes.len()).then_some(bytes)
}

/// Joins the squares of a picture, as a PNG.
fn put_picture_together(picture: &Value, pieces: &dyn Pieces, missing: &mut Vec<Name>) -> Option<Vec<u8>> {
    let side = |key: &str| picture[key].as_u64().and_then(|side| u32::try_from(side).ok());
    let (w, h) = (side("w")?, side("h")?);
    let size = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let mut rgba = Vec::new();
    // The size can be anything in a damaged file, and must not end Kiln.
    rgba.try_reserve_exact(size).ok()?;
    rgba.resize(size, 0);
    // A merge can leave two squares in one place. The last one counts.
    let places: BTreeMap<_, _> =
        squares(picture).flatten().filter(|(x, y, _)| *x < w && *y < h).map(|(x, y, name)| ((y, x), name)).collect();
    for ((y, x), name) in places {
        let (square_w, square_h) = (SQUARE.min(w - x), SQUARE.min(h - y));
        let square = pieces.get(&name).and_then(|bytes| {
            let (w, h, pixels) = decode_rgba(&bytes)?;
            // Never remember other pixels under this name: they would get into the next drawing that is saved.
            let is_right = (w, h) == (square_w, square_h) && name_of("tile/rgba8", w, h, &pixels) == name;
            is_right.then(|| remember_square(name, &Arc::new(bytes))).map(|()| pixels)
        });
        let pixels = square.unwrap_or_else(|| {
            missing.push(name);
            missing_square(square_w, square_h, &name)
        });
        for (row, line) in pixels.chunks_exact(square_w as usize * 4).enumerate() {
            let start = pixel(w, x, y + row as u32);
            rgba[start..start + line.len()].copy_from_slice(line);
        }
    }
    // Nobody can tell which squares these were, or where.
    missing.extend(squares(picture).filter(Option::is_none).map(|_| Name::default()));
    let bytes = png(w, h, &rgba, ExtendedColorType::Rgba8).ok()?;
    if missing.is_empty() {
        remember_picture(&bytes, &json!({ "picture": picture }));
    }
    Some(bytes)
}

/// Where a pixel begins in the bytes of a picture that is `w` wide.
fn pixel(w: u32, x: u32, y: u32) -> usize {
    (y as usize * w as usize + x as usize) * 4
}

/// The squares in the text form of a picture: left, top and name. None for one that cannot be read.
fn squares(picture: &Value) -> impl Iterator<Item = Option<(u32, u32, Name)>> {
    let list = picture["tiles"].as_array().map(Vec::as_slice).unwrap_or_default();
    let side = |value: &Value| value.as_u64().and_then(|side| u32::try_from(side).ok());
    list.iter().map(move |square| Some((side(&square[0])?, side(&square[1])?, read_name(&square[2])?)))
}

/// Draws a checkerboard for a square that is missing. The name of the square is in it: the lowest bit of each red, green and
/// blue is one bit of the name, over and over. Nobody sees that, and saving finds the name again, also when the layer was
/// moved or copied, or saved in another file since. So the real square comes back when it is found one day.
fn missing_square(w: u32, h: u32, name: &Name) -> Vec<u8> {
    let bits = (0..w * h * 3).map(|n| name[n as usize / 8 % 16] >> (n % 8) & 1).collect::<Vec<_>>();
    let pixels = bits.chunks_exact(3).enumerate().flat_map(|(n, bits)| {
        let (x, y) = (n as u32 % w, n as u32 / w);
        let grey = GREYS[((x / 8 + y / 8) % 2) as usize];
        [grey + bits[0], grey + bits[1], grey + bits[2], 255]
    });
    pixels.collect()
}

/// The name of the missing square that these pixels stand for. None for any other picture, also when only one pixel differs.
/// A square of fewer than 43 pixels, at the edge of a picture, has no room for a name.
fn name_of_missing(w: u32, pixels: &[u8]) -> Option<Name> {
    let colours: Vec<_> = pixels.chunks_exact(4).take(43).flat_map(|pixel| &pixel[..3]).collect();
    if colours.len() < 128 || colours.iter().any(|colour| !GREYS.contains(&(**colour & !1))) {
        return None;
    }
    let name = std::array::from_fn(|n| (0..8).map(|bit| (colours[n * 8 + bit] & 1) << bit).sum());
    let h = pixels.len() as u32 / 4 / w;
    // Without a name it is a real picture of a checkerboard.
    (name != Name::default() && missing_square(w, h, &name) == pixels).then_some(name)
}

/// Pieces that are kept in memory: those of a document that is one file.
#[derive(Default)]
pub struct Loose(pub BTreeMap<Name, (Kind, Vec<u8>)>);

impl Pieces for Loose {
    fn has(&self, name: &Name) -> bool {
        self.0.contains_key(name)
    }

    fn get(&self, name: &Name) -> Option<Vec<u8>> {
        self.0.get(name).map(|(_, bytes)| bytes.clone())
    }

    fn put(&mut self, name: Name, kind: Kind, bytes: &[u8]) -> Result<()> {
        self.0.entry(name).or_insert_with(|| (kind, bytes.to_vec()));
        Ok(())
    }
}

/// The error for a file that cannot be read.
pub fn damaged(why: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}
