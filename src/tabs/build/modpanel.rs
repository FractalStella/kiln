//! The Modifiers tab of the side panel (Blender's wrench tab): Add Modifier menu, one collapsible card per modifier with its
//! settings, eye toggle, and a ⋯ menu (edit-mode / export use, Apply, Duplicate, Move up / down, Remove).
use super::*;
use super::modifiers::{ModKind, Modifier, KINDS};
use egui::RichText;

fn num<N: egui::emath::Numeric>(ui: &mut egui::Ui, label: &str, v: &mut N, speed: f64, range: std::ops::RangeInclusive<N>, suffix: &str, tip: &str) {
    ui.horizontal(|ui| { ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::BONE2))); ui.add(crate::theme::drag_value(v).speed(speed).range(range).suffix(suffix).max_decimals(4)).on_hover_text(tip); });
}
fn axes(ui: &mut egui::Ui, label: &str, a: &mut [bool; 3]) {
    ui.horizontal(|ui| { ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::BONE2))); for (k, l) in ["X", "Y", "Z"].iter().enumerate() { if ui.selectable_label(a[k], *l).clicked() { a[k] = !a[k]; } } });
}
fn vec3(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3], tip: &str) {
    ui.horizontal(|ui| { ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(label).color(crate::theme::BONE2))); for x in v.iter_mut() { ui.add(crate::theme::drag_value(x).speed(0.01).max_decimals(3)).on_hover_text(tip); } });
}

impl BuildTab {
    pub(super) fn modifiers_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            ui.add_space(16.0); ui.vertical_centered(|ui| { ui.label(RichText::new("No mesh selected").strong().color(crate::theme::BONE2)); ui.label(RichText::new("Click a mesh in the view or the outliner: its modifiers show here.").small().color(crate::theme::BONE3)); }); return };
        let mut mods = scene.obj(id).map(|o| o.mods.clone()).unwrap_or_default(); let mut apply: Option<Option<usize>> = None; let mut act: Option<(usize, u8)> = None;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.menu_button(RichText::new("Add Modifier").strong(), |ui| { ui.set_min_width(200.0);
                for g in ["Generate", "Deform", "Normals"] { crate::theme::section(ui, g); for (k, l, _, tip) in KINDS.iter().filter(|x| x.2 == g) { if ui.button(*l).on_hover_text(*tip).clicked() { if let Some(kind) = ModKind::new(k) { mods.push(Modifier::new(kind)); } ui.close(); } } } })
                .response.on_hover_text("Non-destructive: the mesh stays as you modelled it; the view and the export show the result");
            if !mods.is_empty() && ui.button("Apply all").on_hover_text("Bake every modifier shown in the view into the mesh and clear the stack").clicked() { apply = Some(None); }
        });
        if mods.is_empty() { ui.label(RichText::new("A low-poly character usually starts with Mirror (model one half) and Subdivision Surface for a smoother look. Solidify gives cloth thickness.").small().color(crate::theme::BONE3)); }
        let n = mods.len();
        for (i, m) in mods.iter_mut().enumerate() {
            ui.add_space(4.0);
            egui::Frame::new().fill(crate::theme::INK2).corner_radius(6).inner_margin(egui::Margin::same(6)).show(ui, |ui| { ui.set_width(ui.available_width());
                let st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), egui::Id::unique(("kiln_mod", id, i, m.kind.key())), true);
                st.show_header(ui, |ui| {
                    ui.label(RichText::new(m.kind.label()).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::theme::more_menu(ui, "Apply, order, remove", |ui| { ui.set_min_width(190.0);
                            ui.checkbox(&mut m.edit, "Show while editing").on_hover_text("Also shown in edit mode (Tab)");
                            ui.checkbox(&mut m.render, "Use in export").on_hover_text("Off: the export leaves this modifier out");
                            ui.separator();
                            if ui.button("Apply").on_hover_text("Bake it into the mesh (Blender: Ctrl+A over the modifier)").clicked() { act = Some((i, 4)); ui.close(); }
                            if ui.button("Duplicate").clicked() { act = Some((i, 3)); ui.close(); }
                            if ui.add_enabled(i > 0, egui::Button::new("Move up")).clicked() { act = Some((i, 0)); ui.close(); }
                            if ui.add_enabled(i + 1 < n, egui::Button::new("Move down")).clicked() { act = Some((i, 1)); ui.close(); }
                            ui.separator(); if ui.button("Remove").clicked() { act = Some((i, 2)); ui.close(); } });
                        if crate::theme::eye_toggle(ui, m.viewport).on_hover_text("Show in the view").clicked() { m.viewport = !m.viewport; }
                    });
                }).body(|ui| Self::mod_body(ui, &mut m.kind));
            });
        }
        if let Some((i, a)) = act { match a { 0 => mods.swap(i, i - 1), 1 => mods.swap(i, i + 1), 2 => { mods.remove(i); } 3 => { let c = mods[i].clone(); mods.insert(i + 1, c); } _ => apply = Some(Some(i)) } }
        let cur = scene.obj(id).map(|o| &o.mods);
        if cur != Some(&mods) { if let Some(o) = scene.obj_mut(id) { o.mods = mods; } scene.touch(); }
        if let Some(which) = apply { let r = scene.obj_mut(id).map(|o| modifiers::apply(o, which)); match r { Some(Err(e)) => self.toast(e), _ => { scene.touch(); self.sel.clear_sub(); self.sel.touch(); self.commit(scene, "apply modifier"); } } return; }
        // one undo step per finished change (a value drag commits on release)
        let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(id)).map(|o| o.mods.clone());
        let now = scene.obj(id).map(|o| o.mods.clone());
        if saved.is_some() && now.is_some() && saved != now && !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() { self.commit(scene, "modifier"); }
    }
    fn mod_body(ui: &mut egui::Ui, k: &mut ModKind) {
        match k {
            ModKind::Mirror { axis, clip, merge, merge_dist } => { axes(ui, "Axis", axis); ui.checkbox(clip, "Clipping").on_hover_text("Vertices on the mirror plane stay on it while you move them; nothing crosses to the other side");
                ui.horizontal(|ui| { ui.checkbox(merge, "Merge").on_hover_text("Weld the two halves where they meet"); if *merge { ui.add(crate::theme::drag_value(merge_dist).speed(0.0005).range(0.0..=1.0).suffix(" m").max_decimals(4)); } }); }
            ModKind::Subsurf { levels, render_levels, simple } => { num(ui, "Levels view", levels, 0.05, 0..=4, "", "Subdivisions shown in the view (each level has 4x the faces)"); num(ui, "Export", render_levels, 0.05, 0..=5, "", "Subdivisions in the exported model");
                ui.checkbox(simple, "Simple").on_hover_text("Split faces without rounding: keeps the shape, adds detail to paint or deform"); }
            ModKind::Solidify { thickness, offset, even, rim } => { num(ui, "Thickness", thickness, 0.002, -10.0..=10.0, " m", "How thick the shell is");
                ui.horizontal(|ui| { ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Offset").color(crate::theme::BONE2))); ui.add(crate::theme::slider(offset, -1.0..=1.0)).on_hover_text("-1: grows inward, 1: outward, 0: centred on the surface"); });
                ui.checkbox(even, "Even thickness").on_hover_text("Keeps corners as thick as flat parts"); ui.checkbox(rim, "Fill rim").on_hover_text("Close the open edges between the two shells"); }
            ModKind::Bevel { width, angle } => { num(ui, "Width", width, 0.002, 0.0..=10.0, " m", "How far each edge is cut back"); num(ui, "Angle limit", angle, 0.5, 0.0..=180.0, "°", "Only edges sharper than this are rounded"); }
            ModKind::Array { count, rel, constant, merge } => { num(ui, "Count", count, 0.1, 1..=512, "", "How many copies, the original included"); vec3(ui, "Relative", rel, "Offset in multiples of the mesh's own size"); vec3(ui, "Constant", constant, "Extra offset in metres"); ui.checkbox(merge, "Merge touching copies"); }
            ModKind::Decimate { ratio, planar, angle } => { ui.horizontal(|ui| { crate::theme::segmented(ui, planar, &[(false, "Collapse", "Collapse edges until this share of the triangles is left"), (true, "Planar", "Merge faces that lie flat against each other")]); });
                if *planar { num(ui, "Angle", angle, 0.2, 0.0..=90.0, "°", "Faces closer than this are merged") } else { ui.horizontal(|ui| { ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Ratio").color(crate::theme::BONE2))); ui.add(crate::theme::slider(ratio, 0.01..=1.0)).on_hover_text("Share of triangles to keep"); }); } }
            ModKind::Triangulate {} => { ui.label(RichText::new("Every face becomes triangles.").small().color(crate::theme::BONE3)); }
            ModKind::Weld { dist } => num(ui, "Distance", dist, 0.0005, 0.0..=10.0, " m", "Vertices closer than this are merged"),
            ModKind::Smooth { factor, repeat } => { num(ui, "Factor", factor, 0.01, -2.0..=2.0, "", "How far each vertex moves towards its neighbours"); num(ui, "Repeat", repeat, 0.1, 0..=64, "", "How many passes"); }
            ModKind::SmoothByAngle { angle } => num(ui, "Angle", angle, 0.5, 0.0..=180.0, "°", "Faces meeting at a sharper angle keep a hard edge"),
        }
    }
}
