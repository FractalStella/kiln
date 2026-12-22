use super::*;

impl Engine {
    pub(super) fn inspector_bar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.scene.is_none() {
            return;
        }
        let project: PathBuf = self.project().unwrap_or_default();
        let classes: Option<Vec<String>> = self.resclasses.get("Resource").cloned();
        let history: Vec<String> = self.xf.x.sel_hist.iter().rev().cloned().collect();
        let selected: String = self.sel.clone();
        let root_name = self.scene.as_ref().and_then(|s| s.tree["n"].as_str()).filter(|n| !n.is_empty()).unwrap_or("root").to_string();
        let name = if selected.is_empty() {
            "No node".to_string()
        } else if selected == "." {
            root_name
        } else {
            selected.rsplit('/').next().unwrap_or(".").to_string()
        };
        let kind = if selected.is_empty() {
            String::new()
        } else if self.sub.is_empty() {
            super::kinds::label(&self.props_cls).to_string()
        } else {
            "resource".to_string()
        };
        let attach_to = self.selected_part_attach();
        let scene3: bool = self.scene.as_ref().is_some_and(|sc| sc.is3d);
        let group_ids: Vec<egui::Id> = self
            .property_sections(&self.props, "")
            .iter()
            .flat_map(|section| {
                section.2.iter().filter(|g| !g.0.is_empty()).map(|g| egui::Id::unique(("prop_group", &section.1, &g.0))).collect::<Vec<_>>()
            })
            .collect();
        let own_props: Vec<(String, i64, String)> = self
            .props
            .iter()
            .filter(|p| {
                !p.n.is_empty() && p.n != "script" && p.cat.is_empty() && p.group.is_empty() && !(p.t == 24 && p.s.starts_with('['))
            })
            .map(|p| (p.n.clone(), p.t, p.s.clone()))
            .collect();
        let own_class = self.props_cls.clone();
        ui.horizontal(|ui| {
            let x = &mut self.xf.x;
            let (can_back, can_forward): (bool, bool) = (x.sel_pos > 0, x.sel_pos + 1 < x.sel_hist.len());
            if ui
                .add_enabled(can_back, crate::theme::kit::Button::new("‹").min_size(egui::vec2(24.0, crate::theme::size::CONTROL)))
                .on_disabled_hover_text("Nothing to go back to")
                .on_hover_text("Back to the node you had selected before")
                .clicked()
            {
                x.sel_pos -= 1;
                x.sel_nav = true;
                acts.push(Act::Select(x.sel_hist[x.sel_pos].clone()));
            }
            if ui
                .add_enabled(can_forward, crate::theme::kit::Button::new("›").min_size(egui::vec2(24.0, crate::theme::size::CONTROL)))
                .on_disabled_hover_text("Nothing to go forward to")
                .on_hover_text("Forward again")
                .clicked()
            {
                x.sel_pos += 1;
                x.sel_nav = true;
                acts.push(Act::Select(x.sel_hist[x.sel_pos].clone()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut want_all = false;
                crate::theme::kit::menu_button(ui, "⋯", |ui| {
                    crate::ui::menu::sub(ui, "plus", "Add", |ui| {
                        if crate::ui::menu::item(ui, "pen", "Script...")
                            .on_hover_text("Write a script and attach it to this node")
                            .clicked()
                        {
                            acts.push(Act::NewScript(Some(attach_to.clone())));
                            ui.close();
                        }
                        crate::ui::menu::sub(ui, "entity", "Child node", |ui| {
                            want_all = super::add_part::menu(ui, &attach_to.0, scene3, acts);
                        });
                    });
                    ui.separator();
                    if crate::ui::menu::item(ui, "plus", "New resource…").on_hover_text("Make a new resource file").clicked() {
                        match &classes {
                            Some(list) => acts.push(Act::Ops(scene_ops::Cmd::Ask(scene_ops::Ask::Pick {
                                title: "New resource".into(),
                                items: list.clone(),
                                q: String::new(),
                                kind: scene_ops::Pk::NewResFile,
                            }))),
                            None => {
                                acts.push(Act::Call("resclasses", json!(["Resource"]), Rk::ResClasses("Resource".into())));
                                notify(Level::Info, "Reading the resource types: choose New resource again");
                            }
                        }
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "open", "Open resource…").on_hover_text("Edit a resource file in the inspector").clicked()
                    {
                        acts.push(Act::Ops(scene_ops::Cmd::Ask(scene_ops::Ask::Pick {
                            title: "Edit resource".into(),
                            items: scene_ops::project_files(&project, &["tres", "res"]),
                            q: String::new(),
                            kind: scene_ops::Pk::EditRes,
                        })));
                        ui.close();
                    }
                    let editing_resource: bool = selected.starts_with("@res:");
                    if crate::ui::menu::item(ui, "", "Save")
                        .on_hover_text(if editing_resource { "Save this resource" } else { "Save the scene" })
                        .clicked()
                    {
                        acts.push(Act::Call(
                            if editing_resource { "res_save_edit" } else { "save" },
                            json!([]),
                            if editing_resource { Rk::Toast } else { Rk::Saved(false) },
                        ));
                        ui.close();
                    }
                    ui.separator();
                    if crate::ui::menu::item(ui, "down", "Expand All").clicked() {
                        ui.data_mut(|d| {
                            for id in &group_ids {
                                d.insert_temp(*id, true);
                            }
                        });
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "up", "Collapse All").clicked() {
                        ui.data_mut(|d| {
                            for id in &group_ids {
                                d.insert_temp(*id, false);
                            }
                        });
                        ui.close();
                    }
                    let clip_id = egui::Id::unique("insp_props_clip");
                    if crate::ui::menu::item(ui, "duplicate", "Copy Properties").clicked() {
                        ui.data_mut(|d| d.insert_temp(clip_id, (own_class.clone(), own_props.clone())));
                        ui.close();
                    }
                    let clip: Option<(String, Vec<(String, i64, String)>)> = ui.data(|d| d.get_temp(clip_id));
                    if crate::ui::menu::item_if(ui, clip.is_some(), "import", "Paste Properties")
                        .on_hover_text(clip.as_ref().map_or(String::new(), |c| format!("Copied from a {}", c.0)))
                        .clicked()
                    {
                        if let Some((_, copied)) = clip {
                            for (name, kind, value) in copied {
                                if own_props.iter().any(|(n, t, v)| *n == name && *t == kind && *v != value) {
                                    acts.push(Act::SetProp(name, value));
                                }
                            }
                        }
                        ui.close();
                    }
                    ui.separator();
                    crate::ui::menu::sub(ui, "rows", "History", |ui| {
                        if history.is_empty() {
                            ui.label("Nothing selected yet");
                        }
                        let mut seen: HashSet<&str> = HashSet::new();
                        for path in &history {
                            if seen.insert(path.as_str())
                                && crate::ui::menu::item(ui, "", if path == "." { "The scene root" } else { path.as_str() }).clicked()
                            {
                                acts.push(Act::Select(path.clone()));
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_hover_text("Add, resources, save and history");
                if want_all {
                    acts.push(Act::Dlg(Dlg::AddNode { parent: attach_to.0.clone(), q: String::new(), name: String::new() }));
                }
                let title = if kind.is_empty() { name.clone() } else { format!("{name}  ·  {kind}") };
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_max_width(ui.available_width());
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.label(egui::RichText::new(title).color(theme::TEXT));
                });
            });
        });
    }
}
