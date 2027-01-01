//! The pictures that a brush lays with, ready to read at any size.

use crate::brush::{Brush, GRAIN, SECOND_TIP, TIP};
use crate::settings::{ROUND_TIP, key};
use crate::tips::{Mask, Mips};

/// A brush's pictures, each with its smaller copies so stamps of any size read them without aliasing.
pub struct Pics {
    pub tip: Mips,
    pub grain: Mips,
    pub dual: Mips,
    /// The tip's own colours and alpha, for a Colour image, Lightness map or Gradient map tip with a picture.
    pub tint: Option<Tint>,
    /// An animated tip's frames (frame 0 first), at least two; empty for a still tip. A stamp reads `Dab::frame` of them.
    pub anim: Vec<Mips>,
}

impl Pics {
    /// Pictures that are there already.
    pub fn new(tip: Mask, grain: Mask, dual: Mask) -> Pics {
        Pics { tip: Mips::new(tip), grain: Mips::new(grain), dual: Mips::new(dual), tint: None, anim: Vec::new() }
    }
    /// The pictures of the brush, read and shrunk to each size they are drawn at.
    pub fn of(b: &Brush) -> Pics {
        let mut p = Pics { tint: Tint::of(b), ..Pics::new(b.tip_picture(), b.mask(GRAIN), b.mask(SECOND_TIP)) };
        if b.values.pick(key::TIP_KIND) != ROUND_TIP {
            let frames = b.pictures[TIP].frames();
            if frames.len() > 1 {
                p.anim = frames.into_iter().map(Mips::new).collect();
            }
        }
        p
    }
}

/// A coloured tip picture, one plane per channel so each reads through its own mip chain.
pub struct Tint {
    pub r: Mips,
    pub g: Mips,
    pub b: Mips,
    pub a: Mips,
}

impl Tint {
    /// The colours of the brush's texture. None when it has none or they are not used.
    fn of(b: &Brush) -> Option<Tint> {
        let pic = &b.pictures[TIP];
        if b.values.pick(key::TIP_MODE) == 0 || pic.png.is_empty() || b.values.pick(key::TIP_KIND) == ROUND_TIP {
            return None;
        }
        let (w, h, px) = kiln_pictures::open::decode_rgba(&pic.png)?;
        let plane = |k: usize| Mips::new(Mask { w: w as usize, h: h as usize, a: px.as_chunks::<4>().0.iter().map(|c| c[k]).collect() });
        Some(Tint { r: plane(0), g: plane(1), b: plane(2), a: plane(3) })
    }
}

/// The brush's tip, grain and second tip, made once and kept for the next strokes: the built-in grains are
/// generated, which is too slow to do at every pen-down.
pub fn pictures(b: &Brush) -> std::sync::Arc<Pics> {
    use std::sync::{Arc, Mutex};
    const KEPT: usize = 8;
    static CACHE: Mutex<Vec<(String, Arc<Pics>)>> = Mutex::new(vec![]);
    let key = format!(
        "{:?}|{}|{}|{}|{:?}",
        b.pictures.iter().map(|p| (&p.built_in, digest(&p.png), p.later.iter().map(|f| digest(f)).collect::<Vec<_>>())).collect::<Vec<_>>(),
        b.values.pick(key::TIP_KIND),
        b.values.num(key::HARDNESS),
        b.values.pick(key::TIP_MODE),
        (b.values.num(key::TIP_SPIKES), b.values.on(key::TIP_BELL))
    );
    let Ok(mut cache) = CACHE.lock() else { return Arc::new(Pics::of(b)) };
    if let Some(p) = cache.iter().find(|(k, _)| *k == key) {
        return p.1.clone();
    }
    let made = Arc::new(Pics::of(b));
    cache.insert(0, (key, made.clone()));
    cache.truncate(KEPT);
    made
}

/// A number that stands for these bytes.
fn digest(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}
