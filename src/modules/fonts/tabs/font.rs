use crate::modules::fonts::key_lists::FONTS;
use crate::modules::{Level, Tab, TabCtx, notify};
use crate::ui::files;
use crate::{gpu::Gpu, theme};
use eframe::{egui, egui_wgpu};
use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[path = "font/bars.rs"]
mod bars;
#[path = "font/canvas.rs"]
mod canvas;
#[path = "font/chars.rs"]
pub mod chars;
#[path = "font/docks.rs"]
mod docks;
#[path = "font/export.rs"]
mod export;
#[path = "font/fallback.rs"]
pub mod fallback;
#[path = "font/find.rs"]
mod find;
#[path = "font/grid.rs"]
mod grid;
#[path = "font/kern.rs"]
mod kern;
#[path = "font/marks.rs"]
mod marks;
#[path = "font/names.rs"]
mod names;
#[path = "font/paper.rs"]
mod paper;
#[path = "font/props.rs"]
mod props;
#[path = "font/sets.rs"]
mod sets;
#[path = "font/sheet.rs"]
pub mod sheet;
#[path = "font/trace.rs"]
pub mod trace;
#[path = "font/ttf.rs"]
pub mod ttf;
#[path = "font/type_test.rs"]
mod type_test;

pub const CELL: usize = 512;
const BASE: f32 = 360.0;
const UNIT: f32 = 2.5;
const THUMB: usize = 128;
const UNDO_MAX: usize = 60;

pub fn new(_g: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(FontTab::default())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Draw,
    Paper,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pen,
    Nib,
    Brush,
    Eraser,
    Fill,
    Move,
}
/// Each tool: its icon, name, id in the key list and what it does.
const TOOLS: [(Tool, &str, &str, &str, &str); 6] = [
    (Tool::Pen, "pen", "Pen", "pen", "Even round line"),
    (Tool::Nib, "nib", "Calligraphy nib", "nib", "Flat angled nib: thick and thin strokes"),
    (Tool::Brush, "brush", "Brush", "brush", "Thins out when you move fast"),
    (Tool::Eraser, "eraser", "Eraser", "eraser", "Rub ink out. The right mouse button erases with any tool"),
    (Tool::Fill, "bucket", "Fill", "fill", "Fill a closed outline. Right-click removes a whole blob"),
    (Tool::Move, "move", "Move", "move", "Drag the whole character. Shift+arrows nudge it"),
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Doc {
    name: String,
    author: String,
    sets: Vec<String>,
    custom: String,
    asc: i16,
    cap: i16,
    xh: i16,
    desc: i16,
    bearing: i16,
    space: i16,
    tracking: i16,
    line_gap: i16,
    adj: BTreeMap<char, [i16; 2]>,
    paper: u8,
    box_size: u8,
    smooth: u8,
    next_batch: u8,
    layouts: Vec<sheet::Layout>,
    fallback: bool,
    fallback_all: bool,
    fallback_font: String,
    ligs: Vec<Lig>,
    kern: kern::Pairs,
    marks: BTreeMap<char, marks::Mark>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Lig {
    seq: String,
    cp: char,
}
const KNOWN_LIGS: [(&str, char); 6] =
    [("ff", '\u{FB00}'), ("fi", '\u{FB01}'), ("fl", '\u{FB02}'), ("ffi", '\u{FB03}'), ("ffl", '\u{FB04}'), ("st", '\u{FB06}')];
impl Default for Doc {
    fn default() -> Self {
        Doc {
            name: "My Font".into(),
            author: String::new(),
            sets: chars::DEFAULT_SETS.iter().map(|s| s.to_string()).collect(),
            custom: String::new(),
            asc: 800,
            cap: 700,
            xh: 480,
            desc: 250,
            bearing: 40,
            space: 280,
            tracking: 0,
            line_gap: 90,
            adj: BTreeMap::new(),
            paper: 0,
            box_size: 1,
            smooth: 1,
            next_batch: 0,
            layouts: vec![],
            fallback: false,
            fallback_all: false,
            fallback_font: String::new(),
            ligs: vec![],
            kern: BTreeMap::new(),
            marks: BTreeMap::new(),
        }
    }
}
impl Doc {
    /// Drops what is set for `c`, for a ligature that is removed: its code may go to another one later.
    fn forget(&mut self, c: char) {
        self.adj.remove(&c);
        self.marks.remove(&c);
        kern::forget(&mut self.kern, c);
    }
}

struct Thumb {
    rev: u64,
    tex: egui::TextureHandle,
    ink: (usize, usize, usize, usize),
}
struct Pen {
    at: Pos2,
    f: f32,
    erase: bool,
}
type Edit = Vec<(char, Option<Vec<u8>>)>;

pub struct FontTab {
    doc: Doc,
    doc_seen: Doc,
    masks: HashMap<char, Vec<u8>>,
    grev: HashMap<char, u64>,
    rev: u64,
    sections: Vec<(String, Vec<char>)>,
    list: Vec<char>,
    sel: char,
    tool: Tool,
    size: f32,
    nib_deg: f32,
    steady: f32,
    cam: crate::ui::canvas2d::View2D,
    fit_k: f32,
    guide_letter: bool,
    pen_pressure: bool,
    pressure: Option<f32>,
    pen: Option<Pen>,
    moving: Option<(Vec<u8>, Pos2)>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    clip: Option<Vec<u8>>,
    canvas: Option<egui::TextureHandle>,
    canvas_for: Option<(char, u64)>,
    thumbs: HashMap<char, Thumb>,
    preview: String,
    preview_px: f32,
    only_missing: bool,
    show: grid::Show,
    faint: bool,
    threshold: f32,
    todo: Vec<&'static str>,
    lig_new: String,
    /// What the grid is searched for.
    find: String,
    /// The characters typed to make kerning pairs with.
    pair_new: String,
    view: View,
}
impl Default for FontTab {
    fn default() -> Self {
        FontTab {
            doc: Doc::default(),
            doc_seen: Doc::default(),
            masks: HashMap::new(),
            grev: HashMap::new(),
            rev: 0,
            sections: vec![],
            list: vec![],
            sel: 'A',
            tool: Tool::Pen,
            size: 34.0,
            nib_deg: 40.0,
            steady: 0.35,
            cam: crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::Center, 1.0, 0.05, 64.0),
            // As the camera starts, so the first frame fits the drawing in its area.
            fit_k: 1.0,
            guide_letter: true,
            pen_pressure: true,
            pressure: None,
            pen: None,
            moving: None,
            undo: vec![],
            redo: vec![],
            clip: None,
            canvas: None,
            canvas_for: None,
            thumbs: HashMap::new(),
            preview: "The quick brown fox jumps over the lazy dog 0123456789".into(),
            preview_px: 48.0,
            only_missing: false,
            show: grid::Show::All,
            faint: false,
            threshold: 0.55,
            todo: vec![],
            lig_new: String::new(),
            find: String::new(),
            pair_new: String::new(),
            view: View::Draw,
        }
    }
}

fn ink_box(m: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (CELL, CELL, 0usize, 0usize);
    for y in 0..CELL {
        let row = &m[y * CELL..(y + 1) * CELL];
        if let Some(a) = row.iter().position(|v| *v > 127) {
            let b = row.iter().rposition(|v| *v > 127).unwrap_or(a);
            x0 = x0.min(a);
            x1 = x1.max(b);
            y0 = y0.min(y);
            y1 = y;
        }
    }
    (x0 <= x1).then_some((x0, y0, x1, y1))
}
fn stamp(m: &mut [u8], cx: f32, cy: f32, rx: f32, ry: f32, ang: f32, erase: bool) {
    let (rx, ry) = (rx.max(0.5), ry.max(0.5));
    let r = rx.max(ry) + 1.5;
    let lim = CELL as i32 - 1;
    let (x0, x1, y0, y1) = (
        ((cx - r).floor() as i32).max(0),
        ((cx + r).ceil() as i32).min(lim),
        ((cy - r).floor() as i32).max(0),
        ((cy + r).ceil() as i32).min(lim),
    );
    let (s, c) = ang.sin_cos();
    let small = rx.min(ry);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let (u, v) = ((dx * c + dy * s) / rx, (dy * c - dx * s) / ry);
            let cov = ((1.0 - (u * u + v * v).sqrt()) * small + 0.5).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let a = (cov * 255.0) as u8;
            let p = &mut m[y as usize * CELL + x as usize];
            *p = if erase { (*p).min(255 - a) } else { (*p).max(a) };
        }
    }
}
fn flood(m: &mut [u8], x: usize, y: usize, erase: bool) -> bool {
    let inside = |v: u8| (v > 127) == erase;
    if !inside(m[y * CELL + x]) {
        return true;
    }
    let mut seen = vec![false; CELL * CELL];
    let mut stack = vec![(x, y)];
    let mut found = vec![];
    seen[y * CELL + x] = true;
    while let Some((x, y)) = stack.pop() {
        if !erase && (x == 0 || y == 0 || x == CELL - 1 || y == CELL - 1) {
            return false;
        }
        found.push(y * CELL + x);
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= CELL as i32 || ny >= CELL as i32 {
                continue;
            }
            let k = ny as usize * CELL + nx as usize;
            if !seen[k] && inside(m[k]) {
                seen[k] = true;
                stack.push((nx as usize, ny as usize));
            }
        }
    }
    for k in found {
        m[k] = if erase { 0 } else { 255 };
    }
    if erase {
        for _ in 0..2 {
            let old = m.to_vec();
            for y in 1..CELL - 1 {
                for x in 1..CELL - 1 {
                    let k = y * CELL + x;
                    if old[k] > 0 && old[k] <= 127 && seen.get(k).is_some() && [k - 1, k + 1, k - CELL, k + CELL].iter().any(|n| seen[*n]) {
                        m[k] = 0;
                        seen[k] = true;
                    }
                }
            }
        }
    }
    true
}
fn shift(m: &[u8], dx: i32, dy: i32) -> Vec<u8> {
    let mut out = vec![0u8; CELL * CELL];
    let n = CELL as i32;
    for y in 0..n {
        let sy = y - dy;
        if sy < 0 || sy >= n {
            continue;
        }
        for x in 0..n {
            let sx = x - dx;
            if sx >= 0 && sx < n {
                out[(y * n + x) as usize] = m[(sy * n + sx) as usize];
            }
        }
    }
    out
}
fn strip_dot(m: &mut [u8]) {
    let Some((_, y0, _, y1)) = ink_box(m) else { return };
    let empty = |y: usize| m[y * CELL..(y + 1) * CELL].iter().all(|v| *v <= 127);
    if let Some(gap) = (y0..y1).rev().find(|y| empty(*y)) {
        for v in &mut m[..gap * CELL] {
            *v = 0;
        }
    }
}
fn compose(base: &[u8], mark: &[u8], place: chars::Place) -> Option<Vec<u8>> {
    let (bx0, by0, bx1, _) = ink_box(base)?;
    let (mx0, my0, mx1, my1) = ink_box(mark)?;
    let (mw, mh) = ((mx1 - mx0 + 1) as i32, (my1 - my0 + 1) as i32);
    let mid = (bx0 + bx1 + 1) as i32 / 2;
    let gap = 18;
    let (tx, ty) = match place {
        chars::Place::Above => (mid - mw / 2, by0 as i32 - gap - mh),
        chars::Place::AboveLeft => (bx0 as i32 - mw * 3 / 4, by0 as i32),
        chars::Place::Below => (mid - mw / 2, BASE as i32 - 6),
        chars::Place::BelowRight => (bx1 as i32 + 1 - mw, BASE as i32 - 6),
    };
    let (tx, ty) = (tx.clamp(0, (CELL as i32 - mw).max(0)), ty.clamp(0, (CELL as i32 - mh).max(0)));
    let mut out = base.to_vec();
    for y in 0..mh {
        for x in 0..mw {
            let (sx, sy, dx, dy) = (mx0 as i32 + x, my0 as i32 + y, tx + x, ty + y);
            if dx < CELL as i32 && dy < CELL as i32 {
                let d = &mut out[dy as usize * CELL + dx as usize];
                *d = (*d).max(mark[sy as usize * CELL + sx as usize]);
            }
        }
    }
    Some(out)
}
fn thumb_image(m: &[u8]) -> egui::ColorImage {
    let k = CELL / THUMB;
    let mut px = Vec::with_capacity(THUMB * THUMB);
    for y in 0..THUMB {
        for x in 0..THUMB {
            let mut s = 0u32;
            for yy in 0..k {
                for xx in 0..k {
                    s += m[(y * k + yy) * CELL + x * k + xx] as u32;
                }
            }
            let a = (s / (k * k) as u32) as u8;
            px.push(Color32::from_rgba_premultiplied(a, a, a, a));
        }
    }
    egui::ColorImage::new([THUMB, THUMB], px)
}
fn full_image(m: Option<&Vec<u8>>) -> egui::ColorImage {
    match m {
        Some(m) => egui::ColorImage::new([CELL, CELL], m.iter().map(|a| Color32::from_rgba_premultiplied(*a, *a, *a, *a)).collect()),
        None => egui::ColorImage::filled([CELL, CELL], Color32::TRANSPARENT),
    }
}
fn slug(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "font".into() } else { s }
}

impl FontTab {
    fn touch(&mut self, c: char) {
        self.rev += 1;
        self.grev.insert(c, self.rev);
    }
    fn checkpoint(&mut self, chars: &[char]) {
        let e: Edit = chars.iter().map(|c| (*c, self.masks.get(c).cloned())).collect();
        self.undo.push(e);
        if self.undo.len() > UNDO_MAX {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    fn set_mask(&mut self, c: char, m: Option<Vec<u8>>) {
        match m {
            Some(m) if m.iter().any(|v| *v > 0) => {
                self.masks.insert(c, m);
            }
            _ => {
                self.masks.remove(&c);
            }
        }
        self.touch(c);
    }
    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(e) = from.pop() else { return };
        let now: Edit = e.iter().map(|(c, _)| (*c, self.masks.get(c).cloned())).collect();
        to.push(now);
        if let Some((c, _)) = e.first() {
            if e.len() == 1 {
                self.sel = *c;
            }
        }
        for (c, m) in e {
            self.set_mask(c, m);
        }
    }
    fn rebuild_list(&mut self) {
        let mut seen: HashSet<char> = HashSet::new();
        let mut out: Vec<(String, Vec<char>)> = vec![];
        let ok = |c: &char| !c.is_whitespace() && !c.is_control();
        for s in chars::SETS {
            if self.doc.sets.iter().any(|x| x == s.id) {
                let v: Vec<char> = s.chars.chars().filter(|c| seen.insert(*c)).collect();
                if !v.is_empty() {
                    out.push((s.name.to_string(), v));
                }
            }
        }
        let extra: Vec<char> = self.doc.custom.chars().filter(ok).filter(|c| seen.insert(*c)).collect();
        if !extra.is_empty() {
            out.push(("Extra characters".into(), extra));
        }
        let ligs: Vec<char> = self.doc.ligs.iter().map(|l| l.cp).filter(|c| seen.insert(*c)).collect();
        if !ligs.is_empty() {
            out.push(("Ligatures".into(), ligs));
        }
        let mut rest: Vec<char> = self.masks.keys().copied().filter(|c| seen.insert(*c)).collect();
        rest.sort_unstable();
        if !rest.is_empty() {
            out.push(("Drawn, not in a set".into(), rest));
        }
        self.list = out.iter().flat_map(|s| s.1.iter().copied()).collect();
        self.sections = out;
        if !self.list.contains(&self.sel) {
            if let Some(c) = self.list.first() {
                self.sel = *c;
            }
        }
    }
    fn label(&self, c: char) -> String {
        self.doc.ligs.iter().find(|l| l.cp == c).map_or_else(|| c.to_string(), |l| l.seq.clone())
    }
    fn add_lig(&mut self, seq: &str) -> bool {
        let seq: String = seq.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
        let n = seq.chars().count();
        if !(2..=8).contains(&n) {
            notify(Level::Warn, "A ligature joins 2 to 8 characters, for example fi or ->");
            return false;
        }
        if self.doc.ligs.iter().any(|l| l.seq == seq) {
            return false;
        }
        if self.doc.ligs.len() >= 400 {
            notify(Level::Warn, "That is the most ligatures one font can hold here (400)");
            return false;
        }
        let used = |c: char| self.doc.ligs.iter().any(|l| l.cp == c) || self.masks.contains_key(&c) || self.doc.custom.contains(c);
        let cp = KNOWN_LIGS
            .iter()
            .find(|k| k.0 == seq)
            .map(|k| k.1)
            .filter(|c| !used(*c))
            .or_else(|| (0xE000u32..0xF800).filter_map(char::from_u32).find(|c| !used(*c)));
        let Some(cp) = cp else { return false };
        self.doc.ligs.push(Lig { seq, cp });
        self.sel = cp;
        true
    }
    fn joined(&self, text: &str) -> Vec<char> {
        let src: Vec<char> = text.chars().collect();
        let ligs: Vec<(Vec<char>, char)> =
            self.doc.ligs.iter().filter(|l| self.masks.contains_key(&l.cp)).map(|l| (l.seq.chars().collect(), l.cp)).collect();
        let (mut out, mut i) = (Vec::with_capacity(src.len()), 0);
        while i < src.len() {
            match ligs.iter().filter(|l| src[i..].starts_with(&l.0)).max_by_key(|l| l.0.len()) {
                Some(l) => {
                    out.push(l.1);
                    i += l.0.len();
                }
                None => {
                    out.push(src[i]);
                    i += 1;
                }
            }
        }
        out
    }
    fn sync_textures(&mut self, ctx: &egui::Context) {
        self.thumbs.retain(|c, _| self.masks.contains_key(c));
        for (c, m) in &self.masks {
            let r = self.grev.get(c).copied().unwrap_or(0);
            if self.thumbs.get(c).is_some_and(|t| t.rev == r) {
                continue;
            }
            let Some(ink) = ink_box(m) else {
                self.thumbs.remove(c);
                continue;
            };
            let img = thumb_image(m);
            match self.thumbs.get_mut(c) {
                Some(t) => {
                    t.tex.set(img, egui::TextureOptions::LINEAR);
                    t.rev = r;
                    t.ink = ink;
                }
                None => {
                    let tex = ctx.load_texture(format!("font_thumb_{}", *c as u32), img, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(*c, Thumb { rev: r, tex, ink });
                }
            }
        }
        let key = (self.sel, self.grev.get(&self.sel).copied().unwrap_or(0));
        if self.canvas_for != Some(key) || self.canvas.is_none() {
            let img = full_image(self.masks.get(&self.sel));
            match &mut self.canvas {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.canvas = Some(ctx.load_texture("font_canvas", img, egui::TextureOptions::LINEAR)),
            }
            self.canvas_for = Some(key);
        }
    }
    fn guides(&self) -> sheet::Guides {
        let d = &self.doc;
        [BASE - d.asc as f32 / UNIT, BASE - d.cap as f32 / UNIT, BASE - d.xh as f32 / UNIT, BASE, BASE + d.desc as f32 / UNIT]
    }
    fn spacing(&self, c: char, ink: (usize, usize, usize, usize)) -> (f32, f32) {
        let a = self.doc.adj.get(&c).copied().unwrap_or([0, 0]);
        let lsb = (self.doc.bearing + a[0]) as f32;
        (lsb, (lsb + (ink.2 - ink.0 + 1) as f32 * UNIT + (self.doc.bearing + a[1] + self.doc.tracking) as f32).max(0.0))
    }
    /// The mark on `c`. One that is not drawn has none: it counts as empty.
    fn mark(&self, c: char) -> Option<marks::Mark> {
        self.doc.marks.get(&c).copied().filter(|_| self.masks.contains_key(&c))
    }
    fn drawn(&self, chars: &[char]) -> usize {
        chars.iter().filter(|c| self.masks.contains_key(c)).count()
    }

    fn outline(&self, c: char, m: &[u8]) -> Option<ttf::Glyph> {
        let ink = ink_box(m)?;
        let (lsb, adv) = self.spacing(c, ink);
        let rounds = self.doc.smooth.min(4) as usize;
        let mut contours = vec![];
        for mut pts in trace::contours(m, CELL, CELL) {
            if trace::area2(&pts).abs() < 24.0 {
                continue;
            }
            for _ in 0..rounds {
                pts = trace::relax(&pts);
            }
            let poly = crate::util::geom::simplify_loop(&pts, 0.4 + 0.15 * rounds as f32);
            let mut out: Vec<ttf::Pt> = vec![];
            for (x, y, on) in trace::fit(&poly, 50.0, 14.0) {
                let p = ttf::Pt {
                    x: ((x - ink.0 as f32) * UNIT + lsb).round().clamp(-16000.0, 16000.0) as i16,
                    y: ((BASE - y) * UNIT).round().clamp(-16000.0, 16000.0) as i16,
                    on,
                };
                match out.last_mut() {
                    Some(l) if l.x == p.x && l.y == p.y => l.on |= p.on,
                    _ => out.push(p),
                }
            }
            if out.len() > 3 && out[0].x == out[out.len() - 1].x && out[0].y == out[out.len() - 1].y {
                let l = out.pop().map_or(false, |l| l.on);
                out[0].on |= l;
            }
            if out.len() >= 3 {
                contours.push(out);
            }
        }
        (!contours.is_empty()).then(|| ttf::Glyph { ch: c, advance: adv.round().min(60000.0) as u16, contours })
    }
    fn build_font(&self) -> anyhow::Result<Vec<u8>> {
        use rayon::prelude::*;
        let all: Vec<(&char, &Vec<u8>)> = self.masks.iter().collect();
        let mut glyphs: Vec<ttf::Glyph> = all.par_iter().filter_map(|(c, m)| self.outline(**c, m)).collect();
        if glyphs.is_empty() {
            return Err(anyhow::anyhow!("Nothing to export yet: draw a character first, or import a filled-in template"));
        }
        let space = (self.doc.space + self.doc.tracking).max(0) as u16;
        for c in [' ', '\u{a0}'] {
            if !glyphs.iter().any(|g| g.ch == c) {
                glyphs.push(ttf::Glyph { ch: c, advance: space, contours: vec![] });
            }
        }
        let d = &self.doc;
        if d.fallback {
            let have: HashSet<char> = glyphs.iter().map(|g| g.ch).collect();
            let extra = self.fallback_glyphs(&have);
            if !extra.is_empty() {
                notify(
                    Level::Info,
                    format!(
                        "{} undrawn {} filled in from the fallback font",
                        extra.len(),
                        if extra.len() == 1 { "character was" } else { "characters were" }
                    ),
                );
            }
            glyphs.extend(extra);
        }
        let ligs: Vec<(Vec<char>, char)> = d.ligs.iter().map(|l| (l.seq.chars().collect(), l.cp)).collect();
        Ok(ttf::build(
            &ttf::Info {
                family: &d.name,
                author: &d.author,
                ascender: d.asc,
                descender: -d.desc,
                line_gap: d.line_gap,
                cap_height: d.cap,
                x_height: d.xh,
            },
            glyphs,
            &ligs,
            &kern::list(&d.kern),
        ))
    }
    fn fallback_glyphs(&self, have: &HashSet<char>) -> Vec<ttf::Glyph> {
        use rayon::prelude::*;
        let d = &self.doc;
        let (cap, em) = (d.cap as f32, (d.asc + d.desc) as f32);
        let mut srcs: Vec<fallback::Source> = vec![];
        if !d.fallback_font.is_empty() {
            match std::fs::read(&d.fallback_font).ok().and_then(|b| ab_glyph::FontArc::try_from_vec(b).ok()) {
                Some(f) => srcs.push(fallback::Source::new(f, cap, em)),
                None => notify(Level::Warn, format!("Could not read the fallback font {}; the built-in one was used", d.fallback_font)),
            }
        }
        let own = srcs.len();
        srcs.extend(fallback::builtin_faces().into_iter().map(|f| fallback::Source::new(f, cap, em)));
        let mut want: Vec<char> = if d.fallback_all {
            srcs.iter().enumerate().filter(|(i, _)| *i <= own || *i == own + 2).flat_map(|(_, s)| s.chars()).collect()
        } else {
            self.list.iter().copied().chain(d.ligs.iter().flat_map(|l| l.seq.chars())).collect()
        };
        want.sort_unstable();
        want.dedup();
        want.retain(|c| !have.contains(c) && !c.is_control() && !d.ligs.iter().any(|l| l.cp == *c));
        want.truncate(60000usize.saturating_sub(have.len()));
        want.par_iter().filter_map(|c| srcs.iter().find_map(|s| s.glyph(*c, d.tracking))).collect()
    }
    fn export_font(&mut self) {
        match self.build_font() {
            Ok(bytes) => {
                let name = format!("{}.ttf", slug(&self.doc.name));
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new().set_title("Export font").add_filter("TrueType font", &["ttf"]).set_file_name(name)
                    },
                    bytes,
                );
            }
            Err(e) => notify(Level::Warn, format!("{e:#}")),
        }
    }
    fn export_template(&mut self) {
        let list: Vec<char> = self.list.iter().copied().filter(|c| !self.only_missing || !self.masks.contains_key(c)).collect();
        if list.is_empty() {
            notify(
                Level::Warn,
                if self.only_missing {
                    "Every character is already drawn. Untick \"Only characters not drawn yet\" to print them all"
                } else {
                    "Turn on a character set first"
                },
            );
            return;
        }
        let layout = sheet::paginate(&list, self.doc.paper, sheet::BOXES[(self.doc.box_size as usize).min(2)].1, self.doc.next_batch);
        self.doc.next_batch = (self.doc.next_batch + 1) & 7;
        self.doc.layouts.retain(|l| l.batch != layout.batch);
        self.doc.layouts.push(layout.clone());
        let (name, guides, faint) = (self.doc.name.clone(), self.guides(), self.faint);
        let labels: HashMap<char, String> = self.doc.ligs.iter().map(|l| (l.cp, l.seq.clone())).collect();
        files::save_into(
            || crate::ui::files::Dialog::new().set_title("Where should the template folder go?"),
            move |chosen| {
                let dir = chosen.join(format!("{}-template", slug(&name)));
                std::fs::create_dir_all(&dir).map_err(|e| anyhow::anyhow!("Could not make {}: {e}", dir.display()))?;
                let g = sheet::grid(layout.paper, layout.cell);
                for p in 0..layout.pages.len() {
                    let png = crate::imgfmt::png(
                        g.w,
                        g.h,
                        &sheet::render(&layout, p, &name, &guides, faint, &labels),
                        image::ExtendedColorType::Rgb8,
                    )?;
                    let f = dir.join(format!("{}-template-{:02}.png", slug(&name), p + 1));
                    std::fs::write(&f, png).map_err(|e| anyhow::anyhow!("Could not write {}: {e}", f.display()))?;
                }
                Ok(format!(
                    "Saved {} template {} in one folder: {}. Print at 100% (no scaling), or draw over them in any paint program",
                    layout.pages.len(),
                    if layout.pages.len() == 1 { "page" } else { "pages" },
                    dir.display()
                ))
            },
        );
    }
    fn import_pages(&mut self, mut paths: Vec<std::path::PathBuf>) {
        paths.sort();
        let (mut total, mut touched): (usize, Vec<char>) = (0, vec![]);
        let mut edit: Edit = vec![];
        for (i, p) in paths.iter().enumerate() {
            let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
            let img = match crate::imgfmt::open(p) {
                Ok(i) => i.to_rgba8(),
                Err(e) => {
                    notify(Level::Error, format!("Could not open {name}: {e}"));
                    continue;
                }
            };
            let stem = p.file_stem().map_or(String::new(), |n| n.to_string_lossy().to_string());
            let digits: String = stem.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
            let hint = digits.parse::<usize>().ok().filter(|n| *n >= 1).map_or(i, |n| n - 1);
            match sheet::read(&img, &self.doc.layouts, hint, self.threshold) {
                Ok(r) => {
                    if !r.aligned {
                        notify(
                            Level::Warn,
                            format!("{name}: the corner squares were not found, so the picture was read as the whole page {}", r.page + 1),
                        );
                    }
                    if r.glyphs.is_empty() {
                        notify(
                            Level::Warn,
                            format!(
                                "{name}: no drawing found in the boxes of page {}. If the ink is faint, raise \"Pick up faint ink\"",
                                r.page + 1
                            ),
                        );
                    }
                    total += r.glyphs.len();
                    for (c, m) in r.glyphs {
                        if !touched.contains(&c) {
                            edit.push((c, self.masks.get(&c).cloned()));
                            touched.push(c);
                        }
                        self.set_mask(c, Some(m));
                    }
                }
                Err(e) => notify(Level::Error, format!("{name}: {e}")),
            }
        }
        if !edit.is_empty() {
            self.undo.push(edit);
            if self.undo.len() > UNDO_MAX {
                self.undo.remove(0);
            }
            self.redo.clear();
            if let Some(c) = touched.first() {
                self.sel = *c;
            }
            self.view = View::Draw;
            notify(
                Level::Success,
                format!("Imported {total} {} (Ctrl+Z undoes the import)", if total == 1 { "character" } else { "characters" }),
            );
        }
    }
    fn build_accents(&mut self) -> usize {
        let mut made: Vec<(char, Vec<u8>)> = vec![];
        for &c in &self.list {
            if self.masks.contains_key(&c) {
                continue;
            }
            let Some((base, mark, place)) = chars::decompose(c) else { continue };
            let above = matches!(place, chars::Place::Above);
            let dotless = match base {
                'i' if above => Some('ı'),
                _ => None,
            };
            let Some(mk) = self.masks.get(&mark) else { continue };
            let b = match dotless.and_then(|d| self.masks.get(&d)) {
                Some(b) => b.clone(),
                None => {
                    let Some(b) = self.masks.get(&base) else { continue };
                    let mut b = b.clone();
                    if above && matches!(base, 'i' | 'j') {
                        strip_dot(&mut b);
                    }
                    b
                }
            };
            if let Some(m) = compose(&b, mk, place) {
                made.push((c, m));
            }
        }
        let n = made.len();
        if n == 0 {
            return 0;
        }
        let cs: Vec<char> = made.iter().map(|m| m.0).collect();
        self.checkpoint(&cs);
        for (c, m) in made {
            self.set_mask(c, Some(m));
        }
        n
    }
    fn run(&mut self, what: &str) {
        match what {
            "ttf" => self.export_font(),
            "template" => self.export_template(),
            "import" => files::pick_many("font_pages", || {
                crate::ui::files::Dialog::new()
                    .set_title("Filled-in template pages (scans, photos or edited PNGs)")
                    .add_filter("Images", &crate::imgfmt::EXTS)
            }),
            "fallback" => files::pick("font_fallback", || {
                crate::ui::files::Dialog::new().set_title("Fallback font").add_filter("Fonts", &["ttf", "otf", "ttc"])
            }),
            "accents" => {
                let n = self.build_accents();
                if n == 0 {
                    notify(
                        Level::Warn,
                        "Nothing to build. Draw the base letters and the accent marks first (turn on the \"Accent marks\" set), and turn on a set with accented letters",
                    );
                } else {
                    notify(
                        Level::Success,
                        format!(
                            "Built {n} accented {}. Each one can be touched up like any other character",
                            if n == 1 { "letter" } else { "letters" }
                        ),
                    );
                }
            }
            "undo" => self.step(true),
            "redo" => self.step(false),
            "clear" => {
                if self.masks.contains_key(&self.sel) {
                    self.checkpoint(&[self.sel]);
                    self.set_mask(self.sel, None);
                }
            }
            "copy" => {
                self.clip = self.masks.get(&self.sel).cloned();
            }
            "paste" => {
                if let Some(m) = self.clip.clone() {
                    self.checkpoint(&[self.sel]);
                    self.set_mask(self.sel, Some(m));
                }
            }
            _ => {}
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() {
            return;
        }
        use egui::{Key, Modifiers as M};
        let hit = |m: M, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(M::COMMAND | M::SHIFT, Key::Z) || hit(M::COMMAND, Key::Y) {
            self.step(false);
        } else if hit(M::COMMAND, Key::Z) {
            self.step(true);
        }
        let (copy, paste) = ctx.input(|i| {
            (i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))
        });
        if copy {
            self.run("copy");
        }
        if paste {
            self.run("paste");
        }
        let on = |id: &str| FONTS.take(ctx, id);
        if self.view == View::Paper {
            if on("draw") {
                self.view = View::Draw;
            }
            return;
        }
        // The nudges first: a plain arrow would also answer to Shift with it.
        for (dx, dy, id) in [(-4, 0, "nudge_left"), (4, 0, "nudge_right"), (0, -4, "nudge_up"), (0, 4, "nudge_down")] {
            if on(id) {
                if let Some(m) = self.masks.get(&self.sel) {
                    let n = shift(m, dx, dy);
                    self.checkpoint(&[self.sel]);
                    self.set_mask(self.sel, Some(n));
                }
            }
        }
        let at = self.list.iter().position(|c| *c == self.sel).unwrap_or(0);
        if on("next") {
            if let Some(c) = self.list.get(at + 1) {
                self.sel = *c;
            }
        }
        if on("previous") && at > 0 {
            self.sel = self.list[at - 1];
        }
        if on("clear") {
            self.run("clear");
        }
        for (t, _, _, id, _) in TOOLS {
            if on(id) {
                self.tool = t;
            }
        }
        if on("smaller") {
            self.size = (self.size / 1.15).max(4.0);
        }
        if on("bigger") {
            self.size = (self.size * 1.15).min(160.0);
        }
    }
    fn nib(&self, pen: &Pen) -> (f32, f32, f32) {
        let press = match (self.pen_pressure, self.pressure) {
            (true, Some(p)) => 0.3 + 0.7 * p.clamp(0.0, 1.0),
            _ => 1.0,
        };
        let r = self.size * 0.5 * press;
        if pen.erase || self.tool == Tool::Eraser {
            return (r, r, 0.0);
        }
        match self.tool {
            Tool::Nib => (r, r * 0.22, -self.nib_deg.to_radians()),
            Tool::Brush => (r * pen.f, r * pen.f, 0.0),
            _ => (r, r, 0.0),
        }
    }
    fn stroke_to(&mut self, target: Pos2) {
        let Some(mut pen) = self.pen.take() else { return };
        let next = pen.at + (target - pen.at) * (1.0 - self.steady * 0.85);
        let d = next - pen.at;
        let len = d.length();
        if self.tool == Tool::Brush {
            let want = (1.3 - len / (self.size * 0.9).max(1.0)).clamp(0.3, 1.0);
            pen.f += (want - pen.f) * 0.35;
        }
        let (rx, ry, ang) = self.nib(&pen);
        let erase = pen.erase || self.tool == Tool::Eraser;
        let m = self.masks.entry(self.sel).or_insert_with(|| vec![0; CELL * CELL]);
        let n = (len / (rx.min(ry) * 0.35).max(0.6)).ceil().max(1.0) as usize;
        for i in 1..=n {
            let q = pen.at + d * (i as f32 / n as f32);
            stamp(m, q.x, q.y, rx, ry, ang, erase);
        }
        pen.at = next;
        self.pen = Some(pen);
        self.touch(self.sel);
    }
    fn press(&mut self, at: Pos2, secondary: bool) {
        let c = self.sel;
        let inside = at.x >= 0.0 && at.y >= 0.0 && at.x < CELL as f32 && at.y < CELL as f32;
        match self.tool {
            Tool::Fill => {
                if !inside {
                    return;
                }
                let Some(m) = self.masks.get(&c).cloned() else { return };
                let mut n = m;
                if flood(&mut n, at.x as usize, at.y as usize, secondary) {
                    self.checkpoint(&[c]);
                    self.set_mask(c, Some(n));
                } else {
                    notify(Level::Warn, "That area is open, so the fill would spill everywhere. Close the outline first");
                }
            }
            Tool::Move if !secondary => {
                if let Some(m) = self.masks.get(&c).cloned() {
                    self.checkpoint(&[c]);
                    self.moving = Some((m, at));
                }
            }
            _ => {
                self.checkpoint(&[c]);
                self.pen = Some(Pen { at, f: if self.tool == Tool::Brush { 0.45 } else { 1.0 }, erase: secondary });
                if let Some(pen) = &self.pen {
                    let (rx, ry, ang) = self.nib(pen);
                    let erase = pen.erase || self.tool == Tool::Eraser;
                    let m = self.masks.entry(c).or_insert_with(|| vec![0; CELL * CELL]);
                    stamp(m, at.x, at.y, rx, ry, ang, erase);
                }
                self.touch(c);
            }
        }
    }
    fn release(&mut self) {
        self.moving = None;
        if self.pen.take().is_some() {
            let c = self.sel;
            if self.masks.get(&c).is_some_and(|m| m.iter().all(|v| *v == 0)) {
                self.masks.remove(&c);
            }
            self.touch(c);
        }
    }

    fn buildable(&self) -> usize {
        self.list
            .iter()
            .filter(|c| !self.masks.contains_key(c))
            .filter_map(|c| chars::decompose(*c))
            .filter(|(b, m, p)| {
                self.masks.contains_key(m)
                    && (self.masks.contains_key(b) || (*b == 'i' && matches!(p, chars::Place::Above) && self.masks.contains_key(&'ı')))
            })
            .count()
    }
}

impl Tab for FontTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.step(!redo);
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        self.build_font().ok().map(|b| vec![crate::auto_export::ForgeFile::new("fonts", format!("{stem}.ttf"), b)]).unwrap_or_default()
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        if self.masks.is_empty() {
            return vec![];
        }
        let (doc, masks, list) = (self.doc.clone(), self.masks.clone(), self.list.clone());
        let n = masks.len();
        let file = format!("{}.ttf", slug(&self.doc.name));
        let name = self.doc.name.clone();
        let files = std::sync::Arc::new(move || {
            let mut t = FontTab::default();
            t.doc = doc.clone();
            t.masks = masks.clone();
            t.list = list.clone();
            match t.build_font() {
                Ok(b) => vec![(file.clone(), b)],
                Err(_) => vec![],
            }
        });
        vec![crate::project::assets::Provided {
            source: "fonts".into(),
            kind: crate::project::assets::Kind::Other,
            name: format!("Font {name}"),
            detail: crate::pl(format!("{n} drawn character(s)")),
            files,
        }]
    }
    fn id(&self) -> &'static str {
        "font"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.menu_rows(ui);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = files::take_many("font_pages") {
            self.import_pages(paths);
        }
        if let Some(p) = files::take("font_fallback") {
            self.doc.fallback_font = p.display().to_string();
        }
        self.rebuild_list();
        self.keys(&ctx);
        self.sync_textures(&ctx);
        self.status(ui);
        self.docks_ui(ui);
        crate::ui::open_items::files(ui, "font");
        self.draw_bar(ui);
        match self.view {
            View::Draw => {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas_ui(ui));
            }
            View::Paper => {
                let frame = egui::Frame::new().inner_margin(egui::Margin::same(theme::size::GAP_L as i8));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| self.paper_view(ui));
            }
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.doc != self.doc_seen {
            self.rev += 1;
            self.doc_seen = self.doc.clone();
        }
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let img = p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e));
        if !img {
            return false;
        }
        if self.doc.layouts.is_empty() {
            notify(Level::Warn, "Export a template from this project first; pictures dropped here are read as filled-in template pages");
            return true;
        }
        self.import_pages(vec![p.to_path_buf()]);
        true
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.masks.is_empty() && self.doc == Doc::default() {
            return vec![];
        }
        let mut out = vec![("font.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        let mut keys: Vec<&char> = self.masks.keys().collect();
        keys.sort_unstable();
        for c in keys {
            if let Ok(b) = crate::imgfmt::png(CELL as u32, CELL as u32, &self.masks[c], image::ExtendedColorType::L8) {
                out.push((format!("g/{:04X}.png", *c as u32), b));
            }
        }
        out
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = FontTab { rev, ..FontTab::default() };
        if let Some(d) = entries.get("font.json").and_then(|b| serde_json::from_slice::<Doc>(b).ok()) {
            self.doc = d;
        }
        for (name, bytes) in entries {
            let Some(c) = name
                .strip_prefix("g/")
                .and_then(|n| n.strip_suffix(".png"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .and_then(char::from_u32)
            else {
                continue;
            };
            let Ok(img) = crate::imgfmt::load(bytes) else { continue };
            let mut g = img.to_luma8();
            if g.dimensions() != (CELL as u32, CELL as u32) {
                g = image::imageops::resize(&g, CELL as u32, CELL as u32, image::imageops::FilterType::Triangle);
            }
            self.masks.insert(c, g.into_raw());
            self.rev += 1;
            self.grev.insert(c, self.rev);
        }
        self.doc_seen = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = FontTab { rev, ..FontTab::default() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Export font as .ttf", "ttf"),
            ("Export font template pages", "template"),
            ("Import filled template pages", "import"),
            ("Build missing accented letters", "accents"),
            ("Clear this character", "clear"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["ttf", "template", "import", "accents", "clear"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let strokes: [(char, &[(f32, f32)]); 4] = [
            ('A', &[(150.0, 360.0), (256.0, 80.0), (362.0, 360.0)]),
            (
                'B',
                &[
                    (180.0, 360.0),
                    (180.0, 80.0),
                    (300.0, 110.0),
                    (300.0, 200.0),
                    (180.0, 220.0),
                    (330.0, 260.0),
                    (320.0, 350.0),
                    (180.0, 360.0),
                ],
            ),
            ('a', &[(320.0, 200.0), (220.0, 190.0), (190.0, 290.0), (250.0, 360.0), (320.0, 300.0), (320.0, 190.0), (330.0, 360.0)]),
            ('o', &[(256.0, 180.0), (190.0, 270.0), (256.0, 360.0), (322.0, 270.0), (256.0, 180.0)]),
        ];
        for (c, pts) in strokes {
            let mut m = vec![0u8; CELL * CELL];
            for w in pts.windows(2) {
                for i in 0..=60 {
                    let t = i as f32 / 60.0;
                    stamp(&mut m, w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t, 17.0, 17.0, 0.0, false);
                }
            }
            self.set_mask(c, Some(m));
        }
        let mut m = self.masks[&'A'].clone();
        for i in 0..=40 {
            stamp(&mut m, 200.0 + i as f32 * 2.8, 260.0, 14.0, 14.0, 0.0, false);
        }
        self.set_mask('A', Some(m));
        kern::add(&mut self.doc.kern, 'A', "Bao".chars());
        for by in self.doc.kern.values_mut().flat_map(|after| after.values_mut()) {
            *by = -18;
        }
        self.doc.marks = BTreeMap::from([('A', marks::Mark::Checked), ('a', marks::Mark::Redraw)]);
        self.preview = "A Baobab".into();
        self.view = match crate::dev_env("KILN_SHOT_FONT_VIEW").as_deref() {
            Ok("paper") => View::Paper,
            _ => View::Draw,
        };
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/fonts/tabs/font/tests.rs"]
mod tests;
