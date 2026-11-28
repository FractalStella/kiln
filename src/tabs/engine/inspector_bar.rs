use super::*;

impl Engine {
    pub(super) fn inspector_bar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.scene.is_none() {
            return;
        }
        let project: PathBuf = self.project().unwrap_or_default();
        let classes: Option<Vec<String>> = self.resclasses.get("Resource").cloned();
        let history: Vec<String> = self.xf.x.sel_hist.iter().rev().cloned().collect();
        let mut nodes: Vec<(String, String, usize)> = vec![];
        fn walk(node: &Value, depth: usize, out: &mut Vec<(String, String, usize)>) {
            if let Some(path) = node["p"].as_str() {
                out.push((path.to_string(), node["c"].as_str().unwrap_or("Node").to_string(), depth));
            }
            for child in node["k"].as_array().into_iter().flatten() {
                walk(child, depth + 1, out);
            }
        }
        if let Some(scene) = &self.scene {
            walk(&scene.tree, 0, &mut nodes);
        }
        let selected: String = self.sel.clone();
        ui.horizontal_wrapped(|ui| {
            let new_button = ui.button("New").on_hover_text("Make a new resource file");
            if new_button.clicked() {
                match &classes {
                    Some(list) => acts.push(Act::Ops(scene_ops::Cmd::Ask(scene_ops::Ask::Pick { title: "New resource".into(), items: list.clone(), q: String::new(), kind: scene_ops::Pk::NewResFile }))),
                    None => {
                        acts.push(Act::Call("resclasses", json!(["Resource"]), Rk::ResClasses("Resource".into())));
                        notify(Level::Info, "Reading the resource types: press New again");
                    }
                }
            }
            if ui.button("Open").on_hover_text("Edit a resource file in the inspector").clicked() {
                acts.push(Act::Ops(scene_ops::Cmd::Ask(scene_ops::Ask::Pick { title: "Edit resource".into(), items: scene_ops::project_files(&project, &["tres", "res"]), q: String::new(), kind: scene_ops::Pk::EditRes })));
            }
            let editing_resource: bool = selected.starts_with("@res:");
            if ui.button("Save").on_hover_text(if editing_resource { "Save this resource" } else { "Save the scene" }).clicked() {
                let method: &'static str = if editing_resource { "res_save_edit" } else { "save" };
                let after: Rk = if editing_resource { Rk::Toast } else { Rk::Saved(false) };
                acts.push(Act::Call(method, json!([]), after));
            }
            ui.menu_button("History", |ui| {
                if history.is_empty() {
                    ui.label("Nothing selected yet");
                }
                let mut seen: HashSet<&str> = HashSet::new();
                for path in &history {
                    if seen.insert(path.as_str()) && ui.button(if path == "." { "The scene root" } else { path.as_str() }).clicked() {
                        acts.push(Act::Select(path.clone()));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Node ▾", |ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (path, class, depth) in &nodes {
                        ui.horizontal(|ui| {
                            ui.add_space(*depth as f32 * 10.0);
                            let (spot, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            kind_glyphs::paint(ui.painter(), spot.center(), kinds::glyph_of(class), kinds::family_color(kinds::family(class)));
                            let name: &str = if path == "." { "Scene root" } else { path.rsplit('/').next().unwrap_or(path) };
                            if ui.selectable_label(*path == selected, name).clicked() {
                                acts.push(Act::Select(path.clone()));
                                ui.close();
                            }
                        });
                    }
                });
            })
            .response
            .on_hover_text("Jump to a node in this scene");
            ui.menu_button("⋯", |ui| {
                for (label, open) in [("Open all sections", true), ("Close all sections", false)] {
                    if ui.button(label).clicked() {
                        ui.data_mut(|data| data.insert_temp(egui::Id::new("props_fold_all"), open));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Property list options");
        });
    }
}
