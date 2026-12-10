use crate::gpu::Gpu;
use crate::modules::*;
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Color32, Pos2, Rect as ERect, Sense, Stroke as EStroke, pos2, vec2};
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::{any::Any, path::Path, sync::Arc, sync::Mutex};
use std::{
    cell::Cell,
    collections::HashMap,
    time::{Duration, Instant},
};

mod anim;
mod brush_panel;
mod buf;
mod canvas;
pub mod lasso;
mod colour_panel;
mod float;
mod import_menu;
mod layer_panel;
mod layers;
pub(crate) mod new_texture;
mod ops;
mod smudge;
mod soft;
mod tools;
use anim::{Kind, QuickAnim};
use buf::{PixBuf, Rect};
use canvas::{DrawCb, GpuDoc, Pipes, U};
use float::{Float, Mv};
use ops::Img;
use tools::*;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(Paint::new(gpu, rs))
}

const PUBLISH_DELAY: Duration = Duration::from_millis(120);
const MAX_BRUSH: i32 = 128;
const SPRING: Duration = Duration::from_millis(250);

struct Doc {
    id: u32,
    buf: PixBuf,
    gpu: GpuDoc,
    rev: u32,
    push_at: Cell<Option<Instant>>,
    stack: layers::Stack,
    view: Option<PixBuf>,
}

struct Draw {
    soft: Vec<((f32, f32), (f32, f32), soft::Stroke)>,
    from: (f32, f32),
    raw: (f32, f32),
    tool: Tool,
    x0: i32,
    y0: i32,
    lx: i32,
    ly: i32,
    a: [u8; 4],
    o: [u8; 4],
    new_sel: bool,
    mv: Option<Mv>,
    /// A Smudge or Blur stroke under way.
    smear: Option<smudge::Smear>,
}
/// Puts a picked-up piece at (nx, ny) over the picture as it was when the drag began, clearing where it came from
/// unless it is a copy. Returns the piece's lasso shape at its new place, if it has one.
fn place_moved(buf: &mut PixBuf, m: &Mv, nx: i32, ny: i32, wrap: bool) -> Option<lasso::Shape> {
    buf.revert();
    // The layer as it was without the piece, so a piece carried again leaves no new hole behind it.
    float::restore(buf, &m.base, Rect::new(m.sx, m.sy, m.fl.w, m.fl.h));
    match &m.shaped {
        Some(shape) => {
            lasso::stamp(buf, &m.fl, nx, ny);
            Some(shape.moved_to(nx, ny))
        }
        None => {
            blit(buf, &m.fl, nx, ny, false, wrap);
            None
        }
    }
}
enum Drag {
    Pan { start: Pos2, pan0: egui::Vec2 },
    Pick(u8),
    Draw(Draw),
}

#[derive(Clone, Copy, PartialEq)]
enum ResizeMode {
    Scale,
    Crop,
}
enum Dialog {
    New(Box<new_texture::Form>),
    Resize { w: i32, h: i32, mode: ResizeMode },
    Rename { id: u32, name: String },
    Delete { id: u32 },
    Import { name: String, img: Img, into: bool, w: i32, h: i32 },
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    opts: Opts,
    c1: [u8; 3],
    c2: [u8; 3],
    recent: Vec<[u8; 3]>,
    palette: Vec<[u8; 3]>,
    cur: Option<u32>,
    tool: Tool,
    /// The shape inside the colour wheel's hue ring.
    wheel: crate::ui::colour_wheel::Shape,
}
fn default_palette() -> Vec<[u8; 3]> {
    ops::palette_presets()[0].1.iter().filter_map(|h| ops::hex2rgb(h)).collect()
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            opts: Opts::default(),
            c1: [0xe8, 0xde, 0xc4],
            c2: [0x25, 0x1f, 0x19],
            recent: vec![],
            palette: default_palette(),
            cur: None,
            tool: Tool::Brush,
            wheel: Default::default(),
        }
    }
}

pub struct Paint {
    wanted_history: Option<bool>,
    gpu: Gpu,
    srgb_target: bool,
    docs: HashMap<u32, Doc>,
    cur: Option<u32>,
    tool: Tool,
    opts: Opts,
    c1: [u8; 3],
    c2: [u8; 3],
    recent: Vec<[u8; 3]>,
    palette: Vec<[u8; 3]>,
    hex1: String,
    hex2: String,
    zoom: f32,
    pan: egui::Vec2,
    fit_pending: bool,
    canvas_rect: ERect,
    drag: Option<Drag>,
    sel: Option<Rect>,
    shape: Option<lasso::Shape>,
    /// The lifted selection that stays floating between drags (see float.rs).
    float: Option<Float>,
    outline: Vec<(f32, f32)>,
    words: String,
    word_size: f32,
    turn: f32,
    grow: [f32; 2],
    clip: Option<Img>,
    mouse: Option<(i32, i32)>,
    rng: u32,
    adj: [f32; 4],
    extract_n: i32,
    quant_cols: i32,
    levels: i32,
    noise_amt: f32,
    off_xy: [i32; 2],
    seam_blend: f32,
    anims: HashMap<u32, QuickAnim>,
    dialog: Option<Dialog>,
    thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    /// Layer previews by layer uid, with the pixel version they show.
    layer_thumbs: HashMap<u32, (u64, egui::TextureHandle)>,
    /// The Brushes panel: the user's saved brushes, sample strokes by brush setting, the name being typed, and the
    /// last save error.
    brushes_mine: Vec<brush_panel::Mine>,
    brush_previews: HashMap<String, egui::TextureHandle>,
    brush_name: String,
    brush_error: Option<String>,
    status: String,
    start: Instant,
    ev_cursor: u64,
    pressure: Option<f32>,
    pen_pressure: bool,
    spring: Option<(Tool, Instant, bool)>,
    dock: u8,
    edit2: bool,
    /// The colour wheel's shape, and the HSV it shows (kept so the hue holds while a grey is picked).
    wheel: crate::ui::colour_wheel::Shape,
    wheel_hsv: crate::ui::colour_wheel::Hsv,
    shift_held: bool,
    fine: Option<(f32, f32)>,
    line_from: Option<(f32, f32)>,
    kept: HashMap<u32, (serde_json::Value, Vec<Vec<u8>>)>,
    layers_open: bool,
}

fn tool_icon(p: &egui::Painter, t: Tool, c: Pos2, col: Color32) {
    let s = EStroke::new(1.6, col);
    let sq = |x: f32, y: f32, w: f32| ERect::from_min_size(c + vec2(x, y), vec2(w, w));
    match t {
        Tool::Brush => {
            p.line_segment([c + vec2(-1.0, 1.0), c + vec2(6.0, -6.0)], EStroke::new(2.2, col));
            p.circle_filled(c + vec2(-3.5, 3.5), 3.2, col);
        }
        Tool::Pencil => crate::theme::glyph(p, "pen", c, col),
        Tool::Move => crate::theme::glyph(p, "move", c, col),
        Tool::Wand => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(2.0, -2.0)], EStroke::new(2.0, col));
            for (x, y) in [(4.5, -4.5), (1.0, -6.5), (6.5, -1.0)] {
                p.circle_filled(c + vec2(x, y), 1.2, col);
            }
        }
        Tool::Smudge => {
            p.line_segment([c + vec2(-2.0, 6.0), c + vec2(3.0, -4.0)], EStroke::new(3.0, col));
            p.add(egui::Shape::line(vec![c + vec2(-6.0, -2.0), c + vec2(-3.0, -5.0), c + vec2(0.0, -2.0), c + vec2(3.0, -5.0)], s));
        }
        Tool::Blur => {
            p.circle_filled(c + vec2(0.0, 1.5), 4.5, col.gamma_multiply(0.45));
            p.circle_stroke(c + vec2(0.0, 1.5), 4.5, s);
            p.line_segment([c + vec2(0.0, -6.5), c + vec2(0.0, -3.0)], s);
        }
        Tool::Eraser => crate::theme::glyph(p, "eraser", c, col),
        Tool::Fill => crate::theme::glyph(p, "bucket", c, col),
        Tool::Dither => {
            for (i, j) in [(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)] {
                p.rect_filled(sq(-6.0 + i as f32 * 4.0, -6.0 + j as f32 * 4.0, 4.0), 0.0, col);
            }
            p.rect_stroke(sq(-6.0, -6.0, 12.0), 0.0, EStroke::new(1.0, col), egui::StrokeKind::Middle);
        }
        Tool::Spray => {
            for (x, y) in
                [(-5.0, -3.0), (-1.0, -6.0), (3.0, -4.0), (-3.0, 1.0), (1.0, -1.0), (5.0, 1.0), (-5.0, 5.0), (0.0, 4.0), (4.0, 6.0)]
            {
                p.circle_filled(c + vec2(x, y), 1.1, col);
            }
        }
        Tool::Line => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], s);
            p.circle_filled(c + vec2(-6.0, 6.0), 1.8, col);
            p.circle_filled(c + vec2(6.0, -6.0), 1.8, col);
        }
        Tool::Rect => {
            p.rect_stroke(ERect::from_center_size(c, vec2(13.0, 10.0)), 1.0, s, egui::StrokeKind::Middle);
        }
        Tool::Ellipse => {
            p.circle_stroke(c, 6.0, s);
        }
        Tool::Gradient => {
            for i in 0..4 {
                p.rect_filled(
                    ERect::from_min_size(c + vec2(-6.0 + i as f32 * 3.0, -6.0), vec2(3.0, 12.0)),
                    0.0,
                    col.gamma_multiply(1.0 - i as f32 * 0.28),
                );
            }
            p.rect_stroke(sq(-6.0, -6.0, 12.0), 0.0, EStroke::new(1.0, col), egui::StrokeKind::Middle);
        }
        Tool::Pick => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(1.5, -1.5)], EStroke::new(2.0, col));
            p.circle_filled(c + vec2(3.5, -3.5), 3.2, col);
        }
        Tool::Lasso => {
            let loop_points: Vec<Pos2> = [(-6.0, 0.0), (-3.0, -5.0), (3.0, -4.0), (6.0, 1.0), (1.0, 4.0), (-4.0, 3.0), (-2.0, 7.0)]
                .iter()
                .map(|(x, y)| c + vec2(*x, *y))
                .collect();
            p.add(egui::Shape::line(loop_points, EStroke::new(1.4, col)));
        }
        Tool::Text => {
            p.line_segment([c + vec2(-5.0, -5.5), c + vec2(5.0, -5.5)], EStroke::new(2.0, col));
            p.line_segment([c + vec2(0.0, -5.5), c + vec2(0.0, 6.0)], EStroke::new(2.0, col));
        }
        Tool::Select => {
            let r = ERect::from_center_size(c, vec2(13.0, 11.0));
            for (a, b) in [
                (r.left_top(), r.right_top()),
                (r.right_top(), r.right_bottom()),
                (r.right_bottom(), r.left_bottom()),
                (r.left_bottom(), r.left_top()),
            ] {
                let n = 4;
                for k in 0..n {
                    if k % 2 == 0 {
                        let (u, v) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                        p.line_segment([a + (b - a) * u, a + (b - a) * v], EStroke::new(1.4, col));
                    }
                }
            }
        }
    }
}
/// The tool column's width: a 30 px tool button, the dock's 8 px margin on each side and its outline.
const TOOL_COLUMN_W: f32 = 48.0;
fn tool_btn(ui: &mut egui::Ui, t: Tool, selected: bool, title: &str, key: char) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let p = ui.painter();
    let hot = resp.hovered();
    if selected {
        p.rect_filled(rect, 6.0, crate::theme::a(crate::theme::ACCENT, 30));
        p.rect_stroke(rect, 6.0, EStroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 110)), egui::StrokeKind::Inside);
    } else if hot {
        p.rect_filled(rect, 6.0, crate::theme::SURFACE_RAISED);
    }
    tool_icon(
        p,
        t,
        rect.center() - vec2(0.0, 0.5),
        if selected {
            crate::theme::ACCENT
        } else if hot {
            crate::theme::TEXT
        } else {
            crate::theme::TEXT_SECONDARY
        },
    );
    resp.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                    .color(crate::theme::TEXT),
            );
            ui.label(egui::RichText::new(key.to_string()).monospace().color(crate::theme::TEXT_MUTED));
        });
        ui.label(egui::RichText::new(hint(t)).small().color(crate::theme::TEXT_SECONDARY));
    })
}

use crate::ui::egui_util::rgb as c32;
fn rgba(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}
type Copy2 = ((f32, f32), (f32, f32));
fn copies(o: &Opts, w: f32, h: f32) -> Vec<Copy2> {
    let mut flips = vec![(1.0, 1.0)];
    if o.sym_x {
        flips.push((-1.0, 1.0));
    }
    if o.sym_y {
        flips.push((1.0, -1.0));
    }
    if o.sym_x && o.sym_y {
        flips.push((-1.0, -1.0));
    }
    let mut shifts: Vec<(f32, f32)> = vec![(0.0, 0.0)];
    if o.wrap {
        for x in [-w, 0.0, w] {
            for y in [-h, 0.0, h] {
                if (x, y) != (0.0, 0.0) {
                    shifts.push((x, y));
                }
            }
        }
    }
    let mut all = vec![];
    for f in &flips {
        for s in &shifts {
            all.push((*f, *s));
        }
    }
    all
}
fn mirrored(p: (f32, f32), flip: (f32, f32), shift: (f32, f32), w: f32, h: f32) -> (f32, f32) {
    ((if flip.0 < 0.0 { w - p.0 } else { p.0 }) + shift.0, (if flip.1 < 0.0 { h - p.1 } else { p.1 }) + shift.1)
}
fn is_img_ext(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e))
}

impl Paint {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        rs.renderer.write().callback_resources.insert(Pipes::new(&gpu.device, rs.target_format));
        let s = Saved::default();
        Self {
            wanted_history: None,
            gpu: gpu.clone(),
            srgb_target: rs.target_format.is_srgb(),
            docs: HashMap::new(),
            cur: None,
            tool: s.tool,
            opts: s.opts,
            c1: s.c1,
            c2: s.c2,
            recent: vec![],
            palette: s.palette,
            hex1: ops::rgb2hex(s.c1),
            hex2: ops::rgb2hex(s.c2),
            zoom: 8.0,
            pan: vec2(0.0, 0.0),
            fit_pending: true,
            canvas_rect: ERect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            drag: None,
            sel: None,
            shape: None,
            float: None,
            outline: vec![],
            words: String::new(),
            word_size: 24.0,
            turn: 0.0,
            grow: [100.0, 100.0],
            clip: None,
            mouse: None,
            rng: 0x9e3779b9,
            adj: [0.0; 4],
            extract_n: 16,
            quant_cols: 16,
            levels: 4,
            noise_amt: 8.0,
            off_xy: [0, 0],
            seam_blend: 0.3,
            anims: HashMap::new(),
            dialog: None,
            thumbs: HashMap::new(),
            layer_thumbs: HashMap::new(),
            brushes_mine: brush_panel::load_mine(),
            brush_previews: HashMap::new(),
            brush_name: String::new(),
            brush_error: None,
            status: String::new(),
            start: Instant::now(),
            ev_cursor: 0,
            pressure: None,
            pen_pressure: true,
            spring: None,
            dock: 0,
            edit2: false,
            wheel: s.wheel,
            wheel_hsv: crate::ui::colour_wheel::hsv_from_rgb(s.c1),
            shift_held: false,
            fine: None,
            line_from: None,
            kept: HashMap::new(),
            layers_open: true,
        }
    }

    fn load_doc(&self, cx: &TabCtx, id: u32) -> Option<Doc> {
        let t = cx.shared.texture(id)?;
        let (w, h) = (t.w as i32, t.h as i32);
        let (stack, buf) = self
            .kept
            .get(&id)
            .and_then(|(meta, pictures)| layers::Stack::load(meta, pictures, &t.rgba, w, h))
            .unwrap_or_else(|| (layers::Stack::default(), PixBuf::new(w, h, t.rgba.to_vec())));
        Some(Doc { id, buf, gpu: GpuDoc::new(&self.gpu.device, w, h), rev: t.rev, push_at: Cell::new(None), stack, view: None })
    }
    fn publish(doc: &mut Doc, cx: &mut TabCtx) {
        doc.stack.same_size(doc.buf.w, doc.buf.h);
        cx.shared.update_texture(doc.id, doc.buf.w as u32, doc.buf.h as u32, doc.stack.flat(&doc.buf));
        doc.rev = cx.shared.texture(doc.id).map_or(doc.rev, |t| t.rev);
        doc.push_at.set(None);
    }
    fn sync(&mut self, cx: &mut TabCtx) -> Option<Doc> {
        let ids: Vec<u32> = cx.shared.textures.iter().map(|t| t.id).collect();
        for (id, d) in &self.docs {
            if cx.shared.texture(*id).is_some_and(|t| t.rev != d.rev) && d.push_at.get().is_none() {
                match d.stack.save(&d.buf) {
                    Some(made) => {
                        self.kept.insert(*id, made);
                    }
                    None => {
                        self.kept.remove(id);
                    }
                }
            }
        }
        self.docs.retain(|id, d| ids.contains(id) && (d.push_at.get().is_some() || cx.shared.texture(*id).is_some_and(|t| t.rev == d.rev)));
        self.anims.retain(|id, _| ids.contains(id));
        if self.cur.is_none_or(|c| !ids.contains(&c)) {
            self.cur = ids.first().copied();
            self.reset_view_state();
        }
        let id = self.cur?;
        if !self.docs.contains_key(&id) {
            let d = self.load_doc(cx, id)?;
            self.kept.remove(&id);
            self.docs.insert(id, d);
            self.fit_pending = true;
        }
        let dragging = self.drag.is_some();
        for d in self.docs.values_mut() {
            if let Some(t) = d.push_at.get() {
                if !dragging && t.elapsed() >= PUBLISH_DELAY {
                    Self::publish(d, cx);
                }
            }
        }
        self.docs.remove(&id)
    }
    fn consume_shared_events(&mut self, cx: &mut TabCtx) {
        for ev in cx.shared.poll(&mut self.ev_cursor) {
            match ev {
                SharedEvent::Removed(id) => {
                    self.docs.remove(&id);
                    self.kept.remove(&id);
                    self.anims.remove(&id);
                    self.thumbs.remove(&id);
                    if self.cur == Some(id) {
                        self.cur = None;
                        self.reset_view_state();
                    }
                    if matches!(self.dialog, Some(Dialog::Rename { id: i, .. } | Dialog::Delete { id: i }) if i == id) {
                        self.dialog = None;
                    }
                }
                SharedEvent::Reset => {
                    self.docs.clear();
                    self.kept.clear();
                    self.anims.clear();
                    self.thumbs.clear();
                    self.cur = None;
                    self.reset_view_state();
                }
                SharedEvent::Renamed(_) | SharedEvent::Added(_) | SharedEvent::Updated(_) => {}
            }
        }
        if let Some(id) = cx.shared.take_focus() {
            if cx.shared.texture(id).is_some() {
                self.select_tex(id);
            }
        }
    }
    fn reset_view_state(&mut self) {
        self.sel = None;
        self.adj = [0.0; 4];
        self.drag = None;
        self.fit_pending = true;
    }
    fn select_tex(&mut self, id: u32) {
        if self.cur != Some(id) {
            self.line_from = None;
            self.cur = Some(id);
            self.reset_view_state();
        }
    }
    fn add_tex(&mut self, cx: &mut TabCtx, name: &str, w: i32, h: i32, px: Vec<u8>) -> u32 {
        let id = cx.shared.add_texture(name, w as u32, h as u32, px);
        self.select_tex(id);
        id
    }
    fn mark_changed(doc: &Doc) {
        doc.push_at.set(Some(Instant::now()));
    }

    fn thumbs(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        self.thumbs.retain(|id, _| cx.shared.texture(*id).is_some());
        for t in &cx.shared.textures {
            if self.thumbs.get(&t.id).is_some_and(|(r, _)| *r == t.rev) {
                continue;
            }
            let (tw, th, px) = ops::thumb(t.w as usize, t.h as usize, &t.rgba, 56);
            let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
            self.thumbs.insert(t.id, (t.rev, ctx.load_texture(format!("paint_thumb_{}", t.id), img, egui::TextureOptions::NEAREST)));
        }
    }

    fn fit(&mut self, doc: &Doc) {
        let k = if self.opts.tile { 3.0 } else { 1.0 };
        let r = self.canvas_rect;
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let z = ((r.width() - 40.0) / (w * k)).min((r.height() - 40.0) / (h * k)).max(0.02);
        self.zoom = if z >= 1.0 { ((z * 2.0).floor() / 2.0).max(1.0) } else { z };
        self.pan = vec2((r.width() - w * self.zoom) / 2.0, (r.height() - h * self.zoom) / 2.0);
    }
    fn to_texel(&self, p: Pos2) -> (i32, i32) {
        let o = self.canvas_rect.min + self.pan;
        (((p.x - o.x) / self.zoom).floor() as i32, ((p.y - o.y) / self.zoom).floor() as i32)
    }
    fn to_texel_f(&self, p: Pos2) -> (f32, f32) {
        let o = self.canvas_rect.min + self.pan;
        ((p.x - o.x) / self.zoom, (p.y - o.y) / self.zoom)
    }
    fn zoom_at(&mut self, p: Pos2, f: f32) {
        let nz = (self.zoom * f).clamp(0.02, 128.0);
        self.pan = crate::ui::canvas2d::zoom_about(self.pan, p - self.canvas_rect.min, self.zoom, nz);
        self.zoom = nz;
    }

    fn set_color(&mut self, n: u8, c: [u8; 3]) {
        if n == 2 {
            self.c2 = c;
            self.hex2 = ops::rgb2hex(c);
        } else {
            self.c1 = c;
            self.hex1 = ops::rgb2hex(c);
        }
    }
    fn push_recent(&mut self, c: [u8; 3]) {
        self.recent.retain(|x| *x != c);
        self.recent.insert(0, c);
        self.recent.truncate(14);
    }
    fn swap_colors(&mut self) {
        let (a, b) = (self.c1, self.c2);
        self.set_color(1, b);
        self.set_color(2, a);
    }

    fn eff_opts(&self) -> Opts {
        let mut o = self.opts.clone();
        if let (true, Some(p)) = (self.pen_pressure, self.pressure) {
            o.size = ((o.size as f32 * (0.25 + 0.75 * p.clamp(0.0, 1.0))).round() as i32).max(1);
        }
        o
    }
    fn begin_draw(&mut self, doc: &mut Doc, x: i32, y: i32, button: u8, alt: bool, ctrl: bool) {
        if alt || self.tool == Tool::Pick {
            self.pick_at(doc, x, y, button);
            self.drag = Some(Drag::Pick(button));
            if let Some(s) = &mut self.spring {
                s.2 = true;
            }
            return;
        }
        let (a, o) = if button == 2 { (rgba(self.c2), rgba(self.c1)) } else { (rgba(self.c1), rgba(self.c2)) };
        let tool = self.tool;
        if !matches!(tool, Tool::Select | Tool::Lasso | Tool::Move) {
            self.float = None;
        }
        doc.buf.guard = self.guard_for_tool();
        doc.buf.begin();
        self.push_recent(if button == 2 { self.c2 } else { self.c1 });
        let at = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let mut d = Draw { soft: vec![], from: at, raw: at, tool, x0: x, y0: y, lx: x, ly: y, a, o, new_sel: false, mv: None, smear: None };
        let (sel, mut rng) = (self.sel, self.rng);
        let eo = self.eff_opts();
        {
            let mut c = Ctx { o: &eo, sel, rng: &mut rng };
            match tool {
                // Inside a selection the lasso carries it like the rectangle does; anywhere else it starts a new one.
                Tool::Lasso => {
                    if self.inside_selection(x, y) {
                        d.mv = Some(self.carry(doc, ctrl));
                    } else {
                        self.deselect();
                        self.outline = vec![at];
                    }
                }
                Tool::Text => match lasso::text(&self.words, self.word_size, a, true) {
                    Some(image) => lasso::stamp(&mut doc.buf, &image, x, y),
                    None => self.status = "Type some words in the options first".into(),
                },
                Tool::Select => {
                    if self.inside_selection(x, y) {
                        d.mv = Some(self.carry(doc, ctrl));
                    } else {
                        self.sel = None;
                        d.new_sel = true;
                    }
                }
                Tool::Fill => {
                    flood(&mut doc.buf, &c, x, y, a);
                }
                Tool::Move => d.mv = Some(self.carry(doc, ctrl)),
                Tool::Wand => {
                    let spans = ops::flood_spans(&doc.buf.px, doc.buf.w, doc.buf.h, x, y, eo.tol, None);
                    self.shape = lasso::Shape::from_spans(&spans);
                    self.sel = self.shape.as_ref().map(|s| s.area);
                }
                Tool::Smudge | Tool::Blur => {
                    let kind = if tool == Tool::Smudge { smudge::Kind::Smudge } else { smudge::Kind::Blur };
                    d.smear = Some(smudge::Smear::new(&mut doc.buf, kind, at, eo.smear_size, eo.smear_strength, sel));
                }
                t if self.is_soft(t) => {
                    let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
                    let keep = doc.stack.list[doc.stack.active].keep_alpha;
                    for (flip, shift) in copies(&eo, w, h) {
                        let start = if self.shift_held { self.line_from.unwrap_or(at) } else { at };
                        let mut stroke = soft::Stroke::new(mirrored(start, flip, shift, w, h), [a[0], a[1], a[2]], t == Tool::Eraser, keep);
                        let first = soft::Soft { steady: 0.0, ..eo.brush };
                        stroke.dab(&mut doc.buf, &eo.brush, mirrored(start, flip, shift, w, h), self.force(), sel);
                        if start != at {
                            stroke.move_to(&mut doc.buf, &first, mirrored(at, flip, shift, w, h), self.force(), sel);
                        }
                        d.soft.push((flip, shift, stroke));
                    }
                }
                t if is_brush(t) => brush_at(&mut doc.buf, &mut c, t, x, y, a, o),
                _ => {}
            }
        }
        self.rng = rng;
        self.drag = Some(Drag::Draw(d));
        if matches!(tool, Tool::Fill | Tool::Text | Tool::Wand) {
            self.end_draw(doc);
        }
    }
    fn move_draw(&mut self, doc: &mut Doc, x: i32, y: i32, shift: bool) {
        let (sel, mut rng) = (self.sel, self.rng);
        let wrap = self.opts.wrap;
        let eo = self.eff_opts();
        let force = self.force();
        let fine = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let Some(Drag::Draw(d)) = &mut self.drag else {
            self.rng = rng;
            return;
        };
        d.raw = fine;
        if d.tool == Tool::Lasso && d.mv.is_none() {
            if self.outline.last().is_none_or(|p| (p.0 - fine.0).hypot(p.1 - fine.1) >= 0.7) {
                self.outline.push(fine);
            }
            self.rng = rng;
            return;
        }
        if let Some(smear) = &mut d.smear {
            smear.move_to(&mut doc.buf, fine, sel);
            self.rng = rng;
            return;
        }
        if !d.soft.is_empty() {
            let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
            for (flip, shifted, stroke) in &mut d.soft {
                stroke.move_to(&mut doc.buf, &eo.brush, mirrored(fine, *flip, *shifted, w, h), force, sel);
            }
            doc.buf.keep_inside_guard();
            self.rng = rng;
            return;
        }
        let mut new_sel = None;
        {
            let mut c = Ctx { o: &eo, sel, rng: &mut rng };
            match d.tool {
                t if is_brush(t) => {
                    brush_line(&mut doc.buf, &mut c, t, (d.lx, d.ly), (x, y), d.a, d.o);
                    d.lx = x;
                    d.ly = y;
                }
                Tool::Line | Tool::Rect | Tool::Ellipse if eo.smooth && !eo.wrap && !eo.sym_x && !eo.sym_y => {
                    doc.buf.revert();
                    let mut to = fine;
                    if shift {
                        let (ex, ey) = ops::constrain(d.tool == Tool::Line, d.x0, d.y0, x, y);
                        to = (ex as f32 + 0.5, ey as f32 + 0.5);
                    }
                    let what = match d.tool {
                        Tool::Line => soft::Outline::Line,
                        Tool::Rect => soft::Outline::Rect,
                        _ => soft::Outline::Ellipse,
                    };
                    soft::smooth_shape(
                        &mut doc.buf,
                        what,
                        d.from,
                        to,
                        eo.size as f32,
                        eo.fill_shape && d.tool != Tool::Line,
                        eo.round,
                        [d.a[0], d.a[1], d.a[2]],
                        sel,
                    );
                }
                Tool::Line | Tool::Rect | Tool::Ellipse => {
                    doc.buf.revert();
                    shape(&mut doc.buf, &mut c, d.tool, d.x0, d.y0, x, y, d.a, shift);
                }
                Tool::Gradient => {
                    doc.buf.revert();
                    gradient(&mut doc.buf, &c, d.x0, d.y0, x, y, d.a, d.o);
                }
                Tool::Select | Tool::Lasso => {
                    if d.new_sel {
                        let (w, h) = (doc.buf.w, doc.buf.h);
                        let (ax, bx) = (d.x0.min(x).max(0), d.x0.max(x).min(w - 1));
                        let (ay, by) = (d.y0.min(y).max(0), d.y0.max(y).min(h - 1));
                        new_sel = Some(Rect::new(ax, ay, bx - ax + 1, by - ay + 1));
                    } else if let (Some(m), Some(_)) = (&d.mv, sel) {
                        let (nx, ny) = (m.sx + x - d.x0, m.sy + y - d.y0);
                        if let Some(shape) = place_moved(&mut doc.buf, m, nx, ny, wrap) {
                            self.shape = Some(shape);
                        }
                        new_sel = Some(Rect::new(nx, ny, m.fl.w, m.fl.h));
                    }
                }
                // The layer, or the selection when there is one; the selection follows it.
                Tool::Move => {
                    if let Some(m) = &d.mv {
                        let (nx, ny) = (m.sx + x - d.x0, m.sy + y - d.y0);
                        if let Some(shape) = place_moved(&mut doc.buf, m, nx, ny, wrap) {
                            self.shape = Some(shape);
                        }
                        if sel.is_some() {
                            new_sel = Some(Rect::new(nx, ny, m.fl.w, m.fl.h));
                        }
                    }
                }
                _ => {}
            }
        }
        self.rng = rng;
        doc.buf.keep_inside_guard();
        if new_sel.is_some() {
            self.sel = new_sel;
        }
    }
    fn end_draw(&mut self, doc: &mut Doc) {
        let Some(d) = self.drag.take() else { return };
        match d {
            Drag::Draw(mut d) => {
                if d.tool == Tool::Lasso && d.mv.is_none() {
                    // A click, or a loop too small to see, is a click away: it clears the selection.
                    self.shape = lasso::Shape::from_outline(&self.outline, doc.buf.w, doc.buf.h).filter(|s| s.area.w * s.area.h > 1);
                    self.sel = self.shape.as_ref().map(|s| s.area);
                    self.outline.clear();
                }
                if !d.soft.is_empty() {
                    let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
                    let last = soft::Soft { steady: 0.0, ..self.eff_opts().brush };
                    let (force, sel) = (self.force(), self.sel);
                    for (flip, shift, stroke) in &mut d.soft {
                        stroke.move_to(&mut doc.buf, &last, mirrored(d.raw, *flip, *shift, w, h), force, sel);
                    }
                    self.line_from = Some(d.raw);
                }
                if d.tool == Tool::Select && d.new_sel && self.sel.is_some_and(|s| s.w * s.h <= 1) {
                    self.sel = None;
                }
                if doc.buf.end() {
                    doc.stack.wrote();
                    Self::mark_changed(doc);
                }
                doc.buf.guard = None;
                // A carried selection stays floating: the next drag moves the same piece.
                self.float = match (d.mv, self.sel) {
                    (Some(mv), Some(at)) if !self.opts.wrap => {
                        Some(Float { doc: doc.id, layer: doc.stack.active, version: doc.buf.version, at, mv })
                    }
                    _ => None,
                };
            }
            _ => {}
        }
    }
    fn inside_selection(&self, x: i32, y: i32) -> bool {
        self.sel.is_some_and(|s| s.contains(x, y)) && self.active_shape().is_none_or(|shape| shape.holds(x, y))
    }
    /// The piece a Select, Lasso or Move drag carries: the one still floating from the last drag, or the selection
    /// (the whole layer when nothing is selected) lifted now.
    fn carry(&self, doc: &Doc, copy: bool) -> Mv {
        let sel = self.sel;
        if let (Some(f), Some(at)) = (&self.float, sel) {
            if f.doc == doc.id && f.layer == doc.stack.active && f.version == doc.buf.version && f.at == at && !self.opts.wrap {
                return Mv { sx: at.x, sy: at.y, ..f.mv.clone() };
            }
        }
        Mv::lift(&doc.buf, sel.unwrap_or(doc.buf.full()), self.active_shape(), copy)
    }
    /// The one way to clear a selection, for every selection tool: a click away, Esc, Ctrl+D and the None button.
    fn deselect(&mut self) {
        self.sel = None;
        self.shape = None;
        self.float = None;
    }
    fn sample_xy(&self, doc: &Doc, x: i32, y: i32) -> Option<(i32, i32)> {
        if self.opts.tile {
            Some((x.rem_euclid(doc.buf.w), y.rem_euclid(doc.buf.h)))
        } else if x < 0 || y < 0 || x >= doc.buf.w || y >= doc.buf.h {
            None
        } else {
            Some((x, y))
        }
    }
    fn pick_at(&mut self, doc: &Doc, x: i32, y: i32, button: u8) {
        let Some((x, y)) = self.sample_xy(doc, x, y) else { return };
        let p = doc.buf.get(x, y);
        let c = [p[0], p[1], p[2]];
        self.set_color(button, c);
        self.push_recent(c);
    }

    fn undo(&mut self, doc: &mut Doc) {
        if doc.stack.undo(&mut doc.buf) {
            self.after_history(doc);
        }
    }
    fn redo(&mut self, doc: &mut Doc) {
        if doc.stack.redo(&mut doc.buf) {
            self.after_history(doc);
        }
    }
    fn is_soft(&self, t: Tool) -> bool {
        t == Tool::Brush || (t == Tool::Eraser && self.opts.smooth)
    }
    fn force(&self) -> f32 {
        if self.pen_pressure { self.pressure.unwrap_or(1.0) } else { 1.0 }
    }
    fn after_history(&mut self, doc: &Doc) {
        self.sel = self.sel.map(|s| s.clip(doc.buf.w, doc.buf.h)).filter(|s| !s.is_empty());
        Self::mark_changed(doc);
    }
    fn filter(&mut self, doc: &mut Doc, whole: bool, f: impl FnOnce(Img) -> Img) {
        doc.buf.guard = if whole { None } else { self.active_shape() };
        let r = if whole { doc.buf.full() } else { self.sel.unwrap_or(doc.buf.full()) };
        let out = f(doc.buf.crop(r));
        if out.w == r.w && out.h == r.h {
            doc.buf.begin();
            doc.buf.write_img(r.x, r.y, &out);
            if doc.buf.end() {
                doc.stack.wrote();
            }
        } else {
            doc.buf.replace_all(out.w, out.h, out.d);
            doc.stack.wrote();
            self.sel = None;
            self.fit_pending = true;
        }
        Self::mark_changed(doc);
    }
    fn active_shape(&self) -> Option<lasso::Shape> {
        self.shape.clone().filter(|shape| Some(shape.area) == self.sel)
    }
    fn guard_for_tool(&self) -> Option<lasso::Shape> {
        // Tools that move or pick the selection itself are not held inside it.
        if matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Text | Tool::Move | Tool::Wand) { None } else { self.active_shape() }
    }
    fn transform_selection(&mut self, doc: &mut Doc) {
        let Some(area) = self.sel else {
            self.status = "Select something first".into();
            return;
        };
        let shape = self.active_shape();
        let lifted = lasso::crop(&doc.buf, area, shape.as_ref());
        let made = lasso::transform(&lifted, self.turn, self.grow[0] / 100.0, self.grow[1] / 100.0, true);
        let (x, y) = (area.x + (area.w - made.w) / 2, area.y + (area.h - made.h) / 2);
        doc.buf.guard = None;
        doc.buf.begin();
        lasso::clear(&mut doc.buf, area, shape.as_ref());
        lasso::stamp(&mut doc.buf, &made, x, y);
        if doc.buf.end() {
            doc.stack.wrote();
            Self::mark_changed(doc);
        }
        self.shape = None;
        self.sel = Some(Rect::new(x, y, made.w, made.h).clip(doc.buf.w, doc.buf.h)).filter(|r| !r.is_empty());
        self.turn = 0.0;
        self.grow = [100.0, 100.0];
    }
    fn copy_sel(&mut self, doc: &Doc) {
        match self.sel {
            Some(s) => {
                self.clip = Some(lasso::crop(&doc.buf, s, self.active_shape().as_ref()));
                self.status = "Copied".into();
            }
            None => self.status = "Nothing selected".into(),
        }
    }
    fn clear_sel(&mut self, doc: &mut Doc) {
        if let Some(s) = self.sel {
            doc.buf.guard = None;
            doc.buf.begin();
            match self.active_shape() {
                Some(shape) => lasso::clear(&mut doc.buf, s, Some(&shape)),
                None => clear_rect(&mut doc.buf, s),
            }
            if doc.buf.end() {
                doc.stack.wrote();
                Self::mark_changed(doc);
            }
        }
    }
    fn paste(&mut self, doc: &mut Doc) {
        let Some(c) = self.clip.clone() else {
            self.status = "Clipboard empty".into();
            return;
        };
        let (x, y) = self.sel.map_or((0, 0), |s| (s.x, s.y));
        doc.buf.guard = None;
        doc.buf.begin();
        blit(&mut doc.buf, &c, x, y, true, self.opts.wrap);
        if doc.buf.end() {
            doc.stack.wrote();
        }
        Self::mark_changed(doc);
        self.sel = Some(Rect::new(x, y, c.w, c.h).clip(doc.buf.w, doc.buf.h));
    }
    fn apply_adj(&mut self, doc: &mut Doc) {
        doc.buf.guard = self.active_shape();
        let a = self.adj;
        if a == [0.0; 4] {
            return;
        }
        self.filter(doc, false, |mut i| {
            ops::hsbc(&mut i, a[0], a[1], a[2], a[3]);
            i
        });
        self.adj = [0.0; 4];
    }
    fn export_png(&mut self, doc: &Doc, name: &str, tags: crate::modules::PictureTags) {
        let n = format!("{name}.png");
        match crate::imgfmt::png_tagged(doc.buf.w as u32, doc.buf.h as u32, &doc.stack.flat(&doc.buf), tags)
            .map(|b| crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().add_filter("PNG", &["png"]).set_file_name(&n), b))
        {
            Ok(_) => {}
            Err(e) => self.status = format!("Export failed: {e}"),
        }
    }
    fn start_import(&mut self, p: &std::path::Path) {
        self.start_import_as(p, false);
    }
    fn start_import_as(&mut self, p: &std::path::Path, into: bool) {
        let Ok(b) = std::fs::read(p) else {
            self.status = format!("Could not read {}", p.display());
            return;
        };
        let Some((w, h, d)) = crate::imgfmt::decode_rgba(&b) else {
            self.status = "Could not decode image".into();
            return;
        };
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
        let (iw, ih) = (w.min(new_texture::MAX_SIDE as u32) as i32, h.min(new_texture::MAX_SIDE as u32) as i32);
        self.dialog = Some(Dialog::Import { name, img: Img { w: w as i32, h: h as i32, d }, into: into && self.cur.is_some(), w: iw, h: ih });
    }

    fn draw_noise(w: i32, h: i32) -> Vec<u8> {
        let mut i = Img::new(w, h);
        i.d.chunks_mut(4).for_each(|p| p[3] = 255);
        i.d.chunks_mut(4).for_each(|p| p[..3].fill(128));
        ops::add_noise(&mut i, 15.0, 7);
        i.d
    }

    fn tool_column(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (t, name, k) in TOOLS {
                if tool_btn(ui, t, self.tool == t, name, k).clicked() {
                    self.tool = t;
                    self.spring = None;
                }
            }
            ui.add_space(12.0);
            let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
            let p = ui.painter();
            let back = ERect::from_min_size(r.min + vec2(13.0, 13.0), vec2(22.0, 22.0));
            let front = ERect::from_min_size(r.min + vec2(1.0, 1.0), vec2(22.0, 22.0));
            p.rect_filled(back, 3.0, c32(self.c2));
            p.rect_stroke(back, 3.0, EStroke::new(1.0, crate::theme::BORDER), egui::StrokeKind::Outside);
            p.rect_filled(front, 3.0, c32(self.c1));
            p.rect_stroke(
                front,
                3.0,
                EStroke::new(1.5, if resp.hovered() { crate::theme::ACCENT } else { crate::theme::BACKGROUND }),
                egui::StrokeKind::Outside,
            );
            let resp = resp.on_hover_text("Colours: primary (left mouse) and secondary (right mouse). Click to pick colours");
            egui::Popup::menu(&resp)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .align(egui::RectAlign::RIGHT_START)
                .show(|ui| self.colour_popover(ui));
            if ui
                .add(egui::Button::new(egui::RichText::new("Swap").small().color(crate::theme::TEXT_SECONDARY)).frame(false))
                .on_hover_text("Swap primary and secondary (X)")
                .clicked()
            {
                self.swap_colors();
            }
            ui.add_space(6.0);
            let (spot, toggle) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
            let lit = self.layers_open;
            toggle.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, "Layers"));
            if lit || toggle.hovered() {
                ui.painter().rect_filled(spot, 5.0, if lit { crate::theme::SURFACE_SELECTED } else { crate::theme::SURFACE_RAISED });
            }
            crate::forge_ui::icon(
                ui.painter(),
                "layers2",
                spot.center(),
                if lit { crate::theme::ACCENT } else { crate::theme::TEXT_SECONDARY },
            );
            if toggle.on_hover_text("Show or hide the colour and layers panel").clicked() {
                self.layers_open = !self.layers_open;
            }
        });
    }
    fn colour_popover(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(250.0);
        ui.horizontal(|ui| {
            crate::theme::segmented(ui, &mut self.edit2, &[(false, "Brush colour", "Left mouse"), (true, "Second colour", "Right mouse")]);
            if crate::theme::quiet_button(ui, "Swap", "Swap the brush colour and the second colour (X)").clicked() {
                self.swap_colors();
            }
        });
        ui.add_space(4.0);
        let n = if self.edit2 { 2 } else { 1 };
        let cur = if self.edit2 { self.c2 } else { self.c1 };
        let mut c = c32(cur);
        if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
            self.set_color(n, [c.r(), c.g(), c.b()]);
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Hex").color(crate::theme::TEXT_SECONDARY));
            let hex = if self.edit2 { &mut self.hex2 } else { &mut self.hex1 };
            let r = ui.add(egui::TextEdit::singleline(hex).desired_width(80.0));
            if r.lost_focus() {
                let h = hex.clone();
                match ops::hex2rgb(&h) {
                    Some(c) => self.set_color(n, c),
                    None => self.set_color(n, cur),
                }
            }
        });
        if !self.recent.is_empty() {
            crate::theme::section(ui, "Recent");
            let (p, _) = Self::swatches(ui, &self.recent.clone(), false, true, 16.0);
            if let Some((m, c)) = p {
                self.set_color(m, c);
            }
        }
        ui.label(egui::RichText::new("The palette is in the bar under the canvas").small().color(crate::theme::TEXT_MUTED));
    }
    fn tool_options(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let t = self.tool;
            let name = TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1);
            ui.label(
                egui::RichText::new(name)
                    .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                    .color(crate::theme::TEXT),
            )
            .on_hover_text(hint(t));
            let o = &mut self.opts;
            if matches!(t, Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse) {
                crate::forge_ui::toggle(ui, &mut o.smooth, "Smooth edges", "Anti-aliased edges. Off gives hard pixels");
            }
            if t == Tool::Brush || (t == Tool::Eraser && o.smooth) {
                let b = &mut o.brush;
                // Picking a brush is in the docked Brushes panel (QA-0008); the bar holds the current brush's settings.
                ui.label(egui::RichText::new("Size").color(crate::theme::TEXT_SECONDARY));
                ui.add(crate::theme::drag_value(&mut b.size).range(1.0..=500.0).speed(0.4).max_decimals(1).suffix(" px"))
                    .on_hover_text("[ and ] change it");
                if t == Tool::Brush {
                    ui.label(egui::RichText::new("Round").color(crate::theme::TEXT_SECONDARY));
                    let mut round = b.roundness * 100.0;
                    if ui
                        .add(crate::theme::drag_value(&mut round).range(5.0..=100.0).speed(0.5).max_decimals(0).suffix(" %"))
                        .on_hover_text("100 % is a round tip; lower is a flat, calligraphy tip")
                        .changed()
                    {
                        b.roundness = round / 100.0;
                    }
                    if b.roundness < 0.999 {
                        ui.label(egui::RichText::new("Angle").color(crate::theme::TEXT_SECONDARY));
                        ui.add(crate::theme::drag_value(&mut b.angle).range(-90.0..=90.0).speed(0.5).max_decimals(0).suffix("°"))
                            .on_hover_text("The flat tip's angle");
                    }
                }
                for (label, tip, value) in [
                    ("Hard", "How crisp the edge is", &mut b.hardness),
                    ("Opacity", "The darkest one stroke can get (number keys)", &mut b.opacity),
                    ("Flow", "How fast colour builds up", &mut b.flow),
                    ("Steady", "Smooths out a shaky hand", &mut b.steady),
                ] {
                    let mut percent = *value * 100.0;
                    ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
                    if ui
                        .add(
                            crate::theme::drag_value(&mut percent)
                                .range(if label == "Flow" || label == "Opacity" {
                                    1.0..=100.0
                                } else {
                                    0.0..=95.0 + if label == "Hard" { 5.0 } else { 0.0 }
                                })
                                .speed(0.5)
                                .max_decimals(0)
                                .suffix("%"),
                        )
                        .on_hover_text(tip)
                        .changed()
                    {
                        *value = percent / 100.0;
                    }
                }
                ui.menu_button("Pen ▾", |ui| {
                    ui.checkbox(&mut b.pressure_size, "Pressure changes size");
                    ui.checkbox(&mut b.pressure_opacity, "Pressure changes strength");
                });
            } else if matches!(t, Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse) {
                ui.label(egui::RichText::new("Size").color(crate::theme::TEXT_SECONDARY));
                ui.add(crate::theme::drag_value(&mut o.size).range(1..=MAX_BRUSH).suffix(" px")).on_hover_text("[ and ] change it");
                crate::theme::segmented(ui, &mut o.round, &[(false, "Square", "Square tip"), (true, "Round", "Round tip")]);
            }
            if matches!(t, Tool::Rect | Tool::Ellipse) {
                crate::forge_ui::toggle(ui, &mut o.fill_shape, "Filled", "");
            }
            if matches!(t, Tool::Fill | Tool::Wand) {
                ui.label(egui::RichText::new("Tolerance").color(crate::theme::TEXT_SECONDARY));
                ui.add(crate::theme::drag_value(&mut o.tol).range(0.0..=100.0).speed(0.5).suffix(" %"));
            }
            if t == Tool::Dither {
                egui::ComboBox::from_id_salt("dpat")
                    .selected_text(match o.dpat {
                        Dpat::Checker => "Checker",
                        Dpat::Bayer => "Bayer 4x4",
                        Dpat::HLines => "Scanlines",
                        Dpat::VLines => "Columns",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut o.dpat, Dpat::Checker, "Checker");
                        ui.selectable_value(&mut o.dpat, Dpat::Bayer, "Bayer 4x4 (density)");
                        ui.selectable_value(&mut o.dpat, Dpat::HLines, "Scanlines");
                        ui.selectable_value(&mut o.dpat, Dpat::VLines, "Columns");
                    });
                if o.dpat == Dpat::Bayer {
                    ui.label(egui::RichText::new("Density").color(crate::theme::TEXT_SECONDARY));
                    ui.add(crate::theme::slider(&mut o.density, 0.0..=1.0).step_by(0.0625));
                }
            }
            if t == Tool::Spray {
                ui.label(egui::RichText::new("Density").color(crate::theme::TEXT_SECONDARY));
                ui.add(crate::theme::slider(&mut o.spray, 0.02..=1.0));
            }
            if t == Tool::Gradient {
                crate::forge_ui::toggle(ui, &mut o.gdither, "Ordered dither", "");
                crate::forge_ui::toggle(
                    ui,
                    &mut o.gfade,
                    "Fade out",
                    "Fade the brush colour out to clear instead of to the second colour, so the drawing under it shows through",
                );
            }
            if matches!(t, Tool::Smudge | Tool::Blur) {
                ui.label(egui::RichText::new("Size").color(crate::theme::TEXT_SECONDARY));
                ui.add(crate::theme::drag_value(&mut o.smear_size).range(2.0..=500.0).speed(0.4).max_decimals(0).suffix(" px"));
                ui.label(egui::RichText::new("Strength").color(crate::theme::TEXT_SECONDARY));
                let mut pct = o.smear_strength * 100.0;
                if ui.add(crate::theme::drag_value(&mut pct).range(1.0..=100.0).speed(0.5).max_decimals(0).suffix(" %")).changed() {
                    o.smear_strength = pct / 100.0;
                }
            }
            if t == Tool::Text {
                ui.add(egui::TextEdit::singleline(&mut self.words).hint_text("Words").desired_width(180.0));
                ui.add(crate::theme::slider(&mut self.word_size, 6.0..=256.0).logarithmic(true).text("Size"));
            }
            if matches!(t, Tool::Select | Tool::Lasso | Tool::Wand) {
                if let Some(d) = doc.as_mut() {
                    if crate::theme::btn(ui, "Copy").on_hover_text("Ctrl+C").clicked() {
                        self.copy_sel(d);
                    }
                    if crate::theme::btn(ui, "Cut").on_hover_text("Ctrl+X").clicked() {
                        self.copy_sel(d);
                        self.clear_sel(d);
                    }
                    if crate::theme::btn(ui, "Paste").on_hover_text("Ctrl+V").clicked() {
                        self.paste(d);
                    }
                    if crate::theme::btn_any(ui, crate::theme::danger("Clear")).on_hover_text("Delete").clicked() {
                        self.clear_sel(d);
                    }
                    if crate::theme::btn(ui, "All").on_hover_text("Select all (Ctrl+A)").clicked() {
                        self.sel = Some(d.buf.full());
                    }
                    if crate::theme::btn(ui, "None").on_hover_text("Deselect (Ctrl+D or Esc)").clicked() {
                        self.deselect();
                    }
                    ui.separator();
                    ui.add(egui::DragValue::new(&mut self.turn).range(-180.0..=180.0).suffix("°").prefix("Turn "));
                    ui.add(egui::DragValue::new(&mut self.grow[0]).range(-800.0..=800.0).suffix("%").prefix("Wide "));
                    ui.add(egui::DragValue::new(&mut self.grow[1]).range(-800.0..=800.0).suffix("%").prefix("Tall "));
                    let changed = self.turn != 0.0 || self.grow != [100.0, 100.0];
                    let apply = ui.add_enabled(changed && self.sel.is_some(), egui::Button::new("Transform"));
                    if apply.on_disabled_hover_text("Select something, then change a number").clicked() {
                        self.transform_selection(d);
                    }
                }
            }
            crate::forge_ui::toggle(ui, &mut self.opts.sym_x, "Mirror X", "Draw the same on the other half");
            crate::forge_ui::toggle(ui, &mut self.opts.sym_y, "Mirror Y", "Draw the same upside down");
            crate::forge_ui::toggle(
                ui,
                &mut self.opts.wrap,
                "Wrap",
                "Strokes that leave one edge come back on the other, for tiling patterns",
            );
            crate::forge_ui::toggle(
                ui,
                &mut self.pen_pressure,
                "Pressure",
                "Brush size follows touch/pen force when the windowing system reports it",
            );
        });
    }
    fn new_dialog(&mut self, cx: &TabCtx) {
        let name = format!("canvas_{}", cx.shared.textures.len() + 1);
        self.dialog = Some(Dialog::New(Box::new(new_texture::Form::new(name, new_texture::load_memory()))));
    }
    fn doc_picker(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let (name, size) =
            match doc.as_ref().and_then(|d| cx.shared.texture(d.id).map(|t| (t.name.clone(), format!("{} × {}", d.buf.w, d.buf.h)))) {
                Some(x) => x,
                None => ("No canvas".to_string(), String::new()),
            };
        let ng = ui.painter().layout_no_wrap(
            name.clone(),
            egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()),
            crate::theme::TEXT,
        );
        let sg = ui.painter().layout_no_wrap(size, egui::FontId::proportional(crate::theme::text::BODY), crate::theme::TEXT_MUTED);
        let w = (ng.size().x.min(180.0) + sg.size().x + 70.0).max(150.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(r, 7.0, if resp.hovered() { crate::theme::SURFACE_RAISED } else { crate::theme::BACKGROUND });
        p.rect_stroke(r, 7.0, EStroke::new(1.0, crate::theme::BORDER), egui::StrokeKind::Inside);
        let tr = ERect::from_min_size(r.min + vec2(5.0, 4.0), vec2(22.0, 22.0));
        p.rect_filled(tr, 3.0, crate::theme::SURFACE_SUNKEN);
        if let Some((_, th)) = doc.as_ref().and_then(|d| self.thumbs.get(&d.id)) {
            let s = th.size_vec2();
            let ir = ERect::from_center_size(tr.center(), s * (22.0 / s.x.max(s.y)));
            p.image(th.id(), ir, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        }
        let tx = tr.right() + 8.0;
        let nw = ng.size().x.min(180.0);
        p.with_clip_rect(ERect::from_min_size(pos2(tx, r.min.y), vec2(nw, r.height()))).galley(
            pos2(tx, r.center().y - ng.size().y / 2.0),
            ng,
            crate::theme::TEXT,
        );
        p.galley(pos2(tx + nw + 8.0, r.center().y - sg.size().y / 2.0), sg, crate::theme::TEXT_MUTED);
        let cx0 = r.right() - 14.0;
        p.add(egui::Shape::convex_polygon(
            vec![pos2(cx0 - 4.0, r.center().y - 2.0), pos2(cx0 + 4.0, r.center().y - 2.0), pos2(cx0, r.center().y + 3.0)],
            crate::theme::TEXT_SECONDARY,
            EStroke::NONE,
        ));
        let resp = resp.on_hover_text("Your canvases: switch, make a new one, import a picture");
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.gallery(ui, cx, doc));
    }
    fn gallery(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        ui.set_width(372.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Canvases")
                    .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                    .color(crate::theme::TEXT),
            );
            ui.label(egui::RichText::new(format!("{}", cx.shared.textures.len())).color(crate::theme::TEXT_MUTED));
        });
        ui.add_space(4.0);
        let list: Vec<(u32, String, u32, u32)> = cx.shared.textures.iter().map(|t| (t.id, t.name.clone(), t.w, t.h)).collect();
        let mut act: Option<(&'static str, u32)> = None;
        egui::ScrollArea::vertical().max_height(430.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let cs = vec2(86.0, 104.0);
                for (k, (g, l, tip)) in [
                    ("plus", "New", "A blank canvas"),
                    ("import", "Import", "A picture as a new canvas or into this one. Dropping an image on the window works too"),
                ]
                .into_iter()
                .enumerate()
                {
                    let (r, resp) = ui.allocate_exact_size(cs, Sense::click());
                    let p = ui.painter();
                    let hot = resp.hovered();
                    p.rect_filled(r, 8.0, if hot { crate::theme::SURFACE_RAISED } else { crate::theme::BACKGROUND });
                    p.rect_stroke(
                        r,
                        8.0,
                        EStroke::new(1.0, if k == 0 { crate::theme::a(crate::theme::ACCENT, 140) } else { crate::theme::BORDER }),
                        egui::StrokeKind::Inside,
                    );
                    crate::theme::glyph(
                        p,
                        g,
                        r.center() - vec2(0.0, 12.0),
                        if k == 0 { crate::theme::ACCENT } else { crate::theme::TEXT_SECONDARY },
                    );
                    p.text(
                        r.center() + vec2(0.0, 14.0),
                        egui::Align2::CENTER_CENTER,
                        l,
                        egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()),
                        crate::theme::TEXT,
                    );
                    if resp.on_hover_text(tip).clicked() {
                        act = Some((if k == 0 { "new" } else { "import" }, 0));
                    }
                }
                for (id, name, w, h) in &list {
                    let (r, resp) = ui.allocate_exact_size(cs, Sense::click());
                    let p = ui.painter();
                    let sel = self.cur == Some(*id);
                    p.rect_filled(
                        r,
                        8.0,
                        if sel {
                            crate::theme::SURFACE_SELECTED
                        } else if resp.hovered() {
                            crate::theme::SURFACE_RAISED
                        } else {
                            crate::theme::SURFACE
                        },
                    );
                    if sel {
                        p.rect_stroke(r, 8.0, EStroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 150)), egui::StrokeKind::Inside);
                    }
                    let tr = ERect::from_min_size(r.min + vec2(7.0, 7.0), vec2(72.0, 64.0));
                    p.rect_filled(tr, 4.0, crate::theme::SURFACE_SUNKEN);
                    if let Some((_, th)) = self.thumbs.get(id) {
                        let s = th.size_vec2();
                        let k = (72.0 / s.x).min(64.0 / s.y);
                        p.image(
                            th.id(),
                            ERect::from_center_size(tr.center(), s * k),
                            ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            crate::theme::TEXT,
                        );
                    }
                    p.with_clip_rect(r.shrink(4.0)).text(
                        pos2(r.min.x + 7.0, tr.bottom() + 5.0),
                        egui::Align2::LEFT_TOP,
                        name,
                        egui::FontId::proportional(crate::theme::text::BODY),
                        crate::theme::TEXT,
                    );
                    p.text(
                        pos2(r.min.x + 7.0, tr.bottom() + 20.0),
                        egui::Align2::LEFT_TOP,
                        format!("{w} × {h}"),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_MUTED,
                    );
                    let resp = resp.on_hover_text(format!("{name}: click to open, double-click to rename, right-click for more"));
                    if resp.double_clicked() {
                        act = Some(("rename", *id));
                    } else if resp.clicked() {
                        act = Some(("open", *id));
                    }
                    resp.context_menu(|ui| {
                        for (l, a) in [("Open", "open"), ("Rename…", "rename"), ("Duplicate", "dup"), ("Delete…", "delete")] {
                            if crate::theme::btn_any(ui, l).clicked() {
                                act = Some((a, *id));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
        let Some((a, id)) = act else { return };
        match a {
            "new" => self.new_dialog(cx),
            "import" => crate::ui::files::pick("paint_img", || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS)),
            "open" => self.select_tex(id),
            "rename" => {
                let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                self.dialog = Some(Dialog::Rename { id, name });
            }
            "dup" => {
                let src = match doc.as_ref().filter(|d| d.id == id) {
                    Some(d) => Some((d.buf.w, d.buf.h, d.buf.px.clone())),
                    None => cx.shared.texture(id).map(|t| (t.w as i32, t.h as i32, t.rgba.to_vec())),
                };
                let name = cx.shared.texture(id).map_or("texture".into(), |t| format!("{}_copy", t.name));
                if let Some((w, h, px)) = src {
                    self.add_tex(cx, &name, w, h, px);
                }
            }
            "delete" => self.dialog = Some(Dialog::Delete { id }),
            _ => {}
        }
        if a != "dup" {
            ui.close();
        }
    }
    fn top_bar(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let name = doc.as_ref().and_then(|d| cx.shared.texture(d.id)).map_or(String::new(), |t| t.name.clone());
            self.doc_picker(ui, cx, doc);
            if crate::theme::quiet_button(ui, "+ New", "A new blank canvas").clicked() {
                self.new_dialog(cx);
            }
            if let Some(d) = doc.as_mut() {
                ui.separator();
                if let Some(redo) = self.wanted_history.take() {
                    if redo {
                        self.redo(d);
                    } else {
                        self.undo(d);
                    }
                }
                ui.separator();
                self.import_menu(ui, d);
                crate::forge_ui::toggle(ui, &mut self.opts.grid, "Grid", "Pixel grid (H)");
                if crate::forge_ui::toggle(ui, &mut self.opts.tile, "Tile 3×3", "See the canvas repeated, to check seams (T)") {
                    self.fit_pending = true;
                }
                if crate::theme::tool_button(ui, "fit", false, "Fit in view", "", "").clicked() {
                    self.fit_pending = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let has = doc.is_some();
                if crate::theme::enabled_group(ui, has, "There is no canvas to export yet", |ui| {
                    crate::theme::primary_button(ui, "export", "Export", "Save this canvas as a PNG file")
                })
                .inner
                .clicked()
                {
                    if let Some(d) = doc.as_ref() {
                        let tags = cx.shared.texture(d.id).map(|t| t.tags).unwrap_or_default();
                        self.export_png(d, if name.is_empty() { "texture" } else { &name }, tags);
                    }
                }
                let id = doc.as_ref().map(|d| d.id);
                let g = id.and_then(|i| self.anims.get(&i)).and_then(|a| a.graph_json());
                let mut act: Option<&'static str> = None;
                crate::theme::more_menu(ui, "More", |ui| {
                    if crate::theme::btn(ui, "New canvas…").clicked() {
                        act = Some("new");
                        ui.close();
                    }
                    if ui
                        .button("Import…")
                        .on_hover_text("An image as a new canvas or into this one. Dropping an image on the window works too")
                        .clicked()
                    {
                        act = Some("import");
                        ui.close();
                    }
                    ui.separator();
                    crate::theme::enabled_group(ui, has, "There is no canvas yet", |ui| {
                        if crate::theme::btn(ui, "Rename…").clicked() {
                            act = Some("rename");
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Resize…").clicked() {
                            act = Some("resize");
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Duplicate").clicked() {
                            act = Some("dup");
                            ui.close();
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete canvas…").color(crate::theme::DANGER)).clicked()
                        {
                            act = Some("delete");
                            ui.close();
                        }
                        ui.separator();
                        if crate::theme::btn(ui, "Open in Generate…")
                            .on_hover_text("Open Generate with this canvas as the starting point")
                            .clicked()
                        {
                            act = Some("generate");
                            ui.close();
                        }
                    });
                    if ui
                        .add_enabled(g.is_some(), egui::Button::new("Animate in Anim nodes"))
                        .on_hover_text("Open the node graph of this canvas's animation (pick an effect under Animate first)")
                        .on_disabled_hover_text("Pick an effect under Animate (top bar) first")
                        .clicked()
                    {
                        act = Some("nodes");
                        ui.close();
                    }
                });
                crate::theme::enabled_group(ui, has, "There is no canvas yet", |ui| {
                    ui.separator();
                    if crate::theme::icon_text_button(
                        ui,
                        "animate",
                        "Animate",
                        self.dock == 2,
                        "Quick canvas animations: scroll, water, pulse, flipbook…",
                    )
                    .clicked()
                    {
                        self.dock = if self.dock == 2 { 0 } else { 2 };
                    }
                    if crate::theme::icon_text_button(
                        ui,
                        "filter",
                        "Adjust",
                        self.dock == 1,
                        "Hue, saturation, brightness, contrast and filters (blur, quantize, dither, make seamless…)",
                    )
                    .clicked()
                    {
                        self.dock = if self.dock == 1 { 0 } else { 1 };
                    }
                });
                match (act, id) {
                    (Some("new"), _) => self.new_dialog(cx),
                    (Some("import"), _) => {
                        crate::ui::files::pick("paint_img", || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS))
                    }
                    (Some("rename"), Some(id)) => self.dialog = Some(Dialog::Rename { id, name: name.clone() }),
                    (Some("resize"), Some(_)) => {
                        if let Some(d) = doc.as_ref() {
                            self.dialog = Some(Dialog::Resize { w: d.buf.w, h: d.buf.h, mode: ResizeMode::Scale });
                        }
                    }
                    (Some("dup"), Some(_)) => {
                        if let Some(d) = doc.as_ref() {
                            let (w, h, px) = (d.buf.w, d.buf.h, d.stack.flat(&d.buf));
                            self.add_tex(cx, &format!("{name}_copy"), w, h, px);
                        }
                    }
                    (Some("delete"), Some(id)) => self.dialog = Some(Dialog::Delete { id }),
                    (Some("generate"), Some(id)) => {
                        mailbox::post("generate", "texture", id.to_string());
                        request_tab("generate");
                    }
                    (Some("nodes"), Some(id)) => {
                        if let Some(g) = g {
                            mailbox::post("nodes", "graph", serde_json::json!({"texture": id, "graph": g}).to_string());
                            request_tab("nodes");
                        }
                    }
                    _ => {}
                }
            });
        });
    }

    fn swatches(ui: &mut egui::Ui, list: &[[u8; 3]], removable: bool, wrap: bool, s: f32) -> (Option<(u8, [u8; 3])>, Option<usize>) {
        let mut pick = None;
        let mut rem = None;
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let body = |ui: &mut egui::Ui| {
            for (i, c) in list.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(s, s), Sense::click());
                ui.painter().rect_filled(r, 2.0, c32(*c));
                if resp.hovered() {
                    ui.painter().rect_stroke(r, 2.0, EStroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Inside);
                }
                let resp = resp.on_hover_text(format!(
                    "{}  ·  click = primary, right-click = secondary{}",
                    ops::rgb2hex(*c),
                    if removable { ", Shift+click = remove" } else { "" }
                ));
                if resp.clicked() {
                    if removable && ui.input(|i| i.modifiers.shift) {
                        rem = Some(i);
                    } else {
                        pick = Some((1, *c));
                    }
                }
                if resp.secondary_clicked() {
                    pick = Some((2, *c));
                }
            }
        };
        if wrap {
            ui.horizontal_wrapped(body);
        } else {
            ui.horizontal(body);
        }
        (pick, rem)
    }

    fn palette_bar(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: Option<&Doc>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let pal = self.palette.clone();
            let room = (ui.available_width() - 520.0).max(80.0);
            egui::ScrollArea::horizontal().id_salt("paint_pal_scroll").max_width(room).auto_shrink([true, true]).show(ui, |ui| {
                let (p, rem) = Self::swatches(ui, &pal, true, false, 18.0);
                if let Some((n, c)) = p {
                    self.set_color(n, c);
                }
                if let Some(i) = rem {
                    self.palette.remove(i);
                }
            });
            if pal.is_empty() {
                ui.label(egui::RichText::new("Empty palette").color(crate::theme::TEXT_MUTED));
            }
            if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add the primary colour to the palette").clicked()
                && !self.palette.contains(&self.c1)
            {
                self.palette.push(self.c1);
            }
            egui::ComboBox::from_id_salt("palpreset").selected_text("Presets").width(78.0).show_ui(ui, |ui| {
                for (name, cols) in ops::palette_presets() {
                    if ui.selectable_label(false, name).clicked() {
                        self.palette = cols.iter().filter_map(|h| ops::hex2rgb(h)).collect();
                    }
                }
            });
            crate::theme::more_menu(ui, "Palette", |ui| {
                if crate::theme::btn(ui, "Import palette…").clicked() {
                    crate::ui::files::pick("paint_pal", || {
                        crate::ui::files::Dialog::new().add_filter("Palette", &["hex", "gpl", "txt", "pal"])
                    });
                    ui.close();
                }
                if crate::theme::btn(ui, "Export palette…").clicked() {
                    let t: String = self.palette.iter().map(|c| format!("{}\n", &ops::rgb2hex(*c)[1..])).collect();
                    crate::ui::files::save_bytes(|| crate::ui::files::Dialog::new().set_file_name("palette.hex"), t.into_bytes());
                    ui.close();
                }
                if crate::theme::btn_any(ui, crate::theme::danger("Clear palette")).clicked() {
                    self.palette.clear();
                    ui.close();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(crate::theme::drag_value(&mut self.extract_n).range(2..=64).prefix("Colours "));
                    if ui
                        .add_enabled(doc.is_some(), egui::Button::new("Extract from canvas"))
                        .on_disabled_hover_text("Open a canvas first")
                        .clicked()
                    {
                        if let Some(d) = doc {
                            let p = ops::extract_palette(&d.buf.crop(d.buf.full()), self.extract_n as usize);
                            if !p.is_empty() {
                                self.palette = p;
                            }
                        }
                        ui.close();
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let Some(d) = doc else { return };
                ui.label(egui::RichText::new(format!("{}%", (self.zoom * 100.0).round())).color(crate::theme::TEXT_MUTED));
                if let Some((x, y)) = self.mouse {
                    if x >= 0 && y >= 0 && x < d.buf.w && y < d.buf.h {
                        let p = d.buf.get(x, y);
                        ui.monospace(format!(
                            "{x},{y}  {}{}",
                            ops::rgb2hex([p[0], p[1], p[2]]),
                            if p[3] < 255 { format!(" a{}", p[3]) } else { String::new() }
                        ));
                    }
                }
                if !self.status.is_empty() {
                    ui.colored_label(crate::theme::WARNING, &self.status);
                }
                let _ = cx;
            });
        });
        if let Some(p) = crate::ui::files::take("paint_pal") {
            match std::fs::read_to_string(&p) {
                Ok(t) => {
                    let v = parse_palette(&t);
                    if v.is_empty() {
                        self.status = "No colors found".into();
                    } else {
                        self.palette = v;
                    }
                }
                Err(e) => self.status = format!("Palette: {e}"),
            }
        }
    }

    fn float_card(&mut self, ctx: &egui::Context, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        if self.dock == 0 || doc.is_none() {
            return;
        }
        let r = self.canvas_rect;
        let w = 272.0f32.min(r.width() - 16.0);
        if w < 120.0 {
            return;
        }
        let title = if self.dock == 1 { "Adjust" } else { "Animate" };
        egui::Area::new(egui::Id::unique("paint_float_card"))
            .order(egui::Order::Middle)
            .fixed_pos(pos2(r.right() - w - 8.0, r.top() + 8.0))
            .show(ctx, |ui| {
                crate::theme::card().outer_margin(egui::Margin::ZERO).show(ui, |ui| {
                    ui.set_width(w - 20.0);
                    ui.spacing_mut().slider_width = (w - 150.0).max(60.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(title)
                                .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                                .color(crate::theme::TEXT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::quiet_button(ui, "Close", "Hide this card").clicked() {
                                self.dock = 0;
                            }
                        });
                    });
                    ui.add_space(2.0);
                    egui::ScrollArea::vertical().max_height((r.height() - 80.0).max(120.0)).show(ui, |ui| {
                        if self.dock == 1 {
                            self.adjust_panel(ui, doc.as_mut());
                        } else {
                            self.anim_panel(ui, cx, doc.as_ref());
                        }
                    });
                });
            });
    }

    fn adjust_panel(&mut self, ui: &mut egui::Ui, doc: Option<&mut Doc>) {
        for (i, (l, lo, hi)) in
            [("Hue", -180.0, 180.0), ("Saturation", -100.0, 100.0), ("Brightness", -100.0, 100.0), ("Contrast", -100.0, 100.0)]
                .into_iter()
                .enumerate()
        {
            ui.add(crate::theme::slider(&mut self.adj[i], lo..=hi).text(l).step_by(1.0));
        }
        let Some(d) = doc else { return };
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Apply").clicked() {
                self.apply_adj(d);
            }
            if crate::theme::btn(ui, "Reset").clicked() {
                self.adj = [0.0; 4];
            }
        });
        ui.separator();
        macro_rules! b {
            ($ui:expr, $l:expr, $whole:expr, $f:expr) => {
                if $crate::theme::btn_any($ui, $l).clicked() {
                    self.filter(d, $whole, $f);
                }
            };
        }
        ui.horizontal_wrapped(|ui| {
            b!(ui, "Invert", false, |mut i| {
                ops::invert(&mut i);
                i
            });
            b!(ui, "PSX 15-bit", false, |mut i| {
                ops::psx15(&mut i);
                i
            });
            b!(ui, "Blur", false, |mut i| {
                ops::blur(&mut i);
                i
            });
            b!(ui, "Sharpen", false, |mut i| {
                ops::sharpen(&mut i);
                i
            });
            b!(ui, "Flip H", false, |mut i| {
                ops::flip_h(&mut i);
                i
            });
            b!(ui, "Flip V", false, |i| ops::flip_v(&i));
            b!(ui, "Rotate 90", true, |i| ops::rot90(&i));
        });
        let pal = self.palette.clone();
        let (qc, lv, na, off, sb) = (self.quant_cols, self.levels, self.noise_amt, self.off_xy, self.seam_blend);
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::drag_value(&mut self.quant_cols).range(2..=256).prefix("Cols "));
            b!(ui, "Quantize", false, move |mut i| {
                ops::quantize_median(&mut i, qc as usize);
                i
            });
        });
        b!(ui, "Snap to palette", false, move |mut i| {
            ops::quantize_palette(&mut i, &pal);
            i
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::drag_value(&mut self.levels).range(2..=16).prefix("Lvl "));
            b!(ui, "Dither", false, move |mut i| {
                ops::ordered_dither(&mut i, lv);
                i
            });
            b!(ui, "Poster", false, move |mut i| {
                ops::posterize(&mut i, lv);
                i
            });
        });
        let seed = (self.start.elapsed().as_micros() & 0xffff_ffff) as u32;
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::drag_value(&mut self.noise_amt).range(0.0..=100.0).prefix("Amt "));
            b!(ui, "Add noise", false, move |mut i| {
                ops::add_noise(&mut i, na, seed);
                i
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::drag_value(&mut self.off_xy[0]).prefix("dX "));
            ui.add(crate::theme::drag_value(&mut self.off_xy[1]).prefix("dY "));
        });
        ui.horizontal_wrapped(|ui| {
            b!(ui, "Offset (wrap)", true, move |i| ops::offset_wrap(&i, off[0], off[1]));
            b!(ui, "Half", true, |i| ops::offset_wrap(&i, i.w >> 1, i.h >> 1));
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::drag_value(&mut self.seam_blend).range(0.02..=0.5).speed(0.01).prefix("Blend "));
            b!(ui, "Make seamless", true, move |i| ops::make_seamless(&i, sb));
        });
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Adjust ops act on the selection if one exists.");
    }

    fn anim_panel(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: Option<&Doc>) {
        let Some(d) = doc else {
            ui.weak("No canvas selected.");
            return;
        };
        let mut qa = self.anims.get(&d.id).cloned().unwrap_or_default();
        let before = qa.clone();
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Pick an effect. It plays here and is saved with the project.");
        let side = ui.available_width().min(220.0);
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let ppp = ui.ctx().pixels_per_point();
        let v = qa.eval(self.start.elapsed().as_secs_f64());
        let (cols, rows) = qa.grid();
        let (a, sc) = (v.rotate as f64 * std::f64::consts::TAU, v.scale.max(1e-4));
        let (cs, sn) = ((a.cos() as f32) / sc, (a.sin() as f32) / sc);
        let u = U {
            canvas_origin: [0.0; 2],
            zoom: 1.0,
            ppp,
            tex_size: [d.buf.w as f32, d.buf.h as f32],
            flags: if self.srgb_target { canvas::F_SRGB } else { 0 },
            mode: 1,
            adj: [0.0; 4],
            sel: [0.0; 4],
            m: [cs, -sn, sn, cs],
            p0: [v.off_x, v.off_y, v.bright, v.alpha],
            p1: [v.glow, v.frame, cols as f32, rows as f32],
            glow_col: [1.0, 0.812, 0.416, 1.0],
            area: [rect.min.x * ppp, rect.min.y * ppp, rect.width() * ppp, rect.height() * ppp],
            reps: [2.0, 0.0, 0.0, 0.0],
        };
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, DrawCb { slot: 1, u, view: d.gpu.view.clone() }));
        ui.painter().rect_stroke(rect, 0.0, EStroke::new(1.0, crate::theme::BORDER), egui::StrokeKind::Outside);
        if qa.kind != Kind::None {
            ui.ctx().request_repaint();
        }
        ui.horizontal_wrapped(|ui| {
            for (k, name, desc) in anim::KINDS {
                if ui.selectable_label(qa.kind == k, name).on_hover_text(desc).clicked() {
                    qa.kind = k;
                }
            }
        });
        ui.weak(anim::KINDS.iter().find(|k| k.0 == qa.kind).map_or("", |k| k.2));
        let k = qa.kind;
        if k != Kind::None && k != Kind::Flipbook {
            ui.add(crate::theme::slider(&mut qa.speed, 0.1..=4.0).text("speed"));
        }
        if matches!(k, Kind::Water | Kind::Pulse | Kind::Flicker | Kind::Blink | Kind::Breathe) {
            ui.add(crate::theme::slider(&mut qa.strength, 0.05..=1.0).text("strength"));
        }
        if k == Kind::Scroll {
            ui.horizontal_wrapped(|ui| {
                ui.label("direction");
                egui::Grid::new("dirpad").spacing([2.0, 2.0]).show(ui, |ui| {
                    for (n, (dx, dy, ch)) in [
                        (-1, -1, "NW"),
                        (0, -1, "N"),
                        (1, -1, "NE"),
                        (-1, 0, "W"),
                        (0, 0, "."),
                        (1, 0, "E"),
                        (-1, 1, "SW"),
                        (0, 1, "S"),
                        (1, 1, "SE"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if ui.add_sized([28.0, 20.0], egui::Button::new(ch).selected(qa.dir_x == dx && qa.dir_y == dy)).clicked()
                            && (dx != 0 || dy != 0)
                        {
                            qa.dir_x = dx;
                            qa.dir_y = dy;
                        }
                        if n % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            });
        }
        if k == Kind::Spin {
            ui.horizontal_wrapped(|ui| {
                ui.label("turn");
                if ui.selectable_label(qa.spin >= 0, "clockwise").clicked() {
                    qa.spin = 1;
                }
                if ui.selectable_label(qa.spin < 0, "counter").clicked() {
                    qa.spin = -1;
                }
            });
        }
        if k == Kind::Flipbook {
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::theme::drag_value(&mut qa.cols).range(1..=16).prefix("cols "));
                ui.add(crate::theme::drag_value(&mut qa.rows).range(1..=16).prefix("rows "));
                ui.add(crate::theme::drag_value(&mut qa.fps).range(0.5..=60.0).prefix("fps "));
            });
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Draw frames left to right, top to bottom on one sheet, then match columns x rows.",
            );
        }
        if qa != before {
            if qa.kind == Kind::None {
                self.anims.remove(&d.id);
            } else {
                self.anims.insert(d.id, qa.clone());
            }
        }
        let name = cx.shared.texture(d.id).map_or(String::new(), |t| t.name.clone());
        if qa.kind != Kind::None {
            ui.label(format!("Applied to \"{name}\"."));
        }
        if qa.kind != Kind::None
            && crate::theme::btn(ui, "Open in Anim nodes").on_hover_text("Keep building this animation as a node graph").clicked()
        {
            if let Some(g) = qa.graph_json() {
                mailbox::post("nodes", "graph", serde_json::json!({"texture": d.id, "graph": g}).to_string());
                request_tab("nodes");
            }
        }
        if qa.kind != Kind::None
            && crate::theme::btn(ui, "Copy node-graph JSON").on_hover_text("Same graph format as the Anim nodes tab").clicked()
        {
            if let Some(g) = qa.graph_json() {
                ui.ctx().copy_text(g.to_string());
            }
        }
    }

    fn handle_keys(&mut self, ui: &egui::Ui, doc: &mut Doc) {
        let ctx = ui.ctx();
        if ctx.text_edit_focused() {
            return;
        }
        let (events, mods) = ctx.input(|i| (i.events.clone(), i.modifiers));
        let mut copied = false;
        for e in &events {
            match e {
                egui::Event::Key { key: egui::Key::I, pressed: false, .. } => {
                    if let Some((t, at, used)) = self.spring.take() {
                        if used || at.elapsed() > SPRING {
                            self.tool = t;
                        }
                    }
                }
                egui::Event::Key { key: egui::Key::I, pressed: true, repeat, modifiers, .. } if !modifiers.command && !modifiers.alt => {
                    if *repeat {
                        continue;
                    }
                    if self.tool != Tool::Pick && self.spring.is_none() {
                        self.spring = Some((self.tool, Instant::now(), false));
                    }
                    self.tool = Tool::Pick;
                }
                egui::Event::Copy => {
                    self.copy_sel(doc);
                    copied = true;
                }
                egui::Event::Cut => {
                    self.copy_sel(doc);
                    self.clear_sel(doc);
                    copied = true;
                }
                egui::Event::Paste(_) => self.paste(doc),
                egui::Event::Key { key, pressed: true, modifiers, repeat, .. }
                    if !*repeat || matches!(key, egui::Key::OpenBracket | egui::Key::CloseBracket) =>
                {
                    use egui::Key as K;
                    let m = modifiers.command;
                    if m {
                        match key {
                            K::Z => {
                                if modifiers.shift {
                                    self.redo(doc)
                                } else {
                                    self.undo(doc)
                                }
                            }
                            K::Y => self.redo(doc),
                            K::A => self.sel = Some(doc.buf.full()),
                            K::D => self.deselect(),
                            K::C if !copied => self.copy_sel(doc),
                            K::X if !copied => {
                                self.copy_sel(doc);
                                self.clear_sel(doc);
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if let Some((t, ..)) = TOOLS.iter().find(|(_, _, c)| key.name().eq_ignore_ascii_case(&c.to_string())) {
                        self.tool = *t;
                        self.spring = None;
                        continue;
                    }
                    match key {
                        K::X => self.swap_colors(),
                        K::Num1 | K::Num2 | K::Num3 | K::Num4 | K::Num5 | K::Num6 | K::Num7 | K::Num8 | K::Num9 | K::Num0
                            if self.is_soft(self.tool) =>
                        {
                            let n = [K::Num1, K::Num2, K::Num3, K::Num4, K::Num5, K::Num6, K::Num7, K::Num8, K::Num9]
                                .iter()
                                .position(|k| k == key)
                                .map_or(10, |i| i + 1);
                            self.opts.brush.opacity = n as f32 / 10.0;
                        }
                        K::OpenBracket if self.is_soft(self.tool) => {
                            self.opts.brush.size = (self.opts.brush.size - (self.opts.brush.size / 8.0).max(1.0)).max(1.0)
                        }
                        K::CloseBracket if self.is_soft(self.tool) => {
                            self.opts.brush.size = (self.opts.brush.size + (self.opts.brush.size / 8.0).max(1.0)).min(500.0)
                        }
                        K::OpenBracket => self.opts.size = (self.opts.size - (self.opts.size / 8).max(1)).max(1),
                        K::CloseBracket => self.opts.size = (self.opts.size + (self.opts.size / 8).max(1)).min(MAX_BRUSH),
                        K::H => self.opts.grid = !self.opts.grid,
                        K::T => {
                            self.opts.tile = !self.opts.tile;
                            self.fit_pending = true;
                        }
                        K::Delete | K::Backspace => self.clear_sel(doc),
                        K::Escape => {
                            self.deselect();
                            self.adj = [0.0; 4];
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        let _ = mods;
    }

    fn canvas_ui(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) -> Option<usize> {
        let rect = ui.available_rect_before_wrap();
        self.canvas_rect = rect;
        crate::wallpaper::exclude(rect);
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
        let Some(d) = doc.as_mut() else {
            return crate::theme::empty_state(ui, rect, "Start a canvas", "", &["New canvas…", "Import"]);
        };
        if self.fit_pending {
            self.fit(d);
            self.fit_pending = false;
        }
        let ctx = ui.ctx().clone();
        let own = |p: Pos2| ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id());
        if resp.hovered() {
            let (scroll, zd, hp) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
            if let Some(p) = hp {
                if scroll != 0.0 {
                    self.zoom_at(p, (scroll * 0.004).exp());
                }
                if zd != 1.0 {
                    self.zoom_at(p, zd);
                }
            }
        }
        let space = ctx.input(|i| i.key_down(egui::Key::Space)) && !ctx.text_edit_focused();
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::PointerButton { pos, button, pressed: true, modifiers, .. }
                    if rect.contains(pos) && own(pos) && self.drag.is_none() =>
                {
                    let (x, y) = self.to_texel(pos);
                    self.fine = Some(self.to_texel_f(pos));
                    self.shift_held = modifiers.shift;
                    if button == egui::PointerButton::Middle || (space && button == egui::PointerButton::Primary) {
                        self.drag = Some(Drag::Pan { start: pos, pan0: self.pan });
                    } else if button == egui::PointerButton::Primary || button == egui::PointerButton::Secondary {
                        if self.adj != [0.0; 4] {
                            self.adj = [0.0; 4];
                        }
                        self.begin_draw(
                            d,
                            x,
                            y,
                            if button == egui::PointerButton::Secondary { 2 } else { 1 },
                            modifiers.alt,
                            modifiers.command,
                        );
                    }
                }
                egui::Event::PointerButton { pressed: false, .. } => {
                    self.end_draw(d);
                    self.fine = None;
                    self.shift_held = false;
                    self.pressure = None;
                }
                egui::Event::PointerMoved(pos) => {
                    let (x, y) = self.to_texel(pos);
                    self.mouse = Some((x, y));
                    self.fine = Some(self.to_texel_f(pos));
                    let shift = ctx.input(|i| i.modifiers.shift);
                    match &self.drag {
                        Some(Drag::Pan { start, pan0 }) => self.pan = *pan0 + (pos - *start),
                        Some(Drag::Pick(b)) => {
                            let b = *b;
                            self.pick_at(d, x, y, b);
                        }
                        Some(Drag::Draw(_)) => self.move_draw(d, x, y, shift),
                        None => {}
                    }
                }
                egui::Event::PointerGone => {
                    self.mouse = None;
                    self.pressure = None;
                }
                egui::Event::Touch { phase, force, .. } => {
                    self.pressure = crate::modules::pen_force(self.pressure, phase, force);
                }
                _ => {}
            }
        }
        if !resp.hovered() && self.drag.is_none() {
            self.mouse = None;
        }
        self.handle_keys(ui, d);
        if resp.hovered() {
            ctx.set_cursor_icon(if space {
                egui::CursorIcon::Grab
            } else if self.tool == Tool::Pick {
                egui::CursorIcon::Copy
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        d.stack.same_size(d.buf.w, d.buf.h);
        if d.stack.simple() {
            if d.view.take().is_some() {
                d.buf.dirty = Some(d.buf.full());
            }
            d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
        } else {
            let fresh = d.view.as_ref().is_none_or(|v| (v.w, v.h) != (d.buf.w, d.buf.h));
            if fresh {
                d.view = Some(PixBuf::new(d.buf.w, d.buf.h, vec![0; d.buf.px.len()]));
                d.buf.dirty = Some(d.buf.full());
            }
            if let Some(view) = &mut d.view {
                if let Some(area) = d.buf.dirty.take() {
                    d.buf.resized = false;
                    d.stack.compose_into(&d.buf, &mut view.px, area);
                    view.mark(area);
                }
                d.gpu.sync(&self.gpu.device, &self.gpu.queue, view);
            }
        }
        let ppp = ctx.pixels_per_point();
        let o = rect.min + self.pan;
        let sel = self.sel.unwrap_or(d.buf.full());
        let mut flags = if self.srgb_target { canvas::F_SRGB } else { 0 };
        if self.opts.tile {
            flags |= canvas::F_TILE;
        }
        if self.opts.grid {
            flags |= canvas::F_GRID;
        }
        if self.adj != [0.0; 4] {
            flags |= canvas::F_ADJ;
        }
        let u = U {
            canvas_origin: [o.x * ppp, o.y * ppp],
            zoom: self.zoom * ppp,
            ppp,
            tex_size: [d.buf.w as f32, d.buf.h as f32],
            flags,
            mode: 0,
            adj: self.adj,
            sel: [sel.x as f32, sel.y as f32, sel.w as f32, sel.h as f32],
            m: [0.0; 4],
            p0: [0.0; 4],
            p1: [0.0; 4],
            glow_col: [0.0; 4],
            area: [0.0; 4],
            reps: [0.0; 4],
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, DrawCb { slot: 0, u, view: d.gpu.view.clone() }));
        let z = self.zoom;
        let tp = |x: f32, y: f32| pos2(o.x + x * z, o.y + y * z);
        let (w, h) = (d.buf.w as f32, d.buf.h as f32);
        if self.opts.sym_x || self.opts.sym_y {
            let st = EStroke::new(1.0, crate::theme::INFO);
            if self.opts.sym_x {
                painter.extend(egui::Shape::dashed_line(
                    &[tp(w / 2.0, 0.0) - vec2(0.0, 6.0), tp(w / 2.0, h) + vec2(0.0, 6.0)],
                    st,
                    4.0,
                    4.0,
                ));
            }
            if self.opts.sym_y {
                painter.extend(egui::Shape::dashed_line(
                    &[tp(0.0, h / 2.0) - vec2(6.0, 0.0), tp(w, h / 2.0) + vec2(6.0, 0.0)],
                    st,
                    4.0,
                    4.0,
                ));
            }
        }
        if !self.outline.is_empty() {
            let line: Vec<Pos2> = self.outline.iter().map(|p| tp(p.0, p.1)).collect();
            painter.add(egui::Shape::line(line.clone(), EStroke::new(2.0, crate::theme::BACKGROUND)));
            painter.add(egui::Shape::line(line, EStroke::new(1.0, crate::theme::TEXT)));
        }
        if let Some(s) = self.sel {
            let (a, b) = (tp(s.x as f32, s.y as f32), tp((s.x + s.w) as f32, (s.y + s.h) as f32));
            let mut pts = vec![a, pos2(b.x, a.y), b, pos2(a.x, b.y), a];
            if let Some(shape) = self.active_shape() {
                if !shape.edges.is_empty() {
                    // A wand selection can have holes and several parts: its border is drawn line by line.
                    for (a, b) in shape.edges.iter() {
                        let line = [tp(s.x as f32 + a.0, s.y as f32 + a.1), tp(s.x as f32 + b.0, s.y as f32 + b.1)];
                        painter.line_segment(line, EStroke::new(2.0, crate::theme::BACKGROUND));
                        painter.line_segment(line, EStroke::new(1.0, crate::theme::TEXT));
                    }
                    pts.clear();
                } else {
                    pts = shape.outline.iter().map(|p| tp(s.x as f32 + p.0, s.y as f32 + p.1)).collect();
                    pts.extend(pts.first().copied());
                }
            }
            painter.extend(egui::Shape::dashed_line(&pts, EStroke::new(1.0, crate::theme::BACKGROUND), 5.0, 4.0));
            painter.extend(egui::Shape::dashed_line_with_offset(&pts, EStroke::new(1.0, crate::theme::TEXT), &[5.0], &[4.0], 4.5));
        }
        if let (Some((mx, my)), None) = (self.mouse, &self.drag) {
            if resp.hovered() && !space {
                let round = if self.is_soft(self.tool) {
                    Some(self.opts.brush.size)
                } else if matches!(self.tool, Tool::Smudge | Tool::Blur) {
                    Some(self.opts.smear_size)
                } else {
                    None
                };
                if let Some(size) = round {
                    if let Some(at) = ctx.input(|i| i.pointer.hover_pos()) {
                        let r = size * 0.5 * self.zoom;
                        painter.circle_stroke(at, r + 1.0, EStroke::new(1.0, crate::theme::BACKGROUND));
                        painter.circle_stroke(at, r, EStroke::new(1.0, crate::theme::TEXT));
                    }
                } else {
                    let sz = if is_brush(self.tool) {
                        if self.tool == Tool::Spray { (self.opts.size * 3).max(3) } else { self.opts.size }
                    } else {
                        1
                    };
                    let off = -((sz - 1) / 2);
                    let r =
                        ERect::from_min_max(tp((mx + off) as f32, (my + off) as f32), tp((mx + off + sz) as f32, (my + off + sz) as f32));
                    painter.rect_stroke(r, 0.0, EStroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Inside);
                    painter.rect_stroke(r.expand(1.0), 0.0, EStroke::new(1.0, crate::theme::BACKGROUND), egui::StrokeKind::Outside);
                }
            }
        }
        if let (Some((mx, my)), true) = (self.mouse, resp.hovered() && (ctx.input(|i| i.modifiers.alt) || self.tool == Tool::Pick)) {
            if let Some((sx, sy)) = self.sample_xy(d, mx, my) {
                crate::texgen::ui::loupe(
                    &painter,
                    ERect::from_min_max(tp(mx as f32, my as f32), tp(mx as f32 + 1.0, my as f32 + 1.0)),
                    rect,
                    self.c1,
                    d.buf.get(sx, sy),
                );
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        }
        if self.drag.is_some() || d.push_at.get().is_some() {
            ctx.request_repaint();
        }
        None
    }

    fn dialogs(&mut self, ctx: &egui::Context, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let Some(dlg) = self.dialog.take() else { return };
        if crate::theme::esc(ctx) {
            return;
        }
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        let win =
            |t: &str| egui::Window::new(t.to_string()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]);
        let size_ui = |ui: &mut egui::Ui, w: &mut i32, h: &mut i32| {
            ui.horizontal(|ui| {
                ui.label("Width");
                ui.add(crate::theme::drag_value(w).range(new_texture::MIN_SIDE..=new_texture::MAX_SIDE));
                ui.label("Height");
                ui.add(crate::theme::drag_value(h).range(new_texture::MIN_SIDE..=new_texture::MAX_SIDE));
            });
            ui.horizontal(|ui| {
                for n in [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, new_texture::MAX_SIDE] {
                    if crate::theme::small(ui, format!("{n}")).clicked() {
                        *w = n;
                        *h = n;
                    }
                }
            });
        };
        match dlg {
            Dialog::New(mut form) => match form.window(ctx, self.c1, self.c2, cx.rs.device.limits().max_texture_dimension_2d) {
                new_texture::Outcome::Open => next = Some(Dialog::New(form)),
                // Cancel and Create close the window: `next` stays empty.
                new_texture::Outcome::Cancel => {}
                new_texture::Outcome::Create(made) => {
                    let (w, h) = (made.w, made.h);
                    let px = match made.fill {
                        new_texture::Fill::Clear => vec![0; (w * h * 4) as usize],
                        new_texture::Fill::Noise => Self::draw_noise(w, h),
                        new_texture::Fill::Colour(c) => rgba(c).iter().copied().cycle().take((w * h * 4) as usize).collect(),
                    };
                    let name = if made.name.is_empty() { "texture" } else { made.name.as_str() };
                    let id = self.add_tex(cx, name, w, h, px);
                    cx.shared.set_texture_tags(id, made.tags);
                    self.docs.remove(&id);
                    *doc = None;
                }
            },
            Dialog::Resize { mut w, mut h, mut mode } => {
                win("Resize canvas").show(ctx, |ui| {
                    size_ui(ui, &mut w, &mut h);
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut mode, ResizeMode::Scale, "Scale (nearest)");
                        ui.selectable_value(&mut mode, ResizeMode::Crop, "Crop / pad (top-left)");
                    });
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn(ui, "Resize").clicked() {
                            keep = false;
                            if let Some(d) = doc.as_mut() {
                                let resize = |src: &Img| {
                                    if mode == ResizeMode::Scale { ops::resize_nearest(src, w, h) } else { ops::crop_pad(src, w, h) }
                                };
                                for l in &mut d.stack.list {
                                    if let Some(b) = &mut l.buf {
                                        let out = resize(&b.crop(b.full()));
                                        b.replace_all(out.w, out.h, out.d);
                                    }
                                }
                                let out = resize(&d.buf.crop(d.buf.full()));
                                d.buf.replace_all(out.w, out.h, out.d);
                                d.stack.wrote();
                                self.sel = None;
                                self.fit_pending = true;
                                Self::mark_changed(d);
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Resize { w, h, mode });
                }
            }
            Dialog::Rename { id, mut name } => {
                win("Rename canvas").show(ctx, |ui| {
                    let r = ui.text_edit_singleline(&mut name);
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !enter {
                        r.request_focus();
                    }
                    let mut ok = enter;
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn(ui, "Rename").clicked() {
                            ok = true;
                        }
                    });
                    if ok {
                        keep = false;
                        if !name.trim().is_empty() {
                            if let Some(t) = cx.shared.textures.iter_mut().find(|t| t.id == id) {
                                t.name = name.trim().to_string();
                            }
                        }
                    }
                });
                if keep {
                    next = Some(Dialog::Rename { id, name });
                }
            }
            Dialog::Delete { id } => {
                let nm = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                win("Delete canvas").show(ctx, |ui| {
                    ui.label(format!("Delete \"{nm}\"? Materials using it lose their texture."));
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                            keep = false;
                            cx.shared.textures.retain(|t| t.id != id);
                            self.docs.remove(&id);
                            self.thumbs.remove(&id);
                            self.anims.remove(&id);
                            if doc.as_ref().is_some_and(|d| d.id == id) {
                                *doc = None;
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Delete { id });
                }
            }
            Dialog::Import { mut name, img, mut into, mut w, mut h } => {
                win("Import").show(ctx, |ui| {
                    ui.label(format!("Source {}x{} - scaled with nearest-neighbour.", img.w, img.h));
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut name);
                    });
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut into, false, "As new canvas");
                        crate::theme::enabled_group(ui, doc.is_some(), "No canvas is open", |ui| {
                            ui.selectable_value(&mut into, true, "Into current canvas")
                        });
                    });
                    size_ui(ui, &mut w, &mut h);
                    if crate::theme::btn(ui, "Source size").clicked() {
                        w = img.w.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE);
                        h = img.h.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE);
                    }
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn(ui, "Import").clicked() {
                            keep = false;
                            let (w, h) = (
                                w.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE),
                                h.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE),
                            );
                            let out = if (w, h) == (img.w, img.h) { img.clone() } else { ops::resize_nearest(&img, w, h) };
                            match (into, doc.as_mut()) {
                                (true, Some(d)) => {
                                    if (w, h) == (d.buf.w, d.buf.h) {
                                        d.stack.add(&mut d.buf, Some(out.d), Some(name.trim().to_string()));
                                    } else {
                                        d.buf.replace_all(w, h, out.d);
                                        d.stack.wrote();
                                        d.stack.same_size(w, h);
                                    }
                                    self.sel = None;
                                    self.fit_pending = true;
                                    Self::mark_changed(d);
                                }
                                _ => {
                                    let id = self.add_tex(cx, name.trim(), w, h, out.d);
                                    self.docs.remove(&id);
                                    *doc = None;
                                }
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Import { name, img, into, w, h });
                }
            }
        }
        self.dialog = next;
    }

    fn scenario(&mut self, cx: &mut TabCtx) {
        if let Some(d) = self.sync(cx) {
            self.docs.insert(d.id, d);
        }
        let id = self.add_tex(cx, "scenario_stone", 64, 64, {
            let mut px = Vec::with_capacity(64 * 64 * 4);
            for y in 0..64 {
                for x in 0..64 {
                    let n = ((x * 7 + y * 13) % 5) as u8 * 6;
                    px.extend_from_slice(&[0x5a + n, 0x52 + n, 0x48 + n, 255]);
                }
            }
            px
        });
        let mut doc = self.load_doc(cx, id).unwrap();
        let d = &mut doc;
        let stroke = |s: &mut Self, d: &mut Doc, tool: Tool, pts: &[(i32, i32)], btn: u8| {
            s.tool = tool;
            s.begin_draw(d, pts[0].0, pts[0].1, btn, false, false);
            for p in &pts[1..] {
                s.move_draw(d, p.0, p.1, false);
            }
            s.end_draw(d);
        };
        self.set_color(1, [0xe8, 0xb8, 0x6a]);
        self.set_color(2, [0x2e, 0x4a, 0x1e]);
        self.opts.size = 2;
        stroke(self, d, Tool::Pencil, &[(4, 4), (40, 9), (58, 30)], 1);
        self.opts.sym_x = true;
        self.opts.size = 1;
        stroke(self, d, Tool::Pencil, &[(6, 40), (14, 52), (20, 44)], 1);
        self.opts.sym_x = false;
        self.opts.fill_shape = true;
        self.set_color(1, [0xc4, 0x2e, 0x2e]);
        stroke(self, d, Tool::Rect, &[(8, 12), (22, 24)], 1);
        self.set_color(1, [0x4a, 0x6a, 0xc4]);
        stroke(self, d, Tool::Ellipse, &[(30, 36), (52, 58)], 1);
        self.opts.fill_shape = false;
        self.opts.size = 1;
        self.opts.round = true;
        self.set_color(1, [0xff, 0xff, 0xff]);
        stroke(self, d, Tool::Line, &[(2, 60), (60, 56)], 1);
        self.opts.dpat = Dpat::Bayer;
        self.opts.size = 3;
        stroke(self, d, Tool::Dither, &[(26, 6), (50, 16)], 1);
        self.set_color(1, [0x5a, 0x8a, 0x2e]);
        stroke(self, d, Tool::Fill, &[(60, 2)], 1);
        stroke(self, d, Tool::Select, &[(26, 36), (52, 58)], 1);
        self.sel = Some(Rect::new(8, 12, 15, 13));
        self.tool = Tool::Select;
        self.begin_draw(d, 12, 16, 1, false, true);
        self.move_draw(d, 40, 22, false);
        self.end_draw(d);
        self.sel = None;
        self.opts.tile = true;
        self.opts.sym_x = true;
        self.anims.insert(id, QuickAnim { kind: Kind::Water, strength: 0.8, ..Default::default() });
        if crate::dev_env("KILN_PAINT_VARIANT").is_ok() {
            self.opts.tile = false;
            self.opts.sym_x = false;
            self.sel = Some(Rect::new(10, 10, 30, 24));
            self.anims.insert(id, QuickAnim { kind: Kind::Flipbook, cols: 8, rows: 8, fps: 2.0, ..Default::default() });
        }
        if crate::dev_env("KILN_PAINT_ADJ").is_ok() {
            self.adj = [30.0, 20.0, 0.0, 10.0];
        }
        let (undos, _) = (d.buf.can_undo(), 0);
        self.status = format!("scenario ok (undo available: {undos})");
        Self::mark_changed(d);
        Self::publish(d, cx);
        self.docs.insert(id, doc);
        if crate::dev_env("KILN_PAINT_BENCH").is_ok() {
            self.bench(cx);
        }
        self.cur = Some(id);
        self.fit_pending = true;
    }
    fn bench(&mut self, cx: &mut TabCtx) {
        let t0 = Instant::now();
        let n = 4096;
        let id = self.add_tex(cx, "bench_4096", n, n, vec![40; (n * n * 4) as usize]);
        let mut d = self.load_doc(cx, id).unwrap();
        d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
        eprintln!("bench: create+upload 4096^2 {:.1} ms", t0.elapsed().as_secs_f64() * 1e3);
        self.opts.size = 4;
        self.tool = Tool::Pencil;
        self.set_color(1, [255, 200, 40]);
        let t1 = Instant::now();
        let mut frames = 0;
        let up0 = d.gpu.uploaded_bytes;
        self.begin_draw(&mut d, 100, 100, 1, false, false);
        for i in 0..2000 {
            let a = i as f32 * 0.05;
            self.move_draw(
                &mut d,
                (2048.0 + a.cos() * (200.0 + i as f32)) as i32,
                (2048.0 + a.sin() * (200.0 + i as f32 * 0.5)) as i32,
                false,
            );
            if i % 8 == 0 {
                d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
                frames += 1;
            }
        }
        self.end_draw(&mut d);
        d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
        eprintln!(
            "bench: 2000 stroke segments, {} frame-syncs: {:.1} ms total, {:.2} ms/segment, uploaded {:.1} MB (full texture = 64 MB per frame)",
            frames,
            t1.elapsed().as_secs_f64() * 1e3,
            t1.elapsed().as_secs_f64() * 1e3 / 2000.0,
            (d.gpu.uploaded_bytes - up0) as f64 / 1e6
        );
        let t2 = Instant::now();
        self.tool = Tool::Fill;
        self.opts.tol = 0.0;
        self.begin_draw(&mut d, 5, 5, 1, false, false);
        eprintln!("bench: flood fill 4096^2 {:.1} ms", t2.elapsed().as_secs_f64() * 1e3);
        let t3 = Instant::now();
        self.filter(&mut d, false, |mut i| {
            ops::blur(&mut i);
            i
        });
        eprintln!("bench: blur 4096^2 (rayon) {:.1} ms", t3.elapsed().as_secs_f64() * 1e3);
        let t4 = Instant::now();
        self.undo(&mut d);
        eprintln!("bench: undo blur {:.1} ms", t4.elapsed().as_secs_f64() * 1e3);
        let t5 = Instant::now();
        Self::publish(&mut d, cx);
        eprintln!("bench: publish to shared (clone 64 MB) {:.1} ms", t5.elapsed().as_secs_f64() * 1e3);
        cx.shared.textures.retain(|t| t.id != id);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/paint/tabs/paint/tests.rs"]
mod tests;

fn parse_palette(t: &str) -> Vec<[u8; 3]> {
    let mut out = vec![];
    for ln in t.lines() {
        let l = ln.trim();
        if l.is_empty() || l.starts_with("GIMP") || l.starts_with("Name") || l.starts_with("Columns") {
            continue;
        }
        let nums: Vec<&str> = l.split_whitespace().take(3).collect();
        if nums.len() == 3 && nums.iter().all(|n| n.parse::<u8>().is_ok()) {
            out.push([nums[0].parse().unwrap(), nums[1].parse().unwrap(), nums[2].parse().unwrap()]);
            continue;
        }
        let h = l.trim_start_matches('#');
        if h.len() >= 6 {
            if let Some(c) = ops::hex2rgb(&h[..6]) {
                out.push(c);
            }
        }
    }
    out
}

impl Tab for Paint {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.wanted_history = Some(redo);
        true
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        let Some(doc) = self.cur.and_then(|id| self.docs.get(&id)) else { return vec![] };
        let (w, h, flat) = (doc.buf.w as u32, doc.buf.h as u32, doc.stack.flat(&doc.buf));
        let tags = cx.shared.texture(doc.id).map(|t| t.tags).unwrap_or_default();
        vec![crate::auto_export::ForgeFile::later("sprites", format!("{stem}.png"), move || {
            crate::imgfmt::png_tagged(w, h, &flat, tags).unwrap_or_default()
        })]
    }
    fn id(&self) -> &'static str {
        "paint"
    }
    fn help(&self) -> &'static str {
        "P smooth brush (Shift+click draws a straight line from the last stroke, number keys set opacity), layers on the right\nB pencil, E eraser, G fill, D dither, S spray, L line, R rect, O ellipse, J gradient, I picker, M select\nLeft/Right mouse - draw primary / secondary color\nAlt+click or hold I - pick color (tap I = Picker tool)      X - swap colors\n[ ] - brush size      H - grid      T - tile preview\nSpace+drag / middle drag - pan      Wheel / pinch - zoom\nCtrl+Z / Ctrl+Y (Shift+Z) - undo / redo\nCtrl+A/C/X/V - select all / copy / cut / paste      Delete - clear selection\nShift while dragging a shape - constrain\nDrop an image - import as a canvas (or into the current one)"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "paint_layer_name");
        }
        let ctx = ui.ctx().clone();
        self.consume_shared_events(cx);
        let mut doc = self.sync(cx);
        self.thumbs(&ctx, cx);
        if let Some(p) = crate::ui::files::take("paint_img") {
            self.start_import(&p);
        }
        self.take_imports(&mut doc);
        // Docked panels touch each other and the window edges, each outlined (docs/design.md, QA-0007).
        egui::Panel::top("paint_top").frame(crate::theme::dock_bar()).show(ui, |ui| self.top_bar(ui, cx, &mut doc));
        egui::Panel::bottom("paint_status").frame(crate::theme::dock_bar()).show(ui, |ui| self.palette_bar(ui, cx, doc.as_ref()));
        egui::Panel::left("paint_tools")
            .exact_size(TOOL_COLUMN_W)
            .resizable(false)
            .frame(crate::theme::dock())
            .show(ui, |ui| self.tool_column(ui));
        egui::Panel::top("paint_opts").frame(crate::theme::dock_bar()).show(ui, |ui| self.tool_options(ui, &mut doc));
        if self.layers_open
            && let Some(d) = doc.as_mut()
        {
            egui::Panel::right("paint_layers")
                .default_size(230.0)
                .size_range(200.0..=340.0)
                .frame(crate::theme::dock())
                .show(ui, |ui| {
                    crate::theme::fixed_panel(ui, |ui| {
                        self.colour_panel(ui);
                        self.brush_panel(ui);
                        self.layer_panel(ui, d);
                    })
                });
        }
        let empty = egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas_ui(ui, &mut doc)).inner;
        match empty {
            Some(0) => self.new_dialog(cx),
            Some(_) => crate::ui::files::pick("paint_img", || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS)),
            None => {}
        }
        self.float_card(&ctx, cx, &mut doc);
        self.dialogs(&ctx, cx, &mut doc);
        if let Some(d) = doc {
            self.docs.insert(d.id, d);
        }
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if is_img_ext(p) {
            self.start_import(p);
            true
        } else {
            false
        }
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        for d in self.docs.values() {
            if d.push_at.get().is_some() {
                cx.shared.update_texture(d.id, d.buf.w as u32, d.buf.h as u32, d.stack.flat(&d.buf));
                d.push_at.set(None);
            }
        }
        let saved = Saved {
            opts: self.opts.clone(),
            c1: self.c1,
            c2: self.c2,
            recent: self.recent.clone(),
            palette: self.palette.clone(),
            cur: self.cur,
            tool: self.tool,
            wheel: self.wheel,
        };
        let mut anims: Vec<serde_json::Value> = self
            .anims
            .iter()
            .filter_map(|(id, a)| {
                Some(serde_json::json!({"tex": id, "name": cx.shared.texture(*id)?.name, "quick": a, "graph": a.graph_json()}))
            })
            .collect();
        anims.sort_by_key(|v| v["tex"].as_u64());
        let mut out = vec![
            ("state.json".into(), serde_json::to_vec_pretty(&saved).unwrap_or_default()),
            ("anims.json".into(), serde_json::to_vec_pretty(&serde_json::json!({"version": 1, "animations": anims})).unwrap_or_default()),
        ];
        let mut all: std::collections::BTreeMap<u32, (serde_json::Value, Vec<Vec<u8>>)> =
            self.kept.iter().map(|(id, v)| (*id, v.clone())).collect();
        for (id, d) in &self.docs {
            match d.stack.save(&d.buf) {
                Some(made) => {
                    all.insert(*id, made);
                }
                None => {
                    all.remove(id);
                }
            }
        }
        for (id, (meta, pictures)) in all {
            out.push((format!("layers/{id}.json"), serde_json::to_vec(&meta).unwrap_or_default()));
            for (k, png) in pictures.into_iter().enumerate() {
                out.push((format!("layers/{id}_{k}.png"), png));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.docs.clear();
        self.thumbs.clear();
        self.anims.clear();
        self.kept.clear();
        self.reset_view_state();
        for (name, bytes) in e {
            let Some(id) = name.strip_prefix("layers/").and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Some(meta) = crate::project::parse::<serde_json::Value>(bytes) else { continue };
            let pictures: Vec<Vec<u8>> = (0..).map_while(|k| e.get(&format!("layers/{id}_{k}.png")).cloned()).collect();
            self.kept.insert(id, (meta, pictures));
        }
        if let Some(s) = e.get("state.json").and_then(|b| crate::project::parse::<Saved>(b)) {
            self.opts = s.opts;
            self.set_color(1, s.c1);
            self.set_color(2, s.c2);
            self.recent = s.recent;
            self.palette = s.palette;
            self.cur = s.cur;
            self.tool = s.tool;
            self.wheel = s.wheel;
        }
        if let Some(v) = e.get("anims.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) {
            for a in v["animations"].as_array().cloned().unwrap_or_default() {
                if let (Some(id), Ok(q)) = (a["tex"].as_u64(), serde_json::from_value::<QuickAnim>(a["quick"].clone())) {
                    self.anims.insert(id as u32, q);
                }
            }
        }
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        self.scenario(cx);
    }
}
