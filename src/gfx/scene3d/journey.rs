use super::*;
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Done,
    Fix,
    Later,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    ApplyScale,
    Outward,
    MergeDoubles,
    DropSlivers,
    Unwrap,
    LayOut,
    GiveMaterial,
    Materials,
    BoneTool,
    Bind,
    FixLoose,
    Weights,
    Animate,
    Export,
}
impl Act {
    pub fn label(self) -> &'static str {
        match self {
            Act::ApplyScale => "Apply scale",
            Act::Outward => "Face outward",
            Act::MergeDoubles => "Merge doubles",
            Act::DropSlivers => "Remove slivers",
            Act::Unwrap => "Unwrap",
            Act::LayOut => "Open UV editor",
            Act::GiveMaterial => "Give it a material",
            Act::Materials => "Open material",
            Act::BoneTool => "Draw bones",
            Act::Bind => "Bind to bones",
            Act::FixLoose => "Weight the loose corners",
            Act::Weights => "Paint weights",
            Act::Animate => "Open Animate",
            Act::Export => "Export…",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Stage {
    pub name: &'static str,
    pub mark: Mark,
    pub notes: Vec<String>,
    pub acts: Vec<Act>,
}
impl Stage {
    fn new(name: &'static str) -> Stage {
        Stage { name, mark: Mark::Done, notes: vec![], acts: vec![] }
    }
    fn problem(&mut self, note: impl Into<String>, act: Act) {
        self.mark = Mark::Fix;
        self.notes.push(note.into());
        if !self.acts.contains(&act) {
            self.acts.push(act);
        }
    }
    fn later(&mut self, note: impl Into<String>, act: Act) {
        if self.mark == Mark::Done {
            self.mark = Mark::Later;
        }
        self.notes.push(note.into());
        if !self.acts.contains(&act) {
            self.acts.push(act);
        }
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn doubles(m: &emesh::EMesh) -> usize {
    let mut seen = HashSet::new();
    m.verts
        .iter()
        .filter(|p| !seen.insert(((p[0] * 10000.0).round() as i64, (p[1] * 10000.0).round() as i64, (p[2] * 10000.0).round() as i64)))
        .count()
}
pub fn slivers(m: &emesh::EMesh) -> usize {
    m.faces.iter().filter(|f| emesh::newell_raw(&m.verts, f).length() < 1e-8).count()
}
pub fn flip_inverted_pieces(m: &mut emesh::EMesh) -> usize {
    let mut root: Vec<usize> = (0..m.verts.len()).collect();
    fn find(r: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while r[i] != i {
            r[i] = r[r[i]];
            i = r[i];
        }
        i
    }
    for f in &m.faces {
        for &v in f.v.iter().skip(1) {
            let (a, b) = (find(&mut root, f.v[0] as usize), find(&mut root, v as usize));
            root[a] = b;
        }
    }
    let mut volume: HashMap<usize, f32> = HashMap::new();
    let mut users: HashMap<emesh::Edge, u32> = HashMap::new();
    let mut piece_of = vec![0usize; m.faces.len()];
    for (fi, f) in m.faces.iter().enumerate() {
        let k = find(&mut root, f.v[0] as usize);
        piece_of[fi] = k;
        let p: Vec<Vec3> = f.v.iter().map(|&i| Vec3::from(m.verts[i as usize])).collect();
        for i in 1..p.len().saturating_sub(1) {
            *volume.entry(k).or_default() += p[0].dot(p[i].cross(p[i + 1])) / 6.0;
        }
        for j in 0..f.v.len() {
            *users.entry(emesh::edge_key(f.v[j], f.v[(j + 1) % f.v.len()])).or_default() += 1;
        }
    }
    let open: std::collections::HashSet<usize> = m
        .faces
        .iter()
        .enumerate()
        .filter(|(_, f)| (0..f.v.len()).any(|j| users.get(&emesh::edge_key(f.v[j], f.v[(j + 1) % f.v.len()])) != Some(&2)))
        .map(|(fi, _)| piece_of[fi])
        .collect();
    let bad: Vec<usize> =
        (0..m.faces.len()).filter(|fi| !open.contains(&piece_of[*fi]) && volume.get(&piece_of[*fi]).is_some_and(|v| *v < -1e-6)).collect();
    if !bad.is_empty() {
        emesh::flip_faces(m, &bad);
    }
    bad.len()
}
pub fn inside_out(m: &emesh::EMesh) -> bool {
    let mut users: HashMap<emesh::Edge, u32> = HashMap::new();
    for f in &m.faces {
        for k in 0..f.v.len() {
            *users.entry(emesh::edge_key(f.v[k], f.v[(k + 1) % f.v.len()])).or_default() += 1;
        }
    }
    if m.faces.len() < 4 || users.values().any(|n| *n != 2) {
        return false;
    }
    m.triangles()
        .iter()
        .map(|t| {
            let p = |i: u32| Vec3::from(m.verts[i as usize]);
            p(t.1).dot(p(t.2).cross(p(t.3)))
        })
        .sum::<f32>()
        < -1e-6
}

pub fn check(scene: &BuildScene, id: ObjId) -> Option<Vec<Stage>> {
    let o = scene.obj(id).filter(|o| o.is_mesh())?;
    let m = &o.mesh;

    let mut shape = Stage::new("Shape");
    if m.faces.is_empty() {
        shape.mark = Mark::Fix;
        shape.notes.push("There are no faces yet".into());
    }
    let s = o.scl;
    if (s[0] - s[1]).abs() > 1e-4 || (s[1] - s[2]).abs() > 1e-4 || s.iter().any(|v| *v < 0.0) {
        shape.problem("The scale is uneven or flipped, which bends bevels and bones", Act::ApplyScale);
    }
    if inside_out(m) {
        shape.problem("The faces point inwards, so it will look hollow in the game", Act::Outward);
    }
    let twice = doubles(m);
    if twice > 0 {
        shape.problem(format!("{} sit on top of another", count(twice, "corner", "corners")), Act::MergeDoubles);
    }
    let thin = slivers(m);
    if thin > 0 {
        shape.problem(format!("{} with no area", count(thin, "face", "faces")), Act::DropSlivers);
    }
    if shape.mark == Mark::Done {
        shape.notes.push(format!("{} triangles", m.tri_count()));
    }

    let mut uvs = Stage::new("UVs");
    let laid = m.faces.iter().filter(|f| !f.tx.auto).count();
    let painted = m.faces.iter().filter_map(|f| f.m).filter_map(|i| scene.mat(i)).any(|mat| mat.tex.is_some());
    if laid == 0 {
        uvs.later(
            if painted {
                "Textures are placed automatically. Unwrap to paint exact spots"
            } else {
                "Not unwrapped. Tiling textures work without it"
            },
            Act::Unwrap,
        );
    } else if laid < m.faces.len() {
        uvs.later(format!("{} still placed automatically", count(m.faces.len() - laid, "face", "faces")), Act::LayOut);
    } else {
        uvs.notes.push(format!("{}", count(unwrap::uv_islands(m, &(0..m.faces.len()).collect::<Vec<_>>()).len(), "island", "islands")));
        uvs.acts.push(Act::LayOut);
    }

    let mut look = Stage::new("Material");
    let bare = m.faces.iter().filter(|f| f.m.is_none_or(|i| scene.mat(i).is_none())).count();
    if bare == m.faces.len() && !m.faces.is_empty() {
        look.later("No material yet", Act::GiveMaterial);
    } else if bare > 0 {
        look.problem(format!("{} no material", count(bare, "face has", "faces have")), Act::GiveMaterial);
    } else {
        let mut used: Vec<MatId> = m.faces.iter().filter_map(|f| f.m).collect();
        used.sort_unstable();
        used.dedup();
        look.notes.push(count(used.len(), "material", "materials"));
        look.acts.push(Act::Materials);
    }

    let mut rig = Stage::new("Rig");
    let bones = scene.objects.iter().filter(|b| b.kind == ObjKind::Bone).count();
    match o.valid_skin() {
        Some(skin) => {
            let loose = skin.w.iter().filter(|w| w.iter().sum::<f32>() < 0.5).count();
            if loose > 0 {
                rig.problem(format!("{} no bone and will stay behind", count(loose, "corner follows", "corners follow")), Act::FixLoose);
            }
            let gone = skin.joints.iter().filter(|j| scene.obj(**j).is_none()).count();
            if gone > 0 {
                rig.problem(format!("{} deleted", count(gone, "bone was", "bones were")), Act::Bind);
            }
            if rig.mark == Mark::Done {
                rig.notes.push(format!("Moves with {}", count(skin.joints.len(), "bone", "bones")));
            }
            rig.acts.push(Act::Weights);
        }
        None if o.skin.is_some() => rig.problem("The mesh changed and the weights no longer fit", Act::Bind),
        None if bones > 0 => rig.later("There are bones, but this mesh is not bound to them", Act::Bind),
        None => rig.later("Static. Draw bones if it should bend", Act::BoneTool),
    }

    let mut motion = Stage::new("Motion");
    let mut moved: HashSet<ObjId> = [id].into();
    if let Some(skin) = o.valid_skin() {
        moved.extend(skin.joints.iter().copied());
    }
    let mut up = o.parent;
    let mut guard = 0;
    while let Some(p) = up {
        moved.insert(p);
        up = scene.obj(p).and_then(|o| o.parent);
        guard += 1;
        if guard > 64 {
            break;
        }
    }
    let clips: Vec<&str> = scene.anims.iter().filter(|a| a.tracks.keys().any(|k| moved.contains(k))).map(|a| a.name.as_str()).collect();
    if clips.is_empty() {
        motion.later("No animation yet", Act::Animate);
    } else {
        motion.notes.push(clips.join(", "));
        motion.acts.push(Act::Animate);
    }

    let mut out = Stage::new("Game");
    match &scene.godot_dir {
        Some(d) => {
            out.notes.push(format!(
                "{} {}",
                if scene.godot_sync { "Updates on save in" } else { "Last exported to" },
                d.file_name().map_or_else(|| d.display().to_string(), |n| n.to_string_lossy().into_owned())
            ));
            out.acts.push(Act::Export);
        }
        None => out.later("Not exported yet. In a Forge project, saving sends it to the game", Act::Export),
    }

    Some(vec![shape, uvs, look, rig, motion, out])
}

#[derive(Default)]
pub struct JourneyState {
    pub open: Option<usize>,
    key: (u64, u64, ObjId),
    stages: Vec<Stage>,
}

impl BuildTab {
    pub(super) fn journey_strip(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        if self.kind != Kind::Model {
            return;
        }
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            self.journey.open = None;
            return;
        };
        let key = (scene.sgen, scene.obj(id).map_or(0, |o| o.rev), id);
        if self.journey.key != key || self.journey.stages.is_empty() {
            self.journey.stages = check(scene, id).unwrap_or_default();
            self.journey.key = key;
        }
        let stages = self.journey.stages.clone();
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
            ui.spacing_mut().button_padding = egui::vec2(4.0, 2.0);
            for (k, s) in stages.iter().enumerate() {
                let colour = if self.journey.open == Some(k) {
                    crate::theme::TEXT
                } else {
                    match s.mark {
                        Mark::Done => crate::theme::SUCCESS,
                        Mark::Fix => crate::theme::WARNING,
                        Mark::Later => crate::theme::TEXT_MUTED,
                    }
                };
                let glyph = match s.mark {
                    Mark::Done => "●",
                    Mark::Fix => "▲",
                    Mark::Later => "○",
                };
                let mut text = egui::text::LayoutJob::default();
                text.append(
                    glyph,
                    0.0,
                    egui::TextFormat {
                        color: colour,
                        font_id: egui::FontId::proportional(crate::theme::text::SMALL),
                        ..Default::default()
                    },
                );
                text.append(
                    s.name,
                    3.0,
                    egui::TextFormat {
                        color: if self.journey.open == Some(k) { crate::theme::TEXT } else { crate::theme::TEXT_SECONDARY },
                        font_id: egui::FontId::proportional(crate::theme::text::SMALL),
                        ..Default::default()
                    },
                );
                if ui
                    .add(crate::theme::kit::Button::selectable(self.journey.open == Some(k), text))
                    .on_hover_text(s.notes.join("\n"))
                    .clicked()
                {
                    picked = Some(k);
                }
            }
        });
        if let Some(k) = picked {
            self.journey.open = if self.journey.open == Some(k) { None } else { Some(k) };
        }
        let Some(stage) = self.journey.open.and_then(|k| stages.get(k)) else { return };
        let mut chosen = None;
        egui::Frame::new().fill(crate::theme::DOCK).corner_radius(6.0).inner_margin(6.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for note in &stage.notes {
                ui.add(egui::Label::new(egui::RichText::new(note).small()).wrap());
            }
            if !stage.acts.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for a in &stage.acts {
                        if crate::theme::kit::small_button(ui, a.label()).clicked() {
                            chosen = Some(*a);
                        }
                    }
                });
            }
        });
        if let Some(a) = chosen {
            let ctx = ui.ctx().clone();
            self.journey_act(&ctx, scene, id, a);
        }
        ui.add_space(2.0);
    }

    pub(super) fn journey_act(&mut self, ctx: &egui::Context, scene: &mut BuildScene, id: ObjId, act: Act) {
        if !self.sel.objs.contains(&id) {
            self.sel.set_objs(vec![id], scene);
        }
        let only = Sel { objs: vec![id], ..Sel::default() };
        match act {
            Act::ApplyScale => self.run(scene, |s, _| model_keys::apply_transform(s, &[id], false, false, true)),
            Act::Outward => self.run(scene, |s, _| {
                let o = s.obj_mut(id).ok_or("That mesh is gone").map_err(anyhow::Error::msg)?;
                meshtools::recalc_normals(o.mesh_mut());
                s.touch();
                Ok("face outward")
            }),
            Act::MergeDoubles => self.run(scene, |s, _| {
                let o = s.obj_mut(id).ok_or("That mesh is gone").map_err(anyhow::Error::msg)?;
                emesh::merge_verts(o.mesh_mut(), 0.0002, None);
                o.fix_morphs();
                s.touch();
                Ok("merge doubles")
            }),
            Act::DropSlivers => self.run(scene, |s, _| {
                let o = s.obj_mut(id).ok_or("That mesh is gone").map_err(anyhow::Error::msg)?;
                let thin: HashSet<usize> = o
                    .mesh
                    .faces
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| emesh::newell_raw(&o.mesh.verts, f).length() < 1e-8)
                    .map(|x| x.0)
                    .collect();
                emesh::delete_faces(o.mesh_mut(), &thin);
                o.fix_morphs();
                s.touch();
                Ok("remove slivers")
            }),
            Act::Unwrap => {
                self.run(scene, |s, _| {
                    let o = s.obj_mut(id).ok_or("That mesh is gone").map_err(anyhow::Error::msg)?;
                    let all: Vec<usize> = (0..o.mesh.faces.len()).collect();
                    unwrap::unwrap(o.mesh_mut(), &all, 0.005).map_err(anyhow::Error::msg)?;
                    s.touch();
                    Ok("unwrap")
                });
                self.uv.open = true;
            }
            Act::LayOut => self.uv.open = true,
            Act::GiveMaterial => {
                let have = self.active_mat.filter(|m| scene.mat(*m).is_some()).or_else(|| scene.materials.first().map(|m| m.id));
                let mat = have.unwrap_or_else(|| scene.new_material("material", None));
                let known: HashSet<MatId> = scene.materials.iter().map(|m| m.id).collect();
                if let Some(o) = scene.obj_mut(id) {
                    for f in o.mesh_mut().faces.iter_mut() {
                        if f.m.is_none_or(|i| !known.contains(&i)) {
                            f.m = Some(mat);
                        }
                    }
                }
                self.active_mat = Some(mat);
                self.want_panel = Some(super::docks::LOOK);
                scene.touch();
                self.commit(scene, "give material");
            }
            Act::Materials => self.want_panel = Some(super::docks::LOOK),
            Act::BoneTool => self.set_tool(Tool::Bone),
            Act::Bind => self.run(scene, |s, _| ops::auto_skin(s, &only)),
            Act::FixLoose => self.run(scene, |s, _| {
                let before = s.obj(id).and_then(|o| o.skin.clone()).ok_or("Not bound").map_err(anyhow::Error::msg)?;
                ops::auto_skin(s, &only)?;
                let o = s.obj_mut(id).ok_or("That mesh is gone").map_err(anyhow::Error::msg)?;
                if let Some(now) = o.skin.clone() {
                    if now.joints == before.joints && now.j.len() == before.j.len() {
                        let mut kept = before.clone();
                        for i in 0..kept.w.len() {
                            if kept.w[i].iter().sum::<f32>() < 0.5 {
                                kept.j[i] = now.j[i];
                                kept.w[i] = now.w[i];
                            }
                        }
                        o.skin = Some(kept);
                    }
                }
                s.touch();
                Ok("weight loose corners")
            }),
            Act::Weights => {
                self.set_mode(scene, Mode::Object);
                self.set_tool(Tool::Weights);
                self.want_panel = Some(super::docks::OBJECT);
            }
            Act::Animate => self.pending = Some("animate".into()),
            Act::Export => {
                self.export_asked = true;
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/journey/tests.rs"]
mod tests;
