use super::modifiers::{KINDS, ModKind, Modifier};
use super::*;
use egui::RichText;

fn num<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut N,
    speed: f64,
    range: std::ops::RangeInclusive<N>,
    suffix: &str,
    tip: &str,
) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::TEXT_SECONDARY)));
        ui.add(crate::theme::drag_value(v).speed(speed).range(range).suffix(suffix).max_decimals(4)).on_hover_text(tip);
    });
}
fn axes(ui: &mut egui::Ui, label: &str, a: &mut [bool; 3]) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::TEXT_SECONDARY)));
        let z_up = super::model_keys::z_up(ui);
        for shown in 0..3 {
            let (k, _, l) = super::model_keys::shown_axis(z_up, shown);
            if crate::theme::kit::selectable_label(ui, a[k], l).clicked() {
                a[k] = !a[k];
            }
        }
    });
}
fn self_problem(g: &super::graph::Graph) -> Option<String> {
    let end = g.output_node(&super::geonodes::BOOK)?;
    g.source(end, 0).is_none().then(|| "Nothing is wired into Result, so the mesh is unchanged".to_string())
}
fn pick_axis(ui: &mut egui::Ui, label: &str, axis: &mut u8) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::TEXT_SECONDARY)));
        let up = super::model_keys::z_up(ui);
        for k in if up { [0u8, 2, 1] } else { [0u8, 1, 2] } {
            crate::theme::kit::selectable_value(ui, axis, k, super::model_keys::axis_name(up, k as usize));
        }
    });
}
fn vec3(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3], tip: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::TEXT_SECONDARY)));
        for x in v.iter_mut() {
            ui.add(crate::theme::drag_value(x).speed(0.01).max_decimals(3)).on_hover_text(tip);
        }
    });
}

impl BuildTab {
    pub(super) fn modifiers_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            ui.add_space(12.0);
            crate::forge_ui::empty(ui, "select", "No mesh selected", "Click a mesh in the view or the outliner: its modifiers show here.");
            return;
        };
        let mut open_nodes = None;
        let mut mods = scene.obj(id).map(|o| o.mods.clone()).unwrap_or_default();
        let mut apply: Option<Option<usize>> = None;
        let mut act: Option<(usize, u8)> = None;
        let others: Vec<(ObjId, String, bool)> = scene
            .objects
            .iter()
            .filter(|o| o.id != id && o.kind != ObjKind::Bone)
            .map(|o| (o.id, o.name.clone(), o.lattice.is_some()))
            .collect();
        let groups: Vec<String> = scene.obj(id).map(|o| o.mesh.groups.iter().map(|g| g.name.clone()).collect()).unwrap_or_default();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            crate::theme::kit::menu_button(ui, RichText::new("Add Modifier").strong(), |ui| {
                ui.set_min_width(200.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for g in ["Generate", "Deform", "Normals", "UV"] {
                        crate::theme::section(ui, g);
                        for (k, l, _, tip) in KINDS.iter().filter(|x| x.2 == g) {
                            if crate::theme::btn_any(ui, *l).on_hover_text(*tip).clicked() {
                                if let Some(kind) = ModKind::new(k) {
                                    mods.push(Modifier::new(kind));
                                }
                                ui.close();
                            }
                        }
                    }
                });
            })
            .response
            .on_hover_text("Non-destructive: the mesh stays as you modelled it; the view and the export show the result");
            if !mods.is_empty()
                && crate::theme::btn(ui, "Apply all")
                    .on_hover_text("Bake every modifier shown in the view into the mesh and clear the stack")
                    .clicked()
            {
                apply = Some(None);
            }
        });
        let n = mods.len();
        for (i, m) in mods.iter_mut().enumerate() {
            ui.add_space(4.0);
            egui::Frame::new().fill(crate::theme::DOCK).corner_radius(6).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let st = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    egui::Id::unique(("kiln_mod", id, i, m.kind.key())),
                    true,
                );
                st.show_header(ui, |ui| {
                    ui.label(RichText::new(m.kind.label()).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::theme::more_menu(ui, "Apply, order, remove", |ui| {
                            ui.set_min_width(190.0);
                            crate::forge_ui::toggle(ui, &mut m.edit, "Show while editing", "Also shown in edit mode (Tab)");
                            crate::forge_ui::toggle(ui, &mut m.render, "Use in export", "Off: the export leaves this modifier out");
                            ui.separator();
                            if crate::theme::btn(ui, "Apply").on_hover_text("Bake it into the mesh (Ctrl+A over the modifier)").clicked() {
                                act = Some((i, 4));
                                ui.close();
                            }
                            if crate::theme::btn(ui, "Duplicate").clicked() {
                                act = Some((i, 3));
                                ui.close();
                            }
                            if ui
                                .add_enabled(i > 0, crate::theme::kit::Button::new("Move up"))
                                .on_disabled_hover_text("Already first")
                                .clicked()
                            {
                                act = Some((i, 0));
                                ui.close();
                            }
                            if ui
                                .add_enabled(i + 1 < n, crate::theme::kit::Button::new("Move down"))
                                .on_disabled_hover_text("Already last")
                                .clicked()
                            {
                                act = Some((i, 1));
                                ui.close();
                            }
                            ui.separator();
                            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove").color(crate::theme::DANGER)).clicked() {
                                act = Some((i, 2));
                                ui.close();
                            }
                        });
                        if crate::theme::eye_toggle(ui, m.viewport).on_hover_text("Show in the view").clicked() {
                            m.viewport = !m.viewport;
                        }
                    });
                })
                .body(|ui| {
                    Self::mod_links(ui, (i, id), m, &others, &groups);
                    Self::mod_body(ui, &mut m.kind);
                    if matches!(m.kind, ModKind::Nodes {}) {
                        let count = m.graph.as_ref().map_or(0, |g| g.nodes.len());
                        ui.horizontal(|ui| {
                            if crate::theme::btn(ui, "Edit the nodes…").clicked() {
                                if m.graph.is_none() {
                                    m.graph = Some(super::geonodes::starter());
                                }
                                open_nodes = Some(i);
                            }
                            ui.small(format!("{count} node(s)"));
                        });
                        if let Some(why) = m.graph.as_ref().and_then(|g| self_problem(g)) {
                            ui.small(egui::RichText::new(why).color(crate::theme::WARNING));
                        }
                    }
                });
            });
        }
        if let Some(i) = open_nodes {
            self.geo_view = Default::default();
            self.geo_view.open = Some((id, i));
        }
        if let Some((i, a)) = act {
            match a {
                0 => mods.swap(i, i - 1),
                1 => mods.swap(i, i + 1),
                2 => {
                    mods.remove(i);
                }
                3 => {
                    let c = mods[i].clone();
                    mods.insert(i + 1, c);
                }
                _ => apply = Some(Some(i)),
            }
        }
        let cur = scene.obj(id).map(|o| &o.mods);
        if cur != Some(&mods) {
            if let Some(o) = scene.obj_mut(id) {
                o.mods = mods;
            }
            scene.touch();
        }
        if let Some(which) = apply {
            let r = scene.obj_mut(id).map(|o| modifiers::apply(o, which));
            match r {
                Some(Err(e)) => self.toast(format!("{e:#}")),
                _ => {
                    scene.touch();
                    self.sel.clear_sub();
                    self.sel.touch();
                    self.commit(scene, "apply modifier");
                }
            }
            return;
        }
        let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(id)).map(|o| o.mods.clone());
        let now = scene.obj(id).map(|o| o.mods.clone());
        if saved.is_some() && now.is_some() && saved != now && !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            self.commit(scene, "modifier");
        }
    }
    fn mod_links(ui: &mut egui::Ui, key: (usize, ObjId), m: &mut Modifier, others: &[(ObjId, String, bool)], groups: &[String]) {
        use super::modmore;
        let lattice = matches!(m.kind, ModKind::Lattice { .. });
        for (second, label) in [(false, modmore::wants_target(&m.kind)), (true, modmore::wants_second(&m.kind))] {
            let Some(label) = label else { continue };
            let held = if second { &mut m.target2 } else { &mut m.target };
            let fits: Vec<&(ObjId, String, bool)> = others.iter().filter(|o| !lattice || o.2).collect();
            let shown = held.and_then(|t| others.iter().find(|o| o.0 == t)).map_or("Choose an object", |o| o.1.as_str());
            ui.horizontal(|ui| {
                ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::TEXT_SECONDARY)));
                crate::theme::kit::ComboBox::from_id_salt(("mod_target", key, second)).selected_text(shown).width(130.0).show_ui(
                    ui,
                    |ui| {
                        if crate::theme::kit::selectable_label(ui, held.is_none(), "None").clicked() {
                            *held = None;
                        }
                        for o in &fits {
                            if crate::theme::kit::selectable_label(ui, *held == Some(o.0), &o.1).clicked() {
                                *held = Some(o.0);
                            }
                        }
                        if fits.is_empty() {
                            ui.label(if lattice { "Add a lattice first (Add menu)" } else { "No other objects yet" });
                        }
                    },
                );
            });
        }
        if modmore::takes_group(&m.kind) {
            let mask = matches!(m.kind, ModKind::Mask { .. });
            if groups.is_empty() {
                if mask {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Mask needs a vertex group. Make one in the Object tab.");
                }
                return;
            }
            ui.horizontal(|ui| {
                ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Vertex group").color(crate::theme::TEXT_SECONDARY)));
                crate::theme::kit::ComboBox::from_id_salt(("mod_group", key))
                    .selected_text(if m.group.is_empty() { "Whole mesh" } else { m.group.as_str() })
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        if crate::theme::kit::selectable_label(ui, m.group.is_empty(), "Whole mesh").clicked() {
                            m.group.clear();
                        }
                        for g in groups {
                            if crate::theme::kit::selectable_label(ui, &m.group == g, g).clicked() {
                                m.group = g.clone();
                            }
                        }
                    });
                if !m.group.is_empty() {
                    crate::theme::kit::checkbox(ui, &mut m.invert_group, "Invert");
                }
            });
        }
    }
    fn mod_body(ui: &mut egui::Ui, k: &mut ModKind) {
        match k {
            ModKind::Mirror { axis, clip, merge, merge_dist } => {
                axes(ui, "Axis", axis);
                crate::theme::kit::checkbox(ui, clip, "Clipping")
                    .on_hover_text("Vertices on the mirror plane stay on it while you move them; nothing crosses to the other side");
                ui.horizontal(|ui| {
                    crate::theme::kit::checkbox(ui, merge, "Merge").on_hover_text("Weld the two halves where they meet");
                    if *merge {
                        ui.add(crate::theme::drag_value(merge_dist).speed(0.0005).range(0.0..=1.0).suffix(" m").max_decimals(4));
                    }
                });
            }
            ModKind::Subsurf { levels, render_levels, simple } => {
                num(ui, "Levels view", levels, 0.05, 0..=4, "", "Subdivisions shown in the view (each level has 4x the faces)");
                num(ui, "Export", render_levels, 0.05, 0..=5, "", "Subdivisions in the exported model");
                crate::theme::kit::checkbox(ui, simple, "Simple")
                    .on_hover_text("Split faces without rounding: keeps the shape, adds detail to paint or deform");
            }
            ModKind::Solidify { thickness, offset, even, rim } => {
                num(ui, "Thickness", thickness, 0.002, -10.0..=10.0, " m", "How thick the shell is");
                ui.horizontal(|ui| {
                    ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Offset").color(crate::theme::TEXT_SECONDARY)));
                    ui.add(crate::theme::slider(offset, -1.0..=1.0))
                        .on_hover_text("-1: grows inward, 1: outward, 0: centred on the surface");
                });
                crate::theme::kit::checkbox(ui, even, "Even thickness").on_hover_text("Keeps corners as thick as flat parts");
                crate::theme::kit::checkbox(ui, rim, "Fill rim").on_hover_text("Close the open edges between the two shells");
            }
            ModKind::Bevel { width, angle, by_weight, arc } => {
                num(ui, "Width", width, 0.002, 0.0..=10.0, " m", "How far each edge is cut back");
                crate::theme::kit::checkbox(ui, arc, "Round the corners").on_hover_text("Where two bevels meet, join them with an arc");
                crate::theme::kit::checkbox(ui, by_weight, "Only edges with a bevel weight")
                    .on_hover_text("Set weights in edit mode: Edge menu, Bevel Weight");
                if !*by_weight {
                    num(ui, "Angle limit", angle, 0.5, 0.0..=180.0, "°", "Only edges sharper than this are rounded");
                }
            }
            ModKind::Array { count, rel, constant, merge } => {
                num(ui, "Count", count, 0.1, 1..=512, "", "How many copies, the original included");
                vec3(ui, "Relative", rel, "Offset in multiples of the mesh's own size");
                vec3(ui, "Constant", constant, "Extra offset in metres");
                crate::theme::kit::checkbox(ui, merge, "Merge touching copies");
            }
            ModKind::Decimate { ratio, planar, angle } => {
                ui.horizontal(|ui| {
                    crate::theme::segmented(
                        ui,
                        planar,
                        &[
                            (false, "Collapse", "Collapse edges until this share of the triangles is left"),
                            (true, "Planar", "Merge faces that lie flat against each other"),
                        ],
                    );
                });
                if *planar {
                    num(ui, "Angle", angle, 0.2, 0.0..=90.0, "°", "Faces closer than this are merged")
                } else {
                    ui.horizontal(|ui| {
                        ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Ratio").color(crate::theme::TEXT_SECONDARY)));
                        ui.add(crate::theme::slider(ratio, 0.01..=1.0)).on_hover_text("Share of triangles to keep");
                    });
                }
            }
            ModKind::Triangulate {} => {
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Every face becomes triangles.");
            }
            ModKind::SimpleDeform { mode, angle, factor, axis } => {
                use super::modifiers::Deform;
                ui.horizontal_wrapped(|ui| {
                    for (d, l) in [(Deform::Twist, "Twist"), (Deform::Bend, "Bend"), (Deform::Taper, "Taper"), (Deform::Stretch, "Stretch")]
                    {
                        crate::theme::kit::selectable_value(ui, mode, d, l);
                    }
                });
                if matches!(mode, Deform::Twist | Deform::Bend) {
                    num(ui, "Angle", angle, 1.0, -1440.0..=1440.0, "°", "How far it turns from one end to the other")
                } else {
                    num(ui, "Factor", factor, 0.01, -10.0..=10.0, "", "How strong the change is")
                }
                ui.horizontal(|ui| {
                    ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Axis").color(crate::theme::TEXT_SECONDARY)));
                    let up = super::model_keys::z_up(ui);
                    for k in if up { [0u8, 2, 1] } else { [0u8, 1, 2] } {
                        crate::theme::kit::selectable_value(ui, axis, k, super::model_keys::axis_name(up, k as usize));
                    }
                });
            }
            ModKind::Cast { shape, factor, radius } => {
                use super::modifiers::CastShape;
                ui.horizontal_wrapped(|ui| {
                    for (s, l) in [(CastShape::Sphere, "Sphere"), (CastShape::Cylinder, "Cylinder"), (CastShape::Cuboid, "Cuboid")] {
                        crate::theme::kit::selectable_value(ui, shape, s, l);
                    }
                });
                num(ui, "Factor", factor, 0.01, -2.0..=2.0, "", "How far each point goes towards the shape");
                num(ui, "Radius", radius, 0.01, 0.0..=1000.0, " m", "0 uses the mesh's own size");
            }
            ModKind::Displace { strength, midlevel, size, seed } => {
                num(ui, "Strength", strength, 0.005, -10.0..=10.0, " m", "How far points move");
                num(ui, "Midlevel", midlevel, 0.01, 0.0..=1.0, "", "0.5 moves points both ways, 0 only outward");
                num(ui, "Size", size, 0.01, 0.001..=100.0, " m", "How wide the bumps are");
                num(ui, "Seed", seed, 0.2, 0..=9999, "", "A different random shape");
            }
            ModKind::Wireframe { thickness } => num(ui, "Thickness", thickness, 0.002, 0.001..=10.0, " m", "How thick each bar is"),
            ModKind::Weld { dist } => num(ui, "Distance", dist, 0.0005, 0.0..=10.0, " m", "Vertices closer than this are merged"),
            ModKind::Smooth { factor, repeat } => {
                num(ui, "Factor", factor, 0.01, -2.0..=2.0, "", "How far each vertex moves towards its neighbours");
                num(ui, "Repeat", repeat, 0.1, 0..=64, "", "How many passes");
            }
            ModKind::SmoothByAngle { angle } => {
                num(ui, "Angle", angle, 0.5, 0.0..=180.0, "°", "Faces meeting at a sharper angle keep a hard edge")
            }
            ModKind::Boolean { op } => {
                ui.horizontal_wrapped(|ui| {
                    for (k, l) in ["Difference", "Union", "Intersect"].iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, op, k as u8, *l);
                    }
                });
            }
            ModKind::Screw { angle, screw, steps, iterations, axis } => {
                num(ui, "Angle", angle, 1.0, -3600.0..=3600.0, "°", "How far one turn goes");
                num(ui, "Rise", screw, 0.01, -1000.0..=1000.0, " m", "How far it climbs in one turn");
                num(ui, "Steps", steps, 0.2, 3..=512, "", "How smooth the turn is");
                num(ui, "Turns", iterations, 0.1, 1..=64, "", "How many times it goes round");
                pick_axis(ui, "Axis", axis);
            }
            ModKind::Shrinkwrap { project, offset, axis } => {
                ui.horizontal(|ui| {
                    crate::theme::segmented(
                        ui,
                        project,
                        &[
                            (false, "Nearest point", "Each vertex jumps to the closest spot on the target"),
                            (true, "Along an axis", "Each vertex slides along one axis until it hits the target"),
                        ],
                    );
                });
                if *project {
                    pick_axis(ui, "Axis", axis);
                }
                num(ui, "Offset", offset, 0.002, -100.0..=100.0, " m", "Keep this far above the target");
            }
            ModKind::Lattice { strength } => num(ui, "Strength", strength, 0.01, -2.0..=2.0, "", "How much of the lattice's bend is used"),
            ModKind::Curve { axis } => {
                pick_axis(ui, "Along axis", axis);
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "The path is the target's longest chain of loose edges.");
            }
            ModKind::Remesh { voxel, smooth } => {
                num(ui, "Voxel size", voxel, 0.002, 0.01..=10.0, " m", "Smaller keeps more detail and makes more faces");
                num(ui, "Smooth", smooth, 0.1, 0..=32, "", "Passes that soften the blocks");
            }
            ModKind::Skin { radius, smooth } => {
                num(ui, "Radius", radius, 0.005, 0.005..=10.0, " m", "How thick the tubes are. A vertex group scales it per vertex");
                num(ui, "Smooth", smooth, 0.1, 0..=32, "", "Passes that soften the surface");
            }
            ModKind::Mask { threshold } => num(ui, "Threshold", threshold, 0.01, 0.0..=1.0, "", "Vertices with at least this weight stay"),
            ModKind::Build { factor, random, seed } => {
                ui.horizontal(|ui| {
                    ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Built").color(crate::theme::TEXT_SECONDARY)));
                    ui.add(crate::theme::slider(factor, 0.0..=1.0));
                });
                crate::theme::kit::checkbox(ui, random, "Random order");
                if *random {
                    num(ui, "Seed", seed, 0.2, 0..=9999, "", "A different order");
                }
            }
            ModKind::Wave { height, width, time, speed, axis, radial } => {
                num(ui, "Height", height, 0.005, -100.0..=100.0, " m", "How tall the ripples are");
                num(ui, "Width", width, 0.01, 0.001..=1000.0, " m", "From one crest to the next");
                num(ui, "Time", time, 0.01, -1000.0..=1000.0, " s", "Slide this to move the wave");
                num(ui, "Speed", speed, 0.01, -100.0..=100.0, "", "Waves per second");
                pick_axis(ui, "Moves along", axis);
                crate::theme::kit::checkbox(ui, radial, "Rings from the middle");
            }
            ModKind::Warp { strength, radius } => {
                num(ui, "Strength", strength, 0.01, -2.0..=2.0, "", "How much of the move is applied");
                num(ui, "Radius", radius, 0.01, 0.001..=1000.0, " m", "How far from the From object it reaches");
            }
            ModKind::EdgeSplit { angle, use_sharp } => {
                num(ui, "Angle", angle, 0.5, 0.0..=180.0, "°", "Edges sharper than this are cut apart");
                crate::theme::kit::checkbox(ui, use_sharp, "Also edges marked sharp");
            }
            ModKind::WeightedNormal { weighting, keep_sharp, angle } => {
                ui.horizontal_wrapped(|ui| {
                    for (k, l) in ["Face area", "Corner angle", "Both"].iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, weighting, k as u8, *l);
                    }
                });
                crate::theme::kit::checkbox(ui, keep_sharp, "Keep edges marked sharp");
                num(ui, "Smooth up to", angle, 0.5, 0.0..=180.0, "°", "Sharper edges stay hard");
            }
            ModKind::LaplacianSmooth { factor, repeat, keep_volume } => {
                num(ui, "Factor", factor, 0.01, 0.0..=1.0, "", "How strong each pass is");
                num(ui, "Repeat", repeat, 0.1, 0..=200, "", "How many passes");
                crate::theme::kit::checkbox(ui, keep_volume, "Keep the volume");
            }
            ModKind::CorrectiveSmooth { factor, repeat } => {
                num(ui, "Factor", factor, 0.01, 0.0..=1.0, "", "How much of the correction is used");
                num(ui, "Repeat", repeat, 0.1, 0..=200, "", "How wide a crease it can fix");
            }
            ModKind::Nodes {} => {}
            ModKind::UvProject { scale } => num(ui, "Size", scale, 0.01, 0.001..=1000.0, " m", "How big one copy of the picture is"),
            ModKind::UvWarp { offset, scale, rotation } => {
                ui.horizontal(|ui| {
                    ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Offset").color(crate::theme::TEXT_SECONDARY)));
                    for x in offset.iter_mut() {
                        ui.add(crate::theme::drag_value(x).speed(0.005).max_decimals(3));
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Scale").color(crate::theme::TEXT_SECONDARY)));
                    for x in scale.iter_mut() {
                        ui.add(crate::theme::drag_value(x).speed(0.01).max_decimals(3));
                    }
                });
                num(ui, "Rotation", rotation, 0.5, -360.0..=360.0, "°", "Turns the UVs around the middle of the picture");
            }
        }
    }
}
