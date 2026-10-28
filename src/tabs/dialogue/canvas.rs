//! Node-graph canvas: pan/zoom, culled drawing of nodes and wires, dragging, wiring, add menu.
use super::model::*;
use super::{DialogueTab, Images};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;

pub const HDR: f32 = 24.0;
pub const ROW: f32 = 22.0;
pub const PAD: f32 = 6.0;
const BG: Color32 = Color32::from_rgb(20, 17, 13);
const NODE_BG: Color32 = Color32::from_rgb(43, 37, 29);
const NODE_LINE: Color32 = Color32::from_rgb(92, 80, 62);
const BONE: Color32 = Color32::from_rgb(232, 222, 196);
const DIM: Color32 = Color32::from_rgb(160, 148, 122);
const MOSS: Color32 = Color32::from_rgb(88, 190, 98);
const EMBER: Color32 = Color32::from_rgb(255, 138, 42);

pub fn node_w(ty: Ty) -> f32 { match ty { Ty::Choice => 270.0, Ty::Comment => 220.0, _ => 244.0 } }
fn text_h(n: &Node) -> f32 {
    match n.ty {
        Ty::Line => 96.0, Ty::Choice | Ty::Random => 0.0,
        Ty::Comment => { let lines: usize = n.text.lines().map(|l| l.chars().count().div_ceil(34).max(1)).sum::<usize>().max(1); lines.min(14) as f32 * 14.5 + 12.0 }
        _ => 22.0,
    }
}
pub fn node_h(n: &Node) -> f32 { HDR + PAD + text_h(n) + n.port_count() as f32 * ROW + 4.0 }
pub fn port_pos(n: &Node, i: usize) -> Pos2 { pos2(n.x + node_w(n.ty), n.y + HDR + PAD + text_h(n) + i as f32 * ROW + ROW / 2.0) }
pub fn in_pos(n: &Node) -> Pos2 { pos2(n.x, n.y + HDR / 2.0) }
fn rgb(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
pub fn hex_color(s: &str) -> Option<Color32> {
    let t = s.trim().trim_start_matches('#');
    if t.len() == 6 || t.len() == 8 { let p = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok(); return Some(Color32::from_rgb(p(0)?, p(2)?, p(4)?)); }
    Some(match s.trim().to_lowercase().as_str() { "red" => Color32::from_rgb(230, 70, 60), "green" => Color32::from_rgb(80, 200, 100), "blue" => Color32::from_rgb(80, 130, 240), "yellow" => Color32::from_rgb(240, 210, 70), "white" => Color32::WHITE, "black" => Color32::BLACK, "orange" => Color32::from_rgb(255, 150, 40), "purple" => Color32::from_rgb(170, 110, 230), "pink" => Color32::from_rgb(240, 120, 180), "cyan" => Color32::from_rgb(80, 220, 230), "gray" | "grey" => Color32::GRAY, _ => return None })
}
fn trunc(s: &str, k: usize) -> String { let t: String = s.split_whitespace().collect::<Vec<_>>().join(" "); if t.chars().count() > k { let mut o: String = t.chars().take(k - 1).collect(); o.push('…'); o } else { t } }

#[derive(Default, Clone)]
pub enum Drag { #[default] None, Pan, Node { id: String, off: Vec2, moved: bool }, Wire { node: String, port: usize } }
pub struct Menu { pub pos: Pos2, pub world: Pos2, pub from: Option<(String, usize)> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { None, Node(usize), Close(usize), Port(usize, usize) }

pub struct Cv {
    pub pan: Vec2, pub zoom: f32, pub drag: Drag, pub menu: Option<Menu>, pub size: Vec2, pub fit_next: bool,
    pub drawn: (usize, usize), idx: HashMap<String, usize>, idx_stamp: (String, usize, u64), pub rev: u64,
}
impl Default for Cv { fn default() -> Self { Cv { pan: vec2(30.0, 30.0), zoom: 1.0, drag: Drag::None, menu: None, size: vec2(800.0, 600.0), fit_next: true, drawn: (0, 0), idx: HashMap::new(), idx_stamp: (String::new(), 0, 0), rev: 0 } } }

impl DialogueTab {
    pub(super) fn fit(&mut self, gi: usize, size: Vec2) {
        let g = &self.d.graphs[gi]; if g.nodes.is_empty() { return; }
        let mut r = Rect::NOTHING; for n in &g.nodes { r = r.union(Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n)))); }
        let z = ((size.x - 60.0) / r.width().max(1.0)).min((size.y - 60.0) / r.height().max(1.0)).clamp(0.2, 1.0);
        self.cv.zoom = z; self.cv.pan = (size - r.size() * z) * 0.5 - r.min.to_vec2() * z;
    }
    /// Index lookup that survives stale caches (verifies, falls back to a scan).
    fn find(&self, g: &Graph, id: &str) -> Option<usize> {
        if let Some(&i) = self.cv.idx.get(id) { if g.nodes.get(i).is_some_and(|n| n.id == id) { return Some(i); } }
        g.nodes.iter().position(|n| n.id == id)
    }
    fn hit(&self, g: &Graph, p: Pos2, origin: Pos2, z: f32) -> Hit {
        let wp = ((p - origin) / z).to_pos2(); let pr = 9.0 / z.min(1.0);
        let sel = g.nodes.iter().position(|n| n.id == self.sel);
        for i in 0..g.nodes.len() {
            let n = &g.nodes[i]; let r = Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n))).expand(pr + 2.0);
            if !r.contains(wp) { continue; }
            for k in 0..n.port_count() { if (port_pos(n, k) - wp).length() <= pr { return Hit::Port(i, k); } }
        }
        let order = sel.into_iter().chain((0..g.nodes.len()).rev().filter(|i| Some(*i) != sel));
        for i in order {
            let n = &g.nodes[i]; let r = Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n)));
            if r.contains(wp) {
                if n.ty != Ty::Start && Rect::from_min_size(pos2(n.x + r.width() - 22.0, n.y + 3.0), vec2(18.0, 18.0)).contains(wp) { return Hit::Close(i); }
                return Hit::Node(i);
            }
        }
        Hit::None
    }
    /// Node whose input dot is under `p` (ignoring `exclude`), for wire drops that land on the dot's outer half.
    fn input_port_at(&self, g: &Graph, p: Pos2, origin: Pos2, z: f32, exclude: &str) -> Option<usize> {
        let wp = ((p - origin) / z).to_pos2(); let pr = 10.0 / z.min(1.0);
        g.nodes.iter().position(|n| n.id != exclude && n.ty.has_input() && (in_pos(n) - wp).length() <= pr)
    }
    fn wire_pts(a: Pos2, b: Pos2, z: f32) -> [Pos2; 4] { let dx = (40.0f32).max((b.x - a.x).abs() * 0.5) * z; [a, a + vec2(dx, 0.0), b - vec2(dx, 0.0), b] }
    fn cut_wire_at(&mut self, gi: usize, p: Pos2, origin: Pos2, z: f32) -> bool {
        let g = &self.d.graphs[gi]; let mut best: Option<(f32, usize, usize)> = None;
        for (ni, n) in g.nodes.iter().enumerate() { for (k, t) in n.targets() {
            let Some(ti) = self.find(g, t) else { continue };
            let pts = Self::wire_pts(origin + port_pos(n, k).to_vec2() * z, origin + in_pos(&g.nodes[ti]).to_vec2() * z, z);
            let bez = egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::NONE);
            let mut prev = pts[0];
            for s in 1..=24 { let q = bez.sample(s as f32 / 24.0); let d = dist_seg(p, prev, q); if d < 7.0 && best.is_none_or(|b| d < b.0) { best = Some((d, ni, k)); } prev = q; }
        } }
        if let Some((_, ni, k)) = best { let g = &mut self.d.graphs[gi]; let port = g.nodes[ni].port_id(k); g.nodes[ni].set_port(&port, ""); true } else { false }
    }
    pub(super) fn add_node_at(&mut self, ty: Ty, world: Pos2, from: Option<(String, usize)>) -> Option<String> {
        let gi = self.d.graphs.iter().position(|g| g.id == self.gid)?;
        let n = Node::new(ty, world.x.round(), world.y.round()); let id = n.id.clone();
        let g = &mut self.d.graphs[gi]; g.nodes.push(n);
        if let Some((fid, k)) = from { if let Some(f) = g.node_mut(&fid) { let port = f.port_id(k); f.set_port(&port, &id); } }
        self.sel = id.clone(); self.mark_struct(); Some(id)
    }

    pub(super) fn canvas(&mut self, ui: &mut egui::Ui, images: &mut Images) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect; painter.rect_filled(rect, 0.0, BG); self.cv.size = rect.size();
        let ctx = ui.ctx().clone();
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else {
            painter.text(rect.center(), Align2::CENTER_CENTER, "No conversation yet - create one on the left or load the sample story.", FontId::proportional(14.0), DIM); return;
        };
        if self.cv.fit_next { self.fit(gi, rect.size()); self.cv.fit_next = false; }
        { let g = &self.d.graphs[gi]; let st = (self.gid.clone(), g.nodes.len(), self.cv.rev); if self.cv.idx_stamp != st { self.cv.idx = g.nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect(); self.cv.idx_stamp = st; } }

        // ---- zoom (scroll / pinch) keeps the point under the cursor fixed
        if resp.hovered() {
            let sc = ctx.input(|i| i.smooth_scroll_delta.y); let pinch = ctx.input(|i| i.zoom_delta());
            let f = (sc * 0.0015).exp() * pinch;
            if (f - 1.0).abs() > 1e-4 { if let Some(m) = resp.hover_pos() { let before = (m - rect.min - self.cv.pan) / self.cv.zoom; self.cv.zoom = (self.cv.zoom * f).clamp(0.12, 2.5); self.cv.pan = m - rect.min - before * self.cv.zoom; } }
        }
        let z = self.cv.zoom;
        // ---- input
        let ptr = ctx.input(|i| i.pointer.latest_pos()); let origin = rect.min + self.cv.pan;
        let s2w = |p: Pos2| ((p - origin) / z).to_pos2();
        if resp.drag_started_by(PointerButton::Primary) {
            if let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                let h = self.hit(&self.d.graphs[gi], p, origin, z); self.cv.menu = None;
                match h {
                    Hit::Port(i, k) => { self.cv.drag = Drag::Wire { node: self.d.graphs[gi].nodes[i].id.clone(), port: k }; }
                    Hit::Node(i) => { let n = &self.d.graphs[gi].nodes[i]; self.sel = n.id.clone(); self.cv.drag = Drag::Node { id: n.id.clone(), off: pos2(n.x, n.y) - s2w(p), moved: false }; }
                    Hit::Close(_) => {}
                    Hit::None => self.cv.drag = Drag::Pan,
                }
            }
        } else if resp.drag_started_by(PointerButton::Middle) { self.cv.drag = Drag::Pan; }
        if resp.dragged() {
            match self.cv.drag.clone() {
                Drag::Pan => self.cv.pan += resp.drag_delta(),
                Drag::Node { id, off, .. } => if let Some(p) = ptr {
                    let w = s2w(p) + off; let g = &mut self.d.graphs[gi];
                    if let Some(n) = g.node_mut(&id) { let (nx, ny) = (w.x.round(), w.y.round()); if (nx, ny) != (n.x, n.y) { n.x = nx; n.y = ny; self.dirty = true; if let Drag::Node { moved, .. } = &mut self.cv.drag { *moved = true; } } }
                },
                _ => {}
            }
            if matches!(self.cv.drag, Drag::Wire { .. } | Drag::Node { .. }) { ctx.request_repaint(); }
        }
        if resp.drag_stopped() {
            if let (Drag::Wire { node, port }, Some(p)) = (std::mem::take(&mut self.cv.drag), ptr) {
                let g = &self.d.graphs[gi];
                match self.hit(g, p, origin, z) {
                    Hit::Node(i) | Hit::Close(i) => { let t = g.nodes[i].clone(); if t.id != node && t.ty.has_input() { let g = &mut self.d.graphs[gi]; if let Some(f) = g.node_mut(&node) { let pid = f.port_id(port); f.set_port(&pid, &t.id); } self.dirty = true; } }
                    // the input dot is centred on the node's left edge, so its left half is outside the node rectangle
                    Hit::None if self.input_port_at(g, p, origin, z, &node).is_some() => { let ti = self.input_port_at(g, p, origin, z, &node).unwrap(); let tid = g.nodes[ti].id.clone(); let g = &mut self.d.graphs[gi]; if let Some(f) = g.node_mut(&node) { let pid = f.port_id(port); f.set_port(&pid, &tid); } self.dirty = true; }
                    Hit::None if rect.contains(p) => self.cv.menu = Some(Menu { pos: p, world: s2w(p), from: Some((node, port)) }),
                    _ => {}
                }
            } else { self.cv.drag = Drag::None; }
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.cv.menu = None;
                match self.hit(&self.d.graphs[gi], p, origin, z) {
                    Hit::Close(i) => { let id = self.d.graphs[gi].nodes[i].id.clone(); self.remove_node(&id); }
                    Hit::Node(i) => self.sel = self.d.graphs[gi].nodes[i].id.clone(),
                    Hit::None => self.sel.clear(),
                    Hit::Port(..) => {}
                }
            }
        }
        if resp.secondary_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                match self.hit(&self.d.graphs[gi], p, origin, z) {
                    Hit::Port(i, k) => { let g = &mut self.d.graphs[gi]; let n = &mut g.nodes[i]; let pid = n.port_id(k); if !n.port_target(&pid).is_empty() { n.set_port(&pid, ""); self.dirty = true; } }
                    Hit::None => self.cv.menu = Some(Menu { pos: p, world: s2w(p), from: None }),
                    Hit::Node(i) => self.sel = self.d.graphs[gi].nodes[i].id.clone(),
                    Hit::Close(_) => {}
                }
            }
        }
        if resp.double_clicked() { if let Some(p) = resp.interact_pointer_pos() { if matches!(self.hit(&self.d.graphs[gi], p, origin, z), Hit::None) && self.cut_wire_at(gi, p, origin, z) { self.dirty = true; } } }
        if !ctx.text_edit_focused() && !self.sel.is_empty() && ctx.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) { let id = self.sel.clone(); self.remove_node(&id); }

        // ---- drawing (everything below is culled to the viewport)
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else { return };
        let g = &self.d.graphs[gi]; let painter = painter.with_clip_rect(rect);
        let w2s = |p: Pos2| origin + p.to_vec2() * z;
        if z >= 0.3 {
            let mut step = 24.0 * z; while step < 14.0 { step *= 2.0; }
            let (x0, y0) = (rect.min.x + (origin.x - rect.min.x).rem_euclid(step), rect.min.y + (origin.y - rect.min.y).rem_euclid(step));
            let dot = Color32::from_rgb(58, 48, 37); let mut y = y0;
            while y < rect.max.y { let mut x = x0; while x < rect.max.x { painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(2.0, 2.0)), 0.0, dot); x += step; } y += step; }
        }
        let view = rect.expand(80.0);
        let mut wires = 0;
        for n in &g.nodes {
            for (k, t) in n.targets() {
                let Some(ti) = self.find(g, t) else { continue };
                let (a, b) = (w2s(port_pos(n, k)), w2s(in_pos(&g.nodes[ti])));
                if !Rect::from_two_pos(a, b).expand(60.0 * z).intersects(view) { continue; }
                let hot = n.id == self.sel || g.nodes[ti].id == self.sel;
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(Self::wire_pts(a, b, z), false, Color32::TRANSPARENT, Stroke::new((if hot { 3.0 } else { 2.2 }) * z.max(0.6), if hot { MOSS } else { Color32::from_rgb(181, 169, 141) })));
                wires += 1;
            }
        }
        let mut drawn = 0; let mut sel_idx = None;
        for (i, n) in g.nodes.iter().enumerate() {
            if n.id == self.sel { sel_idx = Some(i); continue; }
            let r = Rect::from_min_size(w2s(pos2(n.x, n.y)), vec2(node_w(n.ty), node_h(n)) * z);
            if r.expand(8.0).intersects(rect) { draw_node(&painter, &ctx, images, &self.d, n, r, z, false); drawn += 1; }
        }
        if let Some(i) = sel_idx { let n = &g.nodes[i]; let r = Rect::from_min_size(w2s(pos2(n.x, n.y)), vec2(node_w(n.ty), node_h(n)) * z); draw_node(&painter, &ctx, images, &self.d, n, r, z, true); drawn += 1; }
        self.cv.drawn = (drawn, wires);
        // port hover highlight + temp wire
        if let Some(p) = ptr { if rect.contains(p) { if let Hit::Port(i, k) = self.hit(g, p, origin, z) { painter.circle_filled(w2s(port_pos(&g.nodes[i], k)), 9.0 * z.max(0.6), Color32::from_rgba_unmultiplied(255, 138, 42, 110)); } } }
        if let (Drag::Wire { node, port }, Some(p)) = (&self.cv.drag, ptr) {
            if let Some(n) = g.node(node) { painter.add(egui::epaint::CubicBezierShape::from_points_stroke(Self::wire_pts(w2s(port_pos(n, *port)), p, z), false, Color32::TRANSPARENT, Stroke::new(2.2 * z.max(0.6), EMBER))); }
        }
        // ---- add menu
        if let Some(m) = &self.cv.menu {
            let (pos, world, from) = (m.pos, m.world, m.from.clone()); let mut pick = None; let mut close = false;
            let area = egui::Area::new(egui::Id::NULL.with("dlg_add_menu")).order(egui::Order::Foreground).fixed_pos(pos).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| { ui.set_min_width(250.0); ui.label(egui::RichText::new("ADD NODE").small().color(DIM));
                    for t in ADD_ORDER { if ui.button(format!("{}  -  {}", t.label(), t.desc())).clicked() { pick = Some(t); } } });
            });
            if ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() { close = true; }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
            if let Some(t) = pick { self.add_node_at(t, world - vec2(20.0, 10.0), from); self.cv.menu = None; } else if close { self.cv.menu = None; }
        }
    }
}

fn dist_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 { let ab = b - a; let l2 = ab.length_sq(); let t = if l2 <= 1e-6 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) }; (p - (a + ab * t)).length() }

#[allow(clippy::too_many_arguments)]
fn draw_node(painter: &egui::Painter, ctx: &egui::Context, images: &mut Images, d: &Dialogue, n: &Node, r: Rect, z: f32, sel: bool) {
    let col = rgb(n.ty.color()); let comment = n.ty == Ty::Comment;
    painter.rect_filled(r.translate(vec2(4.0, 4.0) * z), 0.0, Color32::BLACK);
    painter.rect_filled(r, 0.0, if comment { Color32::from_rgb(255, 229, 138) } else { NODE_BG });
    let hdr = Rect::from_min_size(r.min, vec2(r.width(), HDR * z)); painter.rect_filled(hdr, 0.0, col);
    painter.rect_stroke(r, 0.0, Stroke::new(2.0 * z.max(0.5), NODE_LINE), egui::StrokeKind::Inside);
    if sel { painter.rect_stroke(r.expand(3.0), 0.0, Stroke::new(3.0, MOSS), egui::StrokeKind::Outside); }
    // ports
    let pr = 6.0 * z.max(0.5);
    if n.ty.has_input() { painter.circle(r.min + vec2(0.0, HDR / 2.0 * z), pr, BG, Stroke::new(2.0, NODE_LINE)); }
    for i in 0..n.port_count() { let c = r.min + (port_pos(n, i) - pos2(n.x, n.y)) * z; painter.circle(c, pr, if n.targets().any(|(k, _)| k == i) { MOSS } else { Color32::from_rgb(70, 130, 76) }, Stroke::new(2.0, NODE_LINE)); }
    if z < 0.35 { return; }
    let txt = painter.with_clip_rect(r.intersect(painter.clip_rect()));
    let f = |s: f32| FontId::proportional(s * z); let mono = |s: f32| FontId::monospace(s * z);
    let hc = if comment { Color32::BLACK } else { Color32::WHITE };
    txt.text(r.min + vec2(16.0, HDR / 2.0) * z, Align2::LEFT_CENTER, n.ty.label().to_uppercase(), f(11.0), hc);
    if n.ty != Ty::Start { txt.text(r.min + vec2(node_w(n.ty) - 14.0, HDR / 2.0) * z, Align2::CENTER_CENTER, "x", f(12.0), hc); }
    let body_y = r.min.y + (HDR + PAD) * z; let tx = r.min.x + 10.0 * z;
    let body = |s: String, mono_f: bool| { txt.text(pos2(tx, body_y + 2.0 * z), Align2::LEFT_TOP, s, if mono_f { mono(11.0) } else { f(11.5) }, BONE); };
    match n.ty {
        Ty::Line => {
            let ch = d.character(&n.speaker); let face = Rect::from_min_size(pos2(tx, body_y + 2.0 * z), vec2(40.0, 40.0) * z);
            txt.rect_filled(face, 0.0, Color32::from_rgb(58, 50, 39));
            if let Some(id) = ch.and_then(|c| c.portraits.iter().find(|p| p.name == n.expression).or_else(|| c.portraits.iter().find(|p| p.tex.is_some()))).and_then(|p| p.tex).and_then(|t| images.tex(ctx, t)) { txt.image(id, face, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
            txt.rect_stroke(face, 0.0, Stroke::new(2.0, NODE_LINE), egui::StrokeKind::Inside);
            txt.text(pos2(tx + 48.0 * z, body_y + 8.0 * z), Align2::LEFT_CENTER, ch.map(|c| c.name.as_str()).unwrap_or("(narrator)"), f(12.0), ch.and_then(|c| hex_color(&c.color)).unwrap_or(BONE));
            txt.text(pos2(tx + 48.0 * z, body_y + 26.0 * z), Align2::LEFT_CENTER, format!("{} · {}", if n.expression.is_empty() { "neutral" } else { &n.expression }, n.side), f(10.0), DIM);
            let mut job = egui::text::LayoutJob::simple(if n.text.is_empty() { "...".into() } else { trunc(&n.text, 90) }, f(11.5), BONE, (node_w(n.ty) - 20.0) * z);
            job.wrap.max_rows = 3; let gal = txt.layout_job(job); txt.galley(pos2(tx, body_y + 46.0 * z), gal, BONE);
        }
        Ty::Condition => body(trunc(&n.expr, 40), true),
        Ty::Set => body(format!("{} {} {}", if n.variable.is_empty() { "?" } else { &n.variable }, n.op, trunc(&n.value, 24)), true),
        Ty::Call => body(format!("{}({})", if n.func.is_empty() { "?" } else { &n.func }, trunc(&n.args.join(", "), 26)), true),
        Ty::Jump => body(format!("-> {}", d.graphs.iter().find(|g| g.id == n.graph).map(|g| g.name.as_str()).unwrap_or("(pick a conversation)")), false),
        Ty::Wait => body(format!("{}s", num_text(n.seconds)), false),
        Ty::End => body("[] finish".into(), false),
        Ty::Start => body("> begins here".into(), false),
        Ty::Comment => { let mut job = egui::text::LayoutJob::simple(n.text.clone(), f(11.5), Color32::BLACK, (node_w(n.ty) - 20.0) * z); job.wrap.max_rows = 14; let gal = txt.layout_job(job); txt.galley(pos2(tx, body_y + 2.0 * z), gal, Color32::BLACK); }
        Ty::Choice | Ty::Random => {}
    }
    for i in 0..n.port_count() {
        let y = r.min.y + (port_pos(n, i).y - n.y) * z;
        if i > 0 || text_h(n) > 0.0 { txt.line_segment([pos2(r.min.x + 6.0 * z, y - ROW / 2.0 * z), pos2(r.max.x - 6.0 * z, y - ROW / 2.0 * z)], Stroke::new(1.0, Color32::from_rgb(64, 55, 43))); }
        let label = match n.ty { Ty::Condition => if i == 0 { "true".to_string() } else { "false".to_string() }, Ty::Choice => { let o = &n.options[i]; if o.text.is_empty() { "(empty)".into() } else { trunc(&o.text, 30) } } Ty::Random => format!("w {}", num_text(n.outs[i].weight)), _ => "next".into() };
        txt.text(pos2(r.min.x + 10.0 * z, y), Align2::LEFT_CENTER, label, f(11.0), BONE);
    }
}
