//! PATTERNS: DESIGN (pixel motif editor with symmetry, wrap-around drawing and live GPU tiling) and GENERATE (parametric seamless patterns, motif scatter, texture filters).
use super::*;
use crate::texgen::{anim::QuickOpts, defs::{self, FilterDef, Group}, cube::{CubeOpts, CubePreview}, ui::{self, AnimPanel, FlipSettings, PrevOpts, Preview, SharedGpu, Thumbs, Vals}, Family, Lab, LabTex};
use serde::{Deserialize, Serialize};

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { Box::new(PatternsTab::new(gpu, rs)) }

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] enum Mode { Design, Generate }
#[derive(Clone, Copy, PartialEq, Eq)] enum Tool { Pencil, Eraser, Fill, Line, Rect, Ellipse, Stamp, Spray, Dither, Picker }
const TOOLS: &[(Tool, &str)] = &[(Tool::Pencil, "Pencil"), (Tool::Eraser, "Eraser"), (Tool::Fill, "Fill"), (Tool::Line, "Line"), (Tool::Rect, "Rect"), (Tool::Ellipse, "Ellipse"), (Tool::Stamp, "Stamp"), (Tool::Spray, "Spray"), (Tool::Dither, "Dither"), (Tool::Picker, "Picker")];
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

struct Stroke { x0: i32, y0: i32, last: Pt, rgba: [u8; 4], base: Vec<u8>, shape: bool }
struct Design {
    n: u32, img: Vec<u8>, undo: Vec<(u32, Vec<u8>)>, redo: Vec<(u32, Vec<u8>)>, tool: Tool, size: i32, round: bool, filled: bool, c1: [u8; 3], c2: [u8; 3],
    stamp: usize, srot: u32, sflip: bool, sscale: i32, sym: usize, kal: i32, wrap: bool, grid: bool, layout: u32, reps: u32, rot: f32, pal: usize, palette: Vec<[u8; 3]>,
    name: String, bake: u32, tex: Option<LabTex>, tex_id: Option<egui::TextureId>, tex_dirty: bool, stroke: Option<Stroke>, mouse: Option<Pt>, linked: Option<u32>, bake_tex: Option<LabTex>, rev: u32, baked_rev: u32, rng: u64,
}
impl Design {
    fn new() -> Self {
        let n = 32; let c2 = defs::hex_rgb("#2b3a55");
        Design { n, img: Self::blank(n, c2), undo: vec![], redo: vec![], tool: Tool::Pencil, size: 1, round: false, filled: false, c1: defs::hex_rgb("#e8dec4"), c2, stamp: 0, srot: 0, sflip: false, sscale: 1, sym: 0, kal: 6, wrap: true, grid: true, layout: 0, reps: 3, rot: 0.0,
            pal: 0, palette: defs::PALETTES[0].1.iter().map(|h| defs::hex_rgb(h)).collect(), name: "pattern".into(), bake: 1, tex: None, tex_id: None, tex_dirty: true, stroke: None, mouse: None, linked: None, bake_tex: None, rev: 1, baked_rev: 0, rng: ui::seed_from_time() }
    }
    fn blank(n: u32, c: [u8; 3]) -> Vec<u8> { (0..n * n).flat_map(|_| [c[0], c[1], c[2], 255]).collect() }
    fn snapshot(&self) -> (u32, Vec<u8>) { (self.n, self.img.clone()) }
    fn push_undo(&mut self) { let s = self.snapshot(); self.undo.push(s); if self.undo.len() > 60 { self.undo.remove(0); } self.redo.clear(); }
    fn touch(&mut self) { self.tex_dirty = true; self.rev += 1; }
    fn do_undo(&mut self) { if let Some((n, d)) = self.undo.pop() { let s = self.snapshot(); self.redo.push(s); self.n = n; self.img = d; self.touch(); } }
    fn do_redo(&mut self) { if let Some((n, d)) = self.redo.pop() { let s = self.snapshot(); self.undo.push(s); self.n = n; self.img = d; self.touch(); } }
    fn pixel(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let n = self.n as i32; let (mut x, mut y) = (x, y);
        if self.wrap { x = md(x, n); y = md(y, n); } else if x < 0 || y < 0 || x >= n || y >= n { return; }
        let i = ((y * n + x) * 4) as usize; self.img[i..i + 4].copy_from_slice(&c);
    }
    fn sym(&self, x: i32, y: i32) -> Vec<Pt> { sym_points(SYMS[self.sym].0, x, y, self.n as i32, self.kal) }
    fn put_raw(&mut self, x: i32, y: i32, c: [u8; 4]) { for (sx, sy) in self.sym(x, y) { self.pixel(sx, sy, c); } }
    fn put(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let r = self.size; let lo = (r - 1) / 2;
        for (sx, sy) in self.sym(x, y) { for dy in 0..r { for dx in 0..r {
            if self.round && r > 2 && ((dx as f32 - (r - 1) as f32 / 2.0).hypot(dy as f32 - (r - 1) as f32 / 2.0)) > r as f32 / 2.0 { continue; }
            self.pixel(sx + dx - lo, sy + dy - lo, c); } } }
    }
    fn flood(&mut self, x: i32, y: i32, c: [u8; 4]) {
        let n = self.n as i32; if !self.wrap && (x < 0 || y < 0 || x >= n || y >= n) { return; } let (x, y) = (md(x, n), md(y, n));
        let at = |x: i32, y: i32| ((y * n + x) * 4) as usize; let t: [u8; 4] = self.img[at(x, y)..at(x, y) + 4].try_into().unwrap(); if t == c { return; }
        let mut st = vec![(x, y)];
        while let Some((x, y)) = st.pop() { let i = at(x, y); if self.img[i..i + 4] != t { continue; } self.img[i..i + 4].copy_from_slice(&c);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let (mut a, mut b) = (x + dx, y + dy); if self.wrap { a = md(a, n); b = md(b, n); } else if a < 0 || b < 0 || a >= n || b >= n { continue; } st.push((a, b)); } }
    }
    fn apply_at(&mut self, x: i32, y: i32, c: [u8; 4], first: bool) {
        match self.tool {
            Tool::Pencil => self.put(x, y, c), Tool::Eraser => self.put(x, y, [0; 4]), Tool::Dither => { if (x + y) & 1 == 0 { self.put(x, y, c); } }
            Tool::Spray => { let r = (self.size * 3).max(2); for _ in 0..r * 2 { let a = ui::rand01(&mut self.rng) * 6.283; let d = ui::rand01(&mut self.rng) * r as f32; self.put((x as f32 + a.cos() * d).round() as i32, (y as f32 + a.sin() * d).round() as i32, c); } }
            Tool::Stamp if first => { let c2 = [self.c2[0], self.c2[1], self.c2[2], 255]; for (dx, dy, k) in stamp_pixels(self.stamp, self.srot, self.sflip, self.sscale) { self.put_raw(x + dx, y + dy, if k == 2 { c2 } else { c }); } }
            _ => {}
        }
    }
    fn transform(&mut self, f: impl Fn(i32, i32, i32) -> (i32, i32)) { self.push_undo(); let n = self.n as i32; let mut o = vec![0u8; self.img.len()];
        for y in 0..n { for x in 0..n { let (sx, sy) = f(x, y, n); let a = ((md(sy, n) * n + md(sx, n)) * 4) as usize; let b = ((y * n + x) * 4) as usize; o[b..b + 4].copy_from_slice(&self.img[a..a + 4]); } } self.img = o; self.touch(); }
    fn resize(&mut self, n: u32) { self.push_undo(); let old = self.n; let mut o = vec![0u8; (n * n * 4) as usize]; for y in 0..n { for x in 0..n { let (sx, sy) = (x * old / n, y * old / n); let a = ((sy * old + sx) * 4) as usize; let b = ((y * n + x) * 4) as usize; o[b..b + 4].copy_from_slice(&self.img[a..a + 4]); } } self.n = n; self.img = o; self.touch(); }
    /// Arrange the cell by its layout and repeat k x k so a plain repeat is seamless (half-drop / brick are baked in).
    fn bake_image(&self) -> (u32, Vec<u8>) {
        let n = self.n as i32; let k = (self.bake * if self.layout == 0 { 1 } else { 2 }) as i32; let sz = n * k; let mut out = vec![0u8; (sz * sz * 4) as usize];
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
        if d.baked_rev != d.rev { let (n, px) = d.bake_image(); d.bake_tex = Some(LabTex::from_rgba(&self.gpu, n, n, &px)); d.baked_rev = d.rev; }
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
            ui::section(ui, "Tools", true, |ui| {
                ui.horizontal_wrapped(|ui| { for (t, l) in TOOLS { if ui.selectable_label(d.tool == *t, *l).clicked() { d.tool = *t; } } });
                ui.horizontal(|ui| { ui.label("brush"); ui.add(egui::DragValue::new(&mut d.size).range(1..=8)); ui.checkbox(&mut d.round, "round"); ui.checkbox(&mut d.filled, "filled shapes"); });
                ui::hint(ui, "Right mouse draws with the secondary color; Alt+click picks; Ctrl+Z undo.");
            });
            ui::section(ui, "Symmetry & tiling", true, |ui| {
                egui::ComboBox::from_id_salt("pd_sym").selected_text(SYMS[d.sym].1).width(200.0).show_ui(ui, |ui| { for (i, s) in SYMS.iter().enumerate() { ui.selectable_value(&mut d.sym, i, s.1); } });
                if SYMS[d.sym].0.starts_with("kal") { ui.horizontal(|ui| { ui.label("folds"); ui.add(egui::DragValue::new(&mut d.kal).range(2..=12)); }); }
                ui.horizontal(|ui| { ui.checkbox(&mut d.wrap, "wrap-around drawing"); ui.checkbox(&mut d.grid, "grid"); });
                egui::ComboBox::from_id_salt("pd_layout").selected_text(LAYOUTS[d.layout as usize]).width(200.0).show_ui(ui, |ui| { for (i, s) in LAYOUTS.iter().enumerate() { ui.selectable_value(&mut d.layout, i as u32, *s); } });
                ui::hint(ui, "Strokes are mirrored/rotated by the group and wrap at the cell edges, so the tile is always seamless. Half-drop / brick are baked on create.");
            });
            ui::section(ui, "Cell", true, |ui| {
                ui.horizontal(|ui| { ui.label("size"); let mut n = d.n; egui::ComboBox::from_id_salt("pd_cell").selected_text(format!("{n} px")).show_ui(ui, |ui| { for s in [8u32, 12, 16, 24, 32, 48, 64, 96, 128] { ui.selectable_value(&mut n, s, format!("{s} px")); } }); if n != d.n { d.resize(n); } });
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
        egui::Panel::top("pd_top").show(ui, |ui| { ui.horizontal(|ui| { ui.label("tiles"); egui::ComboBox::from_id_salt("pd_reps").selected_text(format!("{0}x{0}", self.d.reps)).show_ui(ui, |ui| { for n in 2..=6u32 { ui.selectable_value(&mut self.d.reps, n, format!("{n}x{n}")); } });
            ui.label("rotate preview"); ui.add(egui::Slider::new(&mut self.d.rot, 0.0..=359.0)); ui.checkbox(&mut self.cube_on, "3D cube"); ui.separator(); let n = self.d.n; ui.weak(format!("{n}x{n} cell - {} - wrap {}", SYMS[self.d.sym].1, if self.d.wrap { "on" } else { "off" })); }); });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(20, 17, 14))).show(ui, |ui| {
            let cw = 260.0f32; let side = (((ui.available_width() - if self.cube_on { cw + 12.0 } else { 0.0 }) / 2.0 - 12.0).min(ui.available_height() - 10.0)).max(64.0);
            let mut cube = std::mem::take(&mut self.cube); let (rs, lab, mut o) = (self.rs.clone(), self.lab.clone(), self.cube_o); let (graph, at, on) = (self.anim_d.graph.clone(), self.anim_d.t, self.cube_on);
            ui.horizontal_centered(|ui| {
                if on { if let Some(t) = &self.d.tex { cube.column(ui, &rs, &lab, t, graph.as_ref(), at, &mut o, cw); ui.add_space(8.0); } }
                ui.vertical(|ui| { ui.weak("CELL - draw here"); self.canvas(ui, side); });
                ui.vertical(|ui| { ui.weak("TILED PREVIEW"); if let Some(t) = &self.d.tex { self.pv_cell.show(ui, &self.rs, &self.lab, t, &PrevOpts { reps: self.d.reps, layout: self.d.layout, rot: self.d.rot, guides: true, ..Default::default() }, None, side); } });
            });
            self.cube = cube; self.cube_o = o;
        });
    }
    fn canvas(&mut self, ui: &mut egui::Ui, side: f32) {
        let n = self.d.n as i32; let z = (side / n as f32).floor().max(2.0); let sz = z * n as f32;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(sz, sz), egui::Sense::click_and_drag());
        let checker = |i: i32, j: i32| if (i + j) % 2 == 0 { egui::Color32::from_rgb(43, 37, 29) } else { egui::Color32::from_rgb(58, 50, 39) };
        let cs = (z * 2.0).max(8.0); let nc = (sz / cs).ceil() as i32; for j in 0..nc { for i in 0..nc { let r = egui::Rect::from_min_size(rect.min + egui::vec2(i as f32 * cs, j as f32 * cs), egui::vec2(cs, cs)).intersect(rect); ui.painter().rect_filled(r, 0.0, checker(i, j)); } }
        if let Some(id) = self.d.tex_id { ui.painter().image(id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE); }
        if self.d.grid && z >= 6.0 { let st = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(26)); for i in 0..=n { let o = i as f32 * z; ui.painter().line_segment([rect.min + egui::vec2(o, 0.0), rect.min + egui::vec2(o, sz)], st); ui.painter().line_segment([rect.min + egui::vec2(0.0, o), rect.min + egui::vec2(sz, o)], st); } }
        let g = egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 210, 63, 180)); let (mx, my) = (rect.center().x, rect.center().y); let s = SYMS[self.d.sym].0;
        if ["mx", "pmm", "p4m"].contains(&s) { ui.painter().line_segment([egui::pos2(mx, rect.top()), egui::pos2(mx, rect.bottom())], g); } if ["my", "pmm", "p4m"].contains(&s) { ui.painter().line_segment([egui::pos2(rect.left(), my), egui::pos2(rect.right(), my)], g); }
        if ["diag", "p4m"].contains(&s) { ui.painter().line_segment([rect.left_top(), rect.right_bottom()], g); }
        ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(2.0, ui::ACCENT), egui::StrokeKind::Outside);
        // input
        let cell = |p: egui::Pos2| ((((p.x - rect.left()) / z).floor()) as i32, (((p.y - rect.top()) / z).floor()) as i32);
        let hover = resp.hover_pos().map(cell); self.d.mouse = hover;
        if let Some((hx, hy)) = hover { let r = if self.d.tool == Tool::Stamp { 1 } else { self.d.size }; let lo = (r - 1) / 2; ui.painter().rect_stroke(egui::Rect::from_min_size(rect.min + egui::vec2((hx - lo) as f32 * z, (hy - lo) as f32 * z), egui::vec2(r as f32 * z, r as f32 * z)), 0.0, egui::Stroke::new(1.0, egui::Color32::WHITE), egui::StrokeKind::Inside); }
        let (pp, sp, pd, sd, pr, sr) = ui.input(|i| (i.pointer.button_pressed(egui::PointerButton::Primary), i.pointer.button_pressed(egui::PointerButton::Secondary), i.pointer.button_down(egui::PointerButton::Primary), i.pointer.button_down(egui::PointerButton::Secondary), i.pointer.button_released(egui::PointerButton::Primary), i.pointer.button_released(egui::PointerButton::Secondary)));
        let alt = ui.input(|i| i.modifiers.alt); let shift = ui.input(|i| i.modifiers.shift);
        if (pp || sp) && resp.hovered() { if let Some((x, y)) = hover {
            let d = &mut self.d; let col = if sp { d.c2 } else { d.c1 }; let rgba = [col[0], col[1], col[2], 255];
            if d.tool == Tool::Picker || alt { if x >= 0 && y >= 0 && x < n && y < n { let i = ((y * n + x) * 4) as usize; let c = [d.img[i], d.img[i + 1], d.img[i + 2]]; d.set_color(if sp { 2 } else { 1 }, c); } }
            else { d.push_undo();
                if d.tool == Tool::Fill { for (sx, sy) in d.sym(x, y) { d.flood(sx, sy, rgba); } d.touch(); }
                else { let shape = matches!(d.tool, Tool::Line | Tool::Rect | Tool::Ellipse); d.stroke = Some(Stroke { x0: x, y0: y, last: (x, y), rgba, base: d.img.clone(), shape }); if !shape { d.apply_at(x, y, rgba, true); } d.touch(); } } } }
        if (pd || sd) && self.d.stroke.is_some() { if let Some((x, y)) = hover { let d = &mut self.d; let st = d.stroke.take().unwrap();
            if st.shape { d.img.copy_from_slice(&st.base); let fill = d.filled || shift; let pts = match d.tool { Tool::Line => line_pts(st.x0, st.y0, x, y), Tool::Rect => rect_pts(st.x0, st.y0, x, y, fill), _ => ellipse_pts(st.x0, st.y0, x, y, fill) }; for (a, b) in pts { d.put(a, b, st.rgba); } }
            else if d.tool != Tool::Stamp { for (a, b) in line_pts(st.last.0, st.last.1, x, y) { d.apply_at(a, b, st.rgba, false); } }
            d.stroke = Some(Stroke { last: (x, y), ..st }); d.touch(); } }
        if pr || sr { self.d.stroke = None; }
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
            d.n = s.cell.clamp(4, 256); d.sym = s.sym.min(SYMS.len() - 1); d.kal = s.kal.clamp(2, 12); d.wrap = s.wrap; d.grid = s.grid; d.layout = s.layout.min(2); d.reps = s.reps.clamp(2, 6); d.rot = s.rot; d.c1 = s.c1; d.c2 = s.c2; d.palette = s.palette; d.name = s.name; d.bake = s.bake.max(1); d.linked = s.linked; d.stamp = s.stamp.min(defs::STAMPS.len() - 1);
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
