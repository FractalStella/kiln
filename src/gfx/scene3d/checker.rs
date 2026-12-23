use super::play::{Tris, closest_on_tri, collision_tris};
use super::*;

#[derive(Clone)]
pub struct Problem {
    pub level: u8,
    pub msg: String,
    pub obj: Option<ObjId>,
    pub at: Option<Vec3>,
}
#[derive(Default)]
pub struct Checker {
    pub items: Vec<Problem>,
    pub leak: Vec<Vec3>,
    pub ran: bool,
    /// The list was made since the panel was last hidden.
    pub fresh: bool,
    pub outdoor: bool,
}

pub fn run(scene: &BuildScene, shared: &Shared, outdoor: bool) -> (Vec<Problem>, Vec<Vec3>) {
    let mut out = vec![];
    let mut leak = vec![];
    let w = scene.world_matrices();
    let vis = scene.effective_visible();
    let meshes: Vec<usize> = scene
        .objects
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            o.is_mesh() && vis[*i] && !o.mesh.faces.is_empty() && !o.cutter && !o.reference && o.sprite.is_none() && o.fog.is_none()
        })
        .map(|(i, _)| i)
        .collect();
    let p = |level: u8, msg: String, obj: Option<ObjId>, at: Option<Vec3>| Problem { level, msg, obj, at };
    let spawns: Vec<usize> = scene.objects.iter().enumerate().filter(|(_, o)| o.kind == ObjKind::Spawn).map(|(i, _)| i).collect();
    let (tris, any_col) = collision_tris(scene);
    let tris = Tris::new(tris);
    if spawns.is_empty() {
        out.push(p(2, "No player spawn: drag Spawn from the Shapes shelf to where the player starts".into(), None, None));
    }
    if spawns.len() > 1 {
        out.push(p(1, format!("{} player spawns: the game will use one of them", spawns.len()), Some(scene.objects[spawns[1]].id), None));
    }
    if !meshes.is_empty() && !any_col {
        out.push(p(
            2,
            "Nothing has a collider: the player falls through the level. Use the Collider tool (Shift+C) on floors and walls".into(),
            None,
            None,
        ));
    }
    for &i in &spawns {
        let o = &scene.objects[i];
        let at = w[i].transform_point3(Vec3::ZERO);
        if tris.t.is_empty() {
            continue;
        }
        match tris.ray(at + Vec3::Y * 0.3, Vec3::NEG_Y, 30.0) {
            None => out.push(p(2, format!("{} has no floor under it", o.name), Some(o.id), Some(at))),
            Some(d) if d > 3.0 => out.push(p(1, format!("{} is {:.1} m above the floor", o.name, d - 0.3), Some(o.id), Some(at))),
            _ => {}
        }
        let inside = [0.4f32, 0.9, 1.4].iter().any(|h| {
            let c = at + Vec3::Y * *h;
            tris.near(c - Vec3::splat(0.3), c + Vec3::splat(0.3)).iter().any(|&k| closest_on_tri(c, &tris.t[k as usize]).distance(c) < 0.25)
        });
        if inside {
            out.push(p(2, format!("{} is inside a wall or too close to one", o.name), Some(o.id), Some(at)));
        }
    }
    let (mut no_tex, mut gone) = (0usize, HashSet::new());
    let mut flat: Vec<(ObjId, Vec3)> = vec![];
    for &i in &meshes {
        let o = &scene.objects[i];
        for f in &o.mesh.faces {
            match f.m.and_then(|m| scene.mat(m)) {
                None => no_tex += 1,
                Some(m) => {
                    if let Some(t) = m.tex {
                        if shared.texture(t).is_none() {
                            gone.insert(m.id);
                        }
                    }
                }
            }
            if f.v.len() >= 3 {
                let a: f32 = (1..f.v.len() - 1)
                    .map(|k| {
                        let q = |x: u32| Vec3::from(o.mesh.verts[x as usize]);
                        (q(f.v[k]) - q(f.v[0])).cross(q(f.v[k + 1]) - q(f.v[0])).length() * 0.5
                    })
                    .sum();
                if a < 1e-7 && flat.len() < 20 {
                    flat.push((o.id, w[i].transform_point3(o.mesh.face_center(f))));
                }
            }
        }
    }
    if no_tex > 0 {
        out.push(p(0, crate::pl(format!("{no_tex} face(s) have no texture (they show the default grey)")), None, None));
    }
    for m in gone {
        let name = scene.mat(m).map(|m| m.name.clone()).unwrap_or_default();
        out.push(p(1, format!("Texture of material {name} is missing (deleted from the library?)"), None, None));
    }
    for (id, at) in flat {
        out.push(p(
            1,
            format!("{}: a face with no area (collapsed); it can break colliders", scene.obj(id).map(|o| o.name.as_str()).unwrap_or("?")),
            Some(id),
            Some(at),
        ));
    }
    for o in scene.objects.iter().filter(|o| o.cutter) {
        out.push(p(
            1,
            format!("{} is a hole shape that was never cut (select it, Enter cuts)", o.name),
            Some(o.id),
            Some(scene.world_of(o.id).transform_point3(Vec3::ZERO)),
        ));
    }
    {
        let mut planes: HashMap<(i32, i32, i32, i32), Vec<(usize, usize, Vec<Vec3>, Vec3)>> = HashMap::new();
        for &i in &meshes {
            let o = &scene.objects[i];
            let nt = w[i].inverse().transpose();
            for (fi, f) in o.mesh.faces.iter().enumerate() {
                if f.v.len() < 3 {
                    continue;
                }
                let n = nt.transform_vector3(o.mesh.face_normal(f)).normalize_or_zero();
                if n == Vec3::ZERO {
                    continue;
                }
                let pts: Vec<Vec3> = f.v.iter().map(|&k| w[i].transform_point3(Vec3::from(o.mesh.verts[k as usize]))).collect();
                let d = n.dot(pts[0]);
                planes
                    .entry((
                        (n.x * 200.0).round() as i32,
                        (n.y * 200.0).round() as i32,
                        (n.z * 200.0).round() as i32,
                        (d * 200.0).round() as i32,
                    ))
                    .or_default()
                    .push((i, fi, pts, n));
            }
        }
        let mut pairs: HashSet<(usize, usize)> = HashSet::new();
        let mut shown = 0;
        for faces in planes.values() {
            if faces.len() < 2 || faces.len() > 400 {
                continue;
            }
            for a in 0..faces.len() {
                for b in a + 1..faces.len() {
                    let (fa, fb) = (&faces[a], &faces[b]);
                    if fa.0 == fb.0 || pairs.contains(&(fa.0.min(fb.0), fa.0.max(fb.0))) {
                        continue;
                    }
                    if overlap(&fa.2, &fb.2, fa.3) {
                        pairs.insert((fa.0.min(fb.0), fa.0.max(fb.0)));
                        if shown < 30 {
                            shown += 1;
                            let c = fa.2.iter().copied().sum::<Vec3>() / fa.2.len() as f32;
                            out.push(p(
                                1,
                                crate::util::text::pl(format!(
                                    "{} and {} have face(s) on top of each other: they will flicker in the game",
                                    scene.objects[fa.0].name, scene.objects[fb.0].name
                                )),
                                Some(scene.objects[fa.0].id),
                                Some(c),
                            ));
                        }
                    }
                }
            }
        }
    }
    if !outdoor {
        if let (Some(&si), false) = (spawns.first(), tris.t.is_empty()) {
            let s = w[si].transform_point3(Vec3::ZERO) + Vec3::Y * 0.9;
            if let Some(path) = leak_path(&tris.t, s) {
                let at = path.last().copied();
                leak = path;
                out.push(p(2, "Leak: the play area is open to the outside (follow the red line from the spawn to the gap). Tick Outdoor level if that is on purpose".into(), None, at));
            }
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.level));
    (out, leak)
}

fn overlap(a: &[Vec3], b: &[Vec3], n: Vec3) -> bool {
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let pa: Vec<Vec2> = a.iter().map(|p| Vec2::new(p.dot(u), p.dot(v))).collect();
    let pb: Vec<Vec2> = b.iter().map(|p| Vec2::new(p.dot(u), p.dot(v))).collect();
    for poly in [&pa, &pb] {
        for k in 0..poly.len() {
            let e = poly[(k + 1) % poly.len()] - poly[k];
            let ax = Vec2::new(-e.y, e.x).normalize_or_zero();
            if ax == Vec2::ZERO {
                continue;
            }
            let (mut a0, mut a1, mut b0, mut b1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for p in &pa {
                let d = p.dot(ax);
                a0 = a0.min(d);
                a1 = a1.max(d);
            }
            for p in &pb {
                let d = p.dot(ax);
                b0 = b0.min(d);
                b1 = b1.max(d);
            }
            if a1 <= b0 + 0.01 || b1 <= a0 + 0.01 {
                return false;
            }
        }
    }
    true
}

pub fn leak_path(tris: &[[Vec3; 3]], start: Vec3) -> Option<Vec<Vec3>> {
    let (mut mn, mut mx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for t in tris {
        for p in t {
            mn = mn.min(*p);
            mx = mx.max(*p);
        }
    }
    let ext = (mx - mn).max_element().max(1.0);
    let cell = (ext / 160.0).max(0.2);
    mn -= Vec3::splat(cell * 2.0);
    mx += Vec3::splat(cell * 2.0);
    let dim = ((mx - mn) / cell).ceil().as_ivec3() + glam::IVec3::ONE;
    let (nx, ny, nz) = (dim.x as usize, dim.y as usize, dim.z as usize);
    if nx * ny * nz > 12_000_000 {
        return None;
    }
    let idx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    let mut solid = vec![false; nx * ny * nz];
    let cellof = |p: Vec3| {
        let q = ((p - mn) / cell).floor();
        (q.x.clamp(0.0, (nx - 1) as f32) as usize, q.y.clamp(0.0, (ny - 1) as f32) as usize, q.z.clamp(0.0, (nz - 1) as f32) as usize)
    };
    for t in tris {
        let la = (t[1] - t[0]).length().max((t[2] - t[0]).length()).max((t[2] - t[1]).length());
        let n = ((la / (cell * 0.45)).ceil() as usize).clamp(1, 4000);
        for i in 0..=n {
            for j in 0..=(n - i) {
                let (a, b) = (i as f32 / n as f32, j as f32 / n as f32);
                let p = t[0] + (t[1] - t[0]) * a + (t[2] - t[0]) * b;
                let (x, y, z) = cellof(p);
                solid[idx(x, y, z)] = true;
            }
        }
    }
    let s = cellof(start);
    if solid[idx(s.0, s.1, s.2)] {
        return None;
    }
    let mut prev = vec![u32::MAX; nx * ny * nz];
    let mut q = std::collections::VecDeque::new();
    let si = idx(s.0, s.1, s.2);
    prev[si] = si as u32;
    q.push_back(si);
    let at = |i: usize| (i % nx, (i / nx) % ny, i / (nx * ny));
    while let Some(i) = q.pop_front() {
        let (x, y, z) = at(i);
        if x == 0 || y == 0 || z == 0 || x == nx - 1 || y == ny - 1 || z == nz - 1 {
            let mut path = vec![];
            let mut c = i;
            loop {
                let (a, b, d) = at(c);
                path.push(mn + (Vec3::new(a as f32, b as f32, d as f32) + 0.5) * cell);
                if c == si {
                    break;
                }
                c = prev[c] as usize;
            }
            path.reverse();
            let k = (path.len() / 60).max(1);
            let mut out: Vec<Vec3> = path.iter().step_by(k).copied().collect();
            if out.last() != path.last() {
                out.push(*path.last().unwrap());
            }
            return Some(out);
        }
        for (dx, dy, dz) in [(1i32, 0i32, 0i32), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let (a, b, d) = (x as i32 + dx, y as i32 + dy, z as i32 + dz);
            let j = idx(a as usize, b as usize, d as usize);
            if !solid[j] && prev[j] == u32::MAX {
                prev[j] = i as u32;
                q.push_back(j);
            }
        }
    }
    None
}

impl BuildTab {
    pub(super) fn run_checks(&mut self, scene: &BuildScene, shared: &Shared) {
        let (items, leak) = run(scene, shared, self.lv.check.outdoor || scene.objects.iter().any(|o| o.props.get("outdoor").is_some()));
        self.lv.check.items = items;
        self.lv.check.leak = leak;
        self.lv.check.ran = true;
        self.lv.check.fresh = true;
    }
    /// The Checker panel's body: the row of buttons over the problems it found.
    pub(super) fn checker_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        use crate::theme::{self, size, text};
        // The panel may already be there when Kiln starts, or come back from the Panels menu: never an old list.
        if !self.lv.check.fresh {
            self.run_checks(scene, cx.shared);
        }
        let mut go: Option<Problem> = None;
        let mut rerun = false;
        let (e, wn) =
            (self.lv.check.items.iter().filter(|p| p.level == 2).count(), self.lv.check.items.iter().filter(|p| p.level == 1).count());
        let names: Vec<Option<String>> =
            self.lv.check.items.iter().map(|p| p.obj.and_then(|id| scene.obj(id)).map(|o| o.name.clone())).collect();
        let mut outdoor = self.lv.check.outdoor;
        let no_spawn = !scene.objects.iter().any(|o| o.kind == ObjKind::Spawn);
        let mut add_spawn = false;
        ui.horizontal_wrapped(|ui| {
            if theme::btn_icon(ui, "refresh", "Check again").clicked() {
                rerun = true;
            }
            if no_spawn && theme::btn_icon(ui, "plus", "Add a spawn").on_hover_text("A player spawn at the view centre").clicked() {
                add_spawn = true;
            }
            if crate::forge_ui::toggle(ui, &mut outdoor, "Outdoor level", "Open to the sky on purpose: skip the leak check") {
                rerun = true;
            }
            ui.label(
                egui::RichText::new(crate::util::text::pl(format!("{e} error(s), {wn} warning(s)")))
                    .size(text::SMALL)
                    .color(theme::TEXT_MUTED),
            );
        });
        let items = &self.lv.check.items;
        egui::ScrollArea::vertical().id_salt("build_check_scroll").auto_shrink([false, false]).show(ui, |ui| {
            if items.is_empty() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                    theme::glyph(ui.painter(), "check", r.center(), theme::SUCCESS);
                    ui.label(egui::RichText::new("No problems found").color(theme::TEXT_SECONDARY));
                });
            }
            for (pr, name) in items.iter().zip(&names) {
                let colour = match pr.level {
                    2 => theme::DANGER,
                    1 => theme::WARNING,
                    _ => theme::TEXT_MUTED,
                };
                // The message wraps, with the object's name under it, so neither is cut.
                ui.horizontal_top(|ui| {
                    ui.set_min_height(size::ROW);
                    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                    theme::glyph(ui.painter(), "warning", r.center(), colour);
                    ui.vertical(|ui| {
                        let l = ui.add(egui::Label::new(&pr.msg).wrap().sense(egui::Sense::click()));
                        if (pr.obj.is_some() || pr.at.is_some()) && l.on_hover_text("Click to select it and look at it").clicked() {
                            go = Some(pr.clone());
                        }
                        if let Some(n) = name {
                            ui.label(egui::RichText::new(n).size(text::SMALL).color(theme::TEXT_MUTED));
                        }
                    });
                });
            }
        });
        self.lv.check.outdoor = outdoor;
        if add_spawn {
            let c = self.cam.target;
            let at = ops::Place { x: c.x, y: self.work_y, z: c.z, rot_y: 0.0, snap: false };
            let id = ops::add_entity(scene, &mut self.sel, "spawn", &at);
            self.sel.set_objs(vec![id], scene);
            self.commit(scene, "add player spawn");
        }
        if rerun || add_spawn {
            self.run_checks(scene, cx.shared);
        }
        if let Some(pr) = go {
            if let Some(id) = pr.obj {
                self.sel.set_objs(vec![id], scene);
            }
            if let Some(at) = pr.at {
                self.cam.target = at;
                self.cam.dist = self.cam.dist.min(8.0);
                self.cam.through = None;
            } else if pr.obj.is_some() {
                self.focus(scene);
            }
        }
    }
}
