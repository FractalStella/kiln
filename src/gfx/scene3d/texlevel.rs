use super::*;
use anyhow::Context as _;
use emesh::{Face, Tx};

#[derive(Default)]
pub struct LevelExt {
    pub tex_q: String,
    pub tex_filter: u8,
    pub recent: Vec<MatId>,
    pub used: (u64, HashMap<MatId, usize>),
    pub tx_clip: Option<(Option<MatId>, Tx)>,
    pub play: Option<super::play::Play>,
    pub check: super::checker::Checker,
    pub clip: super::cliptool::ClipTool,
    pub measure: Vec<Vec3>,
    pub links_shown: bool,
    pub ent_file: Option<(ObjId, &'static str)>,
    pub drop_normal: Option<Vec3>,
    pub walkable: bool,
    pub walk_cache: ((u64, u64, i32), Vec<(Vec3, Vec3)>),
    pub poly: super::shapes::PolyTool,
    pub terrain: super::terrain::TerrainBrush,
    pub scatter: super::terrain::ScatterBrush,
}

impl BuildTab {
    pub(super) fn texture_lock(&mut self, scene: &mut BuildScene) {
        let Some(prev) = self.undo.get(self.undo_idx) else { return };
        let (lock, texel) = (scene.tex_lock, scene.texel);
        let want = |o: &Object| o.is_mesh() && o.mesh.faces.iter().any(|f| f.tx.auto && f.tx.world == lock);
        if !scene.objects.iter().any(|o| want(o)) {
            return;
        }
        let (pw, nw) = (prev.scene.world_matrices(), scene.world_matrices());
        let mut jobs = vec![];
        for (i, o) in scene.objects.iter().enumerate() {
            if !want(o) {
                continue;
            }
            let Some(j) = prev.scene.idx(o.id) else { continue };
            let (a, b) = (pw[j], nw[i]);
            if a == b {
                continue;
            }
            let ((sa, ra, ta), (sb, rb, tb)) = (a.to_scale_rotation_translation(), b.to_scale_rotation_translation());
            if (sa - sb).abs().max_element() > 1e-4 || ra.angle_between(rb) > 1e-4 {
                continue;
            }
            let d = tb - ta;
            if d.length_squared() > 1e-12 {
                jobs.push((o.id, b, d));
            }
        }
        if jobs.is_empty() {
            return;
        }
        for (id, w, d) in jobs {
            let Some(o) = scene.obj_mut(id) else { continue };
            let scl = o.scl;
            let nt = w.inverse().transpose();
            let dl = w.inverse().transform_vector3(d);
            let m = o.mesh_mut();
            for fi in 0..m.faces.len() {
                let f = &m.faces[fi];
                if !f.tx.auto || f.tx.world != lock {
                    continue;
                }
                let n = m.face_normal(f);
                let (ns, dd) = if f.tx.world {
                    (nt.transform_vector3(n).try_normalize().unwrap_or(Vec3::Y), d)
                } else {
                    let s = |k: usize| if scl[k] == 0.0 { 1.0 } else { scl[k] };
                    (
                        Vec3::new(n.x / s(0), n.y / s(1), n.z / s(2)).try_normalize().unwrap_or(Vec3::Y),
                        Vec3::new(dl.x * scl[0], dl.y * scl[1], dl.z * scl[2]),
                    )
                };
                let (du, dv) = emesh::tx_shift(ns, &f.tx, dd, texel);
                let g = &mut m.faces[fi];
                g.tx.ox -= du;
                g.tx.oy -= dv;
            }
        }
        scene.touch();
    }

    pub(super) fn uv_extras(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, f0: &Face) {
        let s = self.sel.clone();
        let size =
            f0.m.and_then(|m| scene.mat(m)).and_then(|m| m.tex).and_then(|t| cx.shared.texture(t)).map(|t| (t.w, t.h)).unwrap_or((64, 64));
        ui.horizontal_wrapped(|ui| {
            ui.label("align");
            let mut w = f0.tx.world;
            if crate::theme::segmented(
                ui,
                &mut w,
                &[
                    (false, "Object", "The texture rides along with the brush (object-aligned)"),
                    (true, "World", "Projected from world positions: touching brushes line up without seams"),
                ],
            ) {
                self.run(scene, |sc, _| {
                    ops::edit_tx(sc, &s, "texture alignment", move |f| {
                        f.tx.world = w;
                        f.tx.auto = true;
                    })
                });
            }
        });
        let step = if ui.input(|i| i.modifiers.shift) { 1.0 } else { (size.0.min(size.1) as f32 / 8.0).max(1.0) };
        ui.horizontal_wrapped(|ui| {
            ui.label("move").on_hover_text(format!("Slide the texture {step} texels (Shift: 1 texel)"));
            for (l, dx, dy) in [("Left", 1.0, 0.0), ("Right", -1.0, 0.0), ("Up", 0.0, 1.0), ("Down", 0.0, -1.0)] {
                if crate::theme::small(ui, l).clicked() {
                    self.run(scene, |sc, _| {
                        ops::edit_tx(sc, &s, "nudge texture", move |f| {
                            f.tx.ox += dx * step;
                            f.tx.oy += dy * step;
                            f.tx.auto = true;
                        })
                    });
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("turn");
            for (l, a) in [("-15", -15.0f32), ("+15", 15.0), ("-90", -90.0), ("+90", 90.0)] {
                if crate::theme::small(ui, l).on_hover_text("Rotate the texture (degrees)").clicked() {
                    self.run(scene, |sc, _| {
                        ops::edit_tx(sc, &s, "rotate texture", move |f| {
                            f.tx.rot = (f.tx.rot + a).rem_euclid(360.0);
                            f.tx.auto = true;
                        })
                    });
                }
            }
            ui.label("size");
            for (l, k) in [("x2", 2.0f32), ("/2", 0.5)] {
                if crate::theme::small(ui, l).on_hover_text("Make the texture bigger or smaller on the face").clicked() {
                    self.run(scene, |sc, _| {
                        ops::edit_tx(sc, &s, "scale texture", move |f| {
                            f.tx.sx *= k;
                            f.tx.sy *= k;
                            f.tx.auto = true;
                        })
                    });
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn_any(ui, if f0.tx.world { "Snap to world grid" } else { "Zero offset" }).on_hover_text("Offset back to 0: world-aligned faces then start on the world grid").clicked() { self.run(scene, |sc, _| ops::edit_tx(sc, &s, "texture offset", |f| { f.tx.ox = 0.0; f.tx.oy = 0.0; f.tx.auto = true; })); }
            if crate::theme::btn(ui, "Match neighbour").on_hover_text("Copy the texture and mapping of the face next to each selected face (also across touching brushes), so it carries on without a seam").clicked() { let r = self.match_neighbour(scene); match r { Ok(n) => { self.commit(scene, "match neighbour"); crate::modules::notify_brief(crate::pl(format!("{n} face(s) matched"))); } Err(e) => crate::modules::notify_brief(format!("{e:#}")) } }
        });
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn_any(ui, "Copy")
                .on_hover_text("Copy this face's texture and mapping (Ctrl+Shift+C; Alt+click with Texture faces)")
                .clicked()
            {
                self.lv.tx_clip = Some((f0.m, f0.tx));
                crate::modules::notify_brief("Texture copied");
            }
            let has = self.lv.tx_clip.is_some();
            if ui
                .add_enabled(has, crate::theme::kit::Button::new("Paste"))
                .on_disabled_hover_text("Copy a face's texture first")
                .on_hover_text("Texture and mapping onto the selected faces (Ctrl+Shift+V; Ctrl+click with Texture faces)")
                .clicked()
            {
                self.paste_mapping(scene, true);
            }
            if ui
                .add_enabled(has, crate::theme::kit::Button::new("Paste mapping"))
                .on_disabled_hover_text("Copy a face's texture first")
                .on_hover_text("Only the offset, scale, turn and alignment: keep each face's texture")
                .clicked()
            {
                self.paste_mapping(scene, false);
            }
        });
    }
    pub(super) fn paste_mapping(&mut self, scene: &mut BuildScene, with_tex: bool) {
        let Some((m, tx)) = self.lv.tx_clip else {
            crate::modules::notify_brief("Nothing copied: Alt+click a face with Texture faces, or Copy in the Texture tab");
            return;
        };
        let s = self.sel.clone();
        self.run(scene, |sc, _| {
            ops::edit_tx(sc, &s, "paste texture", move |f| {
                f.tx = Tx { auto: true, ..tx };
                if with_tex && m.is_some() {
                    f.m = m;
                }
            })
        });
    }
    fn match_neighbour(&mut self, scene: &mut BuildScene) -> anyhow::Result<usize> {
        let (id, fs) = ops::target_faces(scene, &self.sel).context("Select faces of a brush")?;
        let o = scene.obj(id).context("no object")?;
        let m = &*o.mesh;
        let set: HashSet<usize> = fs.iter().copied().collect();
        let et = emesh::EdgeTable::build(m);
        let mut by_edge: HashMap<emesh::Edge, [u32; 2]> = HashMap::new();
        for (k, e) in et.edges.iter().enumerate() {
            by_edge.insert(*e, et.faces[k]);
        }
        let w = scene.world_of(id);
        let q = |p: Vec3| ((p.x * 500.0).round() as i64, (p.y * 500.0).round() as i64, (p.z * 500.0).round() as i64);
        let mut outside: Option<HashMap<((i64, i64, i64), (i64, i64, i64)), (ObjId, usize)>> = None;
        let mut out: Vec<(usize, Option<MatId>, Tx)> = vec![];
        for &fi in &fs {
            let f = &m.faces[fi];
            let n = f.v.len();
            let mut got = None;
            for i in 0..n {
                let e = emesh::edge_key(f.v[i], f.v[(i + 1) % n]);
                if let Some(fa) = by_edge.get(&e) {
                    for &g in fa {
                        if g != u32::MAX && g as usize != fi && !set.contains(&(g as usize)) {
                            let gf = &m.faces[g as usize];
                            got = Some((gf.m, gf.tx));
                            break;
                        }
                    }
                }
                if got.is_some() {
                    break;
                }
            }
            if got.is_none() {
                let map = outside.get_or_insert_with(|| {
                    let (wm, vis) = (scene.world_matrices(), scene.effective_visible());
                    let mut h = HashMap::new();
                    for (k, ob) in scene.objects.iter().enumerate() {
                        if ob.id == id || !ob.is_mesh() || !vis[k] {
                            continue;
                        }
                        for (gi, g) in ob.mesh.faces.iter().enumerate() {
                            let l = g.v.len();
                            for i in 0..l {
                                let (a, b) = (
                                    q(wm[k].transform_point3(Vec3::from(ob.mesh.verts[g.v[i] as usize]))),
                                    q(wm[k].transform_point3(Vec3::from(ob.mesh.verts[g.v[(i + 1) % l] as usize]))),
                                );
                                h.insert(if a < b { (a, b) } else { (b, a) }, (ob.id, gi));
                            }
                        }
                    }
                    h
                });
                for i in 0..n {
                    let (a, b) = (
                        q(w.transform_point3(Vec3::from(m.verts[f.v[i] as usize]))),
                        q(w.transform_point3(Vec3::from(m.verts[f.v[(i + 1) % n] as usize]))),
                    );
                    if let Some(&(oid, gi)) = map.get(&if a < b { (a, b) } else { (b, a) }) {
                        if let Some(g) = scene.obj(oid).and_then(|x| x.mesh.faces.get(gi)) {
                            got = Some((g.m, Tx { world: true, ..g.tx }));
                            break;
                        }
                    }
                }
            }
            if let Some((mt, tx)) = got {
                out.push((fi, mt, Tx { auto: true, ..tx }));
            }
        }
        if out.is_empty() {
            return Err(anyhow::anyhow!("No neighbouring face found (select the faces to fix, not the ones to copy)"));
        }
        let n = out.len();
        let o = scene.obj_mut(id).unwrap();
        let mm = o.mesh_mut();
        for (fi, mt, tx) in out {
            let f = &mut mm.faces[fi];
            f.tx = tx;
            if mt.is_some() {
                f.m = mt;
            }
        }
        scene.touch();
        Ok(n)
    }

    pub(super) fn shelf_filter_ui(&mut self, ui: &mut egui::Ui, scene: &BuildScene) {
        if let Some(a) = self.active_mat {
            if self.lv.recent.first() != Some(&a) {
                self.lv.recent.retain(|x| *x != a);
                self.lv.recent.insert(0, a);
                self.lv.recent.truncate(16);
            }
        }
        if self.lv.used.0 != scene.sgen {
            let mut c: HashMap<MatId, usize> = HashMap::new();
            for o in scene.objects.iter().filter(|o| o.is_mesh()) {
                for f in &o.mesh.faces {
                    if let Some(m) = f.m {
                        *c.entry(m).or_default() += 1;
                    }
                }
            }
            self.lv.used = (scene.sgen, c);
        }
        ui.vertical(|ui| {
            ui.set_width(150.0);
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.lv.tex_q).hint_text("Search textures").desired_width(146.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (k, l, t) in [
                    (0u8, "All", "Every material"),
                    (1, "Used", "Only textures used in this level"),
                    (2, "Recent", "The ones you used last, newest first"),
                    (3, "Starred", "Your starred textures (right-click one: Star)"),
                ] {
                    if crate::theme::kit::selectable_label(ui, self.lv.tex_filter == k, l).on_hover_text(t).clicked() {
                        self.lv.tex_filter = k;
                    }
                }
            });
        });
    }
    pub(super) fn shelf_keep(&self, scene: &BuildScene, id: MatId, name: &str) -> bool {
        let q = self.lv.tex_q.trim().to_lowercase();
        if !q.is_empty() && !name.to_lowercase().contains(&q) {
            return false;
        }
        match self.lv.tex_filter {
            1 => self.lv.used.1.get(&id).copied().unwrap_or(0) > 0,
            2 => self.lv.recent.contains(&id),
            3 => scene.mat(id).is_some_and(|m| m.fav),
            _ => true,
        }
    }
    pub(super) fn uses_of(&self, id: MatId) -> usize {
        self.lv.used.1.get(&id).copied().unwrap_or(0)
    }
    pub(super) fn replace_material(&mut self, scene: &mut BuildScene, from: MatId, to: MatId) -> usize {
        let mut n = 0;
        for o in scene.objects.iter_mut().filter(|o| o.is_mesh()) {
            if o.mesh.faces.iter().any(|f| f.m == Some(from)) {
                for f in o.mesh_mut().faces.iter_mut() {
                    if f.m == Some(from) {
                        f.m = Some(to);
                        n += 1;
                    }
                }
            }
        }
        scene.touch();
        n
    }
}
