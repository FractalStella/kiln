use super::{GizmoMode, camera::Cam};
use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    Axis(usize),
    Plane(usize),
    Ring(usize),
    Uniform,
}
#[derive(Clone, Copy, Debug)]
pub enum Delta {
    Translate(Vec3),
    Rotate { axis: Vec3, angle: f32 },
    Scale(Vec3),
}

pub struct GView<'a> {
    pub cam: &'a Cam,
    pub size: Vec2,
    pub origin: Vec3,
    pub basis: [Vec3; 3],
}
const PX: f32 = 92.0;
impl GView<'_> {
    pub fn len(&self) -> f32 {
        self.cam.pixel_scale(self.origin, self.size.y) * PX
    }
    fn p(&self, w: Vec3) -> Vec2 {
        self.cam.project(w, self.size).0
    }
}
/// X, Y and Z as every 3D view names them. Y is up everywhere (docs/design.md, Shortcuts).
pub const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

/// The key that picks each gizmo, the same in every 3D view (docs/design.md, Shortcuts).
const MODE_KEYS: [(GizmoMode, egui::Key); 3] =
    [(GizmoMode::Translate, egui::Key::W), (GizmoMode::Rotate, egui::Key::E), (GizmoMode::Scale, egui::Key::R)];

pub fn mode_for_key(k: egui::Key) -> Option<GizmoMode> {
    MODE_KEYS.iter().find(|m| m.1 == k).map(|m| m.0)
}
/// The gizmo whose key was pressed this frame, without Ctrl.
pub fn pressed_mode(i: &egui::InputState) -> Option<GizmoMode> {
    MODE_KEYS.iter().find(|m| !i.modifiers.command && i.key_pressed(m.1)).map(|m| m.0)
}
/// The key that picks `mode`, as tooltips show it.
pub fn key_name(mode: GizmoMode) -> &'static str {
    MODE_KEYS.iter().find(|m| m.0 == mode).map_or("", |m| m.1.name())
}
pub fn axis_color(i: usize) -> Color32 {
    [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z][i]
}
fn dist_seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    crate::geom::segment_distance(p.to_array(), a.to_array(), b.to_array())
}
fn plane_axes(n: usize) -> (usize, usize) {
    match n {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    }
}
fn in_quad(p: Vec2, q: [Vec2; 4]) -> bool {
    let mut s = 0.0;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let c = (b - a).perp_dot(p - a);
        if c.abs() > 1e-6 {
            if s != 0.0 && c.signum() != s {
                return false;
            }
            s = c.signum();
        }
    }
    true
}
fn ring_pts(v: &GView, axis: usize, n: usize) -> Vec<Vec3> {
    let (a, b) = {
        let (i, j) = plane_axes(axis);
        (v.basis[i], v.basis[j])
    };
    let r = v.len() * 0.85;
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32 * std::f32::consts::TAU;
            v.origin + (a * t.cos() + b * t.sin()) * r
        })
        .collect()
}

pub fn hit_test(mode: GizmoMode, v: &GView, mouse: Vec2) -> Option<Handle> {
    let l = v.len();
    let o = v.p(v.origin);
    match mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            if mode == GizmoMode::Scale && (mouse - o).length() < 9.0 {
                return Some(Handle::Uniform);
            }
            if mode == GizmoMode::Translate {
                for n in 0..3 {
                    let (i, j) = plane_axes(n);
                    let q = [0.3, 0.3, 0.55, 0.55];
                    let (u, w) = ([0.3, 0.55, 0.55, 0.3], q);
                    let quad = [
                        v.p(v.origin + (v.basis[i] * u[0] + v.basis[j] * w[0]) * l),
                        v.p(v.origin + (v.basis[i] * u[1] + v.basis[j] * w[0]) * l),
                        v.p(v.origin + (v.basis[i] * u[1] + v.basis[j] * w[2]) * l),
                        v.p(v.origin + (v.basis[i] * u[0] + v.basis[j] * w[2]) * l),
                    ];
                    if in_quad(mouse, quad) {
                        return Some(Handle::Plane(n));
                    }
                }
            }
            let mut best: Option<(Handle, f32)> = None;
            for i in 0..3 {
                let d = dist_seg(mouse, o, v.p(v.origin + v.basis[i] * l));
                if d < 9.0 && best.map(|b| d < b.1).unwrap_or(true) {
                    best = Some((Handle::Axis(i), d));
                }
            }
            best.map(|b| b.0)
        }
        GizmoMode::Rotate => {
            let mut best: Option<(Handle, f32)> = None;
            for a in 0..3 {
                let pts: Vec<Vec2> = ring_pts(v, a, 48).iter().map(|p| v.p(*p)).collect();
                for w in pts.windows(2) {
                    let d = dist_seg(mouse, w[0], w[1]);
                    if d < 8.0 && best.map(|b| d < b.1).unwrap_or(true) {
                        best = Some((Handle::Ring(a), d));
                    }
                }
            }
            best.map(|b| b.0)
        }
    }
}

fn line_param(p0: Vec3, dir: Vec3, o: Vec3, d: Vec3) -> f32 {
    let w = p0 - o;
    let (a, b, c, dd, e) = (dir.dot(dir), dir.dot(d), d.dot(d), dir.dot(w), d.dot(w));
    let den = a * c - b * b;
    if den.abs() < 1e-8 { 0.0 } else { (b * e - c * dd) / den }
}
fn ray_plane(o: Vec3, d: Vec3, p: Vec3, n: Vec3) -> Option<Vec3> {
    let den = d.dot(n);
    if den.abs() < 1e-7 {
        return None;
    }
    let t = (p - o).dot(n) / den;
    Some(o + d * t)
}

#[derive(Clone, Copy)]
pub struct Drag {
    pub handle: Handle,
    pub mode: GizmoMode,
    pub origin: Vec3,
    pub basis: [Vec3; 3],
    t0: f32,
    p0: Vec3,
    a0: f32,
    mouse0: Vec2,
}
fn ang(v: &Drag, p: Vec3, axis: usize) -> f32 {
    let (i, j) = plane_axes(axis);
    let r = p - v.origin;
    r.dot(v.basis[j]).atan2(r.dot(v.basis[i]))
}
pub fn begin(mode: GizmoMode, h: Handle, v: &GView, ray: (Vec3, Vec3), mouse: Vec2) -> Drag {
    let mut d = Drag { handle: h, mode, origin: v.origin, basis: v.basis, t0: 1.0, p0: v.origin, a0: 0.0, mouse0: mouse };
    match h {
        Handle::Axis(i) => d.t0 = line_param(v.origin, v.basis[i], ray.0, ray.1),
        Handle::Plane(n) => d.p0 = ray_plane(ray.0, ray.1, v.origin, v.basis[n]).unwrap_or(v.origin),
        Handle::Ring(a) => {
            let n = v.basis[a];
            if let Some(p) = ray_plane(ray.0, ray.1, v.origin, n) {
                d.a0 = ang(&d, p, a);
            }
        }
        Handle::Uniform => {}
    }
    d
}
pub fn update(d: &Drag, ray: (Vec3, Vec3), mouse: Vec2, snap: f32) -> Option<Delta> {
    match (d.mode, d.handle) {
        (GizmoMode::Translate, Handle::Axis(i)) => {
            let t = line_param(d.origin, d.basis[i], ray.0, ray.1) - d.t0;
            let t = if snap > 0.0 { (t / snap).round() * snap } else { t };
            Some(Delta::Translate(d.basis[i] * t))
        }
        (GizmoMode::Translate, Handle::Plane(n)) => {
            let p = ray_plane(ray.0, ray.1, d.origin, d.basis[n])?;
            let mut dl = p - d.p0;
            if snap > 0.0 {
                let (i, j) = plane_axes(n);
                let (a, b) = (dl.dot(d.basis[i]), dl.dot(d.basis[j]));
                dl = d.basis[i] * (a / snap).round() * snap + d.basis[j] * (b / snap).round() * snap;
            }
            Some(Delta::Translate(dl))
        }
        (GizmoMode::Rotate, Handle::Ring(a)) => {
            let p = ray_plane(ray.0, ray.1, d.origin, d.basis[a])?;
            let mut da = ang(d, p, a) - d.a0;
            while da > std::f32::consts::PI {
                da -= std::f32::consts::TAU;
            }
            while da < -std::f32::consts::PI {
                da += std::f32::consts::TAU;
            }
            if snap > 0.0 {
                let s = 15f32.to_radians();
                da = (da / s).round() * s;
            }
            Some(Delta::Rotate { axis: d.basis[a], angle: da })
        }
        (GizmoMode::Scale, Handle::Axis(i)) => {
            let t = line_param(d.origin, d.basis[i], ray.0, ray.1);
            let mut f = (t / d.t0.abs().max(1e-3) * d.t0.signum()).max(0.01);
            if !f.is_finite() {
                f = 1.0;
            }
            if snap > 0.0 {
                f = ((f / 0.25).round() * 0.25).max(0.25);
            }
            let mut s = Vec3::ONE;
            s[i] = f;
            Some(Delta::Scale(s))
        }
        (GizmoMode::Scale, Handle::Uniform) => {
            let mut f = ((d.mouse0.y - mouse.y) * 0.01).exp();
            if snap > 0.0 {
                f = ((f / 0.25).round() * 0.25).max(0.25);
            }
            Some(Delta::Scale(Vec3::splat(f)))
        }
        _ => None,
    }
}

pub fn draw(painter: &egui::Painter, rect: egui::Rect, mode: GizmoMode, v: &GView, hover: Option<Handle>, active: Option<Handle>) {
    let l = v.len();
    let tp = |w: Vec3| {
        let p = v.p(w);
        Pos2::new(rect.min.x + p.x, rect.min.y + p.y)
    };
    let o = tp(v.origin);
    let lit = |h: Handle| active == Some(h) || (active.is_none() && hover == Some(h));
    let yellow = crate::theme::WARNING;
    match mode {
        GizmoMode::Translate | GizmoMode::Scale => {
            if mode == GizmoMode::Translate {
                for n in 0..3 {
                    let (i, j) = plane_axes(n);
                    let h = Handle::Plane(n);
                    let u = [0.3, 0.55, 0.55, 0.3];
                    let w = [0.3, 0.3, 0.55, 0.55];
                    let pts: Vec<Pos2> = (0..4).map(|k| tp(v.origin + (v.basis[i] * u[k] + v.basis[j] * w[k]) * l)).collect();
                    let c = if lit(h) { yellow } else { axis_color(n) };
                    painter.add(egui::Shape::convex_polygon(
                        pts,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), if lit(h) { 150 } else { 70 }),
                        Stroke::new(1.0, c),
                    ));
                }
            }
            for i in 0..3 {
                let h = Handle::Axis(i);
                let c = if lit(h) { yellow } else { axis_color(i) };
                let tip = tp(v.origin + v.basis[i] * l);
                painter.line_segment([o, tip], Stroke::new(if lit(h) { 3.5 } else { 2.5 }, c));
                if mode == GizmoMode::Translate {
                    let dir = (tip - o).normalized();
                    let n = egui::vec2(-dir.y, dir.x);
                    painter.add(egui::Shape::convex_polygon(vec![tip + dir * 14.0, tip + n * 5.0, tip - n * 5.0], c, Stroke::NONE));
                } else {
                    painter.rect_filled(egui::Rect::from_center_size(tip, egui::vec2(10.0, 10.0)), 0.0, c);
                }
            }
            if mode == GizmoMode::Scale {
                let c = if lit(Handle::Uniform) { yellow } else { crate::theme::TEXT };
                painter.rect_filled(egui::Rect::from_center_size(o, egui::vec2(12.0, 12.0)), 1.0, c);
            }
        }
        GizmoMode::Rotate => {
            for a in 0..3 {
                let h = Handle::Ring(a);
                let c = if lit(h) { yellow } else { axis_color(a) };
                let pts: Vec<Pos2> = ring_pts(v, a, 64).iter().map(|p| tp(*p)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(if lit(h) { 3.5 } else { 2.0 }, c)));
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/gizmo/tests.rs"]
mod tests;
