use super::text3d::{self, TextShape};
use super::*;

pub(super) fn refresh(o: &mut Object) -> anyhow::Result<()> {
    let Some(shape) = &o.text else { return Ok(()) };
    let material = o.mesh.faces.first().and_then(|f| f.m);
    let font = text3d::font_bytes(&shape.font)?;
    let made = text3d::build(shape, &font, material)?;
    o.mesh = Arc::new(made);
    o.morphs.clear();
    o.skin = None;
    o.rev = model::next_gen();
    Ok(())
}

impl BuildTab {
    pub(super) fn add_text(&mut self, scene: &mut BuildScene, cx: &mut TabCtx) {
        if self.sel.mode != Mode::Object {
            self.set_mode(scene, Mode::Object);
        }
        let name = scene.unique_name("Text", None);
        let id = scene.add_mesh_object(&name, emesh::EMesh::default());
        let material = self.active_mat;
        if let Some(o) = scene.obj_mut(id) {
            o.text = Some(TextShape { align: 1, ..Default::default() });
            o.pos = self.mk.cursor.to_array();
            if let Err(e) = refresh(o) {
                crate::modules::notify_brief(format!("{e:#}"));
            }
            for f in o.mesh_mut().faces.iter_mut() {
                f.m = material;
            }
        }
        let _ = cx;
        scene.touch();
        self.set_tool(Tool::Select);
        self.sel.set_objs(vec![id], scene);
        self.side = SideTab::Edit;
        self.hide_side = false;
        self.commit(scene, "add 3D text");
    }

    pub(super) fn text_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.text.is_some())) else { return };
        let Some(mut shape) = scene.obj(id).and_then(|o| o.text.clone()) else { return };
        crate::theme::section(ui, "3D text");
        let before = shape.clone();
        ui.add(crate::theme::kit::TextEdit::multiline(&mut shape.text).desired_rows(2).desired_width(f32::INFINITY).hint_text("Type here"));
        if self.fonts.is_none()
            && crate::theme::btn(ui, "Choose a font…").on_hover_text("Looks through this project and the fonts on your computer").clicked()
        {
            self.fonts = Some(text3d::find_fonts(crate::workspace::current_folder().as_deref()));
        }
        if let Some(list) = &self.fonts {
            let now =
                if shape.font.is_empty() { "Built in" } else { list.iter().find(|f| f.1 == shape.font).map_or("Custom", |f| f.0.as_str()) };
            ui.horizontal(|ui| {
                ui.add_sized([96.0, 18.0], egui::Label::new("Font"));
                crate::theme::kit::ComboBox::from_id_salt(("text_font", id)).selected_text(now).width(150.0).show_ui(ui, |ui| {
                    if crate::theme::kit::selectable_label(ui, shape.font.is_empty(), "Built in").clicked() {
                        shape.font.clear();
                    }
                    for (label, path) in list {
                        if crate::theme::kit::selectable_label(ui, &shape.font == path, label).clicked() {
                            shape.font = path.clone();
                        }
                    }
                });
            });
        }
        let row = |ui: &mut egui::Ui, label: &str, widget: crate::theme::kit::DragValue<'_>| {
            ui.horizontal(|ui| {
                ui.add_sized([96.0, 18.0], egui::Label::new(label));
                ui.add(widget);
            });
        };
        row(ui, "Size", crate::theme::kit::DragValue::new(&mut shape.size).range(0.01..=1000.0).speed(0.01).suffix(" m"));
        row(
            ui,
            "Depth",
            crate::theme::kit::DragValue::new(&mut shape.extrude).range(0.0..=100.0).speed(0.002).suffix(" m").max_decimals(3),
        );
        row(ui, "Bevel", crate::theme::kit::DragValue::new(&mut shape.bevel).range(0.0..=10.0).speed(0.001).suffix(" m").max_decimals(3));
        row(ui, "Smoothness", crate::theme::kit::DragValue::new(&mut shape.resolution).range(1..=16).speed(0.05));
        row(ui, "Letter gap", crate::theme::kit::DragValue::new(&mut shape.spacing).range(-0.5..=5.0).speed(0.005));
        row(ui, "Line gap", crate::theme::kit::DragValue::new(&mut shape.line).range(0.2..=10.0).speed(0.01));
        ui.horizontal(|ui| {
            ui.add_sized([96.0, 18.0], egui::Label::new("Align"));
            for (k, l) in ["Left", "Middle", "Right"].iter().enumerate() {
                crate::theme::kit::selectable_value(ui, &mut shape.align, k as u8, *l);
            }
        });
        if shape != before {
            let mut failed = None;
            if let Some(o) = scene.obj_mut(id) {
                let old = o.text.replace(shape);
                if let Err(e) = refresh(o) {
                    o.text = old;
                    failed = Some(e);
                }
            }
            if let Some(e) = failed {
                crate::modules::notify_brief(format!("{e:#}"));
            }
            scene.touch();
            self.picker.invalidate();
        }
        let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(id)).and_then(|o| o.text.clone());
        let now = scene.obj(id).and_then(|o| o.text.clone());
        if saved.is_some() && saved != now && !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            self.commit(scene, "3D text");
        }
        if crate::theme::btn(ui, "Convert to mesh")
            .on_hover_text("Keeps the letters as an ordinary mesh you can edit face by face")
            .clicked()
        {
            self.convert_to_mesh(scene);
        }
    }
}
