use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use anyhow::Context as _;
#[cfg(test)]
use eframe::egui::pos2;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Shape as Draw, Stroke, StrokeKind, Vec2, vec2};
use std::collections::HashMap;

pub mod geom;
pub mod letters;
pub mod model;
pub mod svg;
use model::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Select,
    Points,
    Pen,
    Rect,
    Ellipse,
    Polygon,
    Line,
    Text,
}
#[derive(Clone, PartialEq)]
enum Held {
    None,
    Pan,
    Move(Vec2, Vec<Shape>),
    Scale(egui::Rect, usize, Vec<Shape>),
    Turn(Vec2, f32, Vec<Shape>),
    Make(Vec2, Vec2),
    Anchor(u32, usize, usize, u8),
    PenHandle,
    Marquee(Pos2),
}

pub struct Vector {
    art: Art,
    seen: Art,
    hist: crate::ui::history::History<Art>,
    rev: u64,
    tool: Tool,
    sel: Vec<u32>,
    point: Option<(u32, usize, usize)>,
    held: Held,
    pen: Vec<Anchor>,
    view: crate::ui::canvas2d::View2D,
    grid: f32,
    snap: bool,
    fill: Option<[u8; 4]>,
    stroke: Option<[u8; 4]>,
    width: f32,
    sides: u32,
    star: f32,
    clip: Vec<Shape>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Vector::default())
}
impl Default for Vector {
    fn default() -> Self {
        Vector {
            art: Art::default(),
            seen: Art::default(),
            hist: crate::ui::history::History::new(Art::default(), 200),
            rev: 0,
            tool: Tool::Select,
            sel: vec![],
            point: None,
            held: Held::None,
            pen: vec![],
            view: {
                let mut v = crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::Center, 1.0, 0.02, 64.0);
                v.request_fit();
                v
            },
            grid: 8.0,
            snap: false,
            fill: Some([232, 140, 70, 255]),
            stroke: Some([40, 32, 28, 255]),
            width: 2.0,
            sides: 5,
            star: 1.0,
            clip: vec![],
        }
    }
}

fn rgba(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}
fn corners(r: Rect) -> [Pos2; 8] {
    [r.left_top(), r.center_top(), r.right_top(), r.right_center(), r.right_bottom(), r.center_bottom(), r.left_bottom(), r.left_center()]
}
fn scaled(b: Rect, handle: usize, to: Pos2, keep: bool) -> (Pos2, Vec2) {
    let all = corners(b);
    let fixed = all[(handle + 4) % 8];
    let from = all[handle];
    let mut k = vec2(
        if (from.x - fixed.x).abs() < 0.01 { 1.0 } else { (to.x - fixed.x) / (from.x - fixed.x) },
        if (from.y - fixed.y).abs() < 0.01 { 1.0 } else { (to.y - fixed.y) / (from.y - fixed.y) },
    );
    if keep && handle % 2 == 0 {
        let s = k.x.abs().max(k.y.abs());
        k = vec2(s * k.x.signum(), s * k.y.signum());
    }
    let floor = |v: f32| if v.abs() < 0.01 { 0.01 } else { v };
    (fixed, vec2(floor(k.x), floor(k.y)))
}

impl Vector {
    fn remember(&mut self) {
        self.hist.observe(&self.art);
    }
    fn history(&mut self, back: bool) {
        if self.hist.step(&mut self.art, !back) {
            self.sel.retain(|id| self.art.shapes.iter().any(|s| s.id == *id));
            self.point = None;
            self.pen.clear();
        }
    }
    fn picked(&self) -> Vec<Shape> {
        self.art.shapes.iter().filter(|s| self.sel.contains(&s.id)).cloned().collect()
    }
    fn put_back(&mut self, shapes: &[Shape]) {
        for s in shapes {
            if let Some(x) = self.art.shapes.iter_mut().find(|x| x.id == s.id) {
                *x = s.clone();
            }
        }
    }
    fn styled(&self, name: &str, subs: Vec<Sub>, open: bool) -> Shape {
        Shape {
            name: name.into(),
            subs,
            fill: if open { None } else { self.fill },
            stroke: if open && self.stroke.is_none() { Some([40, 32, 28, 255]) } else { self.stroke },
            width: self.width,
            ..Shape::default()
        }
    }
    fn finish_pen(&mut self, closed: bool) {
        let anchors = std::mem::take(&mut self.pen);
        if anchors.len() < 2 {
            return;
        }
        let shape = self.styled("Path", vec![Sub { anchors, closed }], !closed);
        let id = self.art.add(shape);
        self.sel = vec![id];
    }
    fn made(&mut self, from: Vec2, to: Vec2, shift: bool, alt: bool) {
        let mut size = to - from;
        if shift && self.tool != Tool::Line {
            let s = size.x.abs().max(size.y.abs());
            size = vec2(s * size.x.signum(), s * size.y.signum());
        }
        if size.length() < 2.0 {
            return;
        }
        let r = if alt {
            Rect::from_center_size(from.to_pos2(), vec2(size.x.abs() * 2.0, size.y.abs() * 2.0))
        } else {
            Rect::from_two_pos(from.to_pos2(), (from + size).to_pos2())
        };
        let shape = match self.tool {
            Tool::Rect => self.styled("Rectangle", vec![rect(r)], false),
            Tool::Ellipse => self.styled("Ellipse", vec![ellipse(r)], false),
            Tool::Polygon => self.styled(
                if self.star < 0.999 { "Star" } else { "Polygon" },
                vec![polygon(r, self.sides, if self.star < 0.999 { self.star } else { 0.0 })],
                false,
            ),
            Tool::Line => self.styled("Line", vec![Sub { anchors: vec![Anchor::corner(from), Anchor::corner(to)], closed: false }], true),
            _ => return,
        };
        let id = self.art.add(shape);
        self.sel = vec![id];
        self.tool = Tool::Select;
    }
    fn delete(&mut self) {
        if self.tool == Tool::Points
            && let Some((id, s, k)) = self.point.take()
        {
            if let Some(shape) = self.art.shapes.iter_mut().find(|x| x.id == id)
                && let Some(sub) = shape.subs.get_mut(s)
                && k < sub.anchors.len()
            {
                sub.anchors.remove(k);
                shape.subs.retain(|s| s.anchors.len() > 1);
                if shape.subs.is_empty() {
                    self.art.shapes.retain(|x| x.id != id);
                    self.sel.clear();
                }
            }
            return;
        }
        self.art.shapes.retain(|s| !self.sel.contains(&s.id));
        self.sel.clear();
    }
    fn select(&mut self, id: u32, add: bool) {
        let group = self.art.with_group(id);
        if add {
            if group.iter().all(|g| self.sel.contains(g)) {
                self.sel.retain(|s| !group.contains(s));
            } else {
                for g in group {
                    if !self.sel.contains(&g) {
                        self.sel.push(g);
                    }
                }
            }
        } else {
            self.sel = group;
        }
    }
    fn export_png(&self, scale: f32) -> anyhow::Result<Vec<u8>> {
        let (w, h) = ((self.art.w * scale).round().clamp(1.0, 8192.0) as u32, (self.art.h * scale).round().clamp(1.0, 8192.0) as u32);
        let mut sized = svg::write(&self.art.with_text_as_outlines());
        sized = sized.replacen(
            &format!("width=\"{}\" height=\"{}\"", fmt(self.art.w), fmt(self.art.h)),
            &format!("width=\"{w}\" height=\"{h}\""),
            1,
        );
        let (rw, rh, px) = crate::util::svg::rasterize(&sized, w, h).context("Could not draw the picture")?;
        crate::imgfmt::png(rw as u32, rh as u32, &px, image::ExtendedColorType::Rgba8).map_err(anyhow::Error::from)
    }
    fn open_file(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read_to_string(p).map_err(anyhow::Error::from).and_then(|t| svg::read(&t)) {
            Ok(art) => {
                if self.art.shapes.is_empty() {
                    self.art = art;
                    self.view.request_fit();
                    self.sel.clear();
                } else {
                    let mut ids = vec![];
                    for s in art.shapes {
                        ids.push(self.art.add(s));
                    }
                    self.sel = ids;
                }
                true
            }
            Err(e) => {
                notify(Level::Warn, format!("{}: {e}", p.display()));
                false
            }
        }
    }

    fn paint(&self, p: &egui::Painter, ctx: &egui::Context, to: &dyn Fn(Vec2) -> Pos2) {
        for s in self.art.shapes.iter().filter(|s| s.shown) {
            if let Some(t) = &s.text {
                let colour = s.fill.or(s.stroke).map_or(crate::theme::PAPER_TEXT, rgba);
                let font = egui::FontId::new((t.size * self.view.zoom).clamp(1.0, 600.0), theme::medium());
                let wide = |c: char| ctx.fonts_mut(|f| f.glyph_width(&font, c)) / self.view.zoom.max(0.001);
                if t.path != 0
                    && let Some(letters) = self.art.letters_on_path(t, wide)
                {
                    for (letter, at, turn) in letters {
                        let g = ctx.fonts_mut(|f| f.layout_no_wrap(letter.to_string(), font.clone(), colour));
                        let lift = Vec2::angled(turn + std::f32::consts::FRAC_PI_2) * (g.size().y * 0.8);
                        let mut drawn = egui::epaint::TextShape::new(to(at) - lift, g, colour);
                        drawn.angle = turn;
                        p.add(drawn);
                    }
                    continue;
                }
                for (k, line) in t.words.lines().enumerate() {
                    let g = ctx.fonts_mut(|f| {
                        f.layout_no_wrap(
                            line.to_string(),
                            egui::FontId::new((t.size * self.view.zoom).clamp(1.0, 600.0), theme::medium()),
                            colour,
                        )
                    });
                    let at = to(v(t.at) + vec2(0.0, k as f32 * t.size * 1.2));
                    p.galley(at - vec2(0.0, g.size().y * 0.8), g, colour);
                }
                continue;
            }
            if let Some(c) = s.fill {
                let rings: Vec<Vec<Vec2>> = s.subs.iter().map(|sub| flatten(sub, 24)).filter(|r| r.len() > 2).collect();
                let b = s.bounds();
                let finest = if s.fade.is_some_and(|f| f.radial) { (b.width().max(b.height()) / 24.0).max(1.0) } else { 0.0 };
                let mut mesh = egui::Mesh::default();
                for triangle in geom::triangles(&rings, finest) {
                    let first = mesh.vertices.len() as u32;
                    for q in triangle {
                        let here = s.fade.map_or(c, |f| f.colour(c, f.share(b, q)));
                        mesh.colored_vertex(to(q), rgba(here));
                    }
                    mesh.add_triangle(first, first + 1, first + 2);
                }
                p.add(mesh);
            }
            for sub in &s.subs {
                let pts: Vec<Vec2> = flatten(sub, 24);
                let on: Vec<Pos2> = pts.iter().map(|q| to(*q)).collect();
                if let Some(c) = s.stroke
                    && on.len() > 1
                {
                    let st = Stroke::new((s.width * self.view.zoom).max(0.5), rgba(c));
                    p.add(if sub.closed { Draw::closed_line(on.clone(), st) } else { Draw::line(on.clone(), st) });
                }
            }
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (view, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(view);
        let p = ui.painter_at(view);
        p.rect_filled(view, 0.0, theme::BACKGROUND);
        if self.view.fit_pending && view.width() > 40.0 {
            self.view.fit(view, vec2(self.art.w, self.art.h), 30.0);
            self.view.zoom = self.view.zoom.min(40.0);
        }
        let panning = self.view.input(ui, &resp, view);
        let zoom = self.view.zoom;
        let origin = self.view.origin(view, vec2(self.art.w, self.art.h));
        let to = move |q: Vec2| origin + q * zoom;
        let back = move |q: Pos2| (q - origin) / zoom;
        let grid = self.grid.max(1.0);
        let snapping = self.snap;
        let snap = move |q: Vec2| if snapping { vec2((q.x / grid).round() * grid, (q.y / grid).round() * grid) } else { q };
        let page = Rect::from_min_size(origin, vec2(self.art.w, self.art.h) * zoom);
        p.rect_filled(page, 0.0, self.art.background.map_or(crate::theme::PAPER, |b| Color32::from_rgb(b[0], b[1], b[2])));
        if self.snap && grid * zoom >= 6.0 {
            let mut x = 0.0;
            while x <= self.art.w {
                p.line_segment(
                    [to(vec2(x, 0.0)), to(vec2(x, self.art.h))],
                    Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 18)),
                );
                x += grid;
            }
            let mut y = 0.0;
            while y <= self.art.h {
                p.line_segment(
                    [to(vec2(0.0, y)), to(vec2(self.art.w, y))],
                    Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 18)),
                );
                y += grid;
            }
        }
        self.paint(&p, ui.ctx(), &to);
        let reach = 7.0 / zoom;
        let mods = ui.input(|i| i.modifiers);
        let frame = self.art.bounds_of(&self.sel);
        let frame_on = (!self.sel.is_empty() && frame.is_positive())
            .then(|| Rect::from_two_pos(to(frame.min.to_vec2()), to(frame.max.to_vec2())).expand(2.0));
        let knob = frame_on.map(|f| f.center_top() - vec2(0.0, 22.0));
        let anchor_hit = |art: &Art, sel: &[u32], q: Pos2| -> Option<(u32, usize, usize, u8)> {
            for s in art.shapes.iter().filter(|s| sel.contains(&s.id)) {
                for (si, sub) in s.subs.iter().enumerate() {
                    for (k, x) in sub.anchors.iter().enumerate() {
                        if !x.is_corner() {
                            if to(v(x.o)).distance(q) < 7.0 {
                                return Some((s.id, si, k, 2));
                            }
                            if to(v(x.i)).distance(q) < 7.0 {
                                return Some((s.id, si, k, 1));
                            }
                        }
                        if to(v(x.p)).distance(q) < 8.0 {
                            return Some((s.id, si, k, 0));
                        }
                    }
                }
            }
            None
        };
        if resp.drag_started()
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            let q = back(at);
            self.held = if panning {
                Held::None
            } else if resp.dragged_by(egui::PointerButton::Secondary) {
                Held::Pan
            } else {
                match self.tool {
                    Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Line => Held::Make(snap(q), snap(q)),
                    Tool::Pen => {
                        let q = snap(q);
                        self.pen.push(Anchor::corner(q));
                        Held::PenHandle
                    }
                    Tool::Text => Held::None,
                    Tool::Points => match anchor_hit(&self.art, &self.sel, at) {
                        Some((id, s, k, part)) => {
                            self.point = Some((id, s, k));
                            Held::Anchor(id, s, k, part)
                        }
                        None => match self.art.at(q, reach) {
                            Some(id) => {
                                self.sel = vec![id];
                                self.point = None;
                                Held::Move(q, self.picked())
                            }
                            None => Held::Pan,
                        },
                    },
                    Tool::Select => {
                        if knob.is_some_and(|k| k.distance(at) < 9.0) {
                            let c = frame.center().to_vec2();
                            Held::Turn(c, (q - c).angle(), self.picked())
                        } else if let Some(h) = frame_on.and_then(|f| corners(f).iter().position(|c| c.distance(at) < 8.0)) {
                            Held::Scale(frame, h, self.picked())
                        } else if let Some(id) = self.art.at(q, reach) {
                            if !self.sel.contains(&id) {
                                self.select(id, mods.shift);
                            }
                            if mods.alt {
                                let copies = self.art.duplicate(&self.sel.clone(), Vec2::ZERO);
                                self.sel = copies;
                            }
                            Held::Move(q, self.picked())
                        } else if frame_on.is_some_and(|f| f.contains(at)) {
                            Held::Move(q, self.picked())
                        } else {
                            Held::Marquee(at)
                        }
                    }
                }
            };
        }
        if resp.clicked()
            && let Some(at) = resp.interact_pointer_pos()
        {
            let q = back(at);
            match self.tool {
                Tool::Select => match self.art.at(q, reach) {
                    Some(id) => self.select(id, mods.shift),
                    None => self.sel.clear(),
                },
                Tool::Points => {
                    if let Some((id, s, k, 0)) = anchor_hit(&self.art, &self.sel, at) {
                        self.point = Some((id, s, k));
                    } else if let Some(id) = self.art.at(q, reach) {
                        let mut added = None;
                        if self.sel.contains(&id)
                            && let Some(shape) = self.art.shapes.iter_mut().find(|x| x.id == id)
                        {
                            'find: for (si, sub) in shape.subs.iter_mut().enumerate() {
                                for seg in 0..segments(sub) {
                                    let (x, y) = (sub.anchors[seg], sub.anchors[(seg + 1) % sub.anchors.len()]);
                                    for j in 1..20 {
                                        let t = j as f32 / 20.0;
                                        if (bezier(&x, &y, t) - q).length() <= reach {
                                            let at = split(sub, seg, t);
                                            added = Some((id, si, at));
                                            break 'find;
                                        }
                                    }
                                }
                            }
                        }
                        self.sel = vec![id];
                        self.point = added;
                    } else {
                        self.sel.clear();
                        self.point = None;
                    }
                }
                Tool::Pen => {
                    let q = snap(q);
                    if self.pen.len() > 2 && (v(self.pen[0].p) - q).length() <= reach {
                        self.finish_pen(true);
                    } else {
                        self.pen.push(Anchor::corner(q));
                    }
                }
                Tool::Text => {
                    let mut shape = self.styled("Text", vec![], false);
                    shape.fill = Some(self.fill.or(self.stroke).unwrap_or([20, 20, 20, 255]));
                    shape.stroke = None;
                    shape.text = Some(Words { at: a(snap(q)), words: "Text".into(), size: 32.0, ..Default::default() });
                    let id = self.art.add(shape);
                    self.sel = vec![id];
                    self.tool = Tool::Select;
                }
                _ => {}
            }
        }
        if resp.double_clicked()
            && self.tool == Tool::Points
            && let Some((id, s, k)) = self.point
            && let Some(x) = self.art.shapes.iter_mut().find(|x| x.id == id).and_then(|x| x.subs.get_mut(s))
        {
            let n = x.anchors.len();
            if k < n {
                if x.anchors[k].is_corner() {
                    let (before, after, here) = (v(x.anchors[(k + n - 1) % n].p), v(x.anchors[(k + 1) % n].p), v(x.anchors[k].p));
                    let along = (after - before).normalized() * (after - before).length() / 6.0;
                    x.anchors[k] = Anchor::smooth(here, here + along);
                } else {
                    x.anchors[k] = Anchor::corner(v(x.anchors[k].p));
                }
            }
        }
        if resp.double_clicked()
            && self.tool == Tool::Select
            && self.sel.len() == 1
            && self.art.shapes.iter().any(|s| self.sel[0] == s.id && s.text.is_none())
        {
            self.tool = Tool::Points;
        }
        if resp.dragged()
            && let Some(at) = resp.interact_pointer_pos()
        {
            let q = back(at);
            match self.held.clone() {
                Held::Pan => self.view.pan += resp.drag_delta(),
                Held::Move(from, before) => {
                    let mut d = snap(q - from);
                    if mods.shift {
                        d = if d.x.abs() > d.y.abs() { vec2(d.x, 0.0) } else { vec2(0.0, d.y) };
                    }
                    let moved: Vec<Shape> = before
                        .into_iter()
                        .map(|mut s| {
                            s.map(move |p| p + d);
                            s
                        })
                        .collect();
                    self.put_back(&moved);
                }
                Held::Scale(b, h, before) => {
                    let (fixed, k) = scaled(b, h, snap(q).to_pos2(), mods.shift);
                    let f = fixed.to_vec2();
                    let made: Vec<Shape> = before
                        .into_iter()
                        .map(|mut s| {
                            s.map(move |p| f + (p - f) * k);
                            if let Some(t) = &mut s.text {
                                t.size = (t.size * k.y.abs()).max(2.0);
                            }
                            s
                        })
                        .collect();
                    self.put_back(&made);
                }
                Held::Turn(c, start, before) => {
                    let mut turn = (q - c).angle() - start;
                    if mods.shift {
                        let step = std::f32::consts::PI / 12.0;
                        turn = (turn / step).round() * step;
                    }
                    let (sin, cos) = turn.sin_cos();
                    let made: Vec<Shape> = before
                        .into_iter()
                        .map(|mut s| {
                            s.map(move |p| {
                                let d = p - c;
                                c + vec2(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
                            });
                            s
                        })
                        .collect();
                    self.put_back(&made);
                }
                Held::Make(from, _) => self.held = Held::Make(from, snap(q)),
                Held::PenHandle => {
                    if let Some(last) = self.pen.last_mut() {
                        let here = v(last.p);
                        if (q - here).length() > 2.0 / zoom {
                            *last = Anchor::smooth(here, snap(q));
                        }
                    }
                }
                Held::Anchor(id, s, k, part) => {
                    if let Some(x) =
                        self.art.shapes.iter_mut().find(|x| x.id == id).and_then(|x| x.subs.get_mut(s)).and_then(|s| s.anchors.get_mut(k))
                    {
                        match part {
                            0 => {
                                let d = snap(q) - v(x.p);
                                *x = x.map(|p| p + d);
                            }
                            1 => {
                                x.i = a(q);
                                if !mods.alt {
                                    let here = v(x.p);
                                    let len = (v(x.o) - here).length();
                                    x.o = a(here + (here - q).normalized() * len);
                                }
                            }
                            _ => {
                                x.o = a(q);
                                if !mods.alt {
                                    let here = v(x.p);
                                    let len = (v(x.i) - here).length();
                                    x.i = a(here + (here - q).normalized() * len);
                                }
                            }
                        }
                    }
                }
                Held::Marquee(_) | Held::None => {}
            }
        }
        match &self.held {
            Held::Make(from, now) => {
                let r = Rect::from_two_pos(to(*from), to(*now));
                if self.tool == Tool::Line {
                    p.line_segment([to(*from), to(*now)], Stroke::new(1.5, theme::ACCENT));
                } else {
                    p.rect_stroke(r, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Middle);
                }
                p.text(
                    to(*now) + vec2(10.0, 10.0),
                    egui::Align2::LEFT_TOP,
                    format!("{:.0} × {:.0}", (now.x - from.x).abs(), (now.y - from.y).abs()),
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::ACCENT,
                );
            }
            Held::Marquee(from) => {
                if let Some(at) = resp.interact_pointer_pos() {
                    p.rect_stroke(Rect::from_two_pos(*from, at), 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Middle);
                }
            }
            _ => {}
        }
        if resp.drag_stopped() || (self.held != Held::None && !ui.input(|i| i.pointer.any_down())) {
            match std::mem::replace(&mut self.held, Held::None) {
                Held::Make(from, now) => self.made(from, now, mods.shift, mods.alt),
                Held::Marquee(from) => {
                    if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                        let area = Rect::from_two_pos(back(from).to_pos2(), back(at).to_pos2());
                        let found: Vec<u32> =
                            self.art.shapes.iter().filter(|s| s.shown && !s.locked && area.intersects(s.bounds())).map(|s| s.id).collect();
                        if !mods.shift {
                            self.sel.clear();
                        }
                        for id in found {
                            for g in self.art.with_group(id) {
                                if !self.sel.contains(&g) {
                                    self.sel.push(g);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !self.pen.is_empty() {
            let mut shown = self.pen.clone();
            if let Some(at) = resp.hover_pos()
                && self.held == Held::None
            {
                shown.push(Anchor::corner(snap(back(at))));
            }
            let line: Vec<Pos2> = flatten(&Sub { anchors: shown, closed: false }, 24).iter().map(|q| to(*q)).collect();
            p.add(Draw::line(line, Stroke::new(1.5, theme::ACCENT)));
            for (k, x) in self.pen.iter().enumerate() {
                p.circle(to(v(x.p)), if k == 0 { 5.5 } else { 3.5 }, crate::theme::TEXT, Stroke::new(1.5, theme::ACCENT));
                if !x.is_corner() {
                    p.line_segment([to(v(x.i)), to(v(x.o))], Stroke::new(1.0, theme::ACCENT));
                    p.circle_filled(to(v(x.i)), 3.0, theme::ACCENT);
                    p.circle_filled(to(v(x.o)), 3.0, theme::ACCENT);
                }
            }
        }
        if self.tool == Tool::Points {
            for s in self.art.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
                for (si, sub) in s.subs.iter().enumerate() {
                    let line: Vec<Pos2> = flatten(sub, 24).iter().map(|q| to(*q)).collect();
                    p.add(if sub.closed {
                        Draw::closed_line(line, Stroke::new(1.0, theme::ACCENT))
                    } else {
                        Draw::line(line, Stroke::new(1.0, theme::ACCENT))
                    });
                    for (k, x) in sub.anchors.iter().enumerate() {
                        if !x.is_corner() {
                            for h in [x.i, x.o] {
                                p.line_segment([to(v(x.p)), to(v(h))], Stroke::new(1.0, theme::ACCENT));
                                p.circle(to(v(h)), 3.5, crate::theme::TEXT, Stroke::new(1.0, theme::ACCENT));
                            }
                        }
                        let on = self.point == Some((s.id, si, k));
                        p.rect(
                            Rect::from_center_size(to(v(x.p)), vec2(8.0, 8.0)),
                            1.0,
                            if on { theme::ACCENT } else { crate::theme::TEXT },
                            Stroke::new(1.5, theme::ACCENT),
                            StrokeKind::Middle,
                        );
                    }
                }
            }
        } else if self.tool == Tool::Select && !self.sel.is_empty() {
            let now = self.art.bounds_of(&self.sel);
            if now.is_positive() {
                let f = Rect::from_two_pos(to(now.min.to_vec2()), to(now.max.to_vec2())).expand(2.0);
                p.rect_stroke(f, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Middle);
                for c in corners(f) {
                    p.rect(
                        Rect::from_center_size(c, vec2(8.0, 8.0)),
                        1.0,
                        crate::theme::TEXT,
                        Stroke::new(1.0, theme::ACCENT),
                        StrokeKind::Middle,
                    );
                }
                let k = f.center_top() - vec2(0.0, 22.0);
                p.line_segment([f.center_top(), k], Stroke::new(1.0, theme::ACCENT));
                p.circle(k, 5.5, crate::theme::TEXT, Stroke::new(1.5, theme::ACCENT));
            }
        }
        let hint = match self.tool {
            Tool::Select => "",
            Tool::Points => {
                "Drag points and handles (Alt moves one handle alone). Click a line to add a point, double-click a point to switch corner and curve, Del removes it"
            }
            Tool::Pen => "Click for corners, drag for curves. Click the first point to close, Enter to leave it open",
            Tool::Rect | Tool::Ellipse | Tool::Polygon => "Drag to draw. Shift keeps it even, Alt draws from the middle",
            Tool::Line => "Drag a line",
            Tool::Text => "Click to place words, then type them on the right",
        };
        theme::text_fit(
            &p,
            view.left_bottom() + vec2(10.0, -12.0),
            egui::Align2::LEFT_CENTER,
            hint,
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
            view.width() - 20.0,
            false,
        );
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        let one = if self.sel.len() >= 1 { self.art.shapes.iter().find(|s| s.id == self.sel[0]).cloned() } else { None };
        theme::section(ui, if self.sel.is_empty() { "New shapes" } else { "Look" });
        let (mut fill, mut stroke, mut width) = one.as_ref().map_or((self.fill, self.stroke, self.width), |s| (s.fill, s.stroke, s.width));
        let paint = |ui: &mut egui::Ui, label: &str, value: &mut Option<[u8; 4]>, otherwise: [u8; 4]| {
            ui.horizontal(|ui| {
                let mut on = value.is_some();
                if crate::theme::kit::checkbox(ui, &mut on, label).changed() {
                    *value = on.then_some(otherwise);
                }
                if let Some(c) = value {
                    let mut colour = rgba(*c);
                    if crate::theme::kit::color_edit_button_srgba(ui, &mut colour).changed() {
                        *c = colour.to_srgba_unmultiplied();
                    }
                }
            });
        };
        let before = (fill, stroke, width);
        paint(ui, "Fill", &mut fill, [232, 140, 70, 255]);
        paint(ui, "Outline", &mut stroke, [40, 32, 28, 255]);
        ui.add(theme::slider(&mut width, 0.25..=60.0).logarithmic(true).text("Width"));
        ui.horizontal_wrapped(|ui| {
            for c in [
                [232u8, 140, 70],
                [214, 72, 60],
                [244, 200, 70],
                [90, 170, 90],
                [70, 140, 220],
                [150, 100, 200],
                [255, 255, 255],
                [30, 26, 24],
            ] {
                let (r, resp) =
                    crate::theme::kit::hand_drawn(ui, vec2(18.0, 18.0), egui::Sense::click(), "Click to fill, right-click for the outline");
                ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                if resp.on_hover_text("Click to fill, right-click for the outline").clicked() {
                    fill = Some([c[0], c[1], c[2], 255]);
                }
                if ui.rect_contains_pointer(r) && ui.input(|i| i.pointer.secondary_clicked()) {
                    stroke = Some([c[0], c[1], c[2], 255]);
                }
            }
        });
        if (fill, stroke, width) != before {
            for s in self.art.shapes.iter_mut().filter(|s| self.sel.contains(&s.id)) {
                if fill != before.0 {
                    s.fill = fill;
                }
                if stroke != before.1 {
                    s.stroke = stroke;
                }
                if width != before.2 {
                    s.width = width;
                }
            }
            self.fill = fill;
            self.stroke = stroke;
            self.width = width;
        }
        if self.tool == Tool::Polygon {
            theme::section(ui, "Polygon");
            ui.add(theme::slider(&mut self.sides, 3..=24).text("Sides"));
            ui.add(theme::slider(&mut self.star, 0.1..=1.0).text("Star depth")).on_hover_text("1 is a plain polygon; lower makes a star");
        }
        if self.sel.len() >= 2 {
            theme::section(ui, "Combine shapes");
            let mut chosen = None;
            ui.horizontal_wrapped(|ui| {
                for (op, label, tip) in [
                    (geom::Op::Combine, "Combine", "One shape covering them all"),
                    (geom::Op::Cut, "Cut out", "The lowest shape minus the others"),
                    (geom::Op::Overlap, "Overlap", "Only where they all overlap"),
                    (geom::Op::Exclude, "Exclude", "Everything but the overlap"),
                ] {
                    if crate::theme::btn_any(ui, label).on_hover_text(tip).clicked() {
                        chosen = Some(op);
                    }
                }
            });
            if let Some(op) = chosen {
                self.remember();
                match self.art.merge(&self.sel, op) {
                    Ok(id) => self.sel = vec![id],
                    Err(why) => notify(Level::Warn, format!("{why:#}")),
                }
            }
        }
        let guides: Vec<(u32, String)> = self.art.shapes.iter().filter(|s| s.text.is_none()).map(|s| (s.id, s.name.clone())).collect();
        if !self.sel.is_empty() {
            let mut fade = one.as_ref().and_then(|s| s.fade);
            let before = fade;
            let mut on = fade.is_some();
            if crate::theme::kit::checkbox(ui, &mut on, "Gradient fill").changed() {
                fade = on.then_some(Fade { to: [60, 40, 90, 255], angle: 90.0, radial: false });
            }
            if let Some(f) = &mut fade {
                ui.horizontal(|ui| {
                    ui.label("Fades to");
                    let mut colour = rgba(f.to);
                    if crate::theme::kit::color_edit_button_srgba(ui, &mut colour).changed() {
                        f.to = colour.to_srgba_unmultiplied();
                    }
                    crate::theme::kit::checkbox(ui, &mut f.radial, "Round");
                });
                if !f.radial {
                    ui.add(theme::slider(&mut f.angle, 0.0..=360.0).text("Angle"));
                }
            }
            if fade != before {
                for s in self.art.shapes.iter_mut().filter(|s| self.sel.contains(&s.id)) {
                    s.fade = fade;
                    if fade.is_some() && s.fill.is_none() {
                        s.fill = Some([232, 140, 70, 255]);
                    }
                }
            }
        }
        if self.sel.len() == 1
            && let Some(s) = self.art.shapes.iter_mut().find(|s| s.id == self.sel[0])
        {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut s.name).id(egui::Id::unique("vector_name")).desired_width(f32::INFINITY));
            if let Some(t) = &mut s.text {
                ui.add(crate::theme::kit::TextEdit::multiline(&mut t.words).desired_rows(2).desired_width(f32::INFINITY));
                ui.add(theme::slider(&mut t.size, 4.0..=300.0).logarithmic(true).text("Size"));
                let named = guides.iter().find(|g| g.0 == t.path).map_or("Straight line", |g| g.1.as_str()).to_string();
                crate::theme::kit::ComboBox::from_label("Follows").selected_text(named).show_ui(ui, |ui| {
                    crate::theme::kit::selectable_value(ui, &mut t.path, 0, "Straight line");
                    for (id, name) in &guides {
                        crate::theme::kit::selectable_value(ui, &mut t.path, *id, format!("{name} {id}"));
                    }
                });
                if t.path != 0 {
                    ui.add(theme::slider(&mut t.start, 0.0..=2000.0).text("Start along it"));
                }
            }
        }
        if !self.sel.is_empty() {
            let b = self.art.bounds_of(&self.sel);
            if b.is_positive() {
                ui.horizontal(|ui| {
                    let (mut x, mut y) = (b.left(), b.top());
                    ui.label("At");
                    let cx = ui.add(theme::drag_value(&mut x)).changed();
                    let cy = ui.add(theme::drag_value(&mut y)).changed();
                    if cx || cy {
                        let d = vec2(x - b.left(), y - b.top());
                        for s in self.art.shapes.iter_mut().filter(|s| self.sel.contains(&s.id)) {
                            s.map(move |p| p + d);
                        }
                    }
                });
                ui.label(RichText::new(format!("{:.0} × {:.0}", b.width(), b.height())).color(theme::TEXT_MUTED));
            }
            theme::section(ui, if self.sel.len() > 1 { "Align to each other" } else { "Align on the page" });
            let each = ((ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0).floor();
            for (row, labels) in [["Left", "Middle ↔", "Right"], ["Top", "Middle ↕", "Bottom"]].iter().enumerate() {
                ui.horizontal(|ui| {
                    for (k, label) in labels.iter().enumerate() {
                        if ui.add_sized([each, 26.0], crate::theme::kit::Button::new(*label)).clicked() {
                            let ids = self.sel.clone();
                            self.art.align(&ids, (row * 3 + k) as u8);
                        }
                    }
                });
            }
            theme::section(ui, "Arrange");
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "To front").clicked() {
                    let ids = self.sel.clone();
                    self.art.reorder(&ids, true);
                }
                if crate::theme::btn(ui, "To back").clicked() {
                    let ids = self.sel.clone();
                    self.art.reorder(&ids, false);
                }
                if ui
                    .add_enabled(self.sel.len() > 1, crate::theme::kit::Button::new("Group"))
                    .on_disabled_hover_text("Select at least two shapes")
                    .on_hover_text("Ctrl+G")
                    .clicked()
                {
                    self.group(true);
                }
                if crate::theme::btn(ui, "Ungroup").on_hover_text("Ctrl+Shift+G").clicked() {
                    self.group(false);
                }
                if crate::theme::btn(ui, "Duplicate").on_hover_text("Ctrl+D").clicked() {
                    let ids = self.sel.clone();
                    self.sel = self.art.duplicate(&ids, vec2(12.0, 12.0));
                }
                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                    self.delete();
                }
            });
        }
        theme::section(ui, "Page");
        ui.horizontal(|ui| {
            ui.add(theme::drag_value(&mut self.art.w).range(1.0..=20000.0));
            ui.label("×");
            ui.add(theme::drag_value(&mut self.art.h).range(1.0..=20000.0));
        });
        ui.horizontal(|ui| {
            let mut on = self.art.background.is_some();
            if crate::theme::kit::checkbox(ui, &mut on, "Background").changed() {
                self.art.background = on.then_some([255, 255, 255]);
            }
            if let Some(b) = &mut self.art.background {
                crate::theme::kit::color_edit_button_srgb(ui, b);
            }
        });
        theme::section(ui, "Layers (top first)");
        let mut click = None;
        for s in self.art.shapes.iter_mut().rev() {
            ui.push_id(s.id, |ui| {
                ui.horizontal(|ui| {
                    crate::theme::kit::checkbox(ui, &mut s.shown, "").on_hover_text("Shown");
                    if crate::theme::kit::selectable_label(ui, s.locked, "🔒")
                        .on_hover_text("Locked: cannot be picked on the page")
                        .clicked()
                    {
                        s.locked = !s.locked;
                    }
                    if ui
                        .add(
                            crate::theme::kit::Button::selectable(
                                self.sel.contains(&s.id),
                                if s.group != 0 { format!("▸ {}", s.name) } else { s.name.clone() },
                            )
                            .truncate()
                            .min_size(vec2((ui.available_width() - 4.0).max(40.0), 20.0)),
                        )
                        .clicked()
                    {
                        click = Some(s.id);
                    }
                });
            });
        }
        if let Some(id) = click {
            let add = ui.input(|i| i.modifiers.shift);
            self.select(id, add);
        }
    }
    fn group(&mut self, make: bool) {
        let g = if make {
            self.art.next += 1;
            self.art.next
        } else {
            0
        };
        for s in self.art.shapes.iter_mut().filter(|s| self.sel.contains(&s.id)) {
            s.group = g;
        }
    }
}
fn fmt(x: f32) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Tab for Vector {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.history(!redo);
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.art.shapes.is_empty() {
            return vec![];
        }
        vec![crate::auto_export::ForgeFile::new("ui", format!("{stem}.svg"), svg::write(&self.art).into_bytes())]
    }
    fn id(&self) -> &'static str {
        "vector"
    }
    fn catches_drop(&self, p: &std::path::Path) -> bool {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        self.catches_drop(p) && self.open_file(p)
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "vector_name");
        }
        let ctx = ui.ctx().clone();
        if let Some(p) = crate::ui::files::take("vector_open") {
            self.open_file(&p);
        }
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in dropped {
            if self.catches_drop(&p) {
                self.open_file(&p);
            }
        }
        self.sel.retain(|id| self.art.shapes.iter().any(|s| s.id == *id));
        if !ctx.text_edit_focused() {
            use egui::{Key, Modifiers};
            let (redo, undo, dup, all, ungroup, group) = ctx.input_mut(|i| {
                let ungroup = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
                let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
                (
                    redo,
                    i.consume_key(Modifiers::COMMAND, Key::Z),
                    i.consume_key(Modifiers::COMMAND, Key::D),
                    i.consume_key(Modifiers::COMMAND, Key::A),
                    ungroup,
                    i.consume_key(Modifiers::COMMAND, Key::G),
                )
            });
            if redo {
                self.history(false);
            } else if undo {
                self.history(true);
            }
            if dup {
                let ids = self.sel.clone();
                self.sel = self.art.duplicate(&ids, vec2(12.0, 12.0));
            }
            if all {
                self.sel = self.art.shapes.iter().filter(|s| s.shown && !s.locked).map(|s| s.id).collect();
            }
            if group {
                self.group(true);
            }
            if ungroup {
                self.group(false);
            }
            let (copy, paste, del, enter, esc, keys, arrows, shift) = ctx.input(|i| {
                (
                    i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                    i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
                    i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                    i.key_pressed(Key::Enter),
                    i.key_pressed(Key::Escape),
                    [Key::V, Key::A, Key::P, Key::M, Key::L, Key::Y, Key::Minus, Key::T].map(|k| i.modifiers.is_none() && i.key_pressed(k)),
                    [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown].map(|k| i.key_pressed(k)),
                    i.modifiers.shift,
                )
            });
            if copy {
                self.clip = self.picked();
            }
            if paste && !self.clip.is_empty() {
                let mut ids = vec![];
                for mut s in self.clip.clone() {
                    s.map(|p| p + vec2(12.0, 12.0));
                    ids.push(self.art.add(s));
                }
                self.sel = ids;
            }
            for (k, tool) in [Tool::Select, Tool::Points, Tool::Pen, Tool::Rect, Tool::Ellipse, Tool::Polygon, Tool::Line, Tool::Text]
                .into_iter()
                .enumerate()
            {
                if keys[k] {
                    if self.tool == Tool::Pen {
                        self.finish_pen(false);
                    }
                    self.tool = tool;
                }
            }
            if del {
                if self.pen.pop().is_none() {
                    self.delete();
                }
            }
            if enter {
                self.finish_pen(false);
            }
            if esc {
                if !self.pen.is_empty() {
                    self.pen.clear();
                } else {
                    self.sel.clear();
                    self.tool = Tool::Select;
                }
            }
            let step = if shift { 10.0 } else { 1.0 };
            let nudge = vec2((arrows[1] as i32 - arrows[0] as i32) as f32, (arrows[3] as i32 - arrows[2] as i32) as f32) * step;
            if nudge != Vec2::ZERO {
                for s in self.art.shapes.iter_mut().filter(|s| self.sel.contains(&s.id)) {
                    s.map(move |p| p + nudge);
                }
            }
        }
        let mut tool = self.tool;
        let (mut open, mut fit, back, forward) = (false, false, false, false);
        let mut export: Option<u8> = None;
        let (mut snapping, mut grid) = (self.snap, self.grid);
        theme::top_bar(
            ui,
            "vector",
            |ui| {
                theme::segmented(
                    ui,
                    &mut tool,
                    &[
                        (Tool::Select, "Select", "V"),
                        (Tool::Points, "Points", "A"),
                        (Tool::Pen, "Pen", "P"),
                        (Tool::Rect, "Box", "M"),
                        (Tool::Ellipse, "Oval", "L"),
                        (Tool::Polygon, "Polygon", "Y"),
                        (Tool::Line, "Line", "-"),
                        (Tool::Text, "Text", "T"),
                    ],
                );
                ui.separator();
                crate::theme::kit::checkbox(ui, &mut snapping, "Snap");
                if snapping {
                    ui.add(theme::drag_value(&mut grid).range(1.0..=256.0).suffix(" px"));
                }
            },
            |ui| {
                let r = theme::primary_button(ui, "export", "Export", "SVG for other programs, or a picture");
                crate::theme::export_window(&r, |ui| {
                    for (k, label) in ["SVG…", "PNG, same size…", "PNG, 2× size…", "PNG, 4× size…", "Send to Assets"].iter().enumerate()
                    {
                        if crate::theme::btn_any(ui, *label).clicked() {
                            export = Some(k as u8);
                            ui.close();
                        }
                    }
                });
                if crate::theme::btn(ui, "Open SVG…").on_hover_text("Opens a drawing, or adds it to this one").clicked() {
                    open = true;
                }
                if crate::theme::btn(ui, "Fit").clicked() {
                    fit = true;
                }
            },
        );
        if tool != self.tool {
            if self.tool == Tool::Pen {
                self.finish_pen(false);
            }
            self.tool = tool;
        }
        self.snap = snapping;
        self.grid = grid;
        if fit {
            self.view.request_fit();
        }
        if back {
            self.history(true);
        }
        if forward {
            self.history(false);
        }
        if open {
            crate::ui::files::pick("vector_open", || {
                crate::ui::files::Dialog::new().set_title("Open an SVG drawing").add_filter("SVG", &["svg"])
            });
        }
        match export {
            Some(0) => {
                let text = svg::write(&self.art);
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Save the drawing")
                            .add_filter("SVG", &["svg"])
                            .set_file_name("drawing.svg")
                    },
                    text.into_bytes(),
                );
            }
            Some(k @ 1..=3) => match self.export_png([1.0, 2.0, 4.0][k as usize - 1]) {
                Ok(b) => crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Save the picture")
                            .add_filter("PNG", &["png"])
                            .set_file_name("drawing.png")
                    },
                    b,
                ),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            },
            Some(4) => match self.export_png(1.0).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) {
                Some((w, h, px)) => {
                    cx.shared.add_texture("drawing", w, h, px);
                    notify(Level::Success, "Added to Assets");
                }
                None => notify(Level::Error, "The picture could not be drawn. Try a smaller export size"),
            },
            _ => {}
        }
        let w = ui.available_width();
        egui::Panel::right("vector_side").default_size((w * 0.22).clamp(250.0, 310.0)).size_range(230.0..=400.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.side(ui));
                })
            },
        );
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| self.canvas(ui));
        if self.held == Held::None && !ctx.input(|i| i.pointer.any_down()) {
            self.remember();
        }
        if self.art != self.seen {
            self.rev += 1;
            self.seen = self.art.clone();
        }
    }
    fn help(&self) -> &'static str {
        "V select, A points, P pen, M box, L oval, Y polygon or star, - line, T text\nPen: click for corners, drag for curves; click the first point to close\nPoints: drag anchors and handles, click a line to add one, double-click to switch corner and curve\nCtrl+D duplicate, Ctrl+G group, Ctrl+C and Ctrl+V, arrows nudge, wheel zooms, Space or middle-drag pans\nOpens and saves SVG; exports PNG"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        crate::modules::json_entry("vector.json", &self.art, &Art::default())
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Vector { rev, ..Vector::default() };
        if let Some(art) = e.get("vector.json").and_then(|b| crate::project::parse::<Art>(b)) {
            self.art = art;
            self.hist.sync(&self.art);
            self.seen = self.art.clone();
        }
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Vector { rev, ..Vector::default() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.tool = Tool::Rect;
        self.made(vec2(60.0, 220.0), vec2(452.0, 440.0), false, false);
        self.tool = Tool::Ellipse;
        self.fill = Some([244, 200, 70, 255]);
        self.made(vec2(300.0, 60.0), vec2(420.0, 180.0), false, false);
        self.tool = Tool::Polygon;
        self.sides = 5;
        self.star = 0.45;
        self.fill = Some([214, 72, 60, 255]);
        self.made(vec2(90.0, 70.0), vec2(220.0, 200.0), false, false);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/vector/tabs/vector/tests.rs"]
mod tests;
