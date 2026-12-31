//! Brush files as Kiln brushes: Kiln's own, Krita's presets, and the brushes of Procreate (`procreate`) and Photoshop
//! (`abr`). The pictures and the settings Kiln has an equal for come over; each program's engine draws in its own way,
//! so a stroke comes out close, not the same.

mod abr;
mod bplist;
mod procreate;

use crate::gfx::brush::kpp;
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::{Dyn, Key, PRESS, RAND, key};
use crate::gfx::brush::tipfiles;
use crate::gfx::brush::tips::{Mask, Pic, TIP_MAX};
use rayon::prelude::*;

/// The file endings `read` knows, for the file picker.
pub const ENDINGS: &[&str] = &["kbrush", "brush", "brushset", "abr", "kpp", "bundle"];

/// What a brush file held.
#[derive(Default)]
pub struct Import {
    pub brushes: Vec<Brush>,
    /// Brushes the file has that could not be read.
    pub unread: usize,
}
impl Import {
    /// `None` is a brush that could not be read.
    fn of(found: Vec<Option<Brush>>) -> Import {
        let all = found.len();
        let brushes: Vec<Brush> = found.into_iter().flatten().collect();
        Import { unread: all - brushes.len(), brushes }
    }
}

/// The brushes in a file of any kind Kiln reads, told by its bytes. Nothing at all if it is no brush file.
pub fn read(file: &[u8]) -> Import {
    if let Some(b) = Brush::from_zip(file) {
        return Import { brushes: vec![b], unread: 0 };
    }
    let mut found = procreate::read(file).or_else(|| abr::read(file)).unwrap_or_else(|| Import { brushes: kpp::import(file), unread: 0 });
    found.brushes.par_iter_mut().for_each(name_by_content);
    found
}

/// The same brush read twice gets the same id, so the library never keeps two of it.
fn name_by_content(b: &mut Brush) {
    b.uuid.clear();
    let mut all = serde_json::to_vec(b).unwrap_or_default();
    // Its JSON leaves the pictures out.
    b.pics.iter().flat_map(|p| std::iter::once(&p.png).chain(&p.frames)).for_each(|p| all.extend(p));
    b.uuid = format!("imported-{}", crate::util::text::sha256_hex(&all));
}

/// The most brushes read from one file.
const MOST: usize = 2000;

/// Whether a picture of this size is read. Real tips and grains are at most about 5000 px a side; a small packed file
/// can say anything.
fn fits(w: usize, h: usize) -> bool {
    const SIDE_MAX: usize = 10_000;
    const PIXELS_MAX: usize = 25_000_000;
    (1..=SIDE_MAX).contains(&w) && (1..=SIDE_MAX).contains(&h) && w * h <= PIXELS_MAX
}

/// An imported brush before its settings. A dynamic Kiln turns on by itself (size by pressure) is off: the file says.
fn blank(name: &str, fallback: &str) -> Brush {
    let name = name.trim();
    let mut b = Brush { name: if name.is_empty() { fallback } else { name }.to_string(), ..Brush::default() };
    b.group = "Imported".into();
    b.note = "From an imported brush file".into();
    set_dyn(&mut b, key::SIZE_DYN, Dyn::default());
    b
}

fn set_dyn(b: &mut Brush, id: Key, d: Dyn) {
    b.vals.d.insert(id.0.to_string(), d);
}

/// Sets a number, held to what the setting allows; a number that is none (NaN) is left out.
fn set(b: &mut Brush, id: Key, v: f64) {
    use crate::gfx::brush::settings::{K, find};
    if let (true, Some(K::N(lo, hi, ..))) = (v.is_finite(), find(id).map(|s| s.k)) {
        b.vals.set(id, (v as f32).clamp(lo, hi));
    }
}
fn switch(b: &mut Brush, id: Key, on: bool) {
    b.vals.set(id, f32::from(u8::from(on)));
}

/// A computed round tip.
fn round_tip(b: &mut Brush, hardness: f64) {
    b.vals.set(key::TIP_KIND, 1.0);
    set(b, key::HARDNESS, hardness);
}

/// The mask in the middle of a square: a tip is drawn into the square of the brush's size, so a long one would be
/// stretched. Shrunk first to the size tips are kept at, so a very long one does not make a huge square.
fn squared(m: &Mask) -> Mask {
    let m = m.shrunk(TIP_MAX);
    let n = m.w.max(m.h);
    if m.w == m.h {
        return m;
    }
    let (left, top) = ((n - m.w) / 2, (n - m.h) / 2);
    let mut a = vec![0u8; n * n];
    for (y, row) in m.a.chunks_exact(m.w).enumerate() {
        let at = (y + top) * n + left;
        a[at..at + m.w].copy_from_slice(row);
    }
    Mask { w: n, h: n, a }
}

fn picture_tip(b: &mut Brush, m: &Mask) {
    tipfiles::use_as_tip(b, &[squared(m)]);
}
fn second_tip(b: &mut Brush, m: &Mask) {
    b.pics[2] = Pic { png: squared(m).tip_png(), ..Pic::default() };
}

/// The longest side a grain is kept at. Bigger ones only make the brush file and every stroke heavier.
const GRAIN_MAX: usize = 1024;

/// `m` (light paints) as the brush's grain, at `scale` percent of its own size.
fn grain(b: &mut Brush, m: &Mask, scale: f64) {
    let small = m.shrunk(GRAIN_MAX);
    // An opaque picture paints where it is dark, so it is stored the other way round.
    b.pics[1] = Pic { png: small.png(true), ..Pic::default() };
    switch(b, key::GRAIN_ON, true);
    // A shrunk grain is drawn larger by as much, so it covers what it did.
    set(b, key::GRAIN_SCALE, scale * m.w as f64 / small.w.max(1) as f64);
}

/// How much pressure and chance change a setting: `press` from -1 (a hard press gives the least) to 1, `jitter` from 0
/// to 1.
fn pressed(press: f64, curve: f32, jitter: f64) -> Dyn {
    /// Below this a slider is as good as off (files hold values such as 0.00001).
    const NONE: f64 = 0.02;
    let mut d = Dyn { curve, jitter: jitter.clamp(0.0, 1.0) as f32, ..Dyn::default() };
    if press.abs() > NONE {
        d.src |= PRESS;
        d.min = (1.0 - press.abs().min(1.0)) as f32;
        d.reverse = press < 0.0;
    }
    if jitter > NONE {
        d.src |= RAND;
    }
    d
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/brushes/tests.rs"]
mod tests;
