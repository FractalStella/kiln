use super::*;
use emesh::{EMesh, Face};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainInfo {
    pub n: u32,
    pub size: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavOpts {
    pub radius: f32,
    pub height: f32,
    pub slope: f32,
    pub climb: f32,
}
impl Default for NavOpts {
    fn default() -> Self {
        NavOpts { radius: 0.4, height: 1.8, slope: 45.0, climb: 0.35 }
    }
}

pub fn make_terrain(n: u32, size: f32) -> EMesh {
    let mut m = EMesh::default();
    let step = size / n as f32;
    let h = size * 0.5;
    for j in 0..=n {
        for i in 0..=n {
            m.verts.push([i as f32 * step - h, 0.0, j as f32 * step - h]);
        }
    }
    let v = |i: u32, j: u32| j * (n + 1) + i;
    for j in 0..n {
        for i in 0..n {
            m.faces.push(Face::new(vec![v(i, j), v(i, j + 1), v(i + 1, j + 1), v(i + 1, j)], None));
        }
    }
    m
}
fn hash2(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ s.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (a, b, c, d) = (hash2(xi, yi, s), hash2(xi + 1, yi, s), hash2(xi, yi + 1, s), hash2(xi + 1, yi + 1, s));
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}
pub fn fbm(x: f32, y: f32, s: u32) -> f32 {
    let (mut t, mut amp, mut f) = (0.0, 0.5, 1.0);
    for o in 0..5 {
        t += (vnoise(x * f, y * f, s + o) - 0.5) * amp;
        amp *= 0.5;
        f *= 2.0;
    }
    t
}

pub struct TerrainBrush {
    pub mode: u8,
    pub radius: f32,
    pub strength: f32,
    pub flat_y: Option<f32>,
    pub new_size: f32,
    pub new_cells: u32,
    pub hills: f32,
}
impl Default for TerrainBrush {
    fn default() -> Self {
        TerrainBrush { mode: 0, radius: 4.0, strength: 1.0, flat_y: None, new_size: 64.0, new_cells: 64, hills: 4.0 }
    }
}
pub struct ScatterBrush {
    pub source: Option<ObjId>,
    pub radius: f32,
    pub count: u32,
    pub scale: (f32, f32),
    pub align: bool,
    pub last: Option<Vec3>,
    pub seed: u32,
}
impl Default for ScatterBrush {
    fn default() -> Self {
        ScatterBrush { source: None, radius: 3.0, count: 3, scale: (0.8, 1.25), align: false, last: None, seed: 12345 }
    }
}
impl ScatterBrush {
    fn rnd(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed & 0xffffff) as f32 / 16777215.0
    }
}

pub fn is_decal(o: &Object) -> bool {
    o.props.get("decal").is_some()
}

impl BuildTab {
    fn terrain_hit(&mut self, scene: &BuildScene, rect: Rect, p: egui::Pos2) -> Option<(ObjId, Vec3)> {
        let ray = self.ray(rect, p);
        let (w, v) = (scene.world_matrices(), scene.effective_visible());
        self.picker.pick(scene, &w, &v, ray.0, ray.1, &|o: &Object| o.terrain.is_some()).map(|h| (h.id, h.point))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sculpt_input(
        &mut self,
        scene: &mut BuildScene,
        cx: &mut TabCtx,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        let hit = ptr.and_then(|p| self.terrain_hit(scene, rect, p));
        if let Some((_, at)) = hit {
            let r = self.lv.terrain.radius;
            let pts: Vec<Vec3> = (0..=32)
                .map(|k| {
                    let a = k as f32 / 32.0 * std::f32::consts::TAU;
                    at + Vec3::new(a.cos() * r, 0.05, a.sin() * r)
                })
                .collect();
            for w in pts.windows(2) {
                helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.8, 0.3, 0.9]);
            }
        }
        if pressed && hovered {
            self.painting = true;
            self.lv.terrain.flat_y = hit.map(|h| h.1.y);
        }
        if self.painting && down {
            if let Some((id, at)) = hit {
                self.sculpt_at(scene, id, at, cx.dt.clamp(0.0, 0.05), mods.shift);
                scene.touch();
            }
        }
        if released && self.painting {
            self.painting = false;
            self.lv.terrain.flat_y = None;
            self.commit(scene, "sculpt terrain");
        }
        if scene.objects.iter().all(|o| o.terrain.is_none()) {
            self.hud = "No terrain yet: press New terrain above".into();
        }
    }
    fn sculpt_at(&mut self, scene: &mut BuildScene, id: ObjId, at: Vec3, dt: f32, shift: bool) {
        let w = scene.world_of(id);
        let inv = w.inverse();
        let mat = self.active_mat;
        let b = &self.lv.terrain;
        let (mode, strength, flat) = (b.mode, b.strength, b.flat_y);
        let Some(o) = scene.obj_mut(id) else { return };
        let Some(t) = o.terrain.clone() else { return };
        let n = t.n as usize;
        let sx = o.scl[0].abs().max(1e-4);
        let lp = inv.transform_point3(at);
        let r = self.lv.terrain.radius / sx;
        let step = t.size / t.n as f32;
        let half = t.size * 0.5;
        let m = o.mesh_mut();
        if m.verts.len() != (n + 1) * (n + 1) {
            return;
        }
        let (i0, i1) = (((lp.x - r + half) / step).floor().max(0.0) as usize, (((lp.x + r + half) / step).ceil() as usize).min(n));
        let (j0, j1) = (((lp.z - r + half) / step).floor().max(0.0) as usize, (((lp.z + r + half) / step).ceil() as usize).min(n));
        if mode == 4 {
            if let Some(mt) = mat {
                for j in j0..j1.min(n) {
                    for i in i0..i1.min(n) {
                        let c = Vec2::new((i as f32 + 0.5) * step - half, (j as f32 + 0.5) * step - half);
                        if c.distance(Vec2::new(lp.x, lp.z)) <= r {
                            m.faces[j * n + i].m = Some(mt);
                        }
                    }
                }
            }
            return;
        }
        let old: Vec<f32> = m.verts.iter().map(|p| p[1]).collect();
        let flat_l = flat.map(|y| inv.transform_point3(Vec3::new(at.x, y, at.z)).y);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j * (n + 1) + i;
                let p = m.verts[k];
                let d = Vec2::new(p[0] - lp.x, p[2] - lp.z).length();
                if d > r {
                    continue;
                }
                let f = 1.0 - d / r;
                let f = f * f * (3.0 - 2.0 * f);
                let amt = strength * f * dt;
                let y = &mut m.verts[k][1];
                match mode {
                    0 | 1 => {
                        let dir = if (mode == 1) != shift { -1.0 } else { 1.0 };
                        *y += dir * amt * 4.0;
                    }
                    2 => {
                        let mut s = 0.0;
                        let mut c = 0.0;
                        for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                            let (a, bb) = (i as i32 + di, j as i32 + dj);
                            if a >= 0 && bb >= 0 && a <= n as i32 && bb <= n as i32 {
                                s += old[bb as usize * (n + 1) + a as usize];
                                c += 1.0;
                            }
                        }
                        if c > 0.0 {
                            *y += (s / c - *y) * (amt * 6.0).min(1.0);
                        }
                    }
                    3 => {
                        if let Some(t) = flat_l {
                            *y += (t - *y) * (amt * 6.0).min(1.0);
                        }
                    }
                    _ => {
                        *y += (fbm(p[0] * 0.35, p[2] * 0.35, 9) * 2.0) * amt * 3.0;
                    }
                }
            }
        }
    }
    pub(super) fn sculpt_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Terrain").strong());
            for (k, l, t) in [
                (0u8, "Raise", "Shift lowers"),
                (1, "Lower", "Shift raises"),
                (2, "Smooth", "Evens out bumps"),
                (3, "Flatten", "Levels to the height where you started the stroke"),
                (5, "Roughen", "Adds natural bumps"),
                (4, "Paint", "Paints the active texture (Textures shelf) onto the ground"),
            ] {
                if crate::theme::kit::selectable_label(ui, self.lv.terrain.mode == k, l).on_hover_text(t).clicked() {
                    self.lv.terrain.mode = k;
                }
            }
            ui.separator();
            ui.label("size");
            ui.add(crate::theme::drag_value(&mut self.lv.terrain.radius).speed(0.1).range(0.2..=200.0).suffix(" m"));
            ui.label("strength");
            ui.add(crate::theme::drag_value(&mut self.lv.terrain.strength).speed(0.02).range(0.01..=10.0));
            ui.separator();
            ui.label("new:");
            ui.add(crate::theme::drag_value(&mut self.lv.terrain.new_size).speed(1.0).range(4.0..=2000.0).suffix(" m"));
            ui.add(crate::theme::drag_value(&mut self.lv.terrain.new_cells).range(4..=256)).on_hover_text("Cells per side (detail)");
            if crate::theme::btn(ui, "New terrain").on_hover_text("A flat ground grid at the work height; then drag over it").clicked() {
                let (sz, n) = (self.lv.terrain.new_size, self.lv.terrain.new_cells.clamp(4, 256));
                let mut m = make_terrain(n, sz);
                for f in m.faces.iter_mut() {
                    f.m = self.active_mat;
                }
                let id = scene.add_mesh_object("Terrain", m);
                if let Some(o) = scene.obj_mut(id) {
                    o.pos = [0.0, self.work_y, 0.0];
                    o.collision = Collision::Trimesh;
                    o.terrain = Some(TerrainInfo { n, size: sz });
                }
                self.sel.set_objs(vec![id], scene);
                self.commit(scene, "new terrain");
            }
        });
    }
    pub(super) fn terrain_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, _cx: &mut TabCtx) {
        let Some(id) = self.sel.active() else { return };
        let Some(t) = scene.obj(id).and_then(|o| o.terrain.clone()) else { return };
        crate::theme::section(ui, "Terrain");
        ui.label(
            egui::RichText::new(format!("{} m, {} x {} cells. Sculpt with the Terrain tool (Shift+T)", t.size, t.n, t.n))
                .small()
                .color(crate::theme::TEXT_MUTED),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("hills");
            ui.add(crate::theme::drag_value(&mut self.lv.terrain.hills).speed(0.1).range(0.0..=200.0).suffix(" m"));
            if crate::theme::btn(ui, "Make hills")
                .on_hover_text("Replaces the heights with rolling hills (new pattern each time)")
                .clicked()
            {
                let amp = self.lv.terrain.hills;
                let seed = (self.lv.scatter.rnd_seed() * 1000.0) as u32;
                let o = scene.obj_mut(id).unwrap();
                let f = 3.0 / t.size;
                for p in o.mesh_mut().verts.iter_mut() {
                    p[1] = fbm(p[0] * f, p[2] * f, seed) * amp * 2.0;
                }
                scene.touch();
                self.commit(scene, "terrain hills");
            }
            if crate::theme::btn(ui, "Flatten all").clicked() {
                let o = scene.obj_mut(id).unwrap();
                for p in o.mesh_mut().verts.iter_mut() {
                    p[1] = 0.0;
                }
                scene.touch();
                self.commit(scene, "flatten terrain");
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn scatter_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        let src = self.lv.scatter.source.filter(|s| scene.obj(*s).is_some());
        let srcname = src.and_then(|s| scene.obj(s)).map(|o| o.name.clone()).unwrap_or_default();
        let hit = ptr.and_then(|p| {
            let ray = self.ray(rect, p);
            let (w, v) = (scene.world_matrices(), scene.effective_visible());
            let sn = srcname.clone();
            self.picker.pick(scene, &w, &v, ray.0, ray.1, &move |o: &Object| o.props.get("scatter_of").is_none() && o.name != sn)
        });
        let r = self.lv.scatter.radius;
        if let Some(h) = &hit {
            let u = h.normal.any_orthonormal_vector();
            let v2 = h.normal.cross(u);
            let pts: Vec<Vec3> = (0..=32)
                .map(|k| {
                    let a = k as f32 / 32.0 * std::f32::consts::TAU;
                    h.point + (u * a.cos() + v2 * a.sin()) * r + h.normal * 0.05
                })
                .collect();
            for w in pts.windows(2) {
                helpers::line(
                    &mut self.transient.lines_top,
                    w[0],
                    w[1],
                    if mods.shift { [1.0, 0.4, 0.3, 0.9] } else { [0.5, 1.0, 0.5, 0.9] },
                );
            }
        }
        if src.is_none() {
            self.hud = "Scatter: select the object to scatter (a rock, a tuft of grass...) and press Use selected above".into();
            return;
        }
        if pressed && hovered {
            self.painting = true;
            self.lv.scatter.last = None;
        }
        if self.painting && down {
            if let Some(h) = hit {
                let far = self.lv.scatter.last.is_none_or(|l| l.distance(h.point) > r * 0.6);
                if far {
                    self.lv.scatter.last = Some(h.point);
                    if mods.shift {
                        let w = scene.world_matrices();
                        let gone: HashSet<ObjId> = scene
                            .objects
                            .iter()
                            .enumerate()
                            .filter(|(i, o)| {
                                o.props.get("scatter_of") == Some(&srcname) && w[*i].transform_point3(Vec3::ZERO).distance(h.point) <= r
                            })
                            .map(|(_, o)| o.id)
                            .collect();
                        if !gone.is_empty() {
                            scene.delete_objects(&gone);
                        }
                    } else {
                        self.scatter_dab(scene, src.unwrap(), &srcname, h.point, h.normal);
                    }
                }
            }
        }
        if released && self.painting {
            self.painting = false;
            self.commit(scene, "scatter");
        }
        self.hud = format!("Scatter {srcname}: drag over surfaces, Shift erases");
    }
    fn scatter_dab(&mut self, scene: &mut BuildScene, src: ObjId, srcname: &str, at: Vec3, n: Vec3) {
        let Some(base) = scene.obj(src).cloned() else { return };
        let (w, v) = (scene.world_matrices(), scene.effective_visible());
        let group = match scene
            .objects
            .iter()
            .find(|o| o.kind == ObjKind::Empty && o.props.get("scatter_group").map(|s| s.as_str()) == Some(srcname))
        {
            Some(g) => g.id,
            None => {
                let g = scene.add_object(&format!("Scatter {srcname}"), ObjKind::Empty);
                if let Some(o) = scene.obj_mut(g) {
                    o.props.insert("scatter_group".into(), srcname.into());
                }
                g
            }
        };
        let u = n.any_orthonormal_vector();
        let v2 = n.cross(u);
        let r = self.lv.scatter.radius;
        let sn = srcname.to_string();
        for _ in 0..self.lv.scatter.count.max(1) {
            let (a, d) = (self.lv.scatter.rnd() * std::f32::consts::TAU, self.lv.scatter.rnd().sqrt() * r);
            let p = at + (u * a.cos() + v2 * a.sin()) * d;
            let s2 = sn.clone();
            let Some(h) =
                self.picker.pick(scene, &w, &v, p + n * 3.0, -n, &move |o: &Object| o.props.get("scatter_of").is_none() && o.name != s2)
            else {
                continue;
            };
            let (lo, hi) = self.lv.scatter.scale;
            let s = lo + (hi - lo) * self.lv.scatter.rnd();
            let yaw = Quat::from_rotation_y(self.lv.scatter.rnd() * std::f32::consts::TAU);
            let q = if self.lv.scatter.align { Quat::from_rotation_arc(Vec3::Y, h.normal) * yaw } else { yaw };
            let id = scene.alloc_obj_id();
            let mut c = base.clone();
            c.id = id;
            c.name = scene.unique_name(&base.name, None);
            c.parent = Some(group);
            c.props.insert("scatter_of".into(), srcname.into());
            c.visible = true;
            c.rev = next_gen();
            c.layer = base.layer;
            c.set_local(Mat4::from_scale_rotation_translation(Vec3::from(base.scl) * s, q, h.point));
            scene.objects.push(c);
        }
        scene.reindex();
        scene.touch();
    }
    pub(super) fn scatter_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Scatter").strong());
            let name = self.lv.scatter.source.and_then(|s| scene.obj(s)).map(|o| o.name.clone());
            ui.label(name.clone().unwrap_or_else(|| "nothing picked".into()));
            if crate::theme::btn(ui, "Use selected").on_hover_text("The selected object is what gets scattered").clicked() {
                self.lv.scatter.source = self.sel.active();
            }
            ui.separator();
            ui.label("size");
            ui.add(crate::theme::drag_value(&mut self.lv.scatter.radius).speed(0.1).range(0.2..=100.0).suffix(" m"));
            ui.label("per dab");
            ui.add(crate::theme::drag_value(&mut self.lv.scatter.count).range(1..=50));
            ui.label("scale");
            ui.add(crate::theme::drag_value(&mut self.lv.scatter.scale.0).speed(0.01).range(0.05..=10.0));
            ui.add(crate::theme::drag_value(&mut self.lv.scatter.scale.1).speed(0.01).range(0.05..=10.0));
            crate::forge_ui::toggle(ui, &mut self.lv.scatter.align, "Lean with the slope", "");
        });
    }

    pub(super) fn add_decal(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, pl: &ops::Place) -> bool {
        let Some(tex) = self.active_mat.and_then(|m| scene.mat(m)).and_then(|m| m.tex) else {
            crate::modules::notify_brief("Pick a texture in the Textures shelf first: the decal uses it");
            return false;
        };
        let (tw, th, tname) = cx.shared.texture(tex).map(|t| (t.w, t.h, t.name.clone())).unwrap_or((64, 64, "decal".into()));
        let mat = match scene.materials.iter().find(|m| m.tex == Some(tex) && m.name.ends_with("_decal")) {
            Some(m) => m.id,
            None => {
                let id = scene.new_material(&format!("{tname}_decal"), Some(tex));
                if let Some(m) = scene.mat_mut(id) {
                    m.alpha = AlphaMode::Blend;
                    m.double_sided = true;
                }
                id
            }
        };
        let (w, h) = (1.0f32, th as f32 / tw.max(1) as f32);
        let mut m = EMesh::default();
        m.verts = vec![[-w * 0.5, 0.0, h * 0.5], [w * 0.5, 0.0, h * 0.5], [w * 0.5, 0.0, -h * 0.5], [-w * 0.5, 0.0, -h * 0.5]];
        let mut f = Face::new(vec![0, 3, 2, 1], Some(mat));
        f.uv = vec![[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        f.tx.auto = false;
        m.faces.push(f);
        let n = self.lv.drop_normal.unwrap_or(Vec3::Y).normalize_or_zero();
        let n = if n == Vec3::ZERO { Vec3::Y } else { n };
        let id = scene.add_mesh_object("Decal", m);
        if let Some(o) = scene.obj_mut(id) {
            o.props.insert("decal".into(), "1".into());
            o.set_local(Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, n), Vec3::new(pl.x, pl.y, pl.z) + n * 0.01));
        }
        self.sel.mode = Mode::Object;
        self.sel.set_objs(vec![id], scene);
        true
    }

    pub(super) fn level_scene_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, _cx: &mut TabCtx) {
        crate::theme::section(ui, "Gameplay");
        crate::forge_ui::toggle(
            ui,
            &mut self.lv.links_shown,
            "Show all entity links",
            "Lines from triggers and buttons to what they set off (the selected ones always show)",
        );
        let mut nav = scene.nav.is_some();
        let mut ch = false;
        if crate::forge_ui::toggle(
            ui,
            &mut nav,
            "Navigation for AI",
            "Godot: a NavigationRegion3D baked from the level when it starts, for NavigationAgent3D enemies",
        ) {
            scene.nav = if nav { Some(NavOpts::default()) } else { None };
            ch = true;
        }
        if let Some(n) = &mut scene.nav {
            egui::Grid::new("nav_opts").num_columns(2).show(ui, |ui| {
                for (l, v, hi) in [
                    ("Agent radius", &mut n.radius, 5.0),
                    ("Agent height", &mut n.height, 10.0),
                    ("Max slope (deg)", &mut n.slope, 89.0),
                    ("Step up", &mut n.climb, 5.0),
                ] {
                    ui.label(l);
                    if ui.add(crate::theme::drag_value(v).speed(0.01).range(0.0..=hi)).changed() {
                        ch = true;
                    }
                    ui.end_row();
                }
            });
            crate::forge_ui::toggle(
                ui,
                &mut self.lv.walkable,
                "Show walkable ground",
                "Green outlines on collider faces flat enough to walk on",
            );
        }
        if crate::forge_ui::toggle(
            ui,
            &mut scene.bake_gi,
            "Baked lighting",
            "Godot: LightmapGI and lightmap UVs on import; select LightmapGI in Godot and press Bake Lightmaps.",
        ) {
            ch = true;
        }
        if ch {
            self.commit(scene, "level settings");
        }
    }
    pub(super) fn draw_walkable(&mut self, scene: &BuildScene) {
        let Some(nav) = &scene.nav else { return };
        if !self.lv.walkable {
            return;
        }
        let key = (scene.sgen, scene.xgen, (nav.slope * 100.0) as i32);
        if self.lv.walk_cache.0 != key {
            let cs = nav.slope.to_radians().cos();
            let (w, vis) = (scene.world_matrices(), scene.effective_visible());
            let mut out = vec![];
            for (i, o) in scene.objects.iter().enumerate() {
                if !o.is_mesh() || !vis[i] || o.collision == Collision::None || out.len() > 60_000 {
                    continue;
                }
                let nt = w[i].inverse().transpose();
                for f in &o.mesh.faces {
                    if nt.transform_vector3(o.mesh.face_normal(f)).normalize_or_zero().y < cs {
                        continue;
                    }
                    let l = f.v.len();
                    for k in 0..l {
                        out.push((
                            w[i].transform_point3(Vec3::from(o.mesh.verts[f.v[k] as usize])) + Vec3::Y * 0.02,
                            w[i].transform_point3(Vec3::from(o.mesh.verts[f.v[(k + 1) % l] as usize])) + Vec3::Y * 0.02,
                        ));
                    }
                }
            }
            self.lv.walk_cache = (key, out);
        }
        for (a, b) in self.lv.walk_cache.1.clone() {
            helpers::line(&mut self.transient.lines_top, a, b, [0.35, 1.0, 0.45, 0.55]);
        }
    }
}
impl ScatterBrush {
    pub fn rnd_seed(&mut self) -> f32 {
        self.rnd()
    }
}

pub fn godot_extras(scene: &BuildScene, shared: &Shared, res: &str) -> (String, String, usize, Vec<(String, Vec<u8>)>, Vec<String>) {
    let (mut subs, mut nodes, mut n, mut files, mut ext) = (String::new(), String::new(), 0usize, vec![], vec![]);
    let num = |v: f32| format!("{}", (v * 100000.0).round() / 100000.0);
    let (w, vis) = (scene.world_matrices(), scene.effective_visible());
    let mut seen = HashSet::new();
    let mut used: HashSet<String> = HashSet::new();
    for (i, o) in scene.objects.iter().enumerate() {
        if !is_decal(o) || !vis[i] || o.mesh.verts.is_empty() {
            continue;
        }
        let Some(t) = o.mesh.faces.first().and_then(|f| f.m).and_then(|m| scene.mat(m)).and_then(|m| m.tex).and_then(|t| shared.texture(t))
        else {
            continue;
        };
        let rel = format!("textures/{}_decal.png", glb::slug(&t.name));
        let tid = format!("dt_{}", glb::slug(&t.name));
        if seen.insert(rel.clone()) {
            if let Ok(b) = glb::png(t.w, t.h, &t.rgba) {
                files.push((rel.clone(), b));
                files.push((format!("{rel}.import"), glb::png_import(res, &rel).into_bytes()));
            }
            ext.push(format!("[ext_resource type=\"Texture2D\" path=\"{res}/{rel}\" id=\"{tid}\"]"));
        }
        let (mn, mx) = BuildScene::local_bounds(o);
        let (s, q, _) = w[i].to_scale_rotation_translation();
        let size = ((mx - mn) * s).abs();
        let at = w[i].transform_point3((mn + mx) * 0.5);
        let b = glam::Mat3::from_quat(q);
        let (x, y, z) = (b.x_axis, b.y_axis, b.z_axis);
        let basis = [x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z].map(num).join(", ");
        let base = glb::slug(&o.name);
        let (mut nm, mut c) = (base.clone(), 1);
        while !used.insert(nm.clone()) {
            c += 1;
            nm = format!("{base}_{c}");
        }
        nodes += &format!(
            "\n[node name=\"{nm}\" type=\"Decal\" parent=\".\"]\ntransform = Transform3D({basis}, {}, {}, {})\nsize = Vector3({}, 0.5, {})\ntexture_albedo = ExtResource(\"{tid}\")\n",
            num(at.x),
            num(at.y),
            num(at.z),
            num(size.x.max(0.01)),
            num(size.z.max(0.01))
        );
    }
    if let Some(nv) = &scene.nav {
        subs += &format!(
            "[sub_resource type=\"NavigationMesh\" id=\"kiln_navmesh\"]\ngeometry_parsed_geometry_type = 1\ngeometry_source_geometry_mode = 1\ngeometry_source_group_name = &\"kiln_nav\"\nagent_radius = {}\nagent_height = {}\nagent_max_slope = {}\nagent_max_climb = {}\n\n",
            num(nv.radius),
            num(nv.height),
            num(nv.slope),
            num(nv.climb)
        );
        n += 1;
        files.push(("kiln_nav.gd".into(), NAV_GD.as_bytes().to_vec()));
        ext.push(format!("[ext_resource type=\"Script\" path=\"{res}/kiln_nav.gd\" id=\"kn\"]"));
        nodes += "\n[node name=\"Navigation\" type=\"NavigationRegion3D\" parent=\".\"]\nnavigation_mesh = SubResource(\"kiln_navmesh\")\nscript = ExtResource(\"kn\")\n";
    }
    if scene.bake_gi {
        nodes += "\n[node name=\"LightmapGI\" type=\"LightmapGI\" parent=\".\"]\n";
    }
    (subs, nodes, n, files, ext)
}
pub const NAV_GD: &str = "extends NavigationRegion3D\n## Kiln: bakes this navigation mesh from the level's colliders when the level starts.\n## For a fixed one, bake it in the editor (Bake NavigationMesh) and remove this script.\n\n\nfunc _ready() -> void:\n\tawait get_tree().process_frame\n\tif navigation_mesh != null and navigation_mesh.get_polygon_count() == 0:\n\t\tbake_navigation_mesh(true)\n";
