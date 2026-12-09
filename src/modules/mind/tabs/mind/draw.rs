use super::model::*;
use crate::theme;
use eframe::egui::{self, Align, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, epaint, pos2, vec2};
use std::{collections::HashSet, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub org: Pos2,
    pub zoom: f32,
}
impl View {
    pub fn s(&self, p: Pos2) -> Pos2 {
        self.org + p.to_vec2() * self.zoom
    }
    pub fn b(&self, p: Pos2) -> Pos2 {
        ((p - self.org) / self.zoom).to_pos2()
    }
    pub fn r(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.s(r.min), self.s(r.max))
    }
}
pub fn c32(c: Col) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}
const DARK_INK: Color32 = Color32::from_rgb(42, 32, 29);
pub fn ink(o: &Obj) -> Color32 {
    if o.ink[3] > 0 {
        c32(o.ink)
    } else if o.fill[3] < 60 {
        c32(BONE)
    } else if luminance(o.fill) > 0.55 {
        DARK_INK
    } else {
        c32(BONE)
    }
}
pub fn family(bold: bool) -> FontFamily {
    if bold { theme::medium() } else { FontFamily::Proportional }
}
pub fn job(text: &str, size: f32, bold: bool, col: Color32, wrap: f32, align: u8) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::simple(text.to_owned(), FontId::new(size.max(1.0), family(bold)), col, wrap.max(4.0));
    j.halign = [Align::LEFT, Align::Center, Align::RIGHT][(align as usize).min(2)];
    j
}
pub fn text_box(o: &Obj) -> (Vec2, Vec2) {
    let (w, h) = (o.w, o.h);
    match o.kind {
        Kind::Sticky => (Vec2::ZERO, vec2(w - 24.0, h - 24.0)),
        Kind::Text => (Vec2::ZERO, vec2(w - 8.0, h - 4.0)),
        Kind::Node => (Vec2::ZERO, vec2(w - 28.0, h - 12.0)),
        Kind::Shape => match o.form {
            Form::Ellipse => (Vec2::ZERO, vec2(w * 0.72, h * 0.72)),
            Form::Diamond => (Vec2::ZERO, vec2(w * 0.56, h * 0.56)),
            Form::Triangle => (vec2(0.0, h * 0.18), vec2(w * 0.55, h * 0.5)),
            Form::Star => (vec2(0.0, h * 0.06), vec2(w * 0.42, h * 0.36)),
            Form::Hexagon => (Vec2::ZERO, vec2(w * 0.72, h - 16.0)),
            Form::Bubble => (vec2(0.0, -h * 0.095), vec2(w - 24.0, h * 0.81 - 16.0)),
            Form::Parallelogram => (Vec2::ZERO, vec2(w * 0.7, h - 16.0)),
            _ => (Vec2::ZERO, vec2(w - 20.0, h - 16.0)),
        },
        _ => (Vec2::ZERO, vec2(w, h)),
    }
}
const FIT: [f32; 12] = [48.0, 40.0, 34.0, 29.0, 25.0, 22.0, 19.0, 16.5, 14.5, 12.5, 10.5, 8.5];
pub fn layout(p: &Painter, o: &Obj, zoom: f32) -> Option<(Arc<egui::Galley>, f32)> {
    if o.text.is_empty() || !o.has_text() || o.kind == Kind::Frame {
        return None;
    }
    let (_, sz) = text_box(o);
    let (iw, ih) = ((sz.x * zoom).max(4.0), (sz.y * zoom).max(4.0));
    let col = ink(o);
    let lay = |size: f32| p.layout_job(job(&o.text, size * zoom, o.bold, col, iw, o.align));
    if o.font > 0.0 {
        return Some((lay(o.font), o.font));
    }
    let (mut lo, mut hi) = (0usize, FIT.len() - 1);
    while lo < hi {
        let m = (lo + hi) / 2;
        let g = lay(FIT[m]);
        if g.size().y <= ih && g.size().x <= iw + 1.0 {
            hi = m;
        } else {
            lo = m + 1;
        }
    }
    Some((lay(FIT[lo]), FIT[lo]))
}
pub fn needed_height(p: &Painter, o: &Obj) -> Option<f32> {
    if o.text.is_empty() || !matches!(o.kind, Kind::Sticky | Kind::Shape | Kind::Node | Kind::Text) {
        return None;
    }
    let (_, sz) = text_box(o);
    let size = if o.font > 0.0 { o.font } else { FIT[FIT.len() - 1] };
    let need = p.layout_job(job(&o.text, size, o.bold, ink(o), sz.x.max(4.0), o.align)).size().y;
    (need > sz.y + 0.5).then(|| o.h + (need - sz.y) / (sz.y / o.h.max(1.0)).clamp(0.3, 1.0) + 1.0)
}
pub fn text_pos(o: &Obj, v: &View, g: &egui::Galley) -> Pos2 {
    let (c, sz) = text_box(o);
    let top = if o.kind == Kind::Text { -sz.y * 0.5 * v.zoom } else { -g.size().y * 0.5 };
    let x = [-sz.x * 0.5, 0.0, sz.x * 0.5][(o.align as usize).min(2)] * v.zoom;
    v.s(o.center()) + egui::emath::Rot2::from_angle(o.rot) * (c * v.zoom + vec2(x, top))
}
fn poly(out: &mut Vec<Shape>, pts: Vec<Pos2>, fill: Color32, stroke: Stroke, convex: bool) {
    if pts.len() < 3 {
        return;
    }
    if convex {
        out.push(Shape::convex_polygon(pts, fill, stroke));
        return;
    }
    if fill.a() > 0 {
        let c = pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / pts.len() as f32;
        let mut m = egui::Mesh::default();
        m.colored_vertex(c.to_pos2(), fill);
        for p in &pts {
            m.colored_vertex(*p, fill);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        out.push(Shape::mesh(m));
    }
    let st = if stroke.width > 0.0 && stroke.color.a() > 0 { stroke } else { Stroke::new(1.0, fill) };
    if st.color.a() > 0 {
        out.push(Shape::closed_line(pts, st));
    }
}
pub fn obj(out: &mut Vec<Shape>, p: &Painter, o: &Obj, v: &View, tex: Option<egui::TextureId>, hide_text: bool) {
    let z = v.zoom;
    let fill = c32(o.fill);
    let stroke = if o.stroke[3] > 0 && o.stroke_w > 0.0 { Stroke::new((o.stroke_w * z).max(1.0), c32(o.stroke)) } else { Stroke::NONE };
    let world = |pts: Vec<Vec2>| -> Vec<Pos2> { pts.into_iter().map(|q| v.s(o.world(q))).collect() };
    match o.kind {
        Kind::Frame => return,
        Kind::Pen => {
            let pts: Vec<Pos2> = o.pen_points().into_iter().map(|q| v.s(q)).collect();
            let st = Stroke::new((o.stroke_w * z).max(1.0), c32(o.stroke));
            if pts.len() == 1 {
                out.push(Shape::circle_filled(pts[0], st.width * 0.5, st.color));
            } else {
                out.push(Shape::line(pts, st));
            }
            return;
        }
        Kind::Image => {
            let c = o.corners().map(|q| v.s(q));
            match tex {
                Some(t) => {
                    let mut m = egui::Mesh::with_texture(t);
                    for (q, uv) in c.iter().zip([pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)]) {
                        m.vertices.push(epaint::Vertex { pos: *q, uv, color: Color32::WHITE });
                    }
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                    out.push(Shape::mesh(m));
                }
                None => poly(out, c.to_vec(), theme::INK2, Stroke::new(1.0, theme::LINE), true),
            }
            if stroke.width > 0.0 {
                out.push(Shape::closed_line(c.to_vec(), stroke));
            }
            return;
        }
        Kind::Stamp => {
            let c = v.s(o.center());
            let r = o.w.min(o.h) * 0.5 * z;
            out.push(Shape::circle_filled(c + vec2(0.0, 2.0 * z), r, Color32::from_black_alpha(70)));
            out.push(Shape::circle_filled(c, r, fill));
            let col = if luminance(o.fill) > 0.55 { DARK_INK } else { Color32::WHITE };
            let g = p.layout_no_wrap(o.text.clone(), FontId::proportional(r * 1.05), col);
            out.push(Shape::Text(
                epaint::TextShape::new(c + egui::emath::Rot2::from_angle(o.rot) * (-g.size() * 0.5), g, col).with_angle(o.rot),
            ));
            return;
        }
        Kind::Sticky => {
            let sh = world(outline(Form::Rect, o.w, o.h)).into_iter().map(|q| q + vec2(0.0, 3.0 * z)).collect();
            poly(out, sh, Color32::from_black_alpha(80), Stroke::NONE, true);
            poly(out, world(outline(Form::Rect, o.w, o.h)), fill, stroke, true);
            let c = o.corners().map(|q| v.s(q));
            out.push(Shape::line_segment([c[0], c[1]], Stroke::new((1.5 * z).max(0.6), Color32::from_white_alpha(70))));
        }
        Kind::Node => {
            let r = v.r(o.rect());
            out.push(Shape::rect_filled(r, r.height() * 0.5, fill));
            if stroke.width > 0.0 {
                out.push(Shape::rect_stroke(r, r.height() * 0.5, stroke, egui::StrokeKind::Inside));
            }
        }
        Kind::Text => {
            if o.fill[3] > 0 {
                poly(out, world(outline(Form::Rect, o.w, o.h)), fill, stroke, true);
            }
        }
        Kind::Shape => {
            poly(out, world(outline(o.form, o.w, o.h)), fill, stroke, convex(o.form));
        }
    }
    if hide_text {
        return;
    }
    if z * o.font.max(14.0) < 3.0 {
        if !o.text.is_empty() {
            let (c, sz) = text_box(o);
            let cc = v.s(o.world(c));
            out.push(Shape::rect_filled(
                Rect::from_center_size(cc, vec2(sz.x * z * 0.6, (sz.y * z * 0.3).max(1.0))),
                1.0,
                ink(o).gamma_multiply(0.35),
            ));
        }
        return;
    }
    if let Some((g, _)) = layout(p, o, z) {
        let at = text_pos(o, v, &g);
        out.push(Shape::Text(epaint::TextShape::new(at, g, ink(o)).with_angle(o.rot)));
    }
}
pub fn frame(out: &mut Vec<Shape>, p: &Painter, o: &Obj, v: &View, title: f32, sel: bool) {
    let r = v.r(o.rect());
    out.push(Shape::rect_filled(r.translate(vec2(0.0, 3.0)), 6.0 * v.zoom.min(1.0), Color32::from_black_alpha(60)));
    out.push(Shape::rect_filled(r, 6.0 * v.zoom.min(1.0), c32(o.fill)));
    out.push(Shape::rect_stroke(
        r,
        6.0 * v.zoom.min(1.0),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 22)),
        egui::StrokeKind::Inside,
    ));
    let name = if o.text.is_empty() { "Frame".to_string() } else { o.text.clone() };
    let g = p.layout(name, FontId::new(title, theme::medium()), if sel { theme::EMBER_HI } else { theme::BONE2 }, r.width().max(40.0));
    out.push(Shape::galley(r.min - vec2(0.0, g.size().y + title * 0.35), g, theme::BONE2));
}
pub fn frame_title_rect(o: &Obj, v: &View, title: f32) -> Rect {
    let r = v.r(o.rect());
    Rect::from_min_max(
        r.min - vec2(0.0, title * 1.6),
        pos2(r.min.x + (o.text.chars().count().max(5) as f32 * title * 0.62 + 12.0).min(r.width().max(60.0)), r.min.y),
    )
}
fn head(out: &mut Vec<Shape>, tip: Pos2, dir: Vec2, h: Head, size: f32, col: Color32, w: f32) {
    let n = vec2(-dir.y, dir.x);
    let back = tip - dir * size;
    match h {
        Head::None => {}
        Head::Arrow => {
            out.push(Shape::line(vec![back + n * size * 0.55, tip, back - n * size * 0.55], Stroke::new(w, col)));
        }
        Head::Triangle => out.push(Shape::convex_polygon(vec![tip, back + n * size * 0.5, back - n * size * 0.5], col, Stroke::NONE)),
        Head::Dot => out.push(Shape::circle_filled(tip - dir * size * 0.35, size * 0.38, col)),
        Head::Bar => out.push(Shape::line_segment([tip + n * size * 0.5, tip - n * size * 0.5], Stroke::new(w * 1.2, col))),
    }
}
pub fn conn(out: &mut Vec<Shape>, p: &Painter, c: &Conn, pts: &[Pos2], z: f32, sel: bool, hide_label: bool) {
    if pts.len() < 2 {
        return;
    }
    let col = c32(c.color);
    let w = (c.width * z).max(1.0);
    if sel {
        out.push(Shape::line(pts.to_vec(), Stroke::new(w + 6.0, theme::EMBER.gamma_multiply(0.35))));
    }
    if c.dash {
        out.extend(Shape::dashed_line(pts, Stroke::new(w, col), 8.0 * z.max(0.4), 6.0 * z.max(0.4)));
    } else {
        out.push(Shape::line(pts.to_vec(), Stroke::new(w, col)));
    }
    let size = (9.0 + c.width * 2.5) * z;
    let n = pts.len();
    let d1 = (pts[n - 1] - pts[n - 2]).normalized();
    let d0 = (pts[0] - pts[1]).normalized();
    head(out, pts[n - 1], d1, c.head_b, size, col, w);
    head(out, pts[0], d0, c.head_a, size, col, w);
    if !c.label.is_empty() && !hide_label {
        let (m, _) = along(pts, 0.5);
        let g = p.layout(c.label.clone(), FontId::proportional(crate::theme::text::BODY * z), theme::BONE, 220.0 * z);
        let r = Rect::from_center_size(m, g.size()).expand(4.0 * z);
        out.push(Shape::rect_filled(r, 4.0 * z, theme::INK1));
        out.push(Shape::rect_stroke(r, 4.0 * z, Stroke::new(1.0, col.gamma_multiply(0.6)), egui::StrokeKind::Inside));
        out.push(Shape::galley(r.min + vec2(4.0, 4.0) * z, g, theme::BONE));
    }
}
pub fn grid(out: &mut Vec<Shape>, rect: Rect, v: &View) {
    let mut step = 24.0;
    while step * v.zoom < 14.0 {
        step *= 4.0;
    }
    let s = step * v.zoom;
    let a = v.b(rect.min);
    let (x0, y0) = ((a.x / step).floor() * step, (a.y / step).floor() * step);
    let mut m = egui::Mesh::default();
    let col = Color32::from_rgba_unmultiplied(246, 236, 224, 26);
    let r = (1.1 * v.zoom.clamp(0.8, 1.4)).max(0.8);
    let mut y = v.s(pos2(x0, y0)).y;
    while y < rect.max.y + s {
        let mut x = v.s(pos2(x0, y0)).x;
        while x < rect.max.x + s {
            m.add_colored_rect(Rect::from_center_size(pos2(x, y), vec2(r, r) * 2.0), col);
            x += s;
        }
        y += s;
    }
    out.push(Shape::mesh(m));
}

fn hex(c: Col) -> String {
    crate::util::color::rgb_hex([c[0], c[1], c[2]])
}
fn paint(attr: &str, c: Col) -> String {
    if c[3] == 0 {
        format!(" {attr}=\"none\"")
    } else if c[3] == 255 {
        format!(" {attr}=\"{}\"", hex(c))
    } else {
        format!(" {attr}=\"{}\" {attr}-opacity=\"{:.3}\"", hex(c), c[3] as f32 / 255.0)
    }
}
use crate::util::text::xml_attr as esc;
fn pts_attr(v: &[Pos2]) -> String {
    v.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect::<Vec<_>>().join(" ")
}
pub use crate::util::text::b64 as base64;
fn svg_text(s: &mut String, p: &Painter, o: &Obj) {
    let Some((g, size)) = layout(p, o, 1.0) else { return };
    let (c, sz) = text_box(o);
    let cc = o.center() + c;
    let top = if o.kind == Kind::Text { cc.y - sz.y * 0.5 } else { cc.y - g.size().y * 0.5 };
    let (x, anchor) = [(cc.x - sz.x * 0.5, "start"), (cc.x, "middle"), (cc.x + sz.x * 0.5, "end")][(o.align as usize).min(2)];
    let col = ink(o).to_srgba_unmultiplied();
    for r in &g.rows {
        let t = r.row.text();
        if t.trim().is_empty() {
            continue;
        }
        let rr = r.rect();
        s.push_str(&format!(
            "<text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"{size}\" text-anchor=\"{anchor}\"{}{}>{}</text>\n",
            top + rr.min.y + rr.height() * 0.78,
            if o.bold { " font-weight=\"600\"" } else { "" },
            paint("fill", col),
            esc(&t)
        ));
    }
}
pub fn svg(
    d: &Doc,
    p: &Painter,
    area: Rect,
    only: Option<&HashSet<u32>>,
    bg: Option<Col>,
    png: &dyn Fn(u32) -> Option<Arc<Vec<u8>>>,
) -> String {
    let keep = |id: u32| only.is_none_or(|s| s.contains(&id));
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.1} {:.1} {:.1} {:.1}\" width=\"{:.0}\" height=\"{:.0}\" font-family=\"Inter,Helvetica,Arial,sans-serif\">\n",
        area.min.x,
        area.min.y,
        area.width(),
        area.height(),
        area.width(),
        area.height()
    );
    if let Some(bg) = bg {
        s += &format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\"{}/>\n",
            area.min.x,
            area.min.y,
            area.width(),
            area.height(),
            paint("fill", bg)
        );
    }
    for o in d.objs.iter().filter(|o| o.kind == Kind::Frame && keep(o.id)) {
        s += &format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"6\"{}/>\n<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" font-weight=\"600\" fill=\"#cebdaf\">{}</text>\n",
            o.x,
            o.y,
            o.w,
            o.h,
            paint("fill", o.fill),
            o.x,
            o.y - 8.0,
            esc(&o.text)
        );
    }
    for c in d.conns.iter().filter(|c| [c.a.obj, c.b.obj].iter().all(|e| *e == 0 || keep(*e))) {
        let pts = d.path(c);
        if pts.len() < 2 {
            continue;
        }
        s += &format!(
            "<polyline points=\"{}\" fill=\"none\" stroke-width=\"{}\" stroke-linejoin=\"round\"{}{}/>\n",
            pts_attr(&pts),
            c.width,
            paint("stroke", c.color),
            if c.dash { " stroke-dasharray=\"8 6\"" } else { "" }
        );
        let mut hs = vec![];
        let n = pts.len();
        head(&mut hs, pts[n - 1], (pts[n - 1] - pts[n - 2]).normalized(), c.head_b, 9.0 + c.width * 2.5, c32(c.color), c.width);
        head(&mut hs, pts[0], (pts[0] - pts[1]).normalized(), c.head_a, 9.0 + c.width * 2.5, c32(c.color), c.width);
        for h in hs {
            match h {
                Shape::Path(ps) if ps.closed => s += &format!("<polygon points=\"{}\"{}/>\n", pts_attr(&ps.points), paint("fill", c.color)),
                Shape::Path(ps) => {
                    s += &format!(
                        "<polyline points=\"{}\" fill=\"none\" stroke-width=\"{}\"{}/>\n",
                        pts_attr(&ps.points),
                        c.width,
                        paint("stroke", c.color)
                    )
                }
                Shape::LineSegment { points, .. } => {
                    s += &format!(
                        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke-width=\"{}\"{}/>\n",
                        points[0].x,
                        points[0].y,
                        points[1].x,
                        points[1].y,
                        c.width * 1.2,
                        paint("stroke", c.color)
                    )
                }
                Shape::Circle(ci) => {
                    s += &format!(
                        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\"{}/>\n",
                        ci.center.x,
                        ci.center.y,
                        ci.radius,
                        paint("fill", c.color)
                    )
                }
                _ => {}
            }
        }
        if !c.label.is_empty() {
            let (m, _) = along(&pts, 0.5);
            let w = c.label.chars().count() as f32 * 7.2 + 10.0;
            s += &format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{w:.1}\" height=\"22\" rx=\"4\" fill=\"#1f1817\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"13\" text-anchor=\"middle\" fill=\"#f6ece0\">{}</text>\n",
                m.x - w * 0.5,
                m.y - 11.0,
                m.x,
                m.y + 4.5,
                esc(&c.label)
            );
        }
    }
    for o in d.objs.iter().filter(|o| o.kind != Kind::Frame && keep(o.id)) {
        let c = o.center();
        if o.rot != 0.0 {
            s += &format!("<g transform=\"rotate({:.2} {:.1} {:.1})\">\n", o.rot.to_degrees(), c.x, c.y);
        }
        let stroke = if o.stroke[3] > 0 && o.stroke_w > 0.0 {
            format!("{} stroke-width=\"{}\"", paint("stroke", o.stroke), o.stroke_w)
        } else {
            String::new()
        };
        let shape_pts = |f: Form| pts_attr(&outline(f, o.w, o.h).into_iter().map(|q| c + q).collect::<Vec<_>>());
        match o.kind {
            Kind::Sticky => {
                s += &format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\"{}{stroke}/>\n",
                    o.x,
                    o.y,
                    o.w,
                    o.h,
                    paint("fill", o.fill)
                )
            }
            Kind::Shape => s += &format!("<polygon points=\"{}\"{}{stroke}/>\n", shape_pts(o.form), paint("fill", o.fill)),
            Kind::Node => {
                s += &format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{:.1}\"{}{stroke}/>\n",
                    o.x,
                    o.y,
                    o.w,
                    o.h,
                    o.h * 0.5,
                    paint("fill", o.fill)
                )
            }
            Kind::Text if o.fill[3] > 0 => {
                s += &format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\"{}/>\n",
                    o.x,
                    o.y,
                    o.w,
                    o.h,
                    paint("fill", o.fill)
                )
            }
            Kind::Pen => {
                s += &format!(
                    "<polyline points=\"{}\" fill=\"none\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>\n",
                    pts_attr(&o.pen_points()),
                    o.stroke_w,
                    paint("stroke", o.stroke)
                )
            }
            Kind::Image => {
                if let Some(b) = png(o.img) {
                    s += &format!(
                        "<image x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" preserveAspectRatio=\"none\" href=\"data:image/png;base64,{}\"/>\n",
                        o.x,
                        o.y,
                        o.w,
                        o.h,
                        base64(&b)
                    );
                }
            }
            Kind::Stamp => {
                s += &format!(
                    "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\"{}/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" text-anchor=\"middle\" fill=\"{}\">{}</text>\n",
                    c.x,
                    c.y,
                    o.w.min(o.h) * 0.5,
                    paint("fill", o.fill),
                    c.x,
                    c.y + o.h * 0.18,
                    o.h * 0.5,
                    if luminance(o.fill) > 0.55 { "#2a201d" } else { "#ffffff" },
                    esc(&o.text)
                )
            }
            _ => {}
        }
        svg_text(&mut s, p, o);
        if o.rot != 0.0 {
            s += "</g>\n";
        }
    }
    s + "</svg>\n"
}
