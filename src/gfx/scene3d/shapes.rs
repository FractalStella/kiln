use super::*;
use emesh::{EMesh, Face};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeParams {
    pub kind: String,
    pub v: Vec<f32>,
    pub sig: u64,
}

pub const LIBRARY: &[(&str, &str)] = &[
    ("arch", "Arch"),
    ("cyl", "Column"),
    ("ramp", "Ramp"),
    ("stairs", "Stairs"),
    ("curved", "Curved stairs"),
    ("spiral", "Spiral stairs"),
    ("pipe", "Pipe"),
    ("frame", "Door frame"),
];
type P = (&'static str, f32, f32, f32, bool);
pub fn params(kind: &str) -> &'static [P] {
    match kind {
        "arch" => &[
            ("Width", 4.0, 0.5, 100.0, false),
            ("Height", 3.0, 0.5, 100.0, false),
            ("Thickness", 0.5, 0.05, 20.0, false),
            ("Depth", 1.0, 0.05, 50.0, false),
            ("Segments", 10.0, 2.0, 64.0, true),
        ],
        "cyl" => &[("Radius", 0.5, 0.05, 50.0, false), ("Height", 3.0, 0.05, 100.0, false), ("Sides", 12.0, 3.0, 64.0, true)],
        "ramp" => &[("Width", 2.0, 0.1, 100.0, false), ("Height", 1.0, 0.05, 50.0, false), ("Length", 3.0, 0.1, 100.0, false)],
        "stairs" => &[
            ("Width", 2.0, 0.2, 50.0, false),
            ("Height", 2.0, 0.1, 50.0, false),
            ("Length", 3.0, 0.2, 50.0, false),
            ("Steps", 10.0, 1.0, 128.0, true),
        ],
        "curved" => &[
            ("Inner radius", 1.0, 0.0, 50.0, false),
            ("Width", 1.5, 0.2, 20.0, false),
            ("Height", 2.5, 0.1, 50.0, false),
            ("Turn (deg)", 90.0, 10.0, 360.0, false),
            ("Steps", 12.0, 2.0, 128.0, true),
        ],
        "spiral" => &[
            ("Radius", 1.6, 0.4, 20.0, false),
            ("Column radius", 0.2, 0.0, 10.0, false),
            ("Height", 3.0, 0.2, 50.0, false),
            ("Turns", 1.0, 0.25, 10.0, false),
            ("Steps per turn", 16.0, 4.0, 64.0, true),
            ("Step thickness", 0.1, 0.02, 1.0, false),
        ],
        "pipe" => &[
            ("Radius", 0.5, 0.05, 50.0, false),
            ("Wall", 0.1, 0.01, 10.0, false),
            ("Length", 4.0, 0.1, 200.0, false),
            ("Sides", 12.0, 3.0, 64.0, true),
        ],
        "frame" => &[
            ("Width", 1.0, 0.2, 20.0, false),
            ("Height", 2.2, 0.2, 20.0, false),
            ("Frame", 0.12, 0.02, 2.0, false),
            ("Depth", 0.3, 0.02, 5.0, false),
        ],
        _ => &[],
    }
}
fn hexa(m: &mut EMesh, c: [Vec3; 8]) {
    let b = m.verts.len() as u32;
    for p in c {
        m.verts.push(p.to_array());
    }
    let mid = c.iter().copied().sum::<Vec3>() / 8.0;
    for q in [[0u32, 1, 2, 3], [7, 6, 5, 4], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]] {
        let p: Vec<Vec3> = q.iter().map(|&i| c[i as usize]).collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]) + (p[2] - p[0]).cross(p[3] - p[0]);
        let fc = p.iter().copied().sum::<Vec3>() / 4.0;
        let mut v: Vec<u32> = q.iter().map(|&i| b + i).collect();
        if n.dot(fc - mid) < 0.0 {
            v.reverse();
        }
        if n.length_squared() > 1e-12 {
            m.faces.push(Face::new(v, None));
        }
    }
}
fn cube(m: &mut EMesh, mn: Vec3, mx: Vec3) {
    hexa(
        m,
        [
            Vec3::new(mn.x, mn.y, mn.z),
            Vec3::new(mx.x, mn.y, mn.z),
            Vec3::new(mx.x, mn.y, mx.z),
            Vec3::new(mn.x, mn.y, mx.z),
            Vec3::new(mn.x, mx.y, mn.z),
            Vec3::new(mx.x, mx.y, mn.z),
            Vec3::new(mx.x, mx.y, mx.z),
            Vec3::new(mn.x, mx.y, mx.z),
        ],
    );
}
pub fn build(kind: &str, v: &[f32]) -> Option<EMesh> {
    let g = |i: usize| v.get(i).copied().unwrap_or_else(|| params(kind).get(i).map(|p| p.1).unwrap_or(1.0));
    let mut m = EMesh::default();
    match kind {
        "arch" => {
            let (w, h, t, d, seg) = (g(0), g(1), g(2), g(3), g(4).max(2.0) as usize);
            let ro = w * 0.5;
            let ri = (ro - t).max(0.01);
            let rise = (h - ro).max(0.0);
            if rise > 0.0 {
                cube(&mut m, Vec3::new(-ro, 0.0, -d * 0.5), Vec3::new(-ri, rise, d * 0.5));
                cube(&mut m, Vec3::new(ri, 0.0, -d * 0.5), Vec3::new(ro, rise, d * 0.5));
            }
            for k in 0..seg {
                let (a0, a1) = (std::f32::consts::PI * k as f32 / seg as f32, std::f32::consts::PI * (k + 1) as f32 / seg as f32);
                let p = |r: f32, a: f32, z: f32| Vec3::new(-r * a.cos(), rise + r * a.sin(), z);
                hexa(
                    &mut m,
                    [
                        p(ri, a0, -d * 0.5),
                        p(ro, a0, -d * 0.5),
                        p(ro, a1, -d * 0.5),
                        p(ri, a1, -d * 0.5),
                        p(ri, a0, d * 0.5),
                        p(ro, a0, d * 0.5),
                        p(ro, a1, d * 0.5),
                        p(ri, a1, d * 0.5),
                    ],
                );
            }
        }
        "cyl" => {
            let mut c = emesh::make_cylinder(g(0), g(1), g(2).max(3.0) as u32, true, true, None);
            let b = c.bounds();
            for p in c.verts.iter_mut() {
                p[1] -= b.min.y;
            }
            m = c;
        }
        "ramp" => {
            let (w, h, l) = (g(0), g(1), g(2));
            let (x, z) = (w * 0.5, l * 0.5);
            let vs = vec![[-x, 0.0, z], [x, 0.0, z], [x, 0.0, -z], [-x, 0.0, -z], [-x, h, -z], [x, h, -z]];
            m.verts = vs;
            for f in [vec![0u32, 3, 2, 1], vec![3, 4, 5, 2], vec![0, 1, 5, 4], vec![0, 4, 3], vec![1, 2, 5]] {
                m.faces.push(Face::new(f, None));
            }
            let mid = Vec3::new(0.0, h / 3.0, -z / 3.0);
            for f in m.faces.iter_mut() {
                let p: Vec<Vec3> = f.v.iter().map(|&i| Vec3::from(m.verts[i as usize])).collect();
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                let fc = p.iter().copied().sum::<Vec3>() / p.len() as f32;
                if n.dot(fc - mid) < 0.0 {
                    f.v.reverse();
                }
            }
        }
        "stairs" => {
            let (w, h, l, n) = (g(0), g(1), g(2), g(3).max(1.0) as usize);
            let (rise, run) = (h / n as f32, l / n as f32);
            for k in 0..n {
                let z0 = l * 0.5 - run * (k + 1) as f32;
                cube(&mut m, Vec3::new(-w * 0.5, 0.0, z0), Vec3::new(w * 0.5, rise * (k + 1) as f32, z0 + run));
            }
        }
        "curved" => {
            let (ri, w, h, turn, n) = (g(0), g(1), g(2), g(3).to_radians(), g(4).max(2.0) as usize);
            let ro = ri + w;
            let rise = h / n as f32;
            for k in 0..n {
                let (a0, a1) = (turn * k as f32 / n as f32, turn * (k + 1) as f32 / n as f32);
                let top = rise * (k + 1) as f32;
                let p = |r: f32, a: f32, y: f32| Vec3::new(r * a.cos() - (ri + w * 0.5), y, -r * a.sin());
                hexa(
                    &mut m,
                    [
                        p(ri, a0, 0.0),
                        p(ro, a0, 0.0),
                        p(ro, a1, 0.0),
                        p(ri, a1, 0.0),
                        p(ri, a0, top),
                        p(ro, a0, top),
                        p(ro, a1, top),
                        p(ri, a1, top),
                    ],
                );
            }
        }
        "spiral" => {
            let (ro, rc, h, turns, per, t) = (g(0), g(1), g(2), g(3), g(4).max(4.0), g(5));
            let n = (turns * per).round().max(2.0) as usize;
            let rise = h / n as f32;
            let da = std::f32::consts::TAU / per;
            for k in 0..n {
                let (a0, a1) = (da * k as f32, da * (k as f32 + 1.0));
                let y1 = rise * (k + 1) as f32;
                let y0 = (y1 - t).max(0.0);
                let p = |r: f32, a: f32, y: f32| Vec3::new(r * a.cos(), y, -r * a.sin());
                let r0 = rc.max(0.01);
                hexa(
                    &mut m,
                    [
                        p(r0, a0, y0),
                        p(ro, a0, y0),
                        p(ro, a1, y0),
                        p(r0, a1, y0),
                        p(r0, a0, y1),
                        p(ro, a0, y1),
                        p(ro, a1, y1),
                        p(r0, a1, y1),
                    ],
                );
            }
            if rc > 0.0 {
                let c = emesh::make_cylinder(rc, h, 12, true, true, None);
                let b = c.bounds();
                let base = m.verts.len() as u32;
                for p in &c.verts {
                    m.verts.push([p[0], p[1] - b.min.y, p[2]]);
                }
                for f in &c.faces {
                    m.faces.push(Face::new(f.v.iter().map(|i| i + base).collect(), None));
                }
            }
        }
        "pipe" => {
            let (r, wall, l, s) = (g(0), g(1), g(2), g(3).max(3.0) as u32);
            let mut c = emesh::make_tube(r, (r - wall).max(0.01), l, s);
            for p in c.verts.iter_mut() {
                let (y, z) = (p[1], p[2]);
                p[1] = -z;
                p[2] = y;
            }
            let b = c.bounds();
            for p in c.verts.iter_mut() {
                p[1] -= b.min.y;
            }
            m = c;
        }
        "frame" => {
            let (w, h, f, d) = (g(0), g(1), g(2), g(3));
            let x = w * 0.5;
            cube(&mut m, Vec3::new(-x - f, 0.0, -d * 0.5), Vec3::new(-x, h, d * 0.5));
            cube(&mut m, Vec3::new(x, 0.0, -d * 0.5), Vec3::new(x + f, h, d * 0.5));
            cube(&mut m, Vec3::new(-x - f, h, -d * 0.5), Vec3::new(x + f, h + f, d * 0.5));
        }
        _ => return None,
    }
    Some(m)
}
pub fn sig(m: &EMesh) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ (m.verts.len() as u64) << 20 ^ m.faces.len() as u64;
    for p in m.verts.iter().step_by((m.verts.len() / 64).max(1)) {
        for c in p {
            h = (h ^ c.to_bits() as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}
pub fn add_shape(scene: &mut BuildScene, sel: &mut Sel, kind: &str, pl: &ops::Place, mat: Option<MatId>) -> Option<ObjId> {
    let v: Vec<f32> = params(kind).iter().map(|p| p.1).collect();
    let mut m = build(kind, &v)?;
    for f in m.faces.iter_mut() {
        f.m = mat;
    }
    let label = LIBRARY.iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or("Shape");
    let s = sig(&m);
    let id = scene.add_mesh_object(label, m);
    let g = scene.grid;
    let o = scene.obj_mut(id)?;
    o.pos = [ops::snap(pl.x, g, pl.snap), pl.y, ops::snap(pl.z, g, pl.snap)];
    o.rot = [0.0, pl.rot_y, 0.0];
    o.collision = Collision::Trimesh;
    o.shape = Some(ShapeParams { kind: kind.into(), v, sig: s });
    sel.mode = Mode::Object;
    sel.set_objs(vec![id], scene);
    Some(id)
}

impl BuildTab {
    pub(super) fn shape_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active() else { return };
        let Some(sp) = scene.obj(id).and_then(|o| o.shape.clone()) else { return };
        let edited = scene.obj(id).is_some_and(|o| sig(&o.mesh) != sp.sig);
        crate::theme::section(ui, &format!("{} settings", LIBRARY.iter().find(|x| x.0 == sp.kind).map(|x| x.1).unwrap_or("Shape")));
        if edited {
            ui.label(
                egui::RichText::new("Edited by hand: changing a setting rebuilds it and loses those edits")
                    .small()
                    .color(crate::theme::WARNING),
            );
        }
        let mut v = sp.v.clone();
        v.resize(params(&sp.kind).len(), 0.0);
        let (mut ch, mut done) = (false, false);
        egui::Grid::new(("shape_p", id)).num_columns(2).show(ui, |ui| {
            for (i, p) in params(&sp.kind).iter().enumerate() {
                ui.label(p.0);
                let r = if p.4 {
                    let mut n = v[i].round() as i32;
                    let r = ui.add(crate::theme::drag_value(&mut n).range(p.2 as i32..=p.3 as i32));
                    v[i] = n as f32;
                    r
                } else {
                    ui.add(crate::theme::drag_value(&mut v[i]).speed(0.02).range(p.2..=p.3))
                };
                ch |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
                ui.end_row();
            }
        });
        if ch {
            if let Some(mut m) = build(&sp.kind, &v) {
                let o = scene.obj_mut(id).unwrap();
                let mat = o.mesh.faces.first().and_then(|f| f.m);
                for f in m.faces.iter_mut() {
                    f.m = mat;
                }
                let s = sig(&m);
                *o.mesh_mut() = m;
                o.morphs.clear();
                o.shape = Some(ShapeParams { kind: sp.kind.clone(), v, sig: s });
                scene.touch();
            }
        }
        if done && ch {
            self.commit(scene, "shape settings");
        }
        if crate::theme::btn(ui, "Finish (plain brush)")
            .on_hover_text("Forget the settings: it becomes an ordinary brush you edit by hand")
            .clicked()
        {
            if let Some(o) = scene.obj_mut(id) {
                o.shape = None;
            }
            self.commit(scene, "finish shape");
        }
    }
}

pub fn triangulate(p: &[Vec2]) -> Vec<[usize; 3]> {
    let n = p.len();
    if n < 3 {
        return vec![];
    }
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        * 0.5;
    let mut idx: Vec<usize> = (0..n).collect();
    if area < 0.0 {
        idx.reverse();
    }
    let mut out = vec![];
    let mut guard = 0;
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (p[ia], p[ib], p[ic]);
            if cross(a, b, c) <= 1e-9 {
                continue;
            }
            if idx.iter().any(|&k| {
                k != ia && k != ib && k != ic && {
                    let q = p[k];
                    cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0
                }
            }) {
                continue;
            }
            cut = Some(i);
            out.push([ia, ib, ic]);
            break;
        }
        match cut {
            Some(i) => {
                idx.remove(i);
            }
            None => {
                let (a, b, c) = (idx[0], idx[1], idx[2]);
                out.push([a, b, c]);
                idx.remove(1);
            }
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}
pub fn inset_outline(p: &[Vec2], t: f32) -> Vec<Vec2> {
    let n = p.len();
    let area: f32 = (0..n).map(|i| p[i].x * p[(i + 1) % n].y - p[(i + 1) % n].x * p[i].y).sum::<f32>() * 0.5;
    let inward = |a: Vec2, b: Vec2| {
        let e = (b - a).normalize_or_zero();
        let left = Vec2::new(-e.y, e.x);
        if area > 0.0 { left } else { -left }
    };
    (0..n)
        .map(|i| {
            let (before, here, after) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let (a, b) = (inward(before, here), inward(here, after));
            let middle = (a + b).normalize_or_zero();
            let reach = t / middle.dot(a).max(0.25);
            here + if middle == Vec2::ZERO { a * t } else { middle * reach }
        })
        .collect()
}

pub fn poly_room(pts: &[Vec3], h: f32, top: bool, wall: f32) -> Option<(EMesh, Vec3)> {
    let (outer, base) = poly_mesh(pts, h, false, true)?;
    let n = outer.verts.len() / 2;
    let p2: Vec<Vec2> = outer.verts[..n].iter().map(|v| Vec2::new(v[0], v[2])).collect();
    let shortest = (0..n).map(|i| p2[i].distance(p2[(i + 1) % n])).fold(f32::MAX, f32::min);
    let t = wall.min(shortest * 0.3).min(h * 0.3).max(0.01);
    let inner = inset_outline(&p2, t);
    let ceiling = if top { h - t } else { h };
    let mut m = EMesh::default();
    for p in &p2 {
        m.verts.push([p.x, 0.0, p.y]);
    }
    for p in &p2 {
        m.verts.push([p.x, h, p.y]);
    }
    for p in &inner {
        m.verts.push([p.x, t, p.y]);
    }
    for p in &inner {
        m.verts.push([p.x, ceiling, p.y]);
    }
    let push = |m: &mut EMesh, mut v: Vec<u32>, want: Vec3| {
        let q: Vec<Vec3> = v.iter().map(|&i| Vec3::from(m.verts[i as usize])).collect();
        let mut nn = Vec3::ZERO;
        for k in 0..q.len() {
            nn += q[k].cross(q[(k + 1) % q.len()]);
        }
        if nn.dot(want) < 0.0 {
            v.reverse();
        }
        m.faces.push(Face::new(v, None));
    };
    let area: f32 = (0..n).map(|i| p2[i].x * p2[(i + 1) % n].y - p2[(i + 1) % n].x * p2[i].y).sum::<f32>() * 0.5;
    let n32 = n as u32;
    for i in 0..n32 {
        let j = (i + 1) % n32;
        let e = p2[j as usize] - p2[i as usize];
        let out = if area > 0.0 { Vec3::new(e.y, 0.0, -e.x) } else { Vec3::new(-e.y, 0.0, e.x) };
        push(&mut m, vec![i, j, j + n32, i + n32], out);
        push(&mut m, vec![i + 2 * n32, j + 2 * n32, j + 3 * n32, i + 3 * n32], -out);
        if !top {
            push(&mut m, vec![i + n32, j + n32, j + 3 * n32, i + 3 * n32], Vec3::Y);
        }
    }
    for tri in triangulate(&p2) {
        let t3 = tri.map(|k| k as u32);
        push(&mut m, t3.to_vec(), Vec3::NEG_Y);
        push(&mut m, t3.iter().map(|k| k + 2 * n32).collect(), Vec3::Y);
        if top {
            push(&mut m, t3.iter().map(|k| k + n32).collect(), Vec3::Y);
            push(&mut m, t3.iter().map(|k| k + 3 * n32).collect(), Vec3::NEG_Y);
        }
    }
    Some((m, base))
}

pub fn poly_mesh(pts: &[Vec3], h: f32, room: bool, top: bool) -> Option<(EMesh, Vec3)> {
    if pts.len() < 3 {
        return None;
    }
    let y0 = pts[0].y;
    let c = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    let base = Vec3::new(c.x, y0, c.z);
    let p2: Vec<Vec2> = pts.iter().map(|p| Vec2::new(p.x - base.x, p.z - base.z)).collect();
    let n = p2.len();
    let area: f32 = (0..n).map(|i| p2[i].x * p2[(i + 1) % n].y - p2[(i + 1) % n].x * p2[i].y).sum::<f32>() * 0.5;
    if area.abs() < 1e-4 {
        return None;
    }
    let mut m = EMesh::default();
    for p in &p2 {
        m.verts.push([p.x, 0.0, p.y]);
    }
    for p in &p2 {
        m.verts.push([p.x, h, p.y]);
    }
    let push = |m: &mut EMesh, mut v: Vec<u32>, want: Vec3| {
        let q: Vec<Vec3> = v.iter().map(|&i| Vec3::from(m.verts[i as usize])).collect();
        let nn = (q[1] - q[0]).cross(q[2] - q[0]);
        if nn.dot(want) < 0.0 {
            v.reverse();
        }
        m.faces.push(Face::new(v, None));
    };
    let flip = if room { -1.0 } else { 1.0 };
    for i in 0..n {
        let j = (i + 1) % n;
        let e = p2[j] - p2[i];
        let out = if area > 0.0 { Vec3::new(e.y, 0.0, -e.x) } else { Vec3::new(-e.y, 0.0, e.x) };
        push(&mut m, vec![i as u32, j as u32, (j + n) as u32, (i + n) as u32], out * flip);
    }
    for t in triangulate(&p2) {
        push(&mut m, vec![t[0] as u32, t[1] as u32, t[2] as u32], Vec3::NEG_Y * flip);
        if top || !room {
            push(&mut m, vec![(t[0] + n) as u32, (t[1] + n) as u32, (t[2] + n) as u32], Vec3::Y * flip);
        }
    }
    Some((m, base))
}
impl BuildTab {
    pub(super) fn poly_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        k: (bool, bool),
    ) {
        let (enter, back) = k;
        if back {
            self.lv.poly.pts.pop();
        }
        let g = self.gsnap(scene);
        let y0 = self.lv.poly.pts.first().map(|p| p.y);
        let hp = ptr.and_then(|p| {
            let ray = self.ray(rect, p);
            let hit = match y0 {
                Some(y) => {
                    if ray.1.y.abs() < 1e-6 {
                        None
                    } else {
                        let t = (y - ray.0.y) / ray.1.y;
                        (t > 0.0).then(|| ray.0 + ray.1 * t)
                    }
                }
                None => self.point_under(scene, ray),
            }?;
            Some(if g > 0.0 { Vec3::new((hit.x / g).round() * g, hit.y, (hit.z / g).round() * g) } else { hit })
        });
        let size = Vec2::new(rect.width(), rect.height());
        let near_first = |s: &Self, q: Vec3| {
            s.lv.poly.pts.len() >= 3 && {
                let (a, _, _) = s.cam.project(s.lv.poly.pts[0], size);
                let (b, _, _) = s.cam.project(q, size);
                a.distance(b) < 10.0
            }
        };
        let mut close = enter && self.lv.poly.pts.len() >= 3;
        if pressed && hovered {
            if let Some(p) = hp {
                if near_first(self, p) {
                    close = true;
                } else {
                    self.lv.poly.pts.push(p);
                }
            }
        }
        if close {
            let pts = std::mem::take(&mut self.lv.poly.pts);
            let (h, room, top) = (self.lv.poly.h, self.lv.poly.room, self.lv.poly.top);
            let mat = self.active_mat;
            let wall = self.lv.clip.wall;
            if let Some((mut m, base)) = if room { poly_room(&pts, h, top, wall) } else { poly_mesh(&pts, h, false, top) } {
                for f in m.faces.iter_mut() {
                    f.m = mat;
                }
                let id = scene.add_mesh_object(if room { "Room" } else { "Poly" }, m);
                if let Some(o) = scene.obj_mut(id) {
                    o.pos = base.to_array();
                    o.collision = Collision::Trimesh;
                }
                self.sel.mode = Mode::Object;
                self.sel.set_objs(vec![id], scene);
                self.commit(scene, "poly shape");
            } else {
                crate::modules::notify_brief("That outline has no area");
            }
            return;
        }
        let col = [1.0, 0.75, 0.3, 1.0];
        let mut pts = self.lv.poly.pts.clone();
        if let Some(h) = hp {
            pts.push(h);
        }
        for w in pts.windows(2) {
            helpers::line(&mut self.transient.lines_top, w[0], w[1], col);
            helpers::line(
                &mut self.transient.lines_top,
                w[0] + Vec3::Y * self.lv.poly.h,
                w[1] + Vec3::Y * self.lv.poly.h,
                [1.0, 0.75, 0.3, 0.35],
            );
        }
        if pts.len() >= 3 {
            helpers::line(&mut self.transient.lines_top, *pts.last().unwrap(), pts[0], [1.0, 0.75, 0.3, 0.45]);
        }
        for p in &self.lv.poly.pts {
            helpers::line(&mut self.transient.lines_top, *p, *p + Vec3::Y * self.lv.poly.h, [1.0, 0.75, 0.3, 0.35]);
        }
        self.hud = format!(
            "Poly shape: {} point(s). Click the first point or press Enter to raise it, Backspace removes a point",
            self.lv.poly.pts.len()
        );
    }
    pub(super) fn poly_options(&mut self, ui: &mut egui::Ui, _scene: &mut BuildScene) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Poly shape").strong());
            ui.label("Height");
            ui.add(crate::theme::drag_value(&mut self.lv.poly.h).speed(0.05).range(0.01..=200.0).suffix(" m"));
            for (r, l, t) in [
                (false, "Solid", "A block of that outline: platforms, pillars, walls"),
                (true, "Room", "An odd-shaped room with solid walls, floor and optional ceiling"),
            ] {
                if crate::theme::kit::selectable_label(ui, self.lv.poly.room == r, l).on_hover_text(t).clicked() {
                    self.lv.poly.room = r;
                }
            }
            if self.lv.poly.room {
                ui.label("Wall");
                ui.add(crate::theme::drag_value(&mut self.lv.clip.wall).speed(0.01).range(0.02..=4.0).suffix(" m"));
                crate::forge_ui::toggle(ui, &mut self.lv.poly.top, "Ceiling", "");
            }
        });
    }
}
#[derive(Clone)]
pub struct PolyTool {
    pub pts: Vec<Vec3>,
    pub h: f32,
    pub room: bool,
    pub top: bool,
}
impl Default for PolyTool {
    fn default() -> Self {
        PolyTool { pts: vec![], h: 3.0, room: false, top: false }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/shapes/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/shapes/winding_tests.rs"]
mod winding_tests;
