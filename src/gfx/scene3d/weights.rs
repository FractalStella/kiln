use super::*;
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WeightBrush {
    #[default]
    Draw,
    Add,
    Subtract,
    Blur,
    Gradient,
}

pub struct WeightState {
    pub bone: Option<ObjId>,
    pub brush: WeightBrush,
    pub value: f32,
    pub strength: f32,
    pub radius: f32,
    pub groups: bool,
    pub locked: HashSet<ObjId>,
    pub locked_groups: HashSet<String>,
    pub from: Option<egui::Pos2>,
}
impl Default for WeightState {
    fn default() -> Self {
        WeightState {
            bone: None,
            brush: WeightBrush::Draw,
            value: 1.0,
            strength: 0.5,
            radius: 0.35,
            groups: false,
            locked: HashSet::new(),
            locked_groups: HashSet::new(),
            from: None,
        }
    }
}

pub fn weight_of(j: &[u16; 4], w: &[f32; 4], joint: u16) -> f32 {
    (0..4).filter(|&k| j[k] == joint).map(|k| w[k]).sum()
}

pub fn set_weight(j: &mut [u16; 4], w: &mut [f32; 4], joint: u16, target: f32, spare: Option<u16>) {
    let mut target = target.clamp(0.0, 1.0);
    let mut others: Vec<(u16, f32)> = vec![];
    for k in 0..4 {
        if j[k] != joint && w[k] > 1e-6 {
            match others.iter_mut().find(|o| o.0 == j[k]) {
                Some(o) => o.1 += w[k],
                None => others.push((j[k], w[k])),
            }
        }
    }
    let rest: f32 = others.iter().map(|o| o.1).sum();
    if rest < 1e-6 {
        others.clear();
        match spare.filter(|s| *s != joint) {
            Some(s) if target < 1.0 - 1e-6 => others.push((s, 1.0 - target)),
            _ => target = 1.0,
        }
    } else {
        for o in others.iter_mut() {
            o.1 *= (1.0 - target) / rest;
        }
    }
    others.retain(|o| o.1 > 1e-6);
    others.sort_by(|a, b| b.1.total_cmp(&a.1));
    others.truncate(if target > 1e-6 { 3 } else { 4 });
    let held: f32 = others.iter().map(|o| o.1).sum();
    if held > 1e-6 {
        for o in others.iter_mut() {
            o.1 *= (1.0 - target) / held;
        }
    }
    if target > 1e-6 {
        others.insert(0, (joint, target));
    }
    let total: f32 = others.iter().map(|o| o.1).sum();
    *j = [0; 4];
    *w = [0.0; 4];
    if total < 1e-6 {
        j[0] = joint;
        w[0] = 1.0;
        return;
    }
    for (k, (joint, weight)) in others.into_iter().enumerate() {
        j[k] = joint;
        w[k] = weight / total;
    }
}

fn neighbours(m: &emesh::EMesh) -> Vec<Vec<u32>> {
    let mut out = vec![vec![]; m.verts.len()];
    for f in &m.faces {
        for k in 0..f.v.len() {
            let (a, b) = (f.v[k], f.v[(k + 1) % f.v.len()]);
            if !out[a as usize].contains(&b) {
                out[a as usize].push(b);
            }
            if !out[b as usize].contains(&a) {
                out[b as usize].push(a);
            }
        }
    }
    out
}

pub fn joint_ends(scene: &BuildScene, mesh: ObjId, joint: ObjId) -> Option<(Vec3, Vec3)> {
    let into = scene.world_of(mesh).inverse() * scene.world_of(joint);
    let o = scene.obj(joint)?;
    Some((into.transform_point3(Vec3::ZERO), into.transform_point3(Vec3::Y * o.length.max(0.01))))
}

pub fn mirror_joint(scene: &BuildScene, mesh: ObjId, joints: &[ObjId], k: usize) -> usize {
    let Some((head, tail)) = joints.get(k).and_then(|j| joint_ends(scene, mesh, *j)) else { return k };
    let flip = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    let want = (flip(head), flip(tail));
    let off = |i: usize| joint_ends(scene, mesh, joints[i]).map_or(f32::MAX, |(h, t)| h.distance(want.0) + t.distance(want.1));
    (0..joints.len()).min_by(|a, b| off(*a).total_cmp(&off(*b))).filter(|i| off(*i) < 0.05 + want.0.distance(want.1) * 0.25).unwrap_or(k)
}

fn spare_for(scene: &BuildScene, joints: &[ObjId], k: usize) -> Option<u16> {
    let parent = scene.obj(*joints.get(k)?)?.parent?;
    joints.iter().position(|j| *j == parent).map(|p| p as u16)
}

pub struct Stroke {
    pub at: Vec3,
    pub radius: f32,
    pub joint: usize,
    pub brush: WeightBrush,
    pub value: f32,
    pub strength: f32,
}

pub fn hold(j: &mut [u16; 4], w: &mut [f32; 4], before: (&[u16; 4], &[f32; 4]), locked: &[u16], painted: u16) {
    if locked.is_empty() {
        return;
    }
    let kept: Vec<(u16, f32)> =
        (0..4).filter(|&k| before.1[k] > 0.0 && locked.contains(&before.0[k])).map(|k| (before.0[k], before.1[k])).collect();
    let held: f32 = kept.iter().map(|x| x.1).sum();
    let room = (1.0 - held).max(0.0);
    let own = weight_of(j, w, painted).min(room);
    let mut free: Vec<(u16, f32)> =
        (0..4).filter(|&k| w[k] > 0.0 && j[k] != painted && !locked.contains(&j[k])).map(|k| (j[k], w[k])).collect();
    free.sort_by(|a, b| b.1.total_cmp(&a.1));
    free.truncate(4usize.saturating_sub(kept.len() + 1));
    let spare: f32 = free.iter().map(|x| x.1).sum();
    if spare > 1e-6 {
        for x in &mut free {
            x.1 *= (room - own) / spare;
        }
    }
    let own = if spare > 1e-6 { own } else { room };
    let mut all = kept;
    if own > 1e-6 {
        all.push((painted, own));
    }
    all.extend(free.into_iter().filter(|x| x.1 > 1e-6));
    all.truncate(4);
    *j = [0; 4];
    *w = [0.0; 4];
    for (k, (joint, weight)) in all.into_iter().enumerate() {
        j[k] = joint;
        w[k] = weight;
    }
}

fn goal_for(brush: WeightBrush, old: f32, value: f32, amount: f32, around: impl FnOnce() -> Option<f32>) -> f32 {
    match brush {
        WeightBrush::Draw | WeightBrush::Gradient => old + (value - old) * amount,
        WeightBrush::Add => old + value * amount,
        WeightBrush::Subtract => old - value * amount,
        WeightBrush::Blur => around().map_or(old, |mean| old + (mean - old) * amount),
    }
    .clamp(0.0, 1.0)
}

pub fn paint_group(m: &mut emesh::EMesh, group: usize, stroke: &Stroke, radius: f32, mirror: bool) -> usize {
    let Some(old) = m.groups.get(group).cloned() else { return 0 };
    let around = if stroke.brush == WeightBrush::Blur { neighbours(m) } else { vec![] };
    let mut centres = vec![stroke.at];
    if mirror && stroke.at.x.abs() > 1e-4 {
        centres.push(Vec3::new(-stroke.at.x, stroke.at.y, stroke.at.z));
    }
    let mut changes = vec![];
    for centre in centres {
        for (i, p) in m.verts.iter().enumerate() {
            let far = Vec3::from(*p).distance(centre);
            if far > radius {
                continue;
            }
            let t = 1.0 - far / radius;
            let amount = t * t * (3.0 - 2.0 * t) * stroke.strength.clamp(0.0, 1.0);
            if amount <= 1e-5 {
                continue;
            }
            let was = old.weight(i as u32);
            let goal = goal_for(stroke.brush, was, stroke.value, amount, || {
                let near = &around[i];
                (!near.is_empty()).then(|| near.iter().map(|&v| old.weight(v)).sum::<f32>() / near.len() as f32)
            });
            if (goal - was).abs() > 1e-5 {
                changes.push((i as u32, goal));
            }
        }
    }
    let n = changes.len();
    for (v, w) in changes {
        m.groups[group].set(v, w);
    }
    n
}

pub fn normalise_groups(m: &mut emesh::EMesh, locked: &HashSet<String>) -> usize {
    let n = m.verts.len();
    let dense: Vec<Vec<f32>> = m.groups.iter().map(|g| g.dense(n)).collect();
    let counted: Vec<usize> = (0..m.groups.len()).filter(|&i| !m.groups[i].name.starts_with('.')).collect();
    let mut changed = 0;
    for v in 0..n {
        let held: f32 = counted.iter().filter(|&&i| locked.contains(&m.groups[i].name)).map(|&i| dense[i][v]).sum();
        let free: f32 = counted.iter().filter(|&&i| !locked.contains(&m.groups[i].name)).map(|&i| dense[i][v]).sum();
        if free <= 1e-6 {
            continue;
        }
        let scale = (1.0 - held).max(0.0) / free;
        if (scale - 1.0).abs() < 1e-5 {
            continue;
        }
        changed += 1;
        for &i in &counted {
            if !locked.contains(&m.groups[i].name) && dense[i][v] > 0.0 {
                m.groups[i].set(v as u32, dense[i][v] * scale);
            }
        }
    }
    changed
}

pub fn gradient_weights(scene: &mut BuildScene, mesh: ObjId, joint: usize, goals: &[f32], locked: &[u16]) -> usize {
    let Some(o) = scene.obj(mesh) else { return 0 };
    let Some(mut skin) = o.skin.clone() else { return 0 };
    if skin.j.len() != goals.len() || joint >= skin.joints.len() || locked.contains(&(joint as u16)) {
        return 0;
    }
    let spare = spare_for(scene, &skin.joints, joint);
    let before = skin.clone();
    let mut changed = 0;
    for (i, goal) in goals.iter().enumerate() {
        if (weight_of(&before.j[i], &before.w[i], joint as u16) - goal).abs() < 1e-5 {
            continue;
        }
        set_weight(&mut skin.j[i], &mut skin.w[i], joint as u16, *goal, spare);
        hold(&mut skin.j[i], &mut skin.w[i], (&before.j[i], &before.w[i]), locked, joint as u16);
        changed += 1;
    }
    if changed > 0 {
        if let Some(o) = scene.obj_mut(mesh) {
            o.skin = Some(skin);
            o.rev = model::next_gen();
        }
        scene.touch();
    }
    changed
}

pub fn paint(scene: &mut BuildScene, mesh: ObjId, stroke: &Stroke) -> usize {
    paint_held(scene, mesh, stroke, &HashSet::new())
}

pub fn paint_held(scene: &mut BuildScene, mesh: ObjId, stroke: &Stroke, locked_bones: &HashSet<ObjId>) -> usize {
    let Some(o) = scene.obj(mesh) else { return 0 };
    let Some(skin) = o.skin.clone() else { return 0 };
    if skin.j.len() != o.mesh.verts.len() || stroke.joint >= skin.joints.len() {
        return 0;
    }
    let both = o.sym_x;
    let scale = (o.scl[0] * o.scl[1] * o.scl[2]).abs().cbrt().max(1e-3);
    let radius = stroke.radius / scale;
    let mut passes = vec![(stroke.at, stroke.joint)];
    if both && stroke.at.x.abs() > 1e-4 {
        passes.push((Vec3::new(-stroke.at.x, stroke.at.y, stroke.at.z), mirror_joint(scene, mesh, &skin.joints, stroke.joint)));
    }
    let around = if stroke.brush == WeightBrush::Blur { neighbours(&o.mesh) } else { vec![] };
    let verts = o.mesh.verts.clone();
    let spares: Vec<Option<u16>> = passes.iter().map(|p| spare_for(scene, &skin.joints, p.1)).collect();
    let mut next = skin.clone();
    let mut touched = HashSet::new();
    let locked: Vec<u16> = skin.joints.iter().enumerate().filter(|(_, j)| locked_bones.contains(j)).map(|(i, _)| i as u16).collect();
    for ((centre, joint), spare) in passes.into_iter().zip(spares) {
        let before = next.clone();
        let joint = joint as u16;
        if locked.contains(&joint) {
            continue;
        }
        for (i, p) in verts.iter().enumerate() {
            let far = Vec3::from(*p).distance(centre);
            if far > radius {
                continue;
            }
            let t = 1.0 - far / radius;
            let amount = t * t * (3.0 - 2.0 * t) * stroke.strength.clamp(0.0, 1.0);
            if amount <= 1e-5 {
                continue;
            }
            let old = weight_of(&before.j[i], &before.w[i], joint);
            let goal = goal_for(stroke.brush, old, stroke.value, amount, || {
                let near = &around[i];
                (!near.is_empty()).then(|| {
                    near.iter().map(|v| weight_of(&before.j[*v as usize], &before.w[*v as usize], joint)).sum::<f32>() / near.len() as f32
                })
            });
            if (goal.clamp(0.0, 1.0) - old).abs() < 1e-5 {
                continue;
            }
            set_weight(&mut next.j[i], &mut next.w[i], joint, goal, spare);
            hold(&mut next.j[i], &mut next.w[i], (&before.j[i], &before.w[i]), &locked, joint);
            touched.insert(i);
        }
    }
    if touched.is_empty() {
        return 0;
    }
    if let Some(o) = scene.obj_mut(mesh) {
        o.skin = Some(next);
        o.rev = model::next_gen();
    }
    scene.touch();
    touched.len()
}

pub fn smooth_all(scene: &mut BuildScene, mesh: ObjId, passes: u32) -> bool {
    let Some(o) = scene.obj(mesh) else { return false };
    let Some(mut skin) = o.skin.clone() else { return false };
    if skin.j.len() != o.mesh.verts.len() {
        return false;
    }
    let around = neighbours(&o.mesh);
    for _ in 0..passes {
        let before = skin.clone();
        for i in 0..before.j.len() {
            if around[i].is_empty() {
                continue;
            }
            let mut sum: Vec<(u16, f32)> = vec![];
            let mut add = |joint: u16, w: f32| {
                if w > 0.0 {
                    match sum.iter_mut().find(|s| s.0 == joint) {
                        Some(s) => s.1 += w,
                        None => sum.push((joint, w)),
                    }
                }
            };
            for k in 0..4 {
                add(before.j[i][k], before.w[i][k]);
            }
            for v in &around[i] {
                for k in 0..4 {
                    add(before.j[*v as usize][k], before.w[*v as usize][k] / around[i].len() as f32);
                }
            }
            sum.sort_by(|a, b| b.1.total_cmp(&a.1));
            sum.truncate(4);
            let total: f32 = sum.iter().map(|s| s.1).sum();
            if total <= 0.0 {
                continue;
            }
            skin.j[i] = [0; 4];
            skin.w[i] = [0.0; 4];
            for (k, (joint, w)) in sum.into_iter().enumerate() {
                skin.j[i][k] = joint;
                skin.w[i][k] = w / total;
            }
        }
    }
    if let Some(o) = scene.obj_mut(mesh) {
        o.skin = Some(skin);
        o.rev = model::next_gen();
    }
    scene.touch();
    true
}

pub fn clean(scene: &mut BuildScene, mesh: ObjId, smallest: f32) -> usize {
    let Some(mut skin) = scene.obj(mesh).and_then(|o| o.skin.clone()) else { return 0 };
    let mut dropped = 0;
    for (j, w) in skin.j.iter_mut().zip(skin.w.iter_mut()) {
        let keep = (0..4).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap_or(0);
        for k in 0..4 {
            if k != keep && w[k] > 0.0 && w[k] < smallest {
                w[k] = 0.0;
                j[k] = 0;
                dropped += 1;
            }
        }
        let total: f32 = w.iter().sum();
        if total > 0.0 {
            for x in w.iter_mut() {
                *x /= total;
            }
        }
    }
    if dropped > 0 {
        if let Some(o) = scene.obj_mut(mesh) {
            o.skin = Some(skin);
            o.rev = model::next_gen();
        }
        scene.touch();
    }
    dropped
}

pub fn mirror_weights(scene: &mut BuildScene, mesh: ObjId, from_positive: bool) -> usize {
    let Some(o) = scene.obj(mesh) else { return 0 };
    let Some(mut skin) = o.skin.clone() else { return 0 };
    if skin.j.len() != o.mesh.verts.len() {
        return 0;
    }
    let verts = o.mesh.verts.clone();
    let swap: Vec<u16> = (0..skin.joints.len()).map(|k| mirror_joint(scene, mesh, &skin.joints, k) as u16).collect();
    let key = |p: [f32; 3]| ((p[0] * 1000.0).round() as i32, (p[1] * 1000.0).round() as i32, (p[2] * 1000.0).round() as i32);
    let place: HashMap<(i32, i32, i32), usize> = verts.iter().enumerate().map(|(i, p)| (key(*p), i)).collect();
    let source = skin.clone();
    let mut changed = 0;
    for (i, p) in verts.iter().enumerate() {
        let side = if from_positive { p[0] > 1e-4 } else { p[0] < -1e-4 };
        if !side {
            continue;
        }
        let Some(&other) = place.get(&key([-p[0], p[1], p[2]])) else { continue };
        let mut j = source.j[i];
        for k in 0..4 {
            j[k] = swap.get(j[k] as usize).copied().unwrap_or(j[k]);
        }
        skin.j[other] = j;
        skin.w[other] = source.w[i];
        changed += 1;
    }
    if changed > 0 {
        if let Some(o) = scene.obj_mut(mesh) {
            o.skin = Some(skin);
            o.rev = model::next_gen();
        }
        scene.touch();
    }
    changed
}

pub fn heat(w: f32) -> [f32; 4] {
    let stops = [[0.04, 0.08, 0.55], [0.0, 0.5, 0.75], [0.1, 0.62, 0.16], [0.95, 0.75, 0.06], [0.9, 0.08, 0.04]];
    let x = w.clamp(0.0, 1.0) * 4.0;
    let i = (x.floor() as usize).min(3);
    let t = x - i as f32;
    let mix = |k: usize| stops[i][k] + (stops[i + 1][k] - stops[i][k]) * t;
    [mix(0), mix(1), mix(2), 1.0]
}

impl BuildTab {
    pub(super) fn weight_target(&self, scene: &BuildScene) -> Option<ObjId> {
        self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()))
    }

    pub(super) fn weight_bone(&mut self, scene: &BuildScene, mesh: ObjId) -> Option<usize> {
        let skin = scene.obj(mesh)?.skin.as_ref()?;
        if !self.wp.bone.is_some_and(|b| skin.joints.contains(&b)) {
            self.wp.bone = skin.joints.first().copied();
        }
        skin.joints.iter().position(|j| Some(*j) == self.wp.bone)
    }

    fn bone_under(&self, scene: &BuildScene, mesh: ObjId, at: Vec2, size: Vec2) -> Option<ObjId> {
        let skin = scene.obj(mesh)?.skin.as_ref()?;
        let w = scene.world_of(mesh);
        let far = |j: ObjId| {
            joint_ends(scene, mesh, j).map_or(f32::MAX, |(h, t)| {
                let (a, b) = (self.cam.project(w.transform_point3(h), size).0, self.cam.project(w.transform_point3(t), size).0);
                crate::geom::segment_distance(at.to_array(), a.to_array(), b.to_array())
            })
        };
        skin.joints.iter().copied().min_by(|a, b| far(*a).total_cmp(&far(*b))).filter(|j| far(*j) < 14.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn weight_input(
        &mut self,
        scene: &mut BuildScene,
        rect: egui::Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        if released && self.painting && self.wp.brush != WeightBrush::Gradient {
            self.painting = false;
            self.commit(scene, "weight paint");
            return;
        }
        let Some(p) = ptr else { return };
        if self.wp.brush == WeightBrush::Gradient {
            self.weight_gradient(scene, rect, p, hovered, pressed, down, released);
            return;
        }
        let target = self.weight_target(scene);
        if pressed && hovered && mods.alt {
            if let Some(mesh) = target {
                let size = Vec2::new(rect.width(), rect.height());
                if let Some(bone) = self.bone_under(scene, mesh, Vec2::new(p.x - rect.min.x, p.y - rect.min.y), size) {
                    self.wp.bone = Some(bone);
                    let name = scene.obj(bone).map(|o| o.name.clone()).unwrap_or_default();
                    crate::modules::notify_brief(format!("Painting {name}"));
                }
            }
            return;
        }
        let hit = if (pressed && hovered) || (self.painting && down) || hovered {
            let ray = self.ray(rect, p);
            self.pick_obj(scene, ray)
        } else {
            None
        };
        let Some(hit) = hit else { return };
        if pressed && hovered && Some(hit.id) != target && scene.obj(hit.id).is_some_and(|o| o.is_mesh()) {
            self.sel.set_objs(vec![hit.id], scene);
            return;
        }
        let Some(mesh) = self.weight_target(scene).filter(|m| *m == hit.id) else { return };
        let ring = self.wp.radius;
        let n = hit.normal.try_normalize().unwrap_or(Vec3::Y);
        let a = n.any_orthonormal_vector();
        let b = n.cross(a);
        let circle: Vec<Vec3> = (0..=32)
            .map(|k| {
                let t = k as f32 / 32.0 * std::f32::consts::TAU;
                hit.point + (a * t.cos() + b * t.sin()) * ring + n * 0.004
            })
            .collect();
        for w in circle.windows(2) {
            helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 1.0, 1.0, 0.9]);
        }
        if !((pressed && hovered) || (self.painting && down)) {
            return;
        }
        let local = scene.world_of(mesh).inverse().transform_point3(hit.point);
        if self.wp.groups {
            let at = self.mk.group_at;
            if !scene.obj(mesh).is_some_and(|o| at < o.mesh.groups.len()) {
                if pressed {
                    crate::modules::notify_brief("Make a vertex group first (Weights panel)");
                }
                return;
            }
            if pressed {
                self.painting = true;
            }
            let brush = if mods.shift {
                WeightBrush::Blur
            } else if mods.ctrl || mods.command {
                WeightBrush::Subtract
            } else {
                self.wp.brush
            };
            let stroke =
                Stroke { at: local, radius: self.wp.radius, joint: 0, brush, value: self.wp.value, strength: self.wp.strength * 0.35 };
            if let Some(o) = scene.obj_mut(mesh) {
                let radius = self.wp.radius / (o.scl[0] * o.scl[1] * o.scl[2]).abs().cbrt().max(1e-3);
                let mirror = o.sym_x;
                if !o.mesh.groups.get(at).is_some_and(|g| self.wp.locked_groups.contains(&g.name)) {
                    paint_group(o.mesh_mut(), at, &stroke, radius, mirror);
                }
            }
            scene.touch();
            return;
        }
        let Some(joint) = self.weight_bone(scene, mesh) else {
            if pressed {
                crate::modules::notify_brief("Bind this mesh to the bones first (Weights panel)");
            }
            return;
        };
        if pressed {
            self.painting = true;
        }
        let brush = if mods.shift {
            WeightBrush::Blur
        } else if mods.ctrl || mods.command {
            if self.wp.brush == WeightBrush::Subtract { WeightBrush::Add } else { WeightBrush::Subtract }
        } else {
            self.wp.brush
        };
        let locked = self.wp.locked.clone();
        paint_held(
            scene,
            mesh,
            &Stroke { at: local, radius: self.wp.radius, joint, brush, value: self.wp.value, strength: self.wp.strength * 0.35 },
            &locked,
        );
    }

    fn weight_gradient(
        &mut self,
        scene: &mut BuildScene,
        rect: egui::Rect,
        p: egui::Pos2,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
    ) {
        self.hud = "Gradient: drag from full weight to none".into();
        if pressed && hovered {
            self.wp.from = Some(p);
            self.painting = true;
        }
        let Some(from) = self.wp.from else { return };
        let Some(mesh) = self.weight_target(scene) else {
            self.wp.from = None;
            self.painting = false;
            return;
        };
        let ray_at = |this: &BuildTab, q: egui::Pos2| {
            let (o, d) = this.ray(rect, q);
            o + d.normalize_or_zero() * this.cam.dist * 0.5
        };
        let (a, b) = (ray_at(self, from), ray_at(self, p));
        helpers::line(&mut self.transient.lines_top, a, b, [1.0, 0.85, 0.5, 1.0]);
        if !(released || !down) {
            return;
        }
        self.wp.from = None;
        self.painting = false;
        if from.distance(p) < 4.0 {
            return;
        }
        let w = scene.world_of(mesh);
        let camera = self.cam.clone();
        let size = Vec2::new(rect.width(), rect.height());
        let value = self.wp.value;
        let Some(o) = scene.obj(mesh) else { return };
        let goals: Vec<f32> = o
            .mesh
            .verts
            .iter()
            .map(|v| {
                let (s, _, _) = camera.project(w.transform_point3(Vec3::from(*v)), size);
                value * (1.0 - super::vpaint::along_line([s.x + rect.min.x, s.y + rect.min.y], [from.x, from.y], [p.x, p.y]))
            })
            .collect();
        if self.wp.groups {
            let at = self.mk.group_at;
            if let Some(o) = scene.obj_mut(mesh) {
                if at < o.mesh.groups.len() {
                    let m = o.mesh_mut();
                    for (v, g) in goals.iter().enumerate() {
                        m.groups[at].set(v as u32, *g);
                    }
                }
            }
            scene.touch();
        } else {
            let Some(joint) = self.weight_bone(scene, mesh) else {
                crate::modules::notify_brief("Bind this mesh to the bones first");
                return;
            };
            let locked: Vec<u16> = scene
                .obj(mesh)
                .and_then(|o| o.skin.as_ref())
                .map(|s| s.joints.iter().enumerate().filter(|(_, j)| self.wp.locked.contains(j)).map(|(i, _)| i as u16).collect())
                .unwrap_or_default();
            gradient_weights(scene, mesh, joint, &goals, &locked);
        }
        self.commit(scene, "weight gradient");
    }

    pub(super) fn weight_overlay(&mut self, scene: &BuildScene) {
        if self.tool != Tool::Weights {
            return;
        }
        let Some(mesh) = self.weight_target(scene) else { return };
        let joint = if self.wp.groups { None } else { self.weight_bone(scene, mesh) };
        let Some(o) = scene.obj(mesh) else { return };
        let skin = o.valid_skin();
        let shade: Vec<[f32; 4]> = if self.wp.groups {
            let Some(g) = o.mesh.groups.get(self.mk.group_at) else { return };
            g.dense(o.mesh.verts.len()).into_iter().map(heat).collect()
        } else {
            let (Some(joint), Some(skin)) = (joint, skin) else { return };
            (0..o.mesh.verts.len()).map(|i| heat(weight_of(&skin.j[i], &skin.w[i], joint as u16))).collect()
        };
        let w = scene.world_of(mesh);
        let eye = self.cam.eye();
        for (f, a, b, c) in o.mesh.visible_triangles() {
            let corners = [a, b, c].map(|v| w.transform_point3(Vec3::from(o.mesh.verts[v as usize])));
            let n = w.transform_vector3(o.mesh.face_normal(&o.mesh.faces[f as usize])).try_normalize().unwrap_or(Vec3::Y);
            let lit = 0.55 + 0.45 * n.dot((eye - corners[0]).try_normalize().unwrap_or(n)).abs();
            let lift = n * (corners[0].distance(eye) * 0.0006);
            for (k, v) in [a, b, c].into_iter().enumerate() {
                let s = shade[v as usize];
                self.transient
                    .tris
                    .push(helpers::HVert { pos: (corners[k] + lift).to_array(), col: [s[0] * lit, s[1] * lit, s[2] * lit, 1.0] });
            }
        }
        let bone = match (joint, skin) {
            (Some(j), Some(s)) => s.joints.get(j).copied(),
            _ => None,
        };
        if let Some((head, tail)) = bone.and_then(|b| joint_ends(scene, mesh, b)) {
            helpers::line(&mut self.transient.lines_top, w.transform_point3(head), w.transform_point3(tail), [1.0, 1.0, 1.0, 1.0]);
        }
    }

    pub(super) fn weight_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        crate::theme::section(ui, "Weight paint");
        let Some(mesh) = self.weight_target(scene) else {
            ui.small("Click a mesh to paint it.");
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Paint");
            crate::theme::kit::selectable_value(ui, &mut self.wp.groups, false, "Bones");
            crate::theme::kit::selectable_value(ui, &mut self.wp.groups, true, "Vertex groups");
        });
        if self.wp.groups {
            self.group_weight_panel(ui, scene, mesh);
            return;
        }
        let bound = scene.obj(mesh).is_some_and(|o| o.valid_skin().is_some());
        if !bound {
            let any = scene.objects.iter().any(|o| o.kind == ObjKind::Bone);
            ui.small(if any { "This mesh does not move with the bones yet." } else { "Draw bones with the Bone tool first." });
            if ui
                .add_enabled(any, crate::theme::kit::Button::new("Bind with automatic weights"))
                .on_disabled_hover_text("There are no bones yet")
                .clicked()
            {
                let sel = self.sel.clone();
                self.run(scene, |s, _| ops::auto_skin(s, &sel));
            }
            return;
        }
        let current = self.weight_bone(scene, mesh);
        let Some(skin) = scene.obj(mesh).and_then(|o| o.skin.clone()) else { return };
        let mut counts = vec![0usize; skin.joints.len()];
        for (j, w) in skin.j.iter().zip(&skin.w) {
            for k in 0..4 {
                if w[k] > 0.001 {
                    if let Some(c) = counts.get_mut(j[k] as usize) {
                        *c += 1;
                    }
                }
            }
        }
        egui::ScrollArea::vertical().id_salt("weight_bones").max_height(150.0).auto_shrink([false, true]).show(ui, |ui| {
            for (k, bone) in skin.joints.iter().enumerate() {
                let name = scene.obj(*bone).map_or_else(|| "missing bone".to_string(), |o| o.name.clone());
                ui.horizontal(|ui| {
                    let held = self.wp.locked.contains(bone);
                    if crate::theme::kit::selectable_label(ui, held, "lock")
                        .on_hover_text("A locked bone keeps its weights while you paint others")
                        .clicked()
                    {
                        if held {
                            self.wp.locked.remove(bone);
                        } else {
                            self.wp.locked.insert(*bone);
                        }
                    }
                    if ui
                        .add(crate::theme::kit::Button::selectable(current == Some(k), name).right_text(
                            egui::RichText::new(counts[k].to_string()).color(if current == Some(k) {
                                crate::theme::TEXT
                            } else {
                                crate::theme::TEXT_MUTED
                            }),
                        ))
                        .on_hover_text("Paint this bone. The number is how many corners it moves. Alt+click a bone in the view picks it")
                        .clicked()
                    {
                        self.wp.bone = Some(*bone);
                    }
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (b, l, tip) in [
                (WeightBrush::Draw, "Draw", "Pull towards the value"),
                (WeightBrush::Add, "Add", "Add the value. Ctrl subtracts"),
                (WeightBrush::Subtract, "Subtract", "Take the value away. Ctrl adds"),
                (WeightBrush::Blur, "Blur", "Even out neighbours. Shift does this with any brush"),
                (WeightBrush::Gradient, "Gradient", "Drag a line: full value at the start, nothing at the end"),
            ] {
                if crate::theme::kit::selectable_label(ui, self.wp.brush == b, l).on_hover_text(tip).clicked() {
                    self.wp.brush = b;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("value");
            ui.add(crate::theme::slider(&mut self.wp.value, 0.0..=1.0));
        });
        ui.horizontal(|ui| {
            ui.label("strength");
            ui.add(crate::theme::slider(&mut self.wp.strength, 0.05..=1.0));
        });
        ui.horizontal(|ui| {
            ui.label("radius");
            ui.add(crate::theme::drag_value(&mut self.wp.radius).speed(0.01).range(0.02..=20.0)).on_hover_text("[ and ] change it");
        });
        let mut mirror = scene.obj(mesh).is_some_and(|o| o.sym_x);
        if crate::theme::kit::checkbox(ui, &mut mirror, "Paint both sides (X)").changed() {
            if let Some(o) = scene.obj_mut(mesh) {
                o.sym_x = mirror;
            }
            scene.touch();
            self.commit(scene, "mirror painting");
        }
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Smooth all").on_hover_text("Softens every joint").clicked() && smooth_all(scene, mesh, 1) {
                self.commit(scene, "smooth weights");
            }
            if crate::theme::btn(ui, "Normalise all")
                .on_hover_text("Every corner's weights add up to one. Locked bones keep theirs")
                .clicked()
            {
                if let Some(mut skin) = scene.obj(mesh).and_then(|o| o.skin.clone()) {
                    let locked: Vec<u16> =
                        skin.joints.iter().enumerate().filter(|(_, j)| self.wp.locked.contains(j)).map(|(i, _)| i as u16).collect();
                    for (j, w) in skin.j.iter_mut().zip(skin.w.iter_mut()) {
                        let held: f32 = (0..4).filter(|&k| locked.contains(&j[k])).map(|k| w[k]).sum();
                        let free: f32 = (0..4).filter(|&k| !locked.contains(&j[k])).map(|k| w[k]).sum();
                        if free > 1e-6 {
                            for k in 0..4 {
                                if !locked.contains(&j[k]) {
                                    w[k] *= (1.0 - held).max(0.0) / free;
                                }
                            }
                        }
                    }
                    if let Some(o) = scene.obj_mut(mesh) {
                        o.skin = Some(skin);
                        o.rev = model::next_gen();
                    }
                    scene.touch();
                    self.commit(scene, "normalise weights");
                }
            }
            if crate::theme::btn(ui, "Clean").on_hover_text("Drops weights under 2% so each corner follows fewer bones").clicked() {
                let n = clean(scene, mesh, 0.02);
                if n > 0 {
                    self.commit(scene, "clean weights");
                }
                crate::modules::notify_brief(format!("Removed {n} tiny weights"));
            }
            if crate::theme::btn_any(ui, "Copy +X to -X")
                .on_hover_text("Copies the weights of the positive side to the other side, swapping left and right bones")
                .clicked()
            {
                let n = mirror_weights(scene, mesh, true);
                if n > 0 {
                    self.commit(scene, "mirror weights");
                }
                crate::modules::notify_brief(format!("Mirrored {n} corners"));
            }
            if crate::theme::btn(ui, "Automatic again").on_hover_text("Replaces all painting with automatic weights").clicked() {
                let sel = self.sel.clone();
                self.run(scene, |s, _| ops::auto_skin(s, &sel));
            }
        });
    }
}

impl BuildTab {
    fn group_weight_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, mesh: ObjId) {
        let list: Vec<(usize, String)> = scene
            .obj(mesh)
            .map(|o| o.mesh.groups.iter().enumerate().filter(|(_, g)| !g.name.starts_with('.')).map(|(i, g)| (i, g.name.clone())).collect())
            .unwrap_or_default();
        if !list.iter().any(|g| g.0 == self.mk.group_at) {
            self.mk.group_at = list.first().map_or(0, |g| g.0);
        }
        for (i, name) in &list {
            ui.horizontal(|ui| {
                let held = self.wp.locked_groups.contains(name);
                if crate::theme::kit::selectable_label(ui, held, "lock")
                    .on_hover_text("A locked group is left alone by painting and normalising")
                    .clicked()
                {
                    if held {
                        self.wp.locked_groups.remove(name);
                    } else {
                        self.wp.locked_groups.insert(name.clone());
                    }
                }
                if crate::theme::kit::selectable_label(ui, self.mk.group_at == *i, name).clicked() {
                    self.mk.group_at = *i;
                }
            });
        }
        if crate::theme::btn(ui, "+ New group").clicked() {
            if let Some(o) = scene.obj_mut(mesh) {
                let name = super::vgroups::free_name(&o.mesh);
                o.mesh_mut().groups.push(emesh::VGroup { name, w: vec![] });
                self.mk.group_at = o.mesh.groups.len() - 1;
            }
            scene.touch();
            self.commit(scene, "new vertex group");
        }
        ui.horizontal_wrapped(|ui| {
            for (b, l) in [
                (WeightBrush::Draw, "Draw"),
                (WeightBrush::Add, "Add"),
                (WeightBrush::Subtract, "Subtract"),
                (WeightBrush::Blur, "Blur"),
                (WeightBrush::Gradient, "Gradient"),
            ] {
                crate::theme::kit::selectable_value(ui, &mut self.wp.brush, b, l);
            }
        });
        ui.horizontal(|ui| {
            ui.label("value");
            ui.add(crate::theme::slider(&mut self.wp.value, 0.0..=1.0));
        });
        ui.horizontal(|ui| {
            ui.label("strength");
            ui.add(crate::theme::slider(&mut self.wp.strength, 0.05..=1.0));
        });
        ui.horizontal(|ui| {
            ui.label("radius");
            ui.add(crate::theme::drag_value(&mut self.wp.radius).speed(0.01).range(0.02..=20.0));
        });
        if ui
            .add_enabled(list.len() > 1, crate::theme::kit::Button::new("Normalise all groups"))
            .on_disabled_hover_text("Needs two groups or more")
            .on_hover_text("Each vertex's group weights add up to one")
            .clicked()
        {
            let locked = self.wp.locked_groups.clone();
            let mut n = 0;
            if let Some(o) = scene.obj_mut(mesh) {
                n = normalise_groups(o.mesh_mut(), &locked);
            }
            scene.touch();
            self.commit(scene, "normalise groups");
            crate::modules::notify_brief(format!("Normalised {n} vertices"));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/weights/tests.rs"]
mod tests;
