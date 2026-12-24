use super::kinds;
use super::*;

impl Engine {
    pub(super) fn place_text(&self, view_x: f32, view_y: f32, is3d: bool) -> String {
        if is3d {
            let (width, height): (f32, f32) = (self.frame_size.0 as f32, self.frame_size.1 as f32);
            let ground: glam::Vec3 = nav::ground_point(&self.cam3, view_x, view_y, width, height, self.xf.nav.ortho, 0.0);
            format!("Vector3({:.3}, {:.3}, {:.3})", (ground.x * 2.0).round() / 2.0, ground.y, (ground.z * 2.0).round() / 2.0)
        } else {
            let zoom: f32 = self.cam2[0].max(0.001);
            format!("Vector2({:.1}, {:.1})", (view_x - self.cam2[1]) / zoom, (view_y - self.cam2[2]) / zoom)
        }
    }

    pub(super) fn view_context(&mut self, response: &egui::Response, acts: &mut Vec<Act>, is3d: bool, at: Option<(f32, f32)>) {
        if response.secondary_clicked() {
            self.xf.x.menu_at = at;
            self.xf.x.arrange.under_mouse.clear();
            if let Some((vx, vy)) = at {
                self.call("pick_all", json!([vx, vy]), Rk::PickList);
            }
        }
        let spot: Option<(f32, f32)> = self.xf.x.menu_at;
        let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        let has_selection: bool = !self.sel.is_empty() && self.sel != ".";
        let under: Vec<String> = self.xf.x.arrange.under_mouse.clone();
        crate::ui::menu::right_click(&response, |ui| {
            if !under.is_empty() {
                crate::ui::menu::sub(ui, "select", "Select under the mouse", |ui| {
                    for path in &under {
                        if crate::ui::menu::item(ui, "", if path == "." { "The scene root" } else { path.as_str() }).clicked() {
                            acts.push(Act::Select(path.clone()));
                            ui.close();
                        }
                    }
                });
                ui.separator();
            }
            ui.label(egui::RichText::new("Add here").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            for (group, title, _, _) in kinds::GROUPS {
                crate::ui::menu::sub(ui, "", title, |ui| {
                    let known = kinds::of_group(group, is3d);
                    let others = known.iter().position(|kind| !kinds::fits(kind, is3d));
                    for (place, known) in known.into_iter().enumerate() {
                        if others == Some(place) {
                            ui.separator();
                            let lead = if is3d { "For 2D scenes" } else { "For 3D scenes" };
                            ui.label(egui::RichText::new(lead).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
                        }
                        if crate::ui::menu::item(ui, "", known.name).on_hover_text(known.blurb).clicked() {
                            if let Some((vx, vy)) = spot {
                                self.xf.place_at = Some(self.place_text(vx, vy, is3d));
                            }
                            acts.push(super::add_part::create(&parent, known));
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            if crate::ui::menu::item_if(ui, has_selection, "fit", &keymap::KEYS.row("Frame it", "frame"))
                .on_disabled_hover_text("Select a node first")
                .clicked()
            {
                acts.push(Act::Call("focus", json!([self.sel.clone()]), Rk::Focus));
                ui.close();
            }
            if is3d {
                let targets = self.arrange_targets();
                if crate::ui::menu::item_if(ui, has_selection, "snap_surface", &keymap::KEYS.row("Drop to floor", "snap_floor"))
                    .on_hover_text("Onto whatever is under it, or onto height 0")
                    .on_disabled_hover_text("Select a node first")
                    .clicked()
                {
                    acts.push(Act::Call("floor", json!([targets]), Rk::Mut));
                    ui.close();
                }
            } else if crate::ui::menu::item_if(ui, has_selection, "own_pivot", "Set pivot")
                .on_hover_text("Then click in the view where the pivot should be")
                .on_disabled_hover_text("Select a node first")
                .clicked()
            {
                self.xf.x.arrange.pivot_next = true;
                ui.close();
            }
            if crate::ui::menu::item(ui, "paste", "Paste   Ctrl+V").clicked() {
                acts.push(Act::Call("paste", json!([parent.clone()]), Rk::Mut));
                ui.close();
            }
            if crate::ui::menu::item_if(ui, has_selection, "duplicate", &keymap::KEYS.row("Duplicate", "duplicate"))
                .on_disabled_hover_text("Select a node first")
                .clicked()
            {
                acts.push(Act::Call("dup", json!([self.sel.clone()]), Rk::Mut));
                ui.close();
            }
            if crate::ui::menu::item_if(ui, has_selection, "delete", "Delete   Del").on_disabled_hover_text("Select a node first").clicked()
            {
                acts.push(Act::Call("delete", json!([self.sel.clone()]), Rk::Mut));
                acts.push(Act::Select(".".into()));
                ui.close();
            }
        });
    }
}
