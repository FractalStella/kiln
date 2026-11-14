//! FONT: make a typeface. Every character is a small coverage picture that you either draw here with the brushes or bring in from a
//! printed / digitally filled template page (`sheet`). Export traces the pictures into outlines (`trace`) and writes a TrueType file (`ttf`).
use super::{fd, notify, Level, Tab, TabCtx};
use crate::{gpu::Gpu, theme};
use eframe::{egui, egui_wgpu};
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[path = "font/chars.rs"] pub mod chars; #[path = "font/fallback.rs"] pub mod fallback; #[path = "font/sheet.rs"] pub mod sheet; #[path = "font/trace.rs"] pub mod trace; #[path = "font/ttf.rs"] pub mod ttf;

/// Side of a glyph picture in pixels.
pub const CELL: usize = 512;
/// Row of the baseline in a glyph picture.
const BASE: f32 = 360.0;
/// Font units per picture pixel: 1000 units (one em) are 400 pixels.
const UNIT: f32 = 2.5;
const THUMB: usize = 128;
const UNDO_MAX: usize = 60;

pub fn new(_g: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { Box::new(FontTab::default()) }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool { Pen, Nib, Brush, Eraser, Fill, Move }
const TOOLS: [(Tool, &str, &str, &str, &str); 6] = [
    (Tool::Pen, "pen", "Pen", "B", "Even round line"),
    (Tool::Nib, "nib", "Calligraphy nib", "C", "Flat angled nib: thick and thin strokes"),
    (Tool::Brush, "brush", "Brush", "N", "Thins out when you move fast"),
    (Tool::Eraser, "eraser", "Eraser", "E", "Rub ink out. The right mouse button erases with any tool"),
    (Tool::Fill, "bucket", "Fill", "G", "Fill a closed outline. Right-click removes a whole blob"),
    (Tool::Move, "move", "Move", "V", "Drag the whole character. Shift+arrows nudge it"),
];

/// Everything about the font except the glyph pictures.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Doc {
    name: String, author: String, sets: Vec<String>, custom: String,
    // heights in font units (1000 = one em), measured from the baseline
    asc: i16, cap: i16, xh: i16, desc: i16,
    /// room on each side of every character, width of a space, extra room between characters, extra room between lines
    bearing: i16, space: i16, tracking: i16, line_gap: i16,
    /// per character: extra room on the left and right
    adj: BTreeMap<char, [i16; 2]>,
    paper: u8, box_size: u8, smooth: u8, next_batch: u8,
    /// template exports made from this project, oldest first
    layouts: Vec<sheet::Layout>,
    /// characters nobody drew are borrowed from a fallback font on export; `fallback_all` takes everything that font has, not just the ticked sets;
    /// `fallback_font` is a font file, empty for the built-in faces
    fallback: bool, fallback_all: bool, fallback_font: String,
    ligs: Vec<Lig>,
}
/// Letters that turn into one drawing when typed together. The drawing lives under `cp`: the character Unicode has for it, or a private-use one.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Lig { seq: String, cp: char }
const KNOWN_LIGS: [(&str, char); 6] = [("ff", '\u{FB00}'), ("fi", '\u{FB01}'), ("fl", '\u{FB02}'), ("ffi", '\u{FB03}'), ("ffl", '\u{FB04}'), ("st", '\u{FB06}')];
impl Default for Doc {
    fn default() -> Self { Doc { name: "My Font".into(), author: String::new(), sets: chars::DEFAULT_SETS.iter().map(|s| s.to_string()).collect(), custom: String::new(), asc: 800, cap: 700, xh: 480, desc: 250, bearing: 40, space: 280, tracking: 0, line_gap: 90, adj: BTreeMap::new(), paper: 0, box_size: 1, smooth: 1, next_batch: 0, layouts: vec![], fallback: false, fallback_all: false, fallback_font: String::new(), ligs: vec![] } }
}

struct Thumb { rev: u64, tex: egui::TextureHandle, /** ink bounds in picture pixels: left, top, right, bottom (inclusive) */ ink: (usize, usize, usize, usize) }
struct Pen { at: Pos2, f: f32, erase: bool }
type Edit = Vec<(char, Option<Vec<u8>>)>;

pub struct FontTab {
    doc: Doc, doc_seen: Doc, masks: HashMap<char, Vec<u8>>, grev: HashMap<char, u64>, rev: u64,
    sections: Vec<(String, Vec<char>)>, list: Vec<char>, sel: char,
    tool: Tool, size: f32, nib_deg: f32, steady: f32, guide_letter: bool, pen_pressure: bool, pressure: Option<f32>,
    pen: Option<Pen>, moving: Option<(Vec<u8>, Pos2)>, undo: Vec<Edit>, redo: Vec<Edit>, clip: Option<Vec<u8>>,
    canvas: Option<egui::TextureHandle>, canvas_for: Option<(char, u64)>, thumbs: HashMap<char, Thumb>,
    preview: String, preview_px: f32, only_missing: bool, list_missing: bool, faint: bool, threshold: f32, todo: Vec<&'static str>, lig_new: String,
}
impl Default for FontTab {
    fn default() -> Self {
        FontTab { doc: Doc::default(), doc_seen: Doc::default(), masks: HashMap::new(), grev: HashMap::new(), rev: 0, sections: vec![], list: vec![], sel: 'A',
            tool: Tool::Pen, size: 34.0, nib_deg: 40.0, steady: 0.35, guide_letter: true, pen_pressure: true, pressure: None,
            pen: None, moving: None, undo: vec![], redo: vec![], clip: None, canvas: None, canvas_for: None, thumbs: HashMap::new(),
            preview: "The quick brown fox jumps over the lazy dog 0123456789".into(), preview_px: 56.0, only_missing: false, list_missing: false, faint: false, threshold: 0.55, todo: vec![], lig_new: String::new() }
    }
}

// ---------------------------------------------------------------------------------------------------------------- glyph pictures
fn ink_box(m: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (CELL, CELL, 0usize, 0usize);
    for y in 0..CELL { let row = &m[y * CELL..(y + 1) * CELL]; if let Some(a) = row.iter().position(|v| *v > 127) { let b = row.iter().rposition(|v| *v > 127).unwrap_or(a); x0 = x0.min(a); x1 = x1.max(b); y0 = y0.min(y); y1 = y; } }
    (x0 <= x1).then_some((x0, y0, x1, y1))
}
/// Press an elliptical nib into the picture (or rub it out), with a soft one-pixel edge.
fn stamp(m: &mut [u8], cx: f32, cy: f32, rx: f32, ry: f32, ang: f32, erase: bool) {
    let (rx, ry) = (rx.max(0.5), ry.max(0.5)); let r = rx.max(ry) + 1.5; let lim = CELL as i32 - 1;
    let (x0, x1, y0, y1) = (((cx - r).floor() as i32).max(0), ((cx + r).ceil() as i32).min(lim), ((cy - r).floor() as i32).max(0), ((cy + r).ceil() as i32).min(lim));
    let (s, c) = ang.sin_cos(); let small = rx.min(ry);
    for y in y0..=y1 { for x in x0..=x1 {
        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy); let (u, v) = ((dx * c + dy * s) / rx, (dy * c - dx * s) / ry);
        let cov = ((1.0 - (u * u + v * v).sqrt()) * small + 0.5).clamp(0.0, 1.0); if cov <= 0.0 { continue; }
        let a = (cov * 255.0) as u8; let p = &mut m[y as usize * CELL + x as usize]; *p = if erase { (*p).min(255 - a) } else { (*p).max(a) };
    } }
}
/// Fill the empty area around (x, y), or with `erase` remove the blob of ink there. Returns false (and changes nothing) when the empty
/// area is not closed off, since that would flood the whole picture.
fn flood(m: &mut [u8], x: usize, y: usize, erase: bool) -> bool {
    let inside = |v: u8| (v > 127) == erase; if !inside(m[y * CELL + x]) { return true; }
    let mut seen = vec![false; CELL * CELL]; let mut stack = vec![(x, y)]; let mut found = vec![]; seen[y * CELL + x] = true;
    while let Some((x, y)) = stack.pop() {
        if !erase && (x == 0 || y == 0 || x == CELL - 1 || y == CELL - 1) { return false; }
        found.push(y * CELL + x);
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] { let (nx, ny) = (x as i32 + dx, y as i32 + dy); if nx < 0 || ny < 0 || nx >= CELL as i32 || ny >= CELL as i32 { continue; } let k = ny as usize * CELL + nx as usize; if !seen[k] && inside(m[k]) { seen[k] = true; stack.push((nx as usize, ny as usize)); } }
    }
    for k in found { m[k] = if erase { 0 } else { 255 }; }
    if erase { // the soft edge that was left around the blob
        for _ in 0..2 { let old = m.to_vec(); for y in 1..CELL - 1 { for x in 1..CELL - 1 { let k = y * CELL + x; if old[k] > 0 && old[k] <= 127 && seen.get(k).is_some() && [k - 1, k + 1, k - CELL, k + CELL].iter().any(|n| seen[*n]) { m[k] = 0; seen[k] = true; } } } }
    }
    true
}
fn shift(m: &[u8], dx: i32, dy: i32) -> Vec<u8> {
    let mut out = vec![0u8; CELL * CELL]; let n = CELL as i32;
    for y in 0..n { let sy = y - dy; if sy < 0 || sy >= n { continue; } for x in 0..n { let sx = x - dx; if sx >= 0 && sx < n { out[(y * n + x) as usize] = m[(sy * n + sx) as usize]; } } }
    out
}
/// Remove the dot of an i or j: everything above the first empty row found going up from the bottom of the ink.
fn strip_dot(m: &mut [u8]) {
    let Some((_, y0, _, y1)) = ink_box(m) else { return }; let empty = |y: usize| m[y * CELL..(y + 1) * CELL].iter().all(|v| *v <= 127);
    if let Some(gap) = (y0..y1).rev().find(|y| empty(*y)) { for v in &mut m[..gap * CELL] { *v = 0; } }
}
/// A base letter with an accent mark placed on it.
fn compose(base: &[u8], mark: &[u8], place: chars::Place) -> Option<Vec<u8>> {
    let (bx0, by0, bx1, _) = ink_box(base)?; let (mx0, my0, mx1, my1) = ink_box(mark)?; let (mw, mh) = ((mx1 - mx0 + 1) as i32, (my1 - my0 + 1) as i32);
    let mid = (bx0 + bx1 + 1) as i32 / 2; let gap = 18;
    let (tx, ty) = match place {
        chars::Place::Above => (mid - mw / 2, by0 as i32 - gap - mh), chars::Place::AboveLeft => (bx0 as i32 - mw * 3 / 4, by0 as i32),
        chars::Place::Below => (mid - mw / 2, BASE as i32 - 6), chars::Place::BelowRight => (bx1 as i32 + 1 - mw, BASE as i32 - 6),
    };
    let (tx, ty) = (tx.clamp(0, (CELL as i32 - mw).max(0)), ty.clamp(0, (CELL as i32 - mh).max(0))); let mut out = base.to_vec();
    for y in 0..mh { for x in 0..mw { let (sx, sy, dx, dy) = (mx0 as i32 + x, my0 as i32 + y, tx + x, ty + y); if dx < CELL as i32 && dy < CELL as i32 { let d = &mut out[dy as usize * CELL + dx as usize]; *d = (*d).max(mark[sy as usize * CELL + sx as usize]); } } }
    Some(out)
}
fn thumb_image(m: &[u8]) -> egui::ColorImage {
    let k = CELL / THUMB; let mut px = Vec::with_capacity(THUMB * THUMB);
    for y in 0..THUMB { for x in 0..THUMB { let mut s = 0u32; for yy in 0..k { for xx in 0..k { s += m[(y * k + yy) * CELL + x * k + xx] as u32; } } let a = (s / (k * k) as u32) as u8; px.push(Color32::from_rgba_premultiplied(a, a, a, a)); } }
    egui::ColorImage::new([THUMB, THUMB], px)
}
fn full_image(m: Option<&Vec<u8>>) -> egui::ColorImage {
    match m { Some(m) => egui::ColorImage::new([CELL, CELL], m.iter().map(|a| Color32::from_rgba_premultiplied(*a, *a, *a, *a)).collect()), None => egui::ColorImage::filled([CELL, CELL], Color32::TRANSPARENT) }
}
fn slug(name: &str) -> String { let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect(); let s = s.trim_matches('-').to_string(); if s.is_empty() { "font".into() } else { s } }

impl FontTab {
    // ------------------------------------------------------------------------------------------------------------ bookkeeping
    fn touch(&mut self, c: char) { self.rev += 1; self.grev.insert(c, self.rev); }
    /// Record what `chars` look like now, so the change about to be made can be undone.
    fn checkpoint(&mut self, chars: &[char]) { let e: Edit = chars.iter().map(|c| (*c, self.masks.get(c).cloned())).collect(); self.undo.push(e); if self.undo.len() > UNDO_MAX { self.undo.remove(0); } self.redo.clear(); }
    fn set_mask(&mut self, c: char, m: Option<Vec<u8>>) { match m { Some(m) if m.iter().any(|v| *v > 0) => { self.masks.insert(c, m); } _ => { self.masks.remove(&c); } } self.touch(c); }
    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(e) = from.pop() else { return }; let now: Edit = e.iter().map(|(c, _)| (*c, self.masks.get(c).cloned())).collect(); to.push(now);
        if let Some((c, _)) = e.first() { if e.len() == 1 { self.sel = *c; } }
        for (c, m) in e { self.set_mask(c, m); }
    }
    fn rebuild_list(&mut self) {
        let mut seen: HashSet<char> = HashSet::new(); let mut out: Vec<(String, Vec<char>)> = vec![]; let ok = |c: &char| !c.is_whitespace() && !c.is_control();
        for s in chars::SETS { if self.doc.sets.iter().any(|x| x == s.id) { let v: Vec<char> = s.chars.chars().filter(|c| seen.insert(*c)).collect(); if !v.is_empty() { out.push((s.name.to_string(), v)); } } }
        let extra: Vec<char> = self.doc.custom.chars().filter(ok).filter(|c| seen.insert(*c)).collect(); if !extra.is_empty() { out.push(("Extra characters".into(), extra)); }
        let ligs: Vec<char> = self.doc.ligs.iter().map(|l| l.cp).filter(|c| seen.insert(*c)).collect(); if !ligs.is_empty() { out.push(("Ligatures".into(), ligs)); }
        let mut rest: Vec<char> = self.masks.keys().copied().filter(|c| seen.insert(*c)).collect(); rest.sort_unstable(); if !rest.is_empty() { out.push(("Drawn, not in a set".into(), rest)); }
        self.list = out.iter().flat_map(|s| s.1.iter().copied()).collect(); self.sections = out;
        if !self.list.contains(&self.sel) { if let Some(c) = self.list.first() { self.sel = *c; } }
    }
    /// What to show for a character: itself, or for a ligature the letters it joins.
    fn label(&self, c: char) -> String { self.doc.ligs.iter().find(|l| l.cp == c).map_or_else(|| c.to_string(), |l| l.seq.clone()) }
    fn add_lig(&mut self, seq: &str) -> bool {
        let seq: String = seq.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect(); let n = seq.chars().count();
        if !(2..=8).contains(&n) { notify(Level::Warn, "A ligature joins 2 to 8 characters, for example fi or ->"); return false; }
        if self.doc.ligs.iter().any(|l| l.seq == seq) { return false; }
        if self.doc.ligs.len() >= 400 { notify(Level::Warn, "That is the most ligatures one font can hold here (400)"); return false; }
        let used = |c: char| self.doc.ligs.iter().any(|l| l.cp == c) || self.masks.contains_key(&c) || self.doc.custom.contains(c);
        let cp = KNOWN_LIGS.iter().find(|k| k.0 == seq).map(|k| k.1).filter(|c| !used(*c)).or_else(|| (0xE000u32..0xF800).filter_map(char::from_u32).find(|c| !used(*c)));
        let Some(cp) = cp else { return false }; self.doc.ligs.push(Lig { seq, cp }); self.sel = cp; true
    }
    /// The text with ligatures that are drawn swapped in, longest first.
    fn joined(&self, text: &str) -> Vec<char> {
        let src: Vec<char> = text.chars().collect(); let ligs: Vec<(Vec<char>, char)> = self.doc.ligs.iter().filter(|l| self.masks.contains_key(&l.cp)).map(|l| (l.seq.chars().collect(), l.cp)).collect();
        let (mut out, mut i) = (Vec::with_capacity(src.len()), 0);
        while i < src.len() { match ligs.iter().filter(|l| src[i..].starts_with(&l.0)).max_by_key(|l| l.0.len()) { Some(l) => { out.push(l.1); i += l.0.len(); } None => { out.push(src[i]); i += 1; } } }
        out
    }
    fn sync_textures(&mut self, ctx: &egui::Context) {
        self.thumbs.retain(|c, _| self.masks.contains_key(c));
        for (c, m) in &self.masks {
            let r = self.grev.get(c).copied().unwrap_or(0); if self.thumbs.get(c).is_some_and(|t| t.rev == r) { continue; }
            let Some(ink) = ink_box(m) else { self.thumbs.remove(c); continue }; let img = thumb_image(m);
            match self.thumbs.get_mut(c) { Some(t) => { t.tex.set(img, egui::TextureOptions::LINEAR); t.rev = r; t.ink = ink; } None => { let tex = ctx.load_texture(format!("font_thumb_{}", *c as u32), img, egui::TextureOptions::LINEAR); self.thumbs.insert(*c, Thumb { rev: r, tex, ink }); } }
        }
        let key = (self.sel, self.grev.get(&self.sel).copied().unwrap_or(0));
        if self.canvas_for != Some(key) || self.canvas.is_none() {
            let img = full_image(self.masks.get(&self.sel));
            match &mut self.canvas { Some(t) => t.set(img, egui::TextureOptions::LINEAR), None => self.canvas = Some(ctx.load_texture("font_canvas", img, egui::TextureOptions::LINEAR)) }
            self.canvas_for = Some(key);
        }
    }
    /// Guide rows in the glyph picture: ascender, capital height, x-height, baseline, descender.
    fn guides(&self) -> sheet::Guides { let d = &self.doc; [BASE - d.asc as f32 / UNIT, BASE - d.cap as f32 / UNIT, BASE - d.xh as f32 / UNIT, BASE, BASE + d.desc as f32 / UNIT] }
    /// Left side bearing and advance width of a drawn character, in font units.
    fn spacing(&self, c: char, ink: (usize, usize, usize, usize)) -> (f32, f32) {
        let a = self.doc.adj.get(&c).copied().unwrap_or([0, 0]); let lsb = (self.doc.bearing + a[0]) as f32;
        (lsb, (lsb + (ink.2 - ink.0 + 1) as f32 * UNIT + (self.doc.bearing + a[1] + self.doc.tracking) as f32).max(0.0))
    }
    fn drawn(&self, chars: &[char]) -> usize { chars.iter().filter(|c| self.masks.contains_key(c)).count() }

    // ------------------------------------------------------------------------------------------------------------ making the font
    fn outline(&self, c: char, m: &[u8]) -> Option<ttf::Glyph> {
        let ink = ink_box(m)?; let (lsb, adv) = self.spacing(c, ink); let rounds = self.doc.smooth.min(4) as usize; let mut contours = vec![];
        for mut pts in trace::contours(m, CELL, CELL) {
            if trace::area2(&pts).abs() < 24.0 { continue; }
            for _ in 0..rounds { pts = trace::relax(&pts); }
            let poly = trace::simplify(&pts, 0.4 + 0.15 * rounds as f32);
            let mut out: Vec<ttf::Pt> = vec![];
            for (x, y, on) in trace::fit(&poly, 50.0, 14.0) {
                let p = ttf::Pt { x: ((x - ink.0 as f32) * UNIT + lsb).round().clamp(-16000.0, 16000.0) as i16, y: ((BASE - y) * UNIT).round().clamp(-16000.0, 16000.0) as i16, on };
                match out.last_mut() { Some(l) if l.x == p.x && l.y == p.y => l.on |= p.on, _ => out.push(p) }
            }
            if out.len() > 3 && out[0].x == out[out.len() - 1].x && out[0].y == out[out.len() - 1].y { let l = out.pop().map_or(false, |l| l.on); out[0].on |= l; }
            if out.len() >= 3 { contours.push(out); }
        }
        (!contours.is_empty()).then(|| ttf::Glyph { ch: c, advance: adv.round().min(60000.0) as u16, contours })
    }
    fn build_font(&self) -> Result<Vec<u8>, String> {
        use rayon::prelude::*;
        let all: Vec<(&char, &Vec<u8>)> = self.masks.iter().collect();
        let mut glyphs: Vec<ttf::Glyph> = all.par_iter().filter_map(|(c, m)| self.outline(**c, m)).collect();
        if glyphs.is_empty() { return Err("Nothing to export yet: draw a character first, or import a filled-in template".into()); }
        let space = (self.doc.space + self.doc.tracking).max(0) as u16;
        for c in [' ', '\u{a0}'] { if !glyphs.iter().any(|g| g.ch == c) { glyphs.push(ttf::Glyph { ch: c, advance: space, contours: vec![] }); } }
        let d = &self.doc;
        if d.fallback {
            let have: HashSet<char> = glyphs.iter().map(|g| g.ch).collect(); let extra = self.fallback_glyphs(&have);
            if !extra.is_empty() { notify(Level::Info, format!("{} undrawn {} filled in from the fallback font", extra.len(), if extra.len() == 1 { "character was" } else { "characters were" })); }
            glyphs.extend(extra);
        }
        let ligs: Vec<(Vec<char>, char)> = d.ligs.iter().map(|l| (l.seq.chars().collect(), l.cp)).collect();
        Ok(ttf::build(&ttf::Info { family: &d.name, author: &d.author, ascender: d.asc, descender: -d.desc, line_gap: d.line_gap, cap_height: d.cap, x_height: d.xh }, glyphs, &ligs))
    }
    /// Glyphs for characters that were not drawn, from the chosen fallback font and then the built-in faces.
    fn fallback_glyphs(&self, have: &HashSet<char>) -> Vec<ttf::Glyph> {
        use rayon::prelude::*;
        let d = &self.doc; let (cap, em) = (d.cap as f32, (d.asc + d.desc) as f32); let mut srcs: Vec<fallback::Source> = vec![];
        if !d.fallback_font.is_empty() {
            match std::fs::read(&d.fallback_font).ok().and_then(|b| ab_glyph::FontArc::try_from_vec(b).ok()) { Some(f) => srcs.push(fallback::Source::new(f, cap, em)), None => notify(Level::Warn, format!("Could not read the fallback font {}; the built-in one was used", d.fallback_font)) }
        }
        let own = srcs.len(); srcs.extend(fallback::builtin_faces().into_iter().map(|f| fallback::Source::new(f, cap, em)));
        // "everything": the chosen font, Inter and Noto Emoji (not the monospace faces, which are only there to label odd symbols)
        let mut want: Vec<char> = if d.fallback_all { srcs.iter().enumerate().filter(|(i, _)| *i <= own || *i == own + 2).flat_map(|(_, s)| s.chars()).collect() }
            else { self.list.iter().copied().chain(d.ligs.iter().flat_map(|l| l.seq.chars())).collect() };
        want.sort_unstable(); want.dedup(); want.retain(|c| !have.contains(c) && !c.is_control() && !d.ligs.iter().any(|l| l.cp == *c)); want.truncate(60000usize.saturating_sub(have.len()));
        want.par_iter().filter_map(|c| srcs.iter().find_map(|s| s.glyph(*c, d.tracking))).collect()
    }
    fn export_font(&mut self) {
        match self.build_font() {
            Ok(bytes) => { let name = format!("{}.ttf", slug(&self.doc.name)); fd::save_bytes(move || rfd::FileDialog::new().set_title("Export font").add_filter("TrueType font", &["ttf"]).set_file_name(name), bytes); }
            Err(e) => notify(Level::Warn, e),
        }
    }
    fn export_template(&mut self) {
        let list: Vec<char> = self.list.iter().copied().filter(|c| !self.only_missing || !self.masks.contains_key(c)).collect();
        if list.is_empty() { notify(Level::Warn, if self.only_missing { "Every character is already drawn. Untick \"Only characters not drawn yet\" to print them all" } else { "Turn on a character set first" }); return; }
        let layout = sheet::paginate(&list, self.doc.paper, sheet::BOXES[(self.doc.box_size as usize).min(2)].1, self.doc.next_batch);
        self.doc.next_batch = (self.doc.next_batch + 1) & 7; self.doc.layouts.retain(|l| l.batch != layout.batch); self.doc.layouts.push(layout.clone());
        let (name, guides, faint) = (self.doc.name.clone(), self.guides(), self.faint); let labels: HashMap<char, String> = self.doc.ligs.iter().map(|l| (l.cp, l.seq.clone())).collect();
        fd::save_into(|| rfd::FileDialog::new().set_title("Folder for the template pages"), move |dir| {
            let g = sheet::grid(layout.paper, layout.cell);
            for p in 0..layout.pages.len() {
                let png = crate::project::png(g.w, g.h, &sheet::render(&layout, p, &name, &guides, faint, &labels), image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
                let f = dir.join(format!("{}-template-{:02}.png", slug(&name), p + 1)); std::fs::write(&f, png).map_err(|e| format!("Could not write {}: {e}", f.display()))?;
            }
            Ok(format!("Saved {} template {} to {}. Print at 100% (no scaling), or draw over them in any paint program", layout.pages.len(), if layout.pages.len() == 1 { "page" } else { "pages" }, dir.display()))
        });
    }
    fn import_pages(&mut self, mut paths: Vec<std::path::PathBuf>) {
        paths.sort(); let (mut total, mut touched): (usize, Vec<char>) = (0, vec![]); let mut edit: Edit = vec![];
        for (i, p) in paths.iter().enumerate() {
            let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
            let img = match image::open(p) { Ok(i) => i.to_rgba8(), Err(e) => { notify(Level::Error, format!("Could not open {name}: {e}")); continue } };
            // "name-template-03.png" is page 3 when the page code cannot be read
            let stem = p.file_stem().map_or(String::new(), |n| n.to_string_lossy().to_string()); let digits: String = stem.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
            let hint = digits.parse::<usize>().ok().filter(|n| *n >= 1).map_or(i, |n| n - 1);
            match sheet::read(&img, &self.doc.layouts, hint, self.threshold) {
                Ok(r) => {
                    if !r.aligned { notify(Level::Warn, format!("{name}: the corner squares were not found, so the picture was read as the whole page {}", r.page + 1)); }
                    if r.glyphs.is_empty() { notify(Level::Warn, format!("{name}: no drawing found in the boxes of page {}. If the ink is faint, raise \"Pick up faint ink\"", r.page + 1)); }
                    total += r.glyphs.len();
                    for (c, m) in r.glyphs { if !touched.contains(&c) { edit.push((c, self.masks.get(&c).cloned())); touched.push(c); } self.set_mask(c, Some(m)); }
                }
                Err(e) => notify(Level::Error, format!("{name}: {e}")),
            }
        }
        if !edit.is_empty() { self.undo.push(edit); if self.undo.len() > UNDO_MAX { self.undo.remove(0); } self.redo.clear(); if let Some(c) = touched.first() { self.sel = *c; }
            notify(Level::Success, format!("Imported {total} {} (Ctrl+Z undoes the import)", if total == 1 { "character" } else { "characters" })); }
    }
    /// Make every missing accented letter whose base letter and accent mark are both drawn. Returns how many were made.
    fn build_accents(&mut self) -> usize {
        let mut made: Vec<(char, Vec<u8>)> = vec![];
        for &c in &self.list {
            if self.masks.contains_key(&c) { continue; } let Some((base, mark, place)) = chars::decompose(c) else { continue };
            let above = matches!(place, chars::Place::Above); let dotless = match base { 'i' if above => Some('ı'), _ => None };
            let Some(mk) = self.masks.get(&mark) else { continue };
            let b = match dotless.and_then(|d| self.masks.get(&d)) { Some(b) => b.clone(), None => { let Some(b) = self.masks.get(&base) else { continue }; let mut b = b.clone(); if above && matches!(base, 'i' | 'j') { strip_dot(&mut b); } b } };
            if let Some(m) = compose(&b, mk, place) { made.push((c, m)); }
        }
        let n = made.len(); if n == 0 { return 0; }
        let cs: Vec<char> = made.iter().map(|m| m.0).collect(); self.checkpoint(&cs); for (c, m) in made { self.set_mask(c, Some(m)); }
        n
    }
    fn run(&mut self, what: &str) {
        match what {
            "ttf" => self.export_font(), "template" => self.export_template(),
            "import" => fd::pick_many("font_pages", || rfd::FileDialog::new().set_title("Filled-in template pages (scans, photos or edited PNGs)").add_filter("Images", &["png", "jpg", "jpeg", "webp"])),
            "fallback" => fd::pick("font_fallback", || rfd::FileDialog::new().set_title("Fallback font").add_filter("Fonts", &["ttf", "otf", "ttc"])),
            "accents" => { let n = self.build_accents(); if n == 0 { notify(Level::Warn, "Nothing to build. Draw the base letters and the accent marks first (turn on the \"Accent marks\" set), and turn on a set with accented letters"); } else { notify(Level::Success, format!("Built {n} accented {}. Each one can be touched up like any other character", if n == 1 { "letter" } else { "letters" })); } }
            "clear" => { if self.masks.contains_key(&self.sel) { self.checkpoint(&[self.sel]); self.set_mask(self.sel, None); } }
            "copy" => { self.clip = self.masks.get(&self.sel).cloned(); }
            "paste" => { if let Some(m) = self.clip.clone() { self.checkpoint(&[self.sel]); self.set_mask(self.sel, Some(m)); } }
            _ => {}
        }
    }

    // ------------------------------------------------------------------------------------------------------------ input
    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() { return; }
        use egui::{Key, Modifiers as M};
        let hit = |m: M, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(M::COMMAND | M::SHIFT, Key::Z) || hit(M::COMMAND, Key::Y) { self.step(false); } else if hit(M::COMMAND, Key::Z) { self.step(true); }
        let (copy, paste) = ctx.input(|i| (i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))));
        if copy { self.run("copy"); } if paste { self.run("paste"); }
        for (dx, dy, k) in [(-4, 0, Key::ArrowLeft), (4, 0, Key::ArrowRight), (0, -4, Key::ArrowUp), (0, 4, Key::ArrowDown)] {
            if hit(M::SHIFT, k) { if let Some(m) = self.masks.get(&self.sel) { let n = shift(m, dx, dy); self.checkpoint(&[self.sel]); self.set_mask(self.sel, Some(n)); } }
        }
        let at = self.list.iter().position(|c| *c == self.sel).unwrap_or(0);
        if hit(M::NONE, Key::ArrowRight) || hit(M::NONE, Key::ArrowDown) { if let Some(c) = self.list.get(at + 1) { self.sel = *c; } }
        if hit(M::NONE, Key::ArrowLeft) || hit(M::NONE, Key::ArrowUp) { if at > 0 { self.sel = self.list[at - 1]; } }
        for (t, _, _, key, _) in TOOLS { if let Some(k) = Key::from_name(key) { if hit(M::NONE, k) { self.tool = t; } } }
        if hit(M::NONE, Key::OpenBracket) { self.size = (self.size / 1.15).max(4.0); } if hit(M::NONE, Key::CloseBracket) { self.size = (self.size * 1.15).min(160.0); }
        if hit(M::NONE, Key::Delete) { self.run("clear"); }
    }
    fn nib(&self, pen: &Pen) -> (f32, f32, f32) {
        let press = match (self.pen_pressure, self.pressure) { (true, Some(p)) => 0.3 + 0.7 * p.clamp(0.0, 1.0), _ => 1.0 }; let r = self.size * 0.5 * press;
        if pen.erase || self.tool == Tool::Eraser { return (r, r, 0.0); }
        match self.tool { Tool::Nib => (r, r * 0.22, -self.nib_deg.to_radians()), Tool::Brush => (r * pen.f, r * pen.f, 0.0), _ => (r, r, 0.0) }
    }
    fn stroke_to(&mut self, target: Pos2) {
        let Some(mut pen) = self.pen.take() else { return };
        let next = pen.at + (target - pen.at) * (1.0 - self.steady * 0.85); let d = next - pen.at; let len = d.length();
        if self.tool == Tool::Brush { let want = (1.3 - len / (self.size * 0.9).max(1.0)).clamp(0.3, 1.0); pen.f += (want - pen.f) * 0.35; }
        let (rx, ry, ang) = self.nib(&pen); let erase = pen.erase || self.tool == Tool::Eraser;
        let m = self.masks.entry(self.sel).or_insert_with(|| vec![0; CELL * CELL]);
        let n = (len / (rx.min(ry) * 0.35).max(0.6)).ceil().max(1.0) as usize;
        for i in 1..=n { let q = pen.at + d * (i as f32 / n as f32); stamp(m, q.x, q.y, rx, ry, ang, erase); }
        pen.at = next; self.pen = Some(pen); self.touch(self.sel);
    }
    fn press(&mut self, at: Pos2, secondary: bool) {
        let c = self.sel; let inside = at.x >= 0.0 && at.y >= 0.0 && at.x < CELL as f32 && at.y < CELL as f32;
        match self.tool {
            Tool::Fill => { if !inside { return; } let Some(m) = self.masks.get(&c).cloned() else { return }; let mut n = m;
                if flood(&mut n, at.x as usize, at.y as usize, secondary) { self.checkpoint(&[c]); self.set_mask(c, Some(n)); } else { notify(Level::Warn, "That area is open, so the fill would spill everywhere. Close the outline first"); } }
            Tool::Move if !secondary => { if let Some(m) = self.masks.get(&c).cloned() { self.checkpoint(&[c]); self.moving = Some((m, at)); } }
            _ => { self.checkpoint(&[c]); self.pen = Some(Pen { at, f: if self.tool == Tool::Brush { 0.45 } else { 1.0 }, erase: secondary });
                if let Some(pen) = &self.pen { let (rx, ry, ang) = self.nib(pen); let erase = pen.erase || self.tool == Tool::Eraser; let m = self.masks.entry(c).or_insert_with(|| vec![0; CELL * CELL]); stamp(m, at.x, at.y, rx, ry, ang, erase); } self.touch(c); }
        }
    }
    fn release(&mut self) {
        self.moving = None;
        if self.pen.take().is_some() { let c = self.sel; if self.masks.get(&c).is_some_and(|m| m.iter().all(|v| *v == 0)) { self.masks.remove(&c); } self.touch(c); }
    }

    // ------------------------------------------------------------------------------------------------------------ panels
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for (t, icon, title, key, desc) in TOOLS { if theme::tool_button(ui, icon, self.tool == t, title, key, desc).clicked() { self.tool = t; } }
            ui.spacing_mut().item_spacing.x = 8.0; ui.separator();
            ui.add_enabled_ui(!self.undo.is_empty(), |ui| { if theme::tool_button(ui, "undo", false, "Undo", "Ctrl+Z", "").clicked() { self.step(true); } });
            ui.add_enabled_ui(!self.redo.is_empty(), |ui| { if theme::tool_button(ui, "redo", false, "Redo", "Ctrl+Shift+Z", "").clicked() { self.step(false); } });
            ui.separator();
            if !matches!(self.tool, Tool::Fill | Tool::Move) {
                ui.label("Size"); ui.add(theme::slider(&mut self.size, 4.0..=160.0).logarithmic(true).fixed_decimals(0)).on_hover_text("Stroke width. [ and ] change it");
                if self.tool == Tool::Nib { ui.label("Angle"); ui.add(theme::slider(&mut self.nib_deg, 0.0..=90.0).fixed_decimals(0).suffix("°")).on_hover_text("How the flat nib is held: 0 is flat, 90 is upright"); }
                ui.label("Steady"); ui.add(theme::slider(&mut self.steady, 0.0..=0.9).show_value(false)).on_hover_text("Smooths a shaky hand: the line follows the pointer more slowly");
            }
            ui.checkbox(&mut self.guide_letter, "Guide letter").on_hover_text("Show the character faintly behind the drawing, to trace or to judge proportions. It is not part of the font");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new("Export font…").strong().color(Color32::WHITE)).fill(theme::ACTION_FILL)).on_hover_text("Save a .ttf that installs like any font and works in Godot, Unity and on the web").clicked() { self.todo.push("ttf"); }
            });
        });
    }
    fn left_panel(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.doc.name).hint_text("Font name").desired_width(f32::INFINITY).font(egui::FontId::new(15.0, theme::semibold())));
        let (done, total) = (self.drawn(&self.list), self.list.len());
        ui.add_space(2.0);
        ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("{done} of {total} drawn")).color(theme::BONE2)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.checkbox(&mut self.list_missing, "To do").on_hover_text("Only list the characters that are not drawn yet"); }); });
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover()); ui.painter().rect_filled(bar, 2.0, theme::INK3);
        if total > 0 { ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done as f32 / total as f32, bar.height())), 2.0, theme::EMBER_HI); }
        ui.add_space(4.0);
        egui::CollapsingHeader::new("Character sets").id_salt("font_sets").default_open(false).show(ui, |ui| {
            // (group, tick everything in it or nothing)
            let mut bulk: Option<(&str, bool)> = None;
            egui::ScrollArea::vertical().id_salt("font_sets_scroll").max_height(270.0).show(ui, |ui| {
                let mut group = "";
                for s in chars::SETS {
                    if s.group != group {
                        if !group.is_empty() { ui.add_space(6.0); } group = s.group;
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(group).small().color(theme::BONE3));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add_space(8.0); if ui.small_button("None").clicked() { bulk = Some((group, false)); } if ui.small_button("All").clicked() { bulk = Some((group, true)); } });
                        });
                    }
                    let mut on = self.doc.sets.iter().any(|x| x == s.id); let n = s.chars.chars().count();
                    if ui.checkbox(&mut on, format!("{}  ({n})", s.name)).on_hover_text(s.chars).changed() { if on { self.doc.sets.push(s.id.to_string()); } else { self.doc.sets.retain(|x| x != s.id); } }
                }
            });
            if let Some((g, on)) = bulk { for s in chars::SETS.iter().filter(|s| s.group == g) { self.doc.sets.retain(|x| x != s.id); if on { self.doc.sets.push(s.id.to_string()); } } }
            ui.add_space(2.0); ui.label(egui::RichText::new("Extra characters").color(theme::BONE2));
            ui.add(egui::TextEdit::singleline(&mut self.doc.custom).hint_text("Type or paste any others").desired_width(f32::INFINITY)).on_hover_text("Anything not covered above: other alphabets, more emoji, game icons mapped to a character");
        });
        ui.separator();
        let mut pick = None; let sections = std::mem::take(&mut self.sections);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // as many 44 px cells as fit, stretched a little so the row fills the panel
            let gap = 4.0f32; let w = ui.available_width() - 2.0; let cols = (((w + gap) / (44.0 + gap)).floor() as usize).max(1); let size = ((w - gap * (cols as f32 - 1.0)) / cols as f32).floor().min(64.0);
            for (title, chars) in &sections {
                let shown: Vec<char> = chars.iter().copied().filter(|c| !self.list_missing || !self.masks.contains_key(c)).collect(); if shown.is_empty() { continue; }
                ui.add_space(6.0); ui.label(egui::RichText::new(format!("{title}   {}/{}", self.drawn(chars), chars.len())).small().color(theme::BONE3)); ui.add_space(1.0);
                for row in shown.chunks(cols) { ui.horizontal(|ui| { ui.spacing_mut().item_spacing = vec2(gap, gap); for &c in row { if self.glyph_cell(ui, c, size) { pick = Some(c); } } }); }
            }
            if self.list.is_empty() { ui.add_space(12.0); ui.label(egui::RichText::new("No characters yet. Open \"Character sets\" above and tick what the font should cover.").color(theme::BONE2)); }
            else if self.list_missing && done == total { ui.add_space(12.0); ui.label(egui::RichText::new("Every character is drawn.").color(theme::BONE2)); }
        });
        self.sections = sections; if let Some(c) = pick { self.sel = c; }
    }
    fn glyph_cell(&self, ui: &mut egui::Ui, c: char, size: f32) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click()); let sel = self.sel == c; let p = ui.painter();
        p.rect_filled(rect, 5.0, if sel { theme::CARD_SEL } else if resp.hovered() { theme::CARD_HOVER } else { theme::CARD });
        match self.thumbs.get(&c) {
            Some(t) => {
                // the 400 px of the picture around the ink, so letters fill the cell
                let cx = ((t.ink.0 + t.ink.2 + 1) as f32 * 0.5 / CELL as f32).clamp(0.39, 0.61); let uv = Rect::from_min_max(pos2(cx - 0.39, 0.07), pos2(cx + 0.39, 0.85));
                p.image(t.tex.id(), rect.shrink(2.0), uv, theme::BONE);
                p.text(rect.right_bottom() - vec2(3.0, 1.0), egui::Align2::RIGHT_BOTTOM, self.label(c), egui::FontId::proportional(9.5), theme::BONE3);
            }
            None => { let l = self.label(c); let n = l.chars().count().max(1) as f32; p.text(rect.center(), egui::Align2::CENTER_CENTER, l, egui::FontId::proportional((19.0f32).min(size * 1.2 / n)), theme::BONE3.gamma_multiply(0.75)); }
        }
        if sel { p.rect_stroke(rect, 5.0, Stroke::new(1.5, theme::EMBER_HI), StrokeKind::Inside); }
        let clicked = resp.clicked(); resp.on_hover_text(format!("{}   {}", self.label(c), chars::code(c))); clicked
    }
    fn right_panel(&mut self, ui: &mut egui::Ui) {
        let head = |ui: &mut egui::Ui, t: &str| { ui.add_space(10.0); ui.label(egui::RichText::new(t).font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE)); ui.add_space(2.0); };
        let hint = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).small().color(theme::BONE3)); };
        fn num(ui: &mut egui::Ui, label: &str, v: &mut i16, range: std::ops::RangeInclusive<i16>, tip: &str) { ui.horizontal(|ui| { ui.label(egui::RichText::new(label).color(theme::BONE2)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add_space(10.0); ui.add(theme::drag_value(v).range(range).speed(2.0)).on_hover_text(tip); }); }); }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let c = self.sel; let has = self.masks.contains_key(&c);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(self.label(c)).size(30.0).color(theme::BONE));
                ui.vertical(|ui| { ui.label(egui::RichText::new(chars::code(c)).monospace().color(theme::BONE2)); ui.label(egui::RichText::new(if has { "Drawn" } else { "Not drawn yet" }).small().color(if has { theme::MOSS } else { theme::BONE3 })); });
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(has, egui::Button::new("Copy")).on_hover_text("Ctrl+C").clicked() { self.todo.push("copy"); }
                if ui.add_enabled(self.clip.is_some(), egui::Button::new("Paste")).on_hover_text("Ctrl+V: put the copied drawing into this character, a quick start for similar letters").clicked() { self.todo.push("paste"); }
                if ui.add_enabled(has, egui::Button::new("Clear")).on_hover_text("Delete").clicked() { self.todo.push("clear"); }
            });
            if has {
                let mut a = self.doc.adj.get(&c).copied().unwrap_or([0, 0]); let before = a;
                num(ui, "Room on the left", &mut a[0], -400..=600, "Extra space before this character only (negative tucks it under its neighbour)");
                num(ui, "Room on the right", &mut a[1], -400..=600, "Extra space after this character only");
                if a != before { if a == [0, 0] { self.doc.adj.remove(&c); } else { self.doc.adj.insert(c, a); } }
            }

            head(ui, "Template");
            hint(ui, "Print the pages, draw in the boxes and scan or photograph them. Or open the PNGs in a paint program and draw on top.");
            ui.add_space(2.0);
            egui::ComboBox::from_id_salt("font_paper").width(ui.available_width() - 8.0).selected_text(sheet::PAPERS[(self.doc.paper as usize).min(1)].0).show_ui(ui, |ui| { for (i, p) in sheet::PAPERS.iter().enumerate() { ui.selectable_value(&mut self.doc.paper, i as u8, p.0); } });
            egui::ComboBox::from_id_salt("font_box").width(ui.available_width() - 8.0).selected_text(sheet::BOXES[(self.doc.box_size as usize).min(2)].0).show_ui(ui, |ui| { for (i, b) in sheet::BOXES.iter().enumerate() { ui.selectable_value(&mut self.doc.box_size, i as u8, b.0); } });
            ui.checkbox(&mut self.only_missing, "Only characters not drawn yet");
            ui.checkbox(&mut self.faint, "Print faint guide letters").on_hover_text("A very pale copy of each character in its box, to trace over. It is too pale to be picked up when the page is read back");
            let g = sheet::grid(self.doc.paper, sheet::BOXES[(self.doc.box_size as usize).min(2)].1); let n = self.list.iter().filter(|c| !self.only_missing || !self.masks.contains_key(c)).count();
            hint(ui, &format!("{n} characters, {} per page: {} {}", g.per_page(), n.div_ceil(g.per_page().max(1)), if n.div_ceil(g.per_page().max(1)) == 1 { "page" } else { "pages" }));
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Export template…").on_hover_text("Save the pages as PNG files (300 dpi)").clicked() { self.todo.push("template"); }
                if ui.add_enabled(!self.doc.layouts.is_empty(), egui::Button::new("Import filled pages…")).on_hover_text("Scans, photos or edited PNGs of pages exported from this project. Dropping the files on the window works too").on_disabled_hover_text("Export a template from this project first").clicked() { self.todo.push("import"); }
            });
            ui.horizontal(|ui| { ui.label(egui::RichText::new("Pick up faint ink").color(theme::BONE2)); ui.add(theme::slider(&mut self.threshold, 0.3..=0.7).show_value(false)).on_hover_text("Used when pages are imported. Raise it for pencil or a pale scan; lower it if smudges and paper texture come through"); });

            head(ui, "Accents");
            hint(ui, "Draw the letters and the marks (the \"Accent marks\" set) once, and Kiln puts them together.");
            if ui.button("Build missing accented letters").clicked() { self.todo.push("accents"); }

            head(ui, "Ligatures");
            hint(ui, "Letters that become one drawing when typed together, like fi or ->. Add one, then draw it like any other character.");
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.lig_new).hint_text("fi").desired_width(64.0)); let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Add").clicked() || enter { let t = std::mem::take(&mut self.lig_new); if !t.trim().is_empty() { self.add_lig(&t); } }
                if ui.button("Common").on_hover_text("Add ff, fi, fl, ffi and ffl").clicked() { let keep = self.sel; for t in ["ff", "fi", "fl", "ffi", "ffl"] { self.add_lig(t); } self.sel = keep; }
            });
            let mut drop = None;
            ui.horizontal_wrapped(|ui| { for (i, l) in self.doc.ligs.iter().enumerate() {
                let done = self.masks.contains_key(&l.cp);
                if ui.selectable_label(self.sel == l.cp, egui::RichText::new(&l.seq).color(if done { theme::BONE } else { theme::BONE3 })).on_hover_text(if done { "Drawn. Click to edit" } else { "Not drawn yet. Click to draw it" }).clicked() { self.sel = l.cp; }
                if ui.small_button("×").on_hover_text("Remove this ligature and its drawing").clicked() { drop = Some(i); }
                ui.add_space(4.0);
            } });
            if let Some(i) = drop { let l = self.doc.ligs.remove(i); if self.masks.contains_key(&l.cp) { self.checkpoint(&[l.cp]); self.set_mask(l.cp, None); } }

            head(ui, "Undrawn characters");
            ui.checkbox(&mut self.doc.fallback, "Fill in from a fallback font").on_hover_text("When the font is exported, characters you have not drawn are borrowed from another font instead of showing an empty box. Your own drawings always win");
            if self.doc.fallback {
                egui::ComboBox::from_id_salt("font_fb_scope").width(ui.available_width() - 8.0).selected_text(if self.doc.fallback_all { "Everything the fallback has" } else { "Only my character sets" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.doc.fallback_all, false, "Only my character sets").on_hover_text("The ticked sets, extra characters and ligature letters");
                    ui.selectable_value(&mut self.doc.fallback_all, true, "Everything the fallback has").on_hover_text("Every character the fallback font knows: a few thousand, so the file gets bigger");
                });
                let own = !self.doc.fallback_font.is_empty(); let shown = if own { std::path::Path::new(&self.doc.fallback_font).file_name().map_or_else(|| self.doc.fallback_font.clone(), |n| n.to_string_lossy().into_owned()) } else { "Built-in (Inter, Noto Emoji)".to_string() };
                ui.label(egui::RichText::new(shown).color(theme::BONE2)).on_hover_text(if own { self.doc.fallback_font.as_str() } else { "Inter for letters and symbols, Noto Emoji for emoji" });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Choose font…").on_hover_text("Use a .ttf or .otf of your own first; anything it lacks still comes from the built-in one. Colour emoji fonts made of pictures cannot be used").clicked() { self.todo.push("fallback"); }
                    if own && ui.button("Built-in").clicked() { self.doc.fallback_font.clear(); }
                });
                hint(ui, "Borrowed letters keep their own font's licence. Inter and Noto Emoji use the SIL Open Font License, which then also covers the exported font.");
            }

            head(ui, "Spacing");
            num(ui, "Side room", &mut self.doc.bearing, 0..=300, "Space on each side of every character, in font units (1000 = the font size)");
            num(ui, "Space width", &mut self.doc.space, 50..=1000, "Width of the space character");
            num(ui, "Letter spacing", &mut self.doc.tracking, -100..=400, "Extra room after every character");
            num(ui, "Line spacing", &mut self.doc.line_gap, 0..=1000, "Extra room between lines");

            head(ui, "Guide lines");
            num(ui, "Ascender", &mut self.doc.asc, 300..=880, "Top of tall letters such as b, d, h");
            num(ui, "Capital height", &mut self.doc.cap, 200..=880, "Top of capital letters");
            num(ui, "x-height", &mut self.doc.xh, 100..=800, "Top of small letters such as a, e, x");
            num(ui, "Descender", &mut self.doc.desc, 50..=370, "How far g, p, y hang below the line");

            head(ui, "Outlines");
            let mut s = self.doc.smooth as i32; ui.horizontal(|ui| { ui.label(egui::RichText::new("Smoothing").color(theme::BONE2)); if ui.add(theme::slider(&mut s, 0..=4)).on_hover_text("How much the traced outlines are smoothed when the font is exported. 0 keeps every wobble, 4 irons scans out").changed() { self.doc.smooth = s as u8; } });
            ui.horizontal(|ui| { ui.label(egui::RichText::new("Designer").color(theme::BONE2)); ui.add(egui::TextEdit::singleline(&mut self.doc.author).hint_text("Your name (optional)").desired_width(f32::INFINITY)); });
            ui.checkbox(&mut self.pen_pressure, "Pen pressure").on_hover_text("Stroke width follows pen force when the tablet reports it");
            ui.add_space(8.0);
        });
    }
    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Preview").color(theme::BONE2));
            ui.add(theme::slider(&mut self.preview_px, 20.0..=120.0).show_value(false)).on_hover_text("Preview size");
            ui.add(egui::TextEdit::singleline(&mut self.preview).hint_text("Type to try the font").desired_width(f32::INFINITY));
        });
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height().max(40.0)), Sense::hover()); let p = ui.painter_at(rect); p.rect_filled(rect, 6.0, theme::INK0);
        let k = self.preview_px / 400.0; let d = &self.doc; let line = (d.asc + d.desc + d.line_gap) as f32 / UNIT * k; let (left, right) = (rect.left() + 14.0, rect.right() - 14.0);
        let (mut x, mut base) = (left, rect.top() + 8.0 + d.asc as f32 / UNIT * k); let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for c in self.joined(&self.preview) {
            if c == ' ' { x += (d.space + d.tracking).max(0) as f32 / UNIT * k; continue; }
            match self.thumbs.get(&c) {
                Some(t) => { let (lsb, adv) = self.spacing(c, t.ink); let w = adv / UNIT * k; if x + w > right && x > left { x = left; base += line; }
                    p.image(t.tex.id(), Rect::from_min_size(pos2(x + (lsb / UNIT - t.ink.0 as f32) * k, base - BASE * k), vec2(CELL as f32 * k, CELL as f32 * k)), uv, theme::BONE); x += w; }
                None => { let g = p.layout_no_wrap(c.to_string(), egui::FontId::proportional(self.preview_px * 0.72), theme::BONE3.gamma_multiply(0.6)); if x + g.size().x > right && x > left { x = left; base += line; }
                    let w = g.size().x; p.galley(pos2(x, base - g.size().y * 0.8), g, Color32::WHITE); x += w + 1.0; }
            }
        }
    }
    fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap(); let resp = ui.allocate_rect(area, Sense::click_and_drag()); let p = ui.painter_at(area); let ctx = ui.ctx().clone();
        let side = (area.width().min(area.height()) - 28.0).max(120.0); let rect = Rect::from_center_size(area.center(), vec2(side, side)); let k = side / CELL as f32;
        p.rect_filled(rect, 8.0, theme::INK1); p.rect_stroke(rect, 8.0, Stroke::new(1.0, theme::LINE), StrokeKind::Outside);
        // guide lines
        let names = ["ascender", "capitals", "x-height", "baseline", "descender"];
        for (i, gy) in self.guides().iter().enumerate() {
            let y = rect.top() + gy * k; if y < rect.top() + 2.0 || y > rect.bottom() - 2.0 { continue; }
            let col = if i == 3 { theme::EMBER_HI.gamma_multiply(0.55) } else { theme::BONE3.gamma_multiply(0.38) };
            p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, col));
            p.text(pos2(rect.left() + 8.0, y - 2.0), egui::Align2::LEFT_BOTTOM, names[i], egui::FontId::proportional(10.5), theme::BONE3.gamma_multiply(0.8));
        }
        let cap_px = (self.doc.cap as f32 / UNIT * k).max(8.0);
        if self.guide_letter { let size = cap_px / 0.727; p.text(pos2(rect.center().x, rect.top() + BASE * k + size * 0.24), egui::Align2::CENTER_BOTTOM, self.label(self.sel), egui::FontId::proportional(size), theme::BONE.gamma_multiply(0.07)); }
        // the width the character will take in text
        if let Some(t) = self.thumbs.get(&self.sel) { let (lsb, adv) = self.spacing(self.sel, t.ink); let x0 = rect.left() + (t.ink.0 as f32 - lsb / UNIT) * k; let x1 = x0 + adv / UNIT * k;
            for x in [x0, x1] { if x > rect.left() && x < rect.right() { p.line_segment([pos2(x, rect.top() + 6.0), pos2(x, rect.bottom() - 6.0)], Stroke::new(1.0, theme::TEAL.gamma_multiply(0.45))); } } }
        if let Some(t) = &self.canvas { p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::BONE); }
        if !self.masks.contains_key(&self.sel) && self.pen.is_none() { p.text(pos2(rect.center().x, rect.bottom() - 14.0), egui::Align2::CENTER_BOTTOM, "Draw the character here, sitting on the baseline", egui::FontId::proportional(12.5), theme::BONE3); }
        // which character, and stepping through them
        p.text(rect.left_top() + vec2(10.0, 8.0), egui::Align2::LEFT_TOP, format!("{}   {}", self.label(self.sel), chars::code(self.sel)), egui::FontId::new(13.0, theme::semibold()), theme::BONE2);

        // ---- pointer
        let to_canvas = |q: Pos2| pos2((q.x - rect.left()) / k, (q.y - rect.top()) / k);
        let (pp, ps, down, moves, latest) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Primary), i.pointer.button_pressed(egui::PointerButton::Secondary), i.pointer.primary_down() || i.pointer.secondary_down(),
            i.events.iter().filter_map(|e| match e { egui::Event::PointerMoved(q) => Some(*q), _ => None }).collect::<Vec<Pos2>>(), i.pointer.latest_pos()));
        for e in ctx.input(|i| i.events.clone()) { if let egui::Event::Touch { phase, force, .. } = e { self.pressure = if matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel) { None } else { force }; } }
        let active = self.pen.is_some() || self.moving.is_some();
        if (pp || ps) && resp.hovered() && !active { if let Some(q) = latest { self.press(to_canvas(q), ps); } }
        else if active && down {
            if let Some((orig, from)) = &self.moving { if let Some(q) = latest { let d = to_canvas(q) - *from; let n = shift(orig, d.x.round() as i32, d.y.round() as i32); self.masks.insert(self.sel, n); self.touch(self.sel); } }
            else if moves.is_empty() { if let (Some(q), true) = (latest, self.steady > 0.0) { self.stroke_to(to_canvas(q)); } } else { for q in moves { self.stroke_to(to_canvas(q)); } }
            if self.steady > 0.0 && self.pen.is_some() { ctx.request_repaint(); }
        }
        if active && !down { self.release(); }
        if resp.hovered() || active {
            if let Some(q) = latest { if rect.contains(q) {
                match self.tool { Tool::Fill | Tool::Move => ctx.set_cursor_icon(if self.tool == Tool::Move { egui::CursorIcon::Move } else { egui::CursorIcon::Crosshair }),
                    _ => { ctx.set_cursor_icon(egui::CursorIcon::None); let r = (self.size * 0.5 * k).max(1.5); p.circle_stroke(q, r, Stroke::new(1.0, Color32::from_black_alpha(160))); p.circle_stroke(q, r + 1.0, Stroke::new(1.0, Color32::from_white_alpha(170))); } }
            } }
        }
    }
}

impl Tab for FontTab {
    fn id(&self) -> &'static str { "font" }
    fn title(&self) -> &'static str { "FONT" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = fd::take_many("font_pages") { self.import_pages(paths); }
        if let Some(p) = fd::take("font_fallback") { self.doc.fallback_font = p.display().to_string(); }
        self.rebuild_list(); self.keys(&ctx); self.sync_textures(&ctx);
        egui::Panel::top("font_top").frame(theme::bar_card()).show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("font_left").default_size(266.0).size_range(210.0..=380.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| self.left_panel(ui)));
        egui::Panel::right("font_right").default_size(270.0).size_range(240.0..=380.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| self.right_panel(ui)));
        egui::Panel::bottom("font_preview").default_size(150.0).size_range(90.0..=420.0).resizable(true).frame(theme::card()).show(ui, |ui| self.preview_panel(ui));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas_ui(ui));
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.doc_seen { self.rev += 1; self.doc_seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "B pen, C calligraphy nib, N brush, E eraser, G fill, V move\nRight mouse button - erase (with Fill: remove a blob)\n[ ] - stroke size\nLeft / Right - previous / next character      Shift+arrows - nudge the drawing\nCtrl+Z / Ctrl+Shift+Z - undo / redo      Ctrl+C / Ctrl+V - copy / paste a drawing      Del - clear\nTemplate: export the pages, print at 100% or draw over the PNGs, then import the scans, photos or edited files (or drop them on the window)\nAccents: draw letters and accent marks once, then Build missing accented letters\nLigatures: add letters that join (fi, ->) in the right panel and draw them; they switch in automatically where the font is used\nUndrawn characters: tick \"Fill in from a fallback font\" to borrow anything you did not draw" }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let img = p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"));
        if !img { return false; }
        if self.doc.layouts.is_empty() { notify(Level::Warn, "Export a template from this project first; pictures dropped here are read as filled-in template pages"); return true; }
        self.import_pages(vec![p.to_path_buf()]); true
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.masks.is_empty() && self.doc == Doc::default() { return vec![]; }
        let mut out = vec![("font.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        let mut keys: Vec<&char> = self.masks.keys().collect(); keys.sort_unstable();
        for c in keys { if let Ok(b) = crate::project::png(CELL as u32, CELL as u32, &self.masks[c], image::ExtendedColorType::L8) { out.push((format!("g/{:04X}.png", *c as u32), b)); } }
        out
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1; *self = FontTab { rev, ..FontTab::default() };
        if let Some(d) = entries.get("font.json").and_then(|b| serde_json::from_slice::<Doc>(b).ok()) { self.doc = d; }
        for (name, bytes) in entries {
            let Some(c) = name.strip_prefix("g/").and_then(|n| n.strip_suffix(".png")).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) else { continue };
            let Ok(img) = image::load_from_memory(bytes) else { continue }; let mut g = img.to_luma8();
            if g.dimensions() != (CELL as u32, CELL as u32) { g = image::imageops::resize(&g, CELL as u32, CELL as u32, image::imageops::FilterType::Triangle); }
            self.masks.insert(c, g.into_raw()); self.rev += 1; self.grev.insert(c, self.rev);
        }
        self.doc_seen = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = FontTab { rev, ..FontTab::default() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Export font as .ttf", "ttf"), ("Export font template pages", "template"), ("Import filled template pages", "import"), ("Build missing accented letters", "accents"), ("Clear this character", "clear")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["ttf", "template", "import", "accents", "clear"].iter().find(|t| **t == id) { self.todo.push(t); } }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        // a few strokes so screenshots show a font in progress
        let strokes: [(char, &[(f32, f32)]); 4] = [('A', &[(150.0, 360.0), (256.0, 80.0), (362.0, 360.0)]), ('B', &[(180.0, 360.0), (180.0, 80.0), (300.0, 110.0), (300.0, 200.0), (180.0, 220.0), (330.0, 260.0), (320.0, 350.0), (180.0, 360.0)]), ('a', &[(320.0, 200.0), (220.0, 190.0), (190.0, 290.0), (250.0, 360.0), (320.0, 300.0), (320.0, 190.0), (330.0, 360.0)]), ('o', &[(256.0, 180.0), (190.0, 270.0), (256.0, 360.0), (322.0, 270.0), (256.0, 180.0)])];
        for (c, pts) in strokes { let mut m = vec![0u8; CELL * CELL]; for w in pts.windows(2) { for i in 0..=60 { let t = i as f32 / 60.0; stamp(&mut m, w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t, 17.0, 17.0, 0.0, false); } } self.set_mask(c, Some(m)); }
        let mut m = self.masks[&'A'].clone(); for i in 0..=40 { stamp(&mut m, 200.0 + i as f32 * 2.8, 260.0, 14.0, 14.0, 0.0, false); } self.set_mask('A', Some(m)); self.preview = "A Baobab".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ab_glyph::Font;
    fn line(m: &mut [u8], a: (f32, f32), b: (f32, f32), r: f32) { for i in 0..=80 { let t = i as f32 / 80.0; stamp(m, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, r, 0.0, false); } }
    fn letter_o() -> Vec<u8> { let mut m = vec![0u8; CELL * CELL]; for i in 0..200 { let t = i as f32 / 200.0 * std::f32::consts::TAU; stamp(&mut m, 256.0 + t.cos() * 70.0, 270.0 + t.sin() * 90.0, 16.0, 16.0, 0.0, false); } m }
    #[test] fn drawn_glyphs_become_a_font_that_parses() {
        let mut f = FontTab::default(); f.set_mask('o', Some(letter_o())); let mut l = vec![0u8; CELL * CELL]; line(&mut l, (256.0, 60.0), (256.0, 360.0), 15.0); f.set_mask('l', Some(l));
        let bytes = f.build_font().unwrap(); let font = ab_glyph::FontRef::try_from_slice(&bytes).expect("parses");
        let o = font.outline(font.glyph_id('o')).expect("o has an outline");
        // sits on the baseline (360) with the default side room of 40 units, about 2.5 units per pixel of drawing
        assert!((o.bounds.min.x - 40.0).abs() < 4.0, "{:?}", o.bounds); assert!((o.bounds.max.x - o.bounds.min.x - 172.0 * UNIT).abs() < 8.0, "{:?}", o.bounds);
        // ab_glyph keeps the top in `min.y` and the bottom in `max.y`
        assert!(o.bounds.max.y < 0.0 && o.bounds.max.y > -50.0 && (o.bounds.min.y - 490.0).abs() < 6.0, "{:?}", o.bounds);
        // rasterising shows the counter: ink on the ring, none in the middle
        let g = font.glyph_id('o').with_scale_and_position(200.0, ab_glyph::point(0.0, 160.0)); let og = font.outline_glyph(g).unwrap(); let b = og.px_bounds(); let (w, h) = (b.width() as usize, b.height() as usize); let mut px = vec![0f32; w * h];
        og.draw(|x, y, c| px[y as usize * w + x as usize] = c); assert!(px[h / 2 * w + w / 2] < 0.1, "counter is filled"); assert!(px[h / 2 * w + 3] > 0.8 || px[h / 2 * w + 5] > 0.8, "ring is missing");
        assert!(font.outline(font.glyph_id('l')).is_some()); assert!(font.h_advance_unscaled(font.glyph_id(' ')) == 280.0);
    }
    #[test] fn fallback_and_ligatures_reach_the_font() {
        let mut f = FontTab::default(); f.set_mask('o', Some(letter_o())); f.doc.sets.push("e_smile".into()); assert!(f.add_lig("fi")); assert!(!f.add_lig("fi")); assert!(f.add_lig("->")); assert!(!f.add_lig("x"));
        let (fi, arrow) = (f.doc.ligs[0].cp, f.doc.ligs[1].cp); assert_eq!(fi, '\u{FB01}'); assert_eq!(arrow, '\u{E000}'); f.set_mask(fi, Some(letter_o())); f.rebuild_list();
        assert_eq!(f.label(fi), "fi"); assert_eq!(f.joined("fix"), vec![fi, 'x']); assert!(f.list.contains(&arrow));
        // off: only what was drawn
        let font = ab_glyph::FontVec::try_from_vec(f.build_font().unwrap()).unwrap(); assert_eq!(font.glyph_id('A').0, 0); assert_ne!(font.glyph_id(fi).0, 0);
        // on: the ticked sets come from the built-in faces, the drawing is kept, the undrawn ligature stays out
        f.doc.fallback = true; let bytes = f.build_font().unwrap(); let font = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
        for c in ['A', 'z', '7', '?', 'f', 'i', '\u{1F600}'] { assert_ne!(font.glyph_id(c).0, 0, "{c}"); assert!(font.outline(font.glyph_id(c)).is_some(), "{c}"); }
        assert_eq!(font.glyph_id('Ω').0, 0); assert_eq!(font.glyph_id(arrow).0, 0); assert!(bytes.windows(4).any(|w| w == b"GSUB"));
        let h = font.outline(font.glyph_id('H')).unwrap().bounds; assert!((h.max.y.max(h.min.y) - 700.0).abs() < 3.0);
        f.doc.fallback_all = true; let all = ab_glyph::FontVec::try_from_vec(f.build_font().unwrap()).unwrap(); assert_ne!(all.glyph_id('Ω').0, 0); assert!(all.glyph_count() > 2000);
        if let Ok(p) = std::env::var("KILN_FONT_OUT2") { std::fs::write(p, &bytes).unwrap(); }
    }
    #[test] fn save_and_load_round_trip() {
        let mut f = FontTab::default(); f.set_mask('é', Some(letter_o())); f.doc.name = "Round Trip".into(); f.doc.adj.insert('é', [5, -3]); f.doc.sets.push("west".into());
        let doc = serde_json::to_vec(&f.doc).unwrap(); let png = crate::project::png(CELL as u32, CELL as u32, &f.masks[&'é'], image::ExtendedColorType::L8).unwrap();
        let back: Doc = serde_json::from_slice(&doc).unwrap(); assert_eq!(back, f.doc); assert_eq!(image::load_from_memory(&png).unwrap().to_luma8().into_raw(), f.masks[&'é']);
    }
    #[test] fn fill_needs_a_closed_outline_and_undo_restores() {
        let mut f = FontTab::default(); f.sel = 'o'; f.set_mask('o', Some(letter_o())); f.tool = Tool::Fill;
        f.press(pos2(256.0, 270.0), false); assert!(f.masks[&'o'][270 * CELL + 256] == 255); f.step(true); assert!(f.masks[&'o'][270 * CELL + 256] == 0); f.step(false); assert!(f.masks[&'o'][270 * CELL + 256] == 255);
        let before = f.masks[&'o'].clone(); f.press(pos2(20.0, 20.0), false); assert!(f.masks[&'o'] == before, "an open area was flooded");
    }
    #[test] fn accents_are_built_from_letter_and_mark() {
        let mut f = FontTab::default(); f.doc.sets.push("west".into()); f.doc.sets.push("marks".into());
        let mut e = vec![0u8; CELL * CELL]; line(&mut e, (200.0, 200.0), (300.0, 360.0), 14.0); f.set_mask('e', Some(e)); let mut ac = vec![0u8; CELL * CELL]; line(&mut ac, (240.0, 300.0), (270.0, 270.0), 8.0); f.set_mask('´', Some(ac));
        let mut i = vec![0u8; CELL * CELL]; line(&mut i, (256.0, 220.0), (256.0, 360.0), 12.0); stamp(&mut i, 256.0, 170.0, 13.0, 13.0, 0.0, false); f.set_mask('i', Some(i));
        f.rebuild_list(); assert!(f.build_accents() >= 2); let (eb, ea) = (ink_box(&f.masks[&'e']).unwrap(), ink_box(&f.masks[&'é']).unwrap()); assert!(ea.1 < eb.1 && ea.3 == eb.3, "the mark goes above the letter");
        // í loses the dot of the i: its ink is one stem plus the accent, not three pieces
        let ii = &f.masks[&'í']; assert_eq!(trace::contours(ii, CELL, CELL).len(), 2);
    }
}
