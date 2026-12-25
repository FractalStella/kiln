use super::*;
use std::collections::BinaryHeap;

pub fn typed_value(text: &str) -> Option<f32> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    for end in (1..=chars.len()).rev() {
        let mut at = 0;
        if let Some(v) = sum(&chars[..end], &mut at, 0) {
            if at == end {
                return v.is_finite().then_some(v as f32);
            }
        }
    }
    None
}
fn sum(s: &[char], at: &mut usize, depth: u32) -> Option<f64> {
    let mut v = product(s, at, depth)?;
    while let Some(&op) = s.get(*at).filter(|c| matches!(c, '+' | '-')) {
        *at += 1;
        let next = product(s, at, depth)?;
        if op == '+' {
            v += next;
        } else {
            v -= next;
        }
    }
    Some(v)
}
fn product(s: &[char], at: &mut usize, depth: u32) -> Option<f64> {
    let mut v = factor(s, at, depth)?;
    while let Some(&op) = s.get(*at).filter(|c| matches!(c, '*' | '/')) {
        *at += 1;
        let next = factor(s, at, depth)?;
        if op == '*' {
            v *= next;
        } else {
            v /= next;
        }
    }
    Some(v)
}
fn factor(s: &[char], at: &mut usize, depth: u32) -> Option<f64> {
    if depth > 32 {
        return None;
    }
    match s.get(*at)? {
        '-' => {
            *at += 1;
            Some(-factor(s, at, depth + 1)?)
        }
        '+' => {
            *at += 1;
            factor(s, at, depth + 1)
        }
        '(' => {
            *at += 1;
            let v = sum(s, at, depth + 1)?;
            if s.get(*at) == Some(&')') {
                *at += 1;
            } else if *at != s.len() {
                return None;
            }
            Some(v)
        }
        _ => {
            let start = *at;
            while s.get(*at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                *at += 1;
            }
            s[start..*at].iter().collect::<String>().parse().ok()
        }
    }
}

pub fn push_operator(typed: &mut String, text: &str) {
    for c in text.chars() {
        let after_number = typed.chars().last().is_some_and(|l| l.is_ascii_digit() || l == '.' || l == ')');
        match c {
            '*' | '/' | '+' if after_number => typed.push(c),
            '(' if !after_number => typed.push(c),
            ')' if after_number && typed.matches('(').count() > typed.matches(')').count() => typed.push(c),
            _ => {}
        }
    }
}

fn push_dot(typed: &mut String) {
    if !typed.rsplit(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or("").contains('.') {
        typed.push('.');
    }
}

/// What a key does to a number typed while something moves. The other signs of a sum come as text (`push_operator`).
pub fn type_number(typed: &mut String, key: egui::Key) {
    match key {
        egui::Key::Period => push_dot(typed),
        egui::Key::Minus if typed.starts_with('-') => {
            typed.remove(0);
        }
        egui::Key::Minus => typed.insert(0, '-'),
        egui::Key::Backspace => {
            typed.pop();
        }
        _ => typed.extend(key.name().parse::<u8>().ok().filter(|n| *n < 10).map(|n| char::from(b'0' + n))),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PropShape {
    #[default]
    Smooth,
    Sphere,
    Root,
    InverseSquare,
    Sharp,
    Linear,
    Constant,
    Random,
}
impl PropShape {
    pub const ALL: [(PropShape, &'static str); 8] = [
        (PropShape::Smooth, "Smooth"),
        (PropShape::Sphere, "Sphere"),
        (PropShape::Root, "Root"),
        (PropShape::InverseSquare, "Inverse Square"),
        (PropShape::Sharp, "Sharp"),
        (PropShape::Linear, "Linear"),
        (PropShape::Constant, "Constant"),
        (PropShape::Random, "Random"),
    ];
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
    pub fn weight(self, distance: f32, radius: f32, index: u32) -> f32 {
        if distance >= radius {
            return 0.0;
        }
        let t = (1.0 - distance / radius.max(1e-6)).clamp(0.0, 1.0);
        match self {
            PropShape::Smooth => t * t * (3.0 - 2.0 * t),
            PropShape::Sphere => (t * (2.0 - t)).max(0.0).sqrt(),
            PropShape::Root => t.sqrt(),
            PropShape::InverseSquare => t * (2.0 - t),
            PropShape::Sharp => t * t,
            PropShape::Linear => t,
            PropShape::Constant => 1.0,
            PropShape::Random => meshplus::noise(7, index, 3) * t,
        }
    }
}

#[derive(PartialEq)]
struct Reach(f32, u32);
impl Eq for Reach {}
impl PartialOrd for Reach {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Reach {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then_with(|| other.1.cmp(&self.1))
    }
}

pub fn soft_distances(m: &emesh::EMesh, chosen: &HashSet<u32>, radius: f32, connected: bool) -> Vec<(u32, f32)> {
    if connected {
        let links = emesh::vert_links(m);
        let mut best = vec![f32::MAX; m.verts.len()];
        let mut queue = BinaryHeap::new();
        for &v in chosen {
            if (v as usize) < best.len() {
                best[v as usize] = 0.0;
                queue.push(Reach(0.0, v));
            }
        }
        while let Some(Reach(d, v)) = queue.pop() {
            if d > best[v as usize] {
                continue;
            }
            for &n in &links[v as usize] {
                let next = d + Vec3::from(m.verts[v as usize]).distance(Vec3::from(m.verts[n as usize]));
                if next < radius && next < best[n as usize] {
                    best[n as usize] = next;
                    queue.push(Reach(next, n));
                }
            }
        }
        return best
            .into_iter()
            .enumerate()
            .filter(|(i, d)| *d < radius && !chosen.contains(&(*i as u32)))
            .map(|(i, d)| (i as u32, d))
            .collect();
    }
    let from: Vec<Vec3> = chosen.iter().filter_map(|&i| m.verts.get(i as usize)).map(|p| Vec3::from(*p)).collect();
    m.verts
        .iter()
        .enumerate()
        .filter(|(i, _)| !chosen.contains(&(*i as u32)))
        .filter_map(|(i, p)| {
            let p = Vec3::from(*p);
            let d = from.iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            (d < radius).then_some((i as u32, d))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Orient {
    #[default]
    Global,
    Local,
    Normal,
    View,
    Cursor,
}
impl Orient {
    pub const ALL: [(Orient, &'static str); 5] = [
        (Orient::Global, "Global"),
        (Orient::Local, "Local"),
        (Orient::Normal, "Normal"),
        (Orient::View, "View"),
        (Orient::Cursor, "Cursor"),
    ];
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
}

pub fn basis_from_up(up: Vec3, hint: Vec3) -> [Vec3; 3] {
    let up = up.try_normalize().unwrap_or(Vec3::Y);
    let flat = hint - up * hint.dot(up);
    let side = flat.try_normalize().filter(|_| flat.length() > hint.length() * 1e-4).unwrap_or_else(|| {
        let other = if up.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
        (other - up * other.dot(up)).normalize()
    });
    [side, up, side.cross(up)]
}

impl BuildTab {
    pub(super) fn selection_normal(&self, scene: &BuildScene) -> Option<(Vec3, Vec3)> {
        let id = self.sel.active()?;
        let o = scene.obj(id)?;
        let w = scene.world_of(id);
        if self.sel.mode == Mode::Object {
            let q = w.to_scale_rotation_translation().1;
            return Some((q * Vec3::Y, q * Vec3::X));
        }
        let m = &o.mesh;
        let turn = w.inverse().transpose();
        let (normal, hint) = match self.sel.mode {
            Mode::Face => {
                let n: Vec3 = self.sel.faces.iter().filter_map(|&f| m.faces.get(f)).map(|f| emesh::newell_raw(&m.verts, f)).sum();
                let hint = self
                    .sel
                    .faces
                    .iter()
                    .next()
                    .and_then(|&f| m.faces.get(f))
                    .map(|f| Vec3::from(m.verts[f.v[1] as usize]) - Vec3::from(m.verts[f.v[0] as usize]));
                (n, hint)
            }
            _ => {
                let normals = meshplus::vertex_normals(m);
                let verts = self.sel.sel_verts(m);
                let n: Vec3 = verts.iter().map(|&v| normals[v as usize]).sum();
                let hint = self.sel.edges.iter().next().map(|e| Vec3::from(m.verts[e.1 as usize]) - Vec3::from(m.verts[e.0 as usize]));
                (n, hint)
            }
        };
        (normal.length_squared() > 1e-12).then(|| (turn.transform_vector3(normal), w.transform_vector3(hint.unwrap_or(Vec3::X))))
    }

    pub(super) fn orient_basis(&self, scene: &BuildScene, orient: Orient) -> [Vec3; 3] {
        let global = [Vec3::X, Vec3::Y, Vec3::Z];
        match orient {
            Orient::Global => global,
            Orient::Local => self.sel.active().filter(|i| scene.obj(*i).is_some()).map_or(global, |i| {
                let q = scene.world_of(i).to_scale_rotation_translation().1;
                [q * Vec3::X, q * Vec3::Y, q * Vec3::Z]
            }),
            Orient::Normal => self.selection_normal(scene).map_or(global, |(n, hint)| basis_from_up(n, hint)),
            Orient::View => {
                let forward = self.cam.forward();
                let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
                let up = right.cross(forward);
                [right, up, -forward]
            }
            Orient::Cursor => {
                let q = self.mk.cursor_turn;
                [q * Vec3::X, q * Vec3::Y, q * Vec3::Z]
            }
        }
    }

    pub(super) fn gizmo_basis(&self, scene: &BuildScene) -> [Vec3; 3] {
        if self.kind == Kind::Model {
            self.orient_basis(scene, self.mk.orient)
        } else {
            self.orient_basis(scene, if self.local_space { Orient::Local } else { Orient::Global })
        }
    }

    pub(super) fn resize_proportional(&mut self, scene: &mut BuildScene, steps: i32) {
        if steps == 0 {
            return;
        }
        self.soft_radius = (self.soft_radius * 1.15f32.powi(-steps)).clamp(0.01, 1000.0);
        let chosen_radius = self.soft_radius;
        let Some(g) = &mut self.gdrag else { return };
        if let DragKind::Verts { id, vs, soft, soft_part, .. } = &mut g.kind {
            let Some(start) = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(*id)) else { return };
            let w = scene.world_of(*id);
            let Some(o) = scene.obj_mut(*id) else { return };
            let mesh = o.mesh_mut();
            for (i, _, _) in soft.iter() {
                if let Some(p) = start.mesh.verts.get(*i as usize) {
                    mesh.verts[*i as usize] = *p;
                    if let Some(&j) = soft_part.get(i) {
                        if let Some(p) = start.mesh.verts.get(j as usize) {
                            mesh.verts[j as usize] = *p;
                        }
                    }
                }
            }
            let chosen: HashSet<u32> = vs.iter().copied().collect();
            *soft = soft_distances(&start.mesh, &chosen, chosen_radius, self.mk.prop_connected)
                .into_iter()
                .map(|(i, d)| {
                    (i, w.transform_point3(Vec3::from(start.mesh.verts[i as usize])), self.mk.prop_shape.weight(d, chosen_radius, i))
                })
                .collect();
            *soft_part = if start.sym_x && !soft.is_empty() {
                let ids: Vec<u32> = soft.iter().map(|x| x.0).collect();
                emesh::mirror_partners(&start.mesh, &ids, 0)
            } else {
                HashMap::new()
            };
            scene.touch_xf();
        }
    }

    pub(super) fn soft_objects(&self, scene: &BuildScene, moving: &HashSet<ObjId>) -> Vec<(ObjId, Mat4, Mat4, f32)> {
        if !self.soft_on || self.kind != Kind::Model {
            return vec![];
        }
        let from: Vec<Vec3> = moving.iter().filter(|i| scene.obj(**i).is_some()).map(|&i| scene.world_of(i).w_axis.truncate()).collect();
        let radius = self.soft_radius.max(0.001);
        let shown = self.in_view(scene);
        scene
            .objects
            .iter()
            .enumerate()
            .filter(|(i, o)| !moving.contains(&o.id) && shown[*i] && !o.locked && o.parent.is_none())
            .filter_map(|(i, o)| {
                let w = scene.world_of(o.id);
                let at = w.w_axis.truncate();
                let d = from.iter().map(|p| p.distance(at)).fold(f32::MAX, f32::min);
                let weight = self.mk.prop_shape.weight(d, radius, i as u32);
                (weight > 0.0).then_some((o.id, w, Mat4::IDENTITY, weight))
            })
            .collect()
    }
}

pub fn part_way(m: Mat4, amount: f32, about: Vec3, world: Mat4) -> Mat4 {
    let (scale, turn, shift) = m.to_scale_rotation_translation();
    let scale = Vec3::ONE.lerp(scale, amount);
    let turn = Quat::IDENTITY.slerp(turn, amount);
    let moved = m.transform_point3(about) - about;
    let around =
        Mat4::from_translation(about) * Mat4::from_scale_rotation_translation(scale, turn, Vec3::ZERO) * Mat4::from_translation(-about);
    let _ = shift;
    Mat4::from_translation(moved * amount) * around * world
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/xform/tests.rs"]
mod tests;
