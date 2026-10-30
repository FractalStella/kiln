//! PATTERNS: DESIGN (pixel motif editor with symmetry, wrap-around drawing and live GPU tiling) and GENERATE (parametric seamless patterns, motif scatter, texture filters).
use super::*;
use crate::texgen::{anim::QuickOpts, defs::{self, FilterDef, Group}, cube::{CubeOpts, CubePreview}, ui::{self, AnimPanel, FlipSettings, PrevOpts, Preview, SharedGpu, Thumbs, Vals}, Family, Lab, LabTex};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { Box::new(PatternsTab::new(gpu, rs)) }

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] enum Mode { Design, Generate }
#[derive(Clone, Copy, PartialEq, Eq)] enum Tool { Pencil, Soft, Eraser, Fill, Recolor, Line, Rect, Ellipse, Stamp, Spray, Dither, Hatch, Shade, Smudge, Picker }
/// (tool, label, key, what it does)
const TOOLS: &[(Tool, &str, char, &str)] = &[
    (Tool::Pencil, "Pencil", 'B', "Hard pixels in the primary colour (right mouse: secondary)"), (Tool::Soft, "Airbrush", 'A', "Soft round brush that builds up colour with a falloff - good on big cells"),
    (Tool::Eraser, "Eraser", 'E', "Makes pixels transparent"), (Tool::Fill, "Fill", 'G', "Flood fill the connected area (wraps across tile edges)"), (Tool::Recolor, "Recolor", 'R', "Replace every pixel of the clicked colour with the primary"),
    (Tool::Line, "Line", 'L', "Straight line (Shift = filled shapes)"), (Tool::Rect, "Rect", 'U', "Rectangle, Shift = filled"), (Tool::Ellipse, "Ellipse", 'O', "Ellipse, Shift = filled"),
    (Tool::Stamp, "Stamp", 'S', "Places the chosen motif"), (Tool::Spray, "Spray", 'P', "Random speckles around the cursor"),
    (Tool::Dither, "Dither", 'D', "Ordered Bayer dither at the chosen density"), (Tool::Hatch, "Hatch", 'H', "Diagonal hatching lines at the chosen spacing"),
    (Tool::Shade, "Shade", 'T', "Lighten what is there (right mouse darkens), once per stroke"), (Tool::Smudge, "Smudge", 'M', "Drags colours along the stroke"), (Tool::Picker, "Picker", 'I', "Pick a colour (or hold Alt with any tool)"),
];
const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
const CELLS: &[u32] = &[8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048];
#[derive(Clone, Copy)] enum Op { Set([u8; 4]), Dither([u8; 4]), Hatch([u8; 4]), Soft([u8; 4]), Shade(f32), Smudge }
const SYMS: &[(&str, &str)] = &[("p1", "None (plain)"), ("mx", "Mirror H"), ("my", "Mirror V"), ("pmm", "Mirror both (pmm)"), ("diag", "Diagonal mirror"), ("p4", "4-fold rotation (p4)"), ("p4m", "4-fold + mirror (p4m)"), ("kal", "Kaleidoscope N-fold"), ("kalm", "Kaleidoscope + mirror")];
const LAYOUTS: &[&str] = &["Straight grid", "Half-drop (columns offset)", "Brick (rows offset)"];
type Pt = (i32, i32);
fn md(a: i32, n: i32) -> i32 { ((a % n) + n) % n }

fn sym_points(mode: &str, x: i32, y: i32, s: i32, n: i32) -> Vec<Pt> {
    let m = s - 1;
    match mode {
        "mx" => vec![(x, y), (m - x, y)], "my" => vec![(x, y), (x, m - y)], "pmm" => vec![(x, y), (m - x, y), (x, m - y), (m - x, m - y)], "diag" => vec![(x, y), (y, x)],
        "p4" => vec![(x, y), (m - y, x), (m - x, m - y), (y, m - x)], "p4m" => vec![(x, y), (m - y, x), (m - x, m - y), (y, m - x), (m - x, y), (x, m - y), (y, x), (m - y, m - x)],
        "kal" | "kalm" => { let c = (s - 1) as f32 / 2.0; let (dx, dy) = (x as f32 - c, y as f32 - c); let mut out = vec![];
            for k in 0..n { let a = k as f32 * std::f32::consts::TAU / n as f32; let (co, si) = (a.cos(), a.sin()); out.push(((c + dx * co - dy * si).round() as i32, (c + dx * si + dy * co).round() as i32)); if mode == "kalm" { out.push(((c - dx * co - dy * si).round() as i32, (c - dx * si + dy * co).round() as i32)); } } out }
        _ => vec![(x, y)],
    }
}
fn line_pts(mut x0: i32, mut y0: i32, x1: i32, y1: i32) -> Vec<Pt> {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs()); let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 }); let mut e = dx + dy; let mut v = vec![];
    loop { v.push((x0, y0)); if x0 == x1 && y0 == y1 { break; } let e2 = 2 * e; if e2 >= dy { e += dy; x0 += sx; } if e2 <= dx { e += dx; y0 += sy; } } v
}
fn rect_pts(x0: i32, y0: i32, x1: i32, y1: i32, fill: bool) -> Vec<Pt> { let (a, b, c, d) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1)); let mut v = vec![]; for y in c..=d { for x in a..=b { if fill || x == a || x == b || y == c || y == d { v.push((x, y)); } } } v }
fn ellipse_pts(x0: i32, y0: i32, x1: i32, y1: i32, fill: bool) -> Vec<Pt> {
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0); let (rx, ry) = ((x1 - x0).abs() as f32 / 2.0, (y1 - y0).abs() as f32 / 2.0); let mut v = vec![];
    if fill { for y in (cy - ry).ceil() as i32..=(cy + ry).floor() as i32 { let t = if ry > 0.0 { 1.0 - ((y as f32 - cy) / ry).powi(2) } else { 1.0 }; let w = rx * t.max(0.0).sqrt(); for x in (cx - w).ceil() as i32..=(cx + w).floor() as i32 { v.push((x, y)); } } return v; }
    let steps = 16.max(((rx + ry) * 6.0).ceil() as i32); let mut prev: Option<Pt> = None;
    for k in 0..=steps { let a = k as f32 / steps as f32 * std::f32::consts::TAU; let p = ((cx + rx * a.cos()).round() as i32, (cy + ry * a.sin()).round() as i32); if let Some(q) = prev { v.extend(line_pts(q.0, q.1, p.0, p.1)); } prev = Some(p); } v
}
fn stamp_pixels(s: usize, rot: u32, flip: bool, scale: i32) -> Vec<(i32, i32, u8)> {
    let (w, h) = defs::stamp_dims(s); let mut out = vec![]; let (cx, cy) = ((w / 2) as i32, (h / 2) as i32);
    for y in 0..h { for x in 0..w { let k = defs::stamp_cell(s, x, y); if k == 0 { continue; } let (mut dx, mut dy) = (x as i32 - cx, y as i32 - cy); if flip { dx = -dx; }
        for _ in 0..rot { let t = dx; dx = -dy; dy = t; }
        for sy in 0..scale { for sx in 0..scale { out.push((dx * scale + sx - scale / 2, dy * scale + sy - scale / 2, k)); } } } }
    out
}
fn over_px(dst: &mut [u8], di: usize, src: &[u8]) { let sa = src[3] as f32 / 255.0; let da = dst[di + 3] as f32 / 255.0; let oa = sa + da * (1.0 - sa); if oa <= 0.0 { return; } for k in 0..3 { dst[di + k] = ((src[k] as f32 * sa + dst[di + k] as f32 * da * (1.0 - sa)) / oa).round() as u8; } dst[di + 3] = (oa * 255.0).round() as u8; }

struct Stroke { x0: i32, y0: i32, last: Pt, rgba: [u8; 4], base: Vec<u8>, shape: bool, touched: HashSet<usize>, carry: Option<[f32; 4]>, sec: bool, /** anti-aliased strokes: best coverage per pixel so far, blended over `base` */ cov: HashMap<usize, f32> }
struct Design {
    n: u32, img: Vec<u8>, undo: Vec<(u32, Vec<u8>)>, redo: Vec<(u32, Vec<u8>)>, tool: Tool, size: i32, round: bool, filled: bool, c1: [u8; 3], c2: [u8; 3],
    stamp: usize, srot: u32, sflip: bool, sscale: i32, sym: usize, kal: i32, wrap: bool, grid: bool, layout: u32, reps: u32, rot: f32, pal: usize, palette: Vec<[u8; 3]>,
    name: String, bake: u32, tex: Option<LabTex>, tex_id: Option<egui::TextureId>, tex_dirty: bool, stroke: Option<Stroke>, mouse: Option<Pt>, linked: Option<u32>, bake_tex: Option<LabTex>, rev: u32, baked_rev: u32, rng: u64,
    /// infinite canvas view: screen offset of the home tile from the canvas centre, screen pixels per cell pixel
    pan: egui::Vec2, zoom: f32, fit: bool, dens: i32, gap: i32, flow: f32, aa: bool,
}
impl Design {
    fn new() -> Self {
        let n = 32; let c2 = defs::hex_rgb("#2b3a55");
        Design { n, img: Self::blank(n, c2), undo: vec![], redo: vec![], tool: Tool::Pencil, size: 1, round: true, filled: false, c1: defs::hex_rgb("#e8dec4"), c2, stamp: 0, srot: 0, sflip: false, sscale: 1, sym: 0, kal: 6, wrap: true, grid: true, layout: 0, reps: 3, rot: 0.0,
            pal: 0, palette: defs::PALETTES[0].1.iter().map(|h| defs::hex_rgb(h)).collect(), name: "pattern".into(), bake: 1, tex: None, tex_id: None, tex_dirty: true, stroke: None, mouse: None, linked: None, bake_tex: None, rev: 1, baked_rev: 0, rng: ui::seed_from_time(),
            pan: egui::Vec2::ZERO, zoom: 8.0, fit: true, dens: 8, gap: 4, flow: 0.35, aa: true }
    }
    fn blank(n: u32, c: [u8; 3]) -> Vec<u8> { (0..n * n).flat_map(|_| [c[0], c[1], c[2], 255]).collect() }
    fn snapshot(&self) -> (u32, Vec<u8>) { (self.n, self.img.clone()) }
    /// Undo history capped at 60 steps and ~600 MB (a 2048 px cell is 16 MB per step).
    fn push_undo(&mut self) { let s = self.snapshot(); self.undo.push(s); while self.undo.len() > 60 || (self.undo.len() > 2 && self.undo.iter().map(|u| u.1.len()).sum::<usize>() > 600 << 20) { self.undo.remove(0); } self.redo.clear(); }
    fn touch(&mut self) { self.tex_dirty = true; self.rev += 1; }
    fn do_undo(&mut self) { if let Some((n, d)) = self.undo.pop() { let s = self.snapshot(); self.redo.push(s); self.n = n; self.img = d; self.touch(); } }
    fn do_redo(&mut self) { if let Some((n, d)) = self.redo.pop() { let s = self.snapshot(); self.undo.push(s); self.n = n; self.img = d; self.touch(); } }
    /// Canvas pixel (any integer, the canvas is the infinite tiling) -> pixel of the cell, following the half-drop / brick layout.
    fn cell_of(&self, x: i32, y: i32) -> Pt {
        let n = self.n as i32; let h = n / 2;
        let (x, y) = match self.layout { 1 => (x, if x.div_euclid(n) & 1 == 1 { y - h } else { y }), 2 => (if y.div_euclid(n) & 1 == 1 { x - h } else { x }, y), _ => (x, y) };
        (md(x, n), md(y, n))
    }
    fn idx(&self, c: Pt) -> usize { ((md(c.1, self.n as i32) * self.n as i32 + md(c.0, self.n as i32)) * 4) as usize }
    fn get(&self, x: i32, y: i32) -> [u8; 4] { let i = self.idx(self.cell_of(x, y)); self.img[i..i + 4].try_into().unwrap() }
    /// Every cell pixel a canvas pixel lands on after the symmetry group.
    fn targets(&self, x: i32, y: i32) -> Vec<Pt> { let (cx, cy) = self.cell_of(x, y); sym_points(SYMS[self.sym].0, cx, cy, self.n as i32, self.kal) }
    fn put_raw(&mut self, x: i32, y: i32, c: [u8; 4]) { for t in self.targets(x, y) { let i = self.idx(t); self.img[i..i + 4].copy_from_slice(&c); } }
    /// Brush footprint around the cursor: offsets and normalised distance from the centre (0 centre .. 1 rim).
    /// Brush footprint around the cursor: offsets, normalised distance from the centre (0 centre .. 1 rim) and coverage (1 = fully inside;
    /// fractional on the rim of an anti-aliased round brush).
    fn footprint(&self) -> Vec<(i32, i32, f32, f32)> {
        let r = self.size.max(1); let lo = (r - 1) / 2; let c = (r - 1) as f32 / 2.0; let rad = (r as f32 / 2.0).max(0.5); let mut v = vec![];
        if self.aa && r > 1 { let e = 1;
            for dy in -e..r + e { for dx in -e..r + e { let d = (dx as f32 - c).hypot(dy as f32 - c); let cov = (rad + 0.5 - d).clamp(0.0, 1.0); if cov <= 0.0 { continue; } v.push((dx - lo, dy - lo, (d / rad).min(1.0), cov)); } }
            return v; }
        for dy in 0..r { for dx in 0..r { let d = (dx as f32 - c).hypot(dy as f32 - c) / rad; if self.round && r > 2 && d > 1.0 { continue; } v.push((dx - lo, dy - lo, d.min(1.0), 1.0)); } } v
    }
    fn put(&mut self, x: i32, y: i32, c: [u8; 4]) { self.brush(x, y, Op::Set(c), None); }
    fn brush(&mut self, x: i32, y: i32, op: Op, mut st: Option<&mut Stroke>) {
        let fp = self.footprint();
        if let (Op::Smudge, Some(s)) = (op, st.as_deref_mut()) {   // pick up a little of what is under the brush
            let mut acc = [0f32; 4]; for (dx, dy, _, _) in &fp { let p = self.get(x + dx, y + dy); for k in 0..4 { acc[k] += p[k] as f32; } } for a in acc.iter_mut() { *a /= fp.len().max(1) as f32; }
            let c = s.carry.get_or_insert(acc); for k in 0..4 { c[k] += (acc[k] - c[k]) * 0.3; }
        }
        let carry = st.as_ref().and_then(|s| s.carry);
        for (dx, dy, dd, cov) in fp { for t in self.targets(x + dx, y + dy) {
            let i = self.idx(t); let p: [u8; 4] = self.img[i..i + 4].try_into().unwrap();
            let out = match op {
                Op::Set(c) => { match st.as_deref_mut() {
                    // anti-aliased: keep the best coverage of this stroke and blend from the pixel as it was before the stroke
                    Some(s) if s.base.len() == self.img.len() => { let best = s.cov.entry(i).or_insert(0.0); if cov <= *best { continue } *best = cov; let mut q: [u8; 4] = s.base[i..i + 4].try_into().unwrap();
                        if c[3] == 0 { q[3] = (q[3] as f32 * (1.0 - cov)).round() as u8; q } else { over_px(&mut q, 0, &[c[0], c[1], c[2], (cov * 255.0).round() as u8]); q } }
                    _ => if cov >= 0.5 { c } else { continue } } }
                Op::Dither(c) => { if BAYER[md(t.1, 4) as usize][md(t.0, 4) as usize] < self.dens { c } else { continue } }
                Op::Hatch(c) => { if md(t.0 + t.1, self.gap.max(2)) == 0 { c } else { continue } }
                Op::Soft(c) => { let a = self.flow * (1.0 - dd).powi(2); if a <= 0.002 { continue } let mut q = p; over_px(&mut q, 0, &[c[0], c[1], c[2], (a * 255.0).round() as u8]); q }
                Op::Shade(k) => { if let Some(s) = st.as_deref_mut() { if !s.touched.insert(i) { continue } } let f = |v: u8| (if k > 0.0 { v as f32 + (255.0 - v as f32) * k } else { v as f32 * (1.0 + k) }).round().clamp(0.0, 255.0) as u8; [f(p[0]), f(p[1]), f(p[2]), p[3]] }
                Op::Smudge => { let Some(c) = carry else { continue }; let a = 0.5 * (1.0 - dd * 0.6); let m = |k: usize| (p[k] as f32 + (c[k] - p[k] as f32) * a).round().clamp(0.0, 255.0) as u8; [m(0), m(1), m(2), m(3)] }
            };
            self.img[i..i + 4].copy_from_slice(&out);
        } }
    }
    fn flood(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let n = self.n as i32; let (x, y) = self.cell_of(x, y);
        let at = |x: i32, y: i32| ((y * n + x) * 4) as usize; let t: [u8; 4] = self.img[at(x, y)..at(x, y) + 4].try_into().unwrap(); if t == c { return; }
        let mut st = vec![(x, y)];
        while let Some((x, y)) = st.pop() { let i = at(x, y); if self.img[i..i + 4] != t { continue; } self.img[i..i + 4].copy_from_slice(&c);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { st.push((md(x + dx, n), md(y + dy, n))); } }
    }
    fn recolor(&mut self, x: i32, y: i32, c: [u8; 4]) { let t = self.get(x, y); if t == c { return; } for p in self.img.chunks_exact_mut(4) { if p == t { p.copy_from_slice(&c); } } }
    fn apply_at(&mut self, x: i32, y: i32, c: [u8; 4], first: bool) { self.apply_stroke(x, y, c, first, None); }
    fn apply_stroke(&mut self, x: i32, y: i32, c: [u8; 4], first: bool, st: Option<&mut Stroke>) {
        let sec = st.as_ref().is_some_and(|s| s.sec);
        match self.tool {
            Tool::Pencil | Tool::Line | Tool::Rect | Tool::Ellipse => self.brush(x, y, Op::Set(c), st), Tool::Eraser => self.brush(x, y, Op::Set([0; 4]), st), Tool::Dither => self.brush(x, y, Op::Dither(c), st), Tool::Hatch => self.brush(x, y, Op::Hatch(c), st),
            Tool::Soft => self.brush(x, y, Op::Soft(c), st), Tool::Shade => self.brush(x, y, Op::Shade(if sec { -0.18 } else { 0.18 }), st), Tool::Smudge => self.brush(x, y, Op::Smudge, st),
            Tool::Spray => { let r = (self.size * 3).max(2); let keep = self.size; self.size = 1; for _ in 0..r * 2 { let a = ui::rand01(&mut self.rng) * 6.283; let d = ui::rand01(&mut self.rng) * r as f32; self.put((x as f32 + a.cos() * d).round() as i32, (y as f32 + a.sin() * d).round() as i32, c); } self.size = keep; }
            Tool::Stamp if first => { let c2 = [self.c2[0], self.c2[1], self.c2[2], 255]; for (dx, dy, k) in stamp_pixels(self.stamp, self.srot, self.sflip, self.sscale) { self.put_raw(x + dx, y + dy, if k == 2 { c2 } else { c }); } }
            _ => {}
        }
    }
    fn transform(&mut self, f: impl Fn(i32, i32, i32) -> (i32, i32)) { self.push_undo(); let n = self.n as i32; let mut o = vec![0u8; self.img.len()];
        for y in 0..n { for x in 0..n { let (sx, sy) = f(x, y, n); let a = ((md(sy, n) * n + md(sx, n)) * 4) as usize; let b = ((y * n + x) * 4) as usize; o[b..b + 4].copy_from_slice(&self.img[a..a + 4]); } } self.img = o; self.touch(); }
    fn resize(&mut self, n: u32) { self.push_undo(); let old = self.n; let mut o = vec![0u8; (n * n * 4) as usize]; for y in 0..n { for x in 0..n { let (sx, sy) = (x * old / n, y * old / n); let a = ((sy * old + sx) * 4) as usize; let b = ((y * n + x) * 4) as usize; o[b..b + 4].copy_from_slice(&self.img[a..a + 4]); } } self.zoom *= old as f32 / n as f32; self.n = n; self.img = o; self.touch(); }
    /// Arrange the cell by its layout and repeat k x k so a plain repeat is seamless (half-drop / brick are baked in).
    fn bake_image(&self) -> (u32, Vec<u8>) {
        let n = self.n as i32; let k = ((self.bake * if self.layout == 0 { 1 } else { 2 }) as i32).min((4096 / n).max(1)).max(if self.layout == 0 { 1 } else { 2 }); let sz = n * k; let mut out = vec![0u8; (sz * sz * 4) as usize];
        for j in 0..k { for i in 0..k { let (mut x, mut y) = (i * n, j * n); if self.layout == 2 && j & 1 == 1 { x += n / 2; } if self.layout == 1 && i & 1 == 1 { y += n / 2; }
            for cy in 0..n { for cx in 0..n { let s = ((cy * n + cx) * 4) as usize; if self.img[s + 3] == 0 { continue; } let (px, py) = (md(x + cx, sz), md(y + cy, sz)); over_px(&mut out, ((py * sz + px) * 4) as usize, &self.img[s..s + 4]); } } } }
        (sz as u32, out)
    }
    fn set_color(&mut self, n: u8, c: [u8; 3]) { if n == 1 { self.c1 = c } else { self.c2 = c } }
}

#[derive(Serialize, Deserialize, Default)]
struct DesignState { cell: u32, sym: usize, kal: i32, wrap: bool, grid: bool, layout: u32, reps: u32, rot: f32, c1: [u8; 3], c2: [u8; 3], palette: Vec<[u8; 3]>, name: String, bake: u32, linked: Option<u32>, stamp: usize }
#[derive(Serialize, Deserialize, Default)]
struct GenSaved { sel: usize, size: u32, tiles: u32, layout: u32, rot: f32, pvals: HashMap<String, Vals>, fvals: HashMap<String, Vals>, name: String, linked: Option<u32>, src: Option<u32>, auto_update: bool }
#[derive(Serialize, Deserialize)]
struct State { mode: Mode, design: DesignState, genr: GenSaved, quick_d: Option<QuickOpts>, quick_g: Option<QuickOpts>, flip: Option<FlipSettings> }

struct GenState { sel: usize, size: u32, tiles: u32, layout: u32, rot: f32, pvals: Vec<Vals>, fvals: Vec<Vals>, name: String, linked: Option<u32>, src: Option<u32>, auto_update: bool, res: Option<LabTex>, dirty: bool, ms: f32 }

struct PatternsTab {
    gpu: Gpu, rs: egui_wgpu::RenderState, lab: Arc<Lab>, mode: Mode, d: Design, g: GenState, thumbs: Thumbs, anim_d: AnimPanel, anim_g: AnimPanel, sgpu: SharedGpu, pv_cell: Preview, pv_gen: Preview, status: String, rng: u64, cube: CubePreview, cube_on: bool, cube_o: CubeOpts,
}
fn run_filter(lab: &Lab, f: &FilterDef, v: &Vals, src: &LabTex) -> LabTex {
    let (dw, dh) = match f.kind { defs::F_MIRROR => (src.w * 2, src.h * 2), defs::F_TRANSFORM if v.p[0].round() as i32 == 2 => (src.h, src.w), _ => (src.w, src.h) };
    let pal: Vec<[u8; 3]> = if f.kind == defs::F_PALETTE { defs::PALETTES[(v.p[0].round() as usize).min(defs::PALETTES.len() - 1)].1.iter().map(|h| defs::hex_rgb(h)).collect() } else { vec![] };
    let seed = if f.kind == defs::F_NOISE { v.p[1] as u32 } else { 0 };
    if f.kind == defs::F_BLUR_H { let a = LabTex::new(&lab.gpu, dw, dh); lab.filter(defs::F_BLUR_H, &v.p, &v.c, &pal, 0, src, &a); let b = LabTex::new(&lab.gpu, dw, dh); lab.filter(defs::F_BLUR_V, &v.p, &v.c, &pal, 0, &a, &b); return b; }
    let d = LabTex::new(&lab.gpu, dw, dh); lab.filter(f.kind, &v.p, &v.c, &pal, seed, src, &d); d
}

impl PatternsTab {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let g = GenState { sel: 0, size: 256, tiles: 2, layout: 0, rot: 0.0, pvals: defs::PATTERNS.iter().map(|d| Vals::new(d.params, d.colors)).collect(), fvals: defs::FILTERS.iter().map(|f| Vals::new(f.params, f.colors)).collect(), name: "stripes".into(), linked: None, src: None, auto_update: true, res: None, dirty: true, ms: 0.0 };
        Self { gpu: gpu.clone(), rs: rs.clone(), lab: Lab::global(gpu), mode: Mode::Design, d: Design::new(), g, thumbs: Thumbs::default(), anim_d: AnimPanel::default(), anim_g: AnimPanel::default(), sgpu: SharedGpu::default(), pv_cell: Preview::default(), pv_gen: Preview::default(), status: String::new(), rng: ui::seed_from_time(), cube: CubePreview::default(), cube_on: false, cube_o: CubeOpts::default() }
    }
    fn np(&self) -> usize { defs::PATTERNS.len() }
    fn sync_cell_tex(&mut self) {
        let d = &mut self.d;
        if d.tex.as_ref().map_or(true, |t| t.w != d.n) {
            let t = LabTex::new(&self.gpu, d.n, d.n); let mut r = self.rs.renderer.write(); if let Some(old) = d.tex_id.take() { r.free_texture(&old); }
            d.tex_id = Some(r.register_native_texture(&self.gpu.device, &t.view, eframe::wgpu::FilterMode::Nearest)); d.tex = Some(t); d.tex_dirty = true;
        }
        if d.tex_dirty { d.tex.as_ref().unwrap().upload(&self.gpu, &d.img); d.tex_dirty = false; }
        if d.baked_rev != d.rev && d.stroke.is_none() { let (n, px) = d.bake_image(); d.bake_tex = Some(LabTex::from_rgba(&self.gpu, n, n, &px)); d.baked_rev = d.rev; }
    }
    fn gen_render(&mut self, cx: &mut TabCtx) {
        let t0 = std::time::Instant::now(); let np = self.np(); let g = &mut self.g;
        if g.sel < np { let d = &defs::PATTERNS[g.sel]; let _ = d; let v = &g.pvals[g.sel]; if g.res.as_ref().map_or(true, |r| r.w != g.size || r.h != g.size) { g.res = Some(LabTex::new(&self.gpu, g.size, g.size)); } self.lab.render_gen(Family::Pat, g.sel as u32, 0, &v.p, &v.c, g.res.as_ref().unwrap()); }
        else { let f = &defs::FILTERS[g.sel - np]; g.res = g.src.and_then(|id| self.sgpu.get(&self.lab, cx, id)).map(|s| run_filter(&self.lab, f, &g.fvals[g.sel - np], &s)); }
        self.lab.sync(); g.ms = t0.elapsed().as_secs_f32() * 1000.0; g.dirty = false;
    }
    fn publish_gen(&mut self, cx: &mut TabCtx, create: bool) {
        let Some(t) = &self.g.res else { self.status = "Nothing to publish yet (filters need a source texture)".into(); return }; let (w, h) = (t.w, t.h); let rgba = t.read(&self.gpu);
        match (create, self.g.linked.filter(|id| cx.shared.texture(*id).is_some())) {
            (false, Some(id)) => { cx.shared.update_texture(id, w, h, rgba); self.status = format!("Updated shared texture #{id}"); }
            _ => { let id = cx.shared.add_texture(if self.g.name.trim().is_empty() { "pattern" } else { self.g.name.trim() }, w, h, rgba); self.g.linked = Some(id); self.anim_g.apply_to(id); self.status = format!("Created \"{}\" ({w}x{h})", cx.shared.texture(id).map_or("", |t| t.name.as_str())); }
        }
    }
    fn publish_design(&mut self, cx: &mut TabCtx, create: bool) {
        let (n, px) = self.d.bake_image();
        match (create, self.d.linked.filter(|id| cx.shared.texture(*id).is_some())) {
            (false, Some(id)) => { cx.shared.update_texture(id, n, n, px); self.status = format!("Replaced texture #{id}"); }
            _ => { let id = cx.shared.add_texture(if self.d.name.trim().is_empty() { "pattern" } else { self.d.name.trim() }, n, n, px); self.d.linked = Some(id); self.anim_d.apply_to(id); self.status = format!("Created \"{}\" ({n}px, tiles seamlessly)", cx.shared.texture(id).map_or("", |t| t.name.as_str())); }
        }
    }

    // ------------------------------------------------------------------ DESIGN
    fn design_ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.sync_cell_tex();
        let typing = ui.ctx().egui_wants_keyboard_input();
        if !typing { if ui.ctx().input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) { if ui.ctx().input(|i| i.modifiers.shift) { self.d.do_redo() } else { self.d.do_undo() } } if ui.ctx().input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y)) { self.d.do_redo(); } }
        egui::Panel::left("pd_left").default_size(250.0).show(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let d = &mut self.d;
            ui::section(ui, "Brushes", true, |ui| {
                ui.horizontal_wrapped(|ui| { for (t, l, k, tip) in TOOLS { if ui.selectable_label(d.tool == *t, *l).on_hover_text(format!("{tip}  [{k}]")).clicked() { d.tool = *t; } } });
                ui.horizontal(|ui| { ui.label("size"); ui.add(egui::DragValue::new(&mut d.size).range(1..=256)).on_hover_text("[ and ] change it while drawing"); ui.checkbox(&mut d.aa, "anti-alias").on_hover_text("Smooth brush and shape edges. Off = hard pixels for pixel art"); ui.checkbox(&mut d.round, "round"); ui.checkbox(&mut d.filled, "filled shapes"); });
                match d.tool { Tool::Dither => { ui.add(egui::Slider::new(&mut d.dens, 1..=15).text("density")); } Tool::Hatch => { ui.add(egui::Slider::new(&mut d.gap, 2..=16).text("spacing")); } Tool::Soft => { ui.add(egui::Slider::new(&mut d.flow, 0.05..=1.0).text("flow")); } _ => {} }
                ui::hint(ui, "Right mouse = secondary colour (Shade: darken). Hold Alt to pick a colour. [ ] size, Ctrl+Z undo.");
            });
            ui::section(ui, "Symmetry & tiling", true, |ui| {
                egui::ComboBox::from_id_salt("pd_sym").selected_text(SYMS[d.sym].1).width(200.0).show_ui(ui, |ui| { for (i, s) in SYMS.iter().enumerate() { ui.selectable_value(&mut d.sym, i, s.1); } });
                if SYMS[d.sym].0.starts_with("kal") { ui.horizontal(|ui| { ui.label("folds"); ui.add(egui::DragValue::new(&mut d.kal).range(2..=12)); }); }
                ui.checkbox(&mut d.grid, "pixel grid & tile edges");
                egui::ComboBox::from_id_salt("pd_layout").selected_text(LAYOUTS[d.layout as usize]).width(200.0).show_ui(ui, |ui| { for (i, s) in LAYOUTS.iter().enumerate() { ui.selectable_value(&mut d.layout, i as u32, *s); } });
                ui::hint(ui, "Draw anywhere on the canvas: every stroke lands in the one tile (mirrored / rotated by the group), so the pattern is always seamless.");
            });
            ui::section(ui, "Cell", true, |ui| {
                ui.horizontal(|ui| { ui.label("size"); let mut n = d.n; egui::ComboBox::from_id_salt("pd_cell").selected_text(format!("{n} px")).show_ui(ui, |ui| { for s in CELLS { ui.selectable_value(&mut n, *s, format!("{s} px")); } }); if n != d.n { d.resize(n); } });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Fill bg").clicked() { d.push_undo(); d.img = Design::blank(d.n, d.c2); d.touch(); } if ui.button("Clear").clicked() { d.push_undo(); d.img = vec![0; d.img.len()]; d.touch(); }
                    if ui.button("Shift 1/2").clicked() { d.transform(|x, y, n| (x + n / 2, y + n / 2)); } if ui.button("Flip H").clicked() { d.transform(|x, y, n| (n - 1 - x, y)); } if ui.button("Flip V").clicked() { d.transform(|x, y, n| (x, n - 1 - y)); } if ui.button("Rot 90").clicked() { d.transform(|x, y, n| (y, n - 1 - x)); }
                    if ui.button("Undo").clicked() { d.do_undo(); } if ui.button("Redo").clicked() { d.do_redo(); }
                });
            });
            ui::section(ui, "Stamps", d.tool == Tool::Stamp, |ui| {
                ui.horizontal_wrapped(|ui| { for (i, s) in defs::STAMPS.iter().enumerate() { if ui.selectable_label(d.stamp == i, s.0).clicked() { d.stamp = i; d.tool = Tool::Stamp; } } });
                ui.horizontal(|ui| { if ui.button("Rotate").clicked() { d.srot = (d.srot + 1) % 4; } ui.checkbox(&mut d.sflip, "flip"); ui.label("x"); ui.add(egui::DragValue::new(&mut d.sscale).range(1..=6)); });
                ui::hint(ui, &format!("rot {} deg - uses primary + secondary (accent) colors", d.srot * 90));
            });
        }); });
        egui::Panel::right("pd_right").default_size(300.0).show(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui::section(ui, "Colors", true, |ui| {
                let d = &mut self.d;
                ui.horizontal(|ui| { ui.label("primary"); ui.color_edit_button_srgb(&mut d.c1); ui.label("secondary"); ui.color_edit_button_srgb(&mut d.c2); if ui.button("swap").clicked() { std::mem::swap(&mut d.c1, &mut d.c2); } });
                egui::ComboBox::from_id_salt("pd_pal").selected_text(defs::PALETTES[d.pal].0).show_ui(ui, |ui| { for (i, p) in defs::PALETTES.iter().enumerate() { if ui.selectable_value(&mut d.pal, i, p.0).clicked() { d.palette = p.1.iter().map(|h| defs::hex_rgb(h)).collect(); } } });
                let mut pick: Option<(u8, [u8; 3])> = None; let mut rm = None;
                ui.horizontal_wrapped(|ui| { for (i, c) in d.palette.iter().enumerate() { let (r, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click()); ui.painter().rect_filled(r, 2.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                    if resp.clicked() { if ui.input(|i| i.modifiers.shift) { rm = Some(i); } else { pick = Some((1, *c)); } } if resp.secondary_clicked() { pick = Some((2, *c)); } } });
                if let Some(i) = rm { d.palette.remove(i); } if let Some((n, c)) = pick { d.set_color(n, c); }
                ui.horizontal(|ui| { if ui.button("+ Primary").clicked() && !d.palette.contains(&d.c1) { d.palette.push(d.c1); } if ui.button("Clear").clicked() { d.palette.clear(); } });
                ui::hint(ui, "click: primary - right-click: secondary - shift-click: remove");
            });
            ui::section(ui, "1. Create it", true, |ui| {
                let d = &mut self.d; ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut d.name); });
                ui.horizontal(|ui| { ui.label("repeat"); egui::ComboBox::from_id_salt("pd_bake").selected_text(format!("cell x{} = {} px", d.bake, d.n * d.bake * if d.layout == 0 { 1 } else { 2 })).show_ui(ui, |ui| { for k in [1u32, 2, 4] { ui.selectable_value(&mut d.bake, k, format!("cell x{k}")); } }); });
                let linked = d.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
                if ui.add_sized([ui.available_width(), 28.0], egui::Button::new(egui::RichText::new("+ Create texture").strong()).fill(ui::ACCENT.gamma_multiply(0.7))).clicked() { self.publish_design(cx, true); }
                if let Some(l) = linked { if ui.button(format!("Replace \"{l}\"")).clicked() { self.publish_design(cx, false); } }
                if ui.button("Save PNG...").clicked() { let (n, px) = self.d.bake_image(); if let Some(p) = ui::save_png(n, n, &px, &ui::slug(&self.d.name)) { self.status = format!("Saved {p}"); } }
                if !self.status.is_empty() { ui::hint(ui, &self.status); }
            });
            ui::section(ui, "2. Animate it (optional)", false, |ui| {
                let nm = self.d.name.clone(); if self.anim_d.target != self.d.linked { self.anim_d.set_target(self.d.linked); }
                self.sync_cell_tex(); let src = self.d.bake_tex.as_ref(); self.anim_d.ui(ui, cx, &self.lab, &self.rs, src, &nm);
            });
        }); });
        egui::Panel::top("pd_top").show(ui, |ui| { ui.horizontal(|ui| {
            if ui.button("Recentre (F)").clicked() { self.d.fit = true; } ui.checkbox(&mut self.cube_on, "3D cube"); ui.separator(); let n = self.d.n;
            ui.weak(format!("{n}x{n} tile - {} - zoom {:.0}x - wheel zooms, middle-drag / Space pans, Alt picks", SYMS[self.d.sym].1, self.d.zoom)); }); });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(20, 17, 14))).show(ui, |ui| {
            let cw = 260.0f32; let mut cube = std::mem::take(&mut self.cube); let (rs, lab, mut o) = (self.rs.clone(), self.lab.clone(), self.cube_o); let (graph, at, on) = (self.anim_d.graph.clone(), self.anim_d.t, self.cube_on);
            ui.horizontal_top(|ui| {
                if on { if let Some(t) = &self.d.tex { ui.vertical(|ui| { ui.add_space(8.0); cube.column(ui, &rs, &lab, t, graph.as_ref(), at, &mut o, cw); }); ui.add_space(8.0); } }
                let sz = ui.available_size(); self.canvas(ui, sz);
            });
            self.cube = cube; self.cube_o = o;
        });
    }
    /// The infinite canvas: the tile repeated forever (with its half-drop / brick layout). Drawing anywhere edits the one tile.
    fn canvas(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        use egui::{pos2, vec2, Color32, Rect};
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag()); let painter = ui.painter_at(rect);
        let d = &mut self.d; let n = d.n as i32; let nf = n as f32;
        if d.fit { d.zoom = (rect.width().min(rect.height()) / (nf * 2.5)).clamp(0.25, 48.0); d.pan = egui::Vec2::ZERO; d.fit = false; }
        let min_z = (6.0 / nf).max(0.05);
        let (typing, keys) = (ui.ctx().egui_wants_keyboard_input(), ui.input(|i| (i.key_down(egui::Key::Space), i.key_pressed(egui::Key::F), i.key_pressed(egui::Key::OpenBracket), i.key_pressed(egui::Key::CloseBracket), i.modifiers)));
        let (space, fkey, smaller, bigger, mods) = (keys.0 && !typing, keys.1 && !typing, keys.2 && !typing, keys.3 && !typing, keys.4);
        if resp.hovered() || resp.dragged() {
            if fkey { d.fit = true; } if smaller { d.size = (d.size - (d.size / 8).max(1)).max(1); } if bigger { d.size = (d.size + (d.size / 8).max(1)).min(256); }
            if !typing && !mods.command && !mods.alt { for (t, _, k, _) in TOOLS { if let Some(key) = egui::Key::from_name(&k.to_string()) { if ui.input(|i| i.key_pressed(key)) && *k != 'F' { d.tool = *t; } } } }
            let (sc, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let f = (sc * 0.0015).exp() * pinch;
            if (f - 1.0).abs() > 1e-4 { if let Some(m) = resp.hover_pos() { let c = rect.center(); let before = (m - c - d.pan) / d.zoom; d.zoom = (d.zoom * f).clamp(min_z, 64.0); d.pan = m - c - before * d.zoom; } }
        }
        let panning = ui.input(|i| i.pointer.middle_down()) || space;
        if panning && resp.dragged() { d.pan += resp.drag_delta(); }
        let z = d.zoom; let origin = rect.center() + d.pan - vec2(nf * z / 2.0, nf * z / 2.0); let ts = nf * z;
        // checker under transparency, then the tiles
        let cs = 24.0; let (c0, c1) = (Color32::from_rgb(43, 37, 29), Color32::from_rgb(52, 45, 35));
        let (gx0, gy0) = (((rect.min.x - origin.x) / cs).floor() as i32, ((rect.min.y - origin.y) / cs).floor() as i32);
        for j in gy0..=gy0 + (rect.height() / cs) as i32 + 1 { for i in gx0..=gx0 + (rect.width() / cs) as i32 + 1 { painter.rect_filled(Rect::from_min_size(origin + vec2(i as f32 * cs, j as f32 * cs), vec2(cs, cs)), 0.0, if (i + j) & 1 == 0 { c0 } else { c1 }); } }
        let (i0, j0) = (((rect.min.x - origin.x) / ts).floor() as i32 - 1, ((rect.min.y - origin.y) / ts).floor() as i32 - 1);
        let (i1, j1) = (((rect.max.x - origin.x) / ts).ceil() as i32, ((rect.max.y - origin.y) / ts).ceil() as i32);
        let off = |i: i32, j: i32| match d.layout { 1 => vec2(0.0, if i & 1 == 1 { nf / 2.0 } else { 0.0 }), 2 => vec2(if j & 1 == 1 { nf / 2.0 } else { 0.0 }, 0.0), _ => egui::Vec2::ZERO };
        let tile = |i: i32, j: i32| Rect::from_min_size(origin + (vec2(i as f32 * nf, j as f32 * nf) + off(i, j)) * z, vec2(ts, ts));
        if let Some(id) = d.tex_id { if ((i1 - i0 + 1) * (j1 - j0 + 1)) < 60000 { for j in j0..=j1 { for i in i0..=i1 { painter.image(id, tile(i, j), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } } } }
        if d.grid {
            if z >= 6.0 { let st = egui::Stroke::new(1.0, Color32::from_white_alpha(18));
                let (x0, x1) = (((rect.min.x - origin.x) / z).floor() as i32, ((rect.max.x - origin.x) / z).ceil() as i32); for x in x0..=x1 { let sx = origin.x + x as f32 * z; painter.line_segment([pos2(sx, rect.min.y), pos2(sx, rect.max.y)], st); }
                let (y0, y1) = (((rect.min.y - origin.y) / z).floor() as i32, ((rect.max.y - origin.y) / z).ceil() as i32); for y in y0..=y1 { let sy = origin.y + y as f32 * z; painter.line_segment([pos2(rect.min.x, sy), pos2(rect.max.x, sy)], st); } }
            if ts >= 24.0 { let st = egui::Stroke::new(1.0, Color32::from_white_alpha(40)); for j in j0..=j1 { for i in i0..=i1 { painter.rect_stroke(tile(i, j), 0.0, st, egui::StrokeKind::Inside); } } }
        }
        // the home tile and its symmetry guides
        let home = tile(0, 0); let g = egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 210, 63, 150)); let s = SYMS[d.sym].0; let (mx, my) = (home.center().x, home.center().y);
        if ["mx", "pmm", "p4m"].contains(&s) { painter.line_segment([pos2(mx, home.top()), pos2(mx, home.bottom())], g); } if ["my", "pmm", "p4m"].contains(&s) { painter.line_segment([pos2(home.left(), my), pos2(home.right(), my)], g); }
        if ["diag", "p4m"].contains(&s) { painter.line_segment([home.left_top(), home.right_bottom()], g); } if s.starts_with("kal") || s.starts_with("p4") { painter.circle_stroke(home.center(), 3.0, g); }
        painter.rect_stroke(home, 0.0, egui::Stroke::new(1.5, ui::ACCENT.gamma_multiply(0.8)), egui::StrokeKind::Outside);
        // input (canvas pixel coordinates, unbounded)
        let cell = |p: egui::Pos2| ((((p.x - origin.x) / z).floor()) as i32, (((p.y - origin.y) / z).floor()) as i32);
        let hover = resp.hover_pos().or(resp.interact_pointer_pos()).filter(|p| rect.contains(*p)).map(cell); d.mouse = hover;
        let alt = mods.alt; let picking = d.tool == Tool::Picker || alt;
        if let (Some((hx, hy)), false) = (hover, panning) {
            if picking { let c = d.get(hx, hy); let at = pos2(origin.x + (hx as f32 + 0.5) * z, origin.y + (hy as f32 + 0.5) * z) + vec2(26.0, -26.0);
                painter.circle_filled(at, 17.0, Color32::from_rgb(d.c1[0], d.c1[1], d.c1[2])); painter.circle_filled(at, 12.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3].max(40))); painter.circle_stroke(at, 17.0, egui::Stroke::new(1.5, Color32::BLACK)); painter.circle_stroke(at, 12.0, egui::Stroke::new(1.0, Color32::WHITE)); ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); }
            else { let r = if matches!(d.tool, Tool::Stamp | Tool::Fill | Tool::Recolor) { 1 } else if d.tool == Tool::Spray { (d.size * 3).max(2) * 2 + 1 } else { d.size }; let lo = (r - 1) / 2; let br = Rect::from_min_size(pos2(origin.x + (hx - lo) as f32 * z, origin.y + (hy - lo) as f32 * z), vec2(r as f32 * z, r as f32 * z));
                if d.round && r > 2 { painter.circle_stroke(br.center(), br.width() / 2.0, egui::Stroke::new(1.0, Color32::WHITE)); } else { painter.rect_stroke(br, 0.0, egui::Stroke::new(1.0, Color32::WHITE), egui::StrokeKind::Inside); } }
        }
        if panning { if resp.dragged() || resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing); } return; }
        let (pp, sp, pd, sd, pr, sr) = ui.input(|i| (i.pointer.button_pressed(egui::PointerButton::Primary), i.pointer.button_pressed(egui::PointerButton::Secondary), i.pointer.button_down(egui::PointerButton::Primary), i.pointer.button_down(egui::PointerButton::Secondary), i.pointer.button_released(egui::PointerButton::Primary), i.pointer.button_released(egui::PointerButton::Secondary)));
        let shift = mods.shift;
        if picking && (pd || sd) && (resp.hovered() || resp.dragged()) { if let Some((x, y)) = hover { let c = d.get(x, y); d.set_color(if sd { 2 } else { 1 }, [c[0], c[1], c[2]]); } }
        else if (pp || sp) && resp.hovered() { if let Some((x, y)) = hover {
            let col = if sp { d.c2 } else { d.c1 }; let rgba = [col[0], col[1], col[2], 255];
            d.push_undo();
            match d.tool {
                Tool::Fill => { for t in d.targets(x, y) { d.flood(t.0, t.1, rgba); } d.touch(); }
                Tool::Recolor => { d.recolor(x, y, rgba); d.touch(); }
                _ => { let shape = matches!(d.tool, Tool::Line | Tool::Rect | Tool::Ellipse);
                    let mut st = Stroke { x0: x, y0: y, last: (x, y), rgba, base: if shape || d.aa { d.img.clone() } else { vec![] }, shape, cov: HashMap::new(), touched: HashSet::new(), carry: None, sec: sp };
                    if !shape { d.apply_stroke(x, y, rgba, true, Some(&mut st)); } d.stroke = Some(st); d.touch(); }
            } } }
        if (pd || sd) && self.d.stroke.is_some() { if let Some((x, y)) = hover { let d = &mut self.d; let mut st = d.stroke.take().unwrap();
            if st.shape { d.img.copy_from_slice(&st.base); let fill = d.filled || shift; let pts = match d.tool { Tool::Line => line_pts(st.x0, st.y0, x, y), Tool::Rect => rect_pts(st.x0, st.y0, x, y, fill), _ => ellipse_pts(st.x0, st.y0, x, y, fill) }; st.cov.clear(); let c = st.rgba; for (a, b) in pts { d.apply_stroke(a, b, c, false, Some(&mut st)); } }
            else if d.tool != Tool::Stamp && (x, y) != st.last { let (l, c) = (st.last, st.rgba); for (a, b) in line_pts(l.0, l.1, x, y).into_iter().skip(1) { d.apply_stroke(a, b, c, false, Some(&mut st)); } }
            st.last = (x, y); d.stroke = Some(st); d.touch(); } }
        if pr || sr { if self.d.stroke.take().is_some() { self.d.touch(); } }
    }

    // ------------------------------------------------------------------ GENERATE
    fn generate_ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.thumbs.new_frame(); let np = self.np();
        egui::Panel::left("pg_left").default_size(250.0).show(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (grp, title, sub) in [(Some(Group::Patterns), "PATTERNS", "seamless tiles"), (Some(Group::Motifs), "MOTIFS", "scatter pixel motifs"), (None, "FILTERS", "work on an existing texture")] {
                ui.add_space(4.0); ui.label(egui::RichText::new(title).strong().color(ui::ACCENT)); ui::hint(ui, sub);
                if let Some(gp) = grp { for (i, d) in defs::PATTERNS.iter().enumerate().filter(|(_, d)| d.group == gp) { let v = Vals::new(d.params, d.colors);
                    let tex = self.thumbs.get(&self.rs, &self.lab, d.id, |t| self.lab.render_gen(Family::Pat, i as u32, 0, &v.p, &v.c, t));
                    if ui::thumb_row(ui, tex, d.name, self.g.sel == i).clicked() { self.g.sel = i; self.g.name = d.id.into(); self.g.dirty = true; } } }
                else { for (i, f) in defs::FILTERS.iter().enumerate() { if ui.selectable_label(self.g.sel == np + i, f.name).clicked() { self.g.sel = np + i; self.g.name = f.id.into(); self.g.dirty = true; } } }
            }
        }); });
        egui::Panel::right("pg_right").default_size(310.0).show(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let sel = self.g.sel; let is_f = sel >= np; let mut released = false;
            let title = if is_f { defs::FILTERS[sel - np].name } else { defs::PATTERNS[sel].name };
            ui::section(ui, &format!("Tweak - {title}"), true, |ui| {
                if is_f {
                    let names: Vec<(u32, String)> = cx.shared.textures.iter().map(|t| (t.id, format!("{} ({}px)", t.name, t.w))).collect();
                    ui.horizontal(|ui| { ui.label("source"); egui::ComboBox::from_id_salt("pg_src").selected_text(names.iter().find(|n| Some(n.0) == self.g.src).map_or("- choose texture -", |n| n.1.as_str())).show_ui(ui, |ui| { for (id, n) in &names { if ui.selectable_value(&mut self.g.src, Some(*id), n).clicked() { self.g.dirty = true; } } }); });
                    if ui.button("Re-read source").clicked() { self.g.dirty = true; }
                }
                ui.horizontal(|ui| {
                    if !is_f && ui.button("Random").clicked() { let d = &defs::PATTERNS[sel]; let mut r = self.rng; self.g.pvals[sel].randomize(d.params, &["dir", "style"], &mut r); self.rng = r; self.g.dirty = true; released = true; }
                    if ui.button("Reset").clicked() { if is_f { let f = &defs::FILTERS[sel - np]; self.g.fvals[sel - np] = Vals::new(f.params, f.colors); } else { let d = &defs::PATTERNS[sel]; self.g.pvals[sel] = Vals::new(d.params, d.colors); } self.g.dirty = true; released = true; }
                });
                let ch = if is_f { let f = &defs::FILTERS[sel - np]; if f.kind == defs::F_PALETTE { let mut i = self.g.fvals[sel - np].p[0].round() as usize; let mut c = ui::Change::default(); egui::ComboBox::from_id_salt("pg_pal").selected_text(defs::PALETTES[i].0).show_ui(ui, |ui| { for (k, p) in defs::PALETTES.iter().enumerate() { if ui.selectable_value(&mut i, k, p.0).clicked() { c = ui::Change { changed: true, released: true }; } } }); self.g.fvals[sel - np].p[0] = i as f32; c } else { ui::params_ui(ui, f.params, f.colors, &mut self.g.fvals[sel - np]) } }
                    else { let d = &defs::PATTERNS[sel]; let c = ui::params_ui(ui, d.params, d.colors, &mut self.g.pvals[sel]); if d.group == Group::Motifs { let (i, _) = (self.g.pvals[sel].p[5] as usize, 0); ui::hint(ui, &format!("Motif {}: {}", i, if i == 0 { "mix" } else { defs::STAMPS[(i - 1) % defs::STAMPS.len()].0 })); } c };
                self.g.dirty |= ch.changed; released |= ch.released;
            });
            ui::section(ui, "1. Create it", true, |ui| {
                if self.g.dirty { self.gen_render(cx); }
                let linked = self.g.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
                let (c, u) = ui::create_block(ui, &mut self.g.name, linked.as_deref(), &mut self.g.auto_update);
                if c { self.publish_gen(cx, true); } if u { self.publish_gen(cx, false); }
                if ui.button("Save PNG...").clicked() { if let Some(t) = &self.g.res { let px = t.read(&self.gpu); if let Some(p) = ui::save_png(t.w, t.h, &px, &ui::slug(&self.g.name)) { self.status = format!("Saved {p}"); } } }
                if !self.status.is_empty() { ui::hint(ui, &self.status); }
                ui::hint(ui, if is_f { "Filters read the source texture and never change it." } else { "Every pattern is exactly periodic, so the texture tiles seamlessly." });
            });
            ui::section(ui, "2. Animate it (optional)", false, |ui| {
                let nm = self.g.name.clone(); if self.anim_g.target != self.g.linked { self.anim_g.set_target(self.g.linked); }
                if self.g.dirty { self.gen_render(cx); } let src = self.g.res.as_ref(); self.anim_g.ui(ui, cx, &self.lab, &self.rs, src, &nm);
            });
            if released && self.g.auto_update && self.g.linked.is_some() { if self.g.dirty { self.gen_render(cx); } self.publish_gen(cx, false); }
        }); });
        egui::Panel::top("pg_top").show(ui, |ui| { ui.horizontal(|ui| {
            if self.g.sel < np { ui.label("tile"); egui::ComboBox::from_id_salt("pg_size").selected_text(format!("{} px", self.g.size)).show_ui(ui, |ui| { for s in ui::SIZES { if ui.selectable_value(&mut self.g.size, *s, format!("{s} px")).clicked() { self.g.dirty = true; } } }); }
            ui.label("preview"); egui::ComboBox::from_id_salt("pg_tiles").selected_text(format!("{0}x{0}", self.g.tiles)).show_ui(ui, |ui| { for n in 1..=6u32 { ui.selectable_value(&mut self.g.tiles, n, format!("{n}x{n}")); } });
            ui.label("layout"); egui::ComboBox::from_id_salt("pg_layout").selected_text(LAYOUTS[self.g.layout as usize]).show_ui(ui, |ui| { for (i, s) in LAYOUTS.iter().enumerate() { ui.selectable_value(&mut self.g.layout, i as u32, *s); } });
            ui.label("rotate"); ui.add(egui::Slider::new(&mut self.g.rot, 0.0..=359.0).max_decimals(0)); ui.checkbox(&mut self.cube_on, "3D cube");
            ui.separator(); if let Some(r) = &self.g.res { ui.weak(format!("{}x{} tile - {:.1} ms GPU", r.w, r.h, self.g.ms)); }
        }); });
        if self.g.dirty { self.gen_render(cx); }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(20, 17, 14))).show(ui, |ui| {
            let cw = 280.0f32; let mut side = ui::fit_side(ui, 8.0); if self.cube_on { side = side.min(ui.available_width() - cw - 24.0).max(96.0); }
            let mut cube = std::mem::take(&mut self.cube); let (rs, lab, mut o) = (self.rs.clone(), self.lab.clone(), self.cube_o); let (graph, at, on) = (self.anim_g.graph.clone(), self.anim_g.t, self.cube_on);
            ui.horizontal_top(|ui| {
                ui.add_space(((ui.available_width() - side - if on { cw + 16.0 } else { 0.0 }) / 2.0).max(0.0));
                ui.vertical(|ui| { if let Some(t) = &self.g.res { self.pv_gen.show(ui, &rs, &lab, t, &PrevOpts { reps: self.g.tiles, layout: self.g.layout, rot: self.g.rot, guides: true, ..Default::default() }, None, side); } else { ui.add_space(60.0); ui.label("Choose a source texture on the right to preview this filter."); } });
                if on { if let Some(t) = &self.g.res { ui.add_space(8.0); ui.vertical(|ui| { ui.add_space(((ui.available_height() - 240.0) / 2.0).max(0.0)); cube.column(ui, &rs, &lab, t, graph.as_ref(), at, &mut o, cw); }); } }
            });
            self.cube = cube; self.cube_o = o;
        });
    }
}

impl Tab for PatternsTab {
    fn id(&self) -> &'static str { "patterns" }
    // ---- help overlay text (QA) ----
    fn help(&self) -> &'static str { "Left / right mouse - draw primary / secondary colour\nAlt+click - pick a colour from the cell\nCtrl+Z / Ctrl+Y (Ctrl+Shift+Z) - undo / redo\nStrokes mirror / wrap per the symmetry group" }
    fn title(&self) -> &'static str { "PATTERNS" }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.d.linked.is_some_and(|id| cx.shared.texture(id).is_none()) { self.d.linked = None; }
        if self.g.linked.is_some_and(|id| cx.shared.texture(id).is_none()) { self.g.linked = None; }
        egui::Panel::top("pat_mode").show(ui, |ui| { ui.horizontal(|ui| { ui.strong("PATTERN"); if ui.selectable_label(self.mode == Mode::Design, "Design a motif").clicked() { self.mode = Mode::Design; } if ui.selectable_label(self.mode == Mode::Generate, "Generate patterns").clicked() { self.mode = Mode::Generate; self.g.dirty = true; }
            ui.weak(if self.mode == Mode::Design { "Draw once - symmetry + wrap make it tile perfectly." } else { "Parametric seamless patterns, motif scatter and texture filters." }); }); });
        match self.mode { Mode::Design => self.design_ui(ui, cx), Mode::Generate => self.generate_ui(ui, cx) }
    }
    fn ready(&self) -> bool { self.d.tex.is_some() }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let d = &self.d; let g = &self.g;
        let st = State { mode: self.mode, design: DesignState { cell: d.n, sym: d.sym, kal: d.kal, wrap: d.wrap, grid: d.grid, layout: d.layout, reps: d.reps, rot: d.rot, c1: d.c1, c2: d.c2, palette: d.palette.clone(), name: d.name.clone(), bake: d.bake, linked: d.linked, stamp: d.stamp },
            genr: GenSaved { sel: g.sel, size: g.size, tiles: g.tiles, layout: g.layout, rot: g.rot, pvals: defs::PATTERNS.iter().enumerate().map(|(i, p)| (p.id.to_string(), g.pvals[i].clone())).collect(), fvals: defs::FILTERS.iter().enumerate().map(|(i, f)| (f.id.to_string(), g.fvals[i].clone())).collect(), name: g.name.clone(), linked: g.linked, src: g.src, auto_update: g.auto_update },
            quick_d: Some(self.anim_d.o.clone()), quick_g: Some(self.anim_g.o.clone()), flip: Some(self.anim_g.flip.clone()) };
        let mut v = vec![]; if let Ok(b) = serde_json::to_vec_pretty(&st) { v.push(("state.json".to_string(), b)); }
        if let Ok(b) = crate::project::png(d.n, d.n, &d.img, image::ExtendedColorType::Rgba8) { v.push(("design.png".to_string(), b)); } v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(st) = e.get("state.json").and_then(|b| serde_json::from_slice::<State>(b).ok()) {
            self.mode = st.mode; let s = st.design; let d = &mut self.d;
            d.n = s.cell.clamp(4, 2048); d.sym = s.sym.min(SYMS.len() - 1); d.kal = s.kal.clamp(2, 12); d.wrap = s.wrap; d.grid = s.grid; d.layout = s.layout.min(2); d.reps = s.reps.clamp(2, 6); d.rot = s.rot; d.c1 = s.c1; d.c2 = s.c2; d.palette = s.palette; d.name = s.name; d.bake = s.bake.max(1); d.linked = s.linked; d.stamp = s.stamp.min(defs::STAMPS.len() - 1);
            let gs = st.genr; let g = &mut self.g; g.sel = gs.sel.min(defs::PATTERNS.len() + defs::FILTERS.len() - 1); g.size = gs.size.clamp(16, 16384); g.tiles = gs.tiles.clamp(1, 6); g.layout = gs.layout.min(2); g.rot = gs.rot; g.name = gs.name; g.linked = gs.linked; g.src = gs.src; g.auto_update = gs.auto_update;
            for (i, p) in defs::PATTERNS.iter().enumerate() { if let Some(v) = gs.pvals.get(p.id) { let mut v = v.clone(); v.fit(p.params, p.colors); g.pvals[i] = v; } }
            for (i, f) in defs::FILTERS.iter().enumerate() { if let Some(v) = gs.fvals.get(f.id) { let mut v = v.clone(); v.fit(f.params, f.colors); g.fvals[i] = v; } }
            if let Some(q) = st.quick_d { self.anim_d.o = q; } if let Some(q) = st.quick_g { self.anim_g.o = q; } if let Some(f) = st.flip { self.anim_g.flip = f; }
            self.anim_d.set_target(self.d.linked); self.anim_g.set_target(self.g.linked); self.g.dirty = true;
        }
        if let Some((w, h, px)) = e.get("design.png").and_then(|b| crate::project::decode_rgba(b)) { if w == h && w == self.d.n { self.d.img = px; } }
        self.d.tex = None; self.d.touch();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        // design: draw with p4m symmetry + wrap, stamp, shapes
        let d = &mut self.d; d.sym = 6; d.n = 32; d.img = Design::blank(32, d.c2); d.push_undo();
        for (a, b) in line_pts(3, 2, 12, 14) { d.put(a, b, [232, 222, 196, 255]); }
        for (a, b) in ellipse_pts(5, 3, 14, 12, false) { d.put(a, b, [200, 80, 60, 255]); }
        d.tool = Tool::Stamp; d.stamp = 11; d.apply_at(22, 20, [232, 222, 196, 255], true); d.sym = 3; d.stamp = 0; d.apply_at(8, 24, [255, 210, 63, 255], true); d.sym = 6; d.touch(); d.layout = 1;
        let (n, px) = d.bake_image(); println!("design bake {n}px ({} bytes)", px.len()); self.publish_design(cx, true);
        // generate-mode: two pattern renders + a filter chain at 2048 timed
        let t0 = std::time::Instant::now(); let big = LabTex::new(&self.gpu, 2048, 2048);
        for (i, p) in defs::PATTERNS.iter().enumerate() { let v = Vals::new(p.params, p.colors); self.lab.render_gen(Family::Pat, i as u32, 0, &v.p, &v.c, &big); } self.lab.sync();
        println!("bench: all {} patterns at 2048x2048 in {:.1} ms total", defs::PATTERNS.len(), t0.elapsed().as_secs_f32() * 1000.0);
        let t0 = std::time::Instant::now(); let b2 = run_filter(&self.lab, &defs::FILTERS[4], &Vals::new(defs::FILTERS[4].params, defs::FILTERS[4].colors), &big); self.lab.sync(); println!("bench: blur r3 at 2048x2048 {:.1} ms ({}x{})", t0.elapsed().as_secs_f32() * 1000.0, b2.w, b2.h);
        self.mode = Mode::Generate; self.g.sel = defs::PATTERNS.iter().position(|p| p.id == "hex").unwrap(); self.g.size = 512; self.g.tiles = 3; self.g.dirty = true; self.g.name = "hex".into();
        self.gen_render(cx); self.publish_gen(cx, true); self.anim_g.o.kind = "scroll".into(); self.anim_g.rebuild(); if let Some(id) = self.g.linked { self.anim_g.apply_to(id); }
        self.cube_on = true; self.cube.yaw = 0.9;
        if std::env::var("KILN_PAT_MODE").is_ok_and(|v| v == "design") { self.mode = Mode::Design; }
    }
}
