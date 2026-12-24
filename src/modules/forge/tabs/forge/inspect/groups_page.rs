//! The groups the selected node is in, and all groups of the scene.
use super::*;
use crate::theme::kit;

impl Engine {
    pub(super) fn groups_page(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let sel = self.sel.clone();
        let groups: Vec<String> =
            self.groups["groups"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(String::from)).collect();
        egui::ScrollArea::vertical().id_salt("eng_groups").auto_shrink([false, false]).show(ui, |ui| {
            theme::section(ui, "This node is in");
            if groups.is_empty() {
                ui.label(egui::RichText::new("No group yet").color(theme::TEXT_MUTED));
            }
            for group in &groups {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::icon_btn(ui, "minus", "Take it out of this group").clicked() {
                            acts.push(Act::Call("group_set", json!([sel, group, false]), Rk::Quiet));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(group).truncate());
                        });
                    });
                });
            }
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let project: PathBuf = self.project().unwrap_or_default();
                    let mut join: Option<String> = None;
                    if theme::btn(ui, "Add").clicked() {
                        join = Some(std::mem::take(&mut self.xf.x.insp.new_group));
                    }
                    crate::ui::menu::icon(ui, "down", "Pick a group of the project", |ui| {
                        let known: Vec<String> = super::scene_ops::project_groups(&project);
                        if known.is_empty() {
                            ui.label("No groups in the project yet");
                        }
                        for name in known.into_iter().filter(|name| !groups.contains(name)) {
                            if crate::ui::menu::item(ui, "tag", &name).clicked() {
                                join = Some(name);
                                ui.close();
                            }
                        }
                    });
                    let field = kit::TextEdit::singleline(&mut self.xf.x.insp.new_group).hint_text("Add to group");
                    ui.add(field.desired_width(ui.available_width()));
                    if let Some(name) = join.filter(|name| !name.trim().is_empty()) {
                        acts.push(Act::Call("group_set", json!([sel, name.trim(), true]), Rk::Quiet));
                    }
                });
            });
            self.scene_group_manager(ui, acts);
        });
    }

    fn scene_group_manager(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let open = kit::Fold::new("All groups in this scene").id_salt("scene_groups").show(ui, |ui| {
            let groups = self.groups["scene_groups"].as_object().cloned().unwrap_or_default();
            if groups.is_empty() {
                ui.label(
                    egui::RichText::new("No node of this scene is in a group").size(crate::theme::text::BODY).color(theme::TEXT_MUTED),
                );
            }
            for (name, members) in &groups {
                let paths: Vec<String> = members.as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
                kit::Fold::new(format!("{name} ({})", paths.len())).id_salt(("scene_group", name)).show(ui, |ui| {
                    for path in &paths {
                        let shown = if path == "." { "the scene root" } else { path.as_str() };
                        if kit::link(ui, egui::RichText::new(shown).size(crate::theme::text::BODY))
                            .on_hover_text("Select this node")
                            .clicked()
                        {
                            acts.push(Act::Select(path.clone()));
                        }
                    }
                    let id = egui::Id::unique(("scene_group_name", name));
                    let mut typed: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| name.clone());
                    ui.horizontal(|ui| {
                        ui.add(kit::TextEdit::singleline(&mut typed).desired_width(110.0));
                        if theme::sbtn(ui, "Rename").clicked() && typed.trim() != name.as_str() && !typed.trim().is_empty() {
                            acts.push(Act::Call("scene_group_change", json!([name, typed.trim()]), Rk::SceneGroups));
                        }
                        if theme::sbtn(ui, "Dissolve").on_hover_text("Take every node out of this group").clicked() {
                            acts.push(Act::Call("scene_group_change", json!([name, ""]), Rk::SceneGroups));
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id, typed));
                });
            }
        });
        if open.header_response.clicked() {
            acts.push(Act::Call("scene_groups", json!([]), Rk::SceneGroups));
        }
    }
}
