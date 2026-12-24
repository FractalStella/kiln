//! The header of the inspector: what is selected, whether it is visible, and the menu of the panel.
use super::*;
use crate::theme::{kit, size};
use eframe::egui::RichText;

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
        let last = |path: &str| if path == "." { root_name.clone() } else { path.rsplit('/').next().unwrap_or(path).to_string() };
        let name =
            if self.sub.is_empty() && !selected.starts_with("@res:") { last(&selected) } else { super::kinds::label(&self.props_cls) };
        let holder: Option<String> =
            (selected != "." && !selected.starts_with("@res:")).then(|| last(selected.rsplit_once('/').map_or(".", |(parent, _)| parent)));
        let visible: Option<bool> = self.visible_row().map(|row| row.s == "true");
        let mut fold_all: Option<bool> = None;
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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::ui::menu::of(&crate::theme::icon_btn(ui, "dots", "More: resources and history")).show(|ui| {
                    let x = &mut self.xf.x;
                    let (back, forward): (bool, bool) = (x.sel_pos > 0, x.sel_pos + 1 < x.sel_hist.len());
                    for (can, icon, text, forth) in
                        [(back, "left", "Back to the node before", false), (forward, "right", "Forward again", true)]
                    {
                        if crate::ui::menu::item_if(ui, can, icon, text).clicked() {
                            x.sel_pos = if forth { x.sel_pos + 1 } else { x.sel_pos - 1 };
                            x.sel_nav = true;
                            acts.push(Act::Select(x.sel_hist[x.sel_pos].clone()));
                            ui.close();
                        }
                    }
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
                    ui.separator();
                    for (icon, text, open) in [("expand", "Expand all", true), ("collapse", "Collapse all", false)] {
                        if crate::ui::menu::item(ui, icon, text).clicked() {
                            fold_all = Some(open);
                            ui.close();
                        }
                    }
                    let clip_id = egui::Id::unique("insp_props_clip");
                    if crate::ui::menu::item(ui, "copy", "Copy properties").clicked() {
                        ui.data_mut(|d| d.insert_temp(clip_id, (own_class.clone(), own_props.clone())));
                        ui.close();
                    }
                    let clip: Option<(String, Vec<(String, i64, String)>)> = ui.data(|d| d.get_temp(clip_id));
                    if crate::ui::menu::item_if(ui, clip.is_some(), "paste", "Paste properties")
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
                    crate::ui::menu::sub(ui, "history", "History", |ui| {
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
                });
                if let Some(row) = self.visible_row().filter(|row| self.keyable(row)) {
                    self.key_button(ui, row, acts);
                }
                if let Some(mut on) = visible
                    && kit::checkbox(ui, &mut on, "Visible").on_hover_text("Show or hide this node and what it holds").changed()
                {
                    acts.push(Act::SetProp("visible".into(), on.to_string()));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = size::GAP_S;
                    ui.add(egui::Label::new(RichText::new(name).strong().color(theme::TEXT)).truncate());
                    if let Some(holder) = holder {
                        ui.add(egui::Label::new(RichText::new(format!("in {holder}")).color(theme::TEXT_MUTED)).truncate());
                    }
                });
            });
        });
        // The scene is saved from Kiln's own menu; a resource file only here.
        if let Some(path) = selected.strip_prefix("@res:") {
            ui.add(
                egui::Label::new(RichText::new(panels::shown_path(path)).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL))
                    .truncate(),
            );
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Save resource").clicked() {
                    acts.push(Act::Ops(scene_ops::Cmd::SaveRes));
                }
                if crate::theme::btn(ui, "Close resource").clicked() {
                    acts.push(Act::Ops(scene_ops::Cmd::CloseRes));
                }
            });
        }
        if let Some(open) = fold_all {
            self.fold_all(open);
        }
    }

    fn visible_row(&self) -> Option<&PropItem> {
        self.props.iter().find(|p| p.n == "visible" && p.t == 1).filter(|_| self.sub.is_empty())
    }

    pub(super) fn header_shows_visible(&self) -> bool {
        self.visible_row().is_some()
    }
}
