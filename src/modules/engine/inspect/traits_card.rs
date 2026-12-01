use super::kind_glyphs;
use super::kinds::Glyph;
use super::panels::{Out, Pk, prop_edit};
use super::*;
use eframe::egui::{RichText, vec2};

fn friendly(name: &str) -> String {
    let spaced: String = name.replace('_', " ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

fn meaningful(text: &str) -> bool {
    text.chars().any(|letter| letter.is_alphanumeric())
}

pub(super) fn card(ui: &mut egui::Ui, title: &str, glyph: Glyph, add_rows: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(theme::INK2).corner_radius(3.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
            kind_glyphs::paint(ui.painter(), rect.center(), glyph, theme::EMBER_HI);
            ui.label(RichText::new(title).strong().size(12.0).color(theme::EMBER_HI));
        });
        ui.add_space(4.0);
        add_rows(ui);
    });
    ui.add_space(theme::GAP);
}

impl Engine {
    pub(super) fn trait_row(
        &self,
        ui: &mut egui::Ui,
        item: &PropItem,
        salt: &str,
        want_classes: &mut Option<String>,
        pk: &Pk,
        acts: &mut Vec<Act>,
    ) {
        let mut out: Out = Out::None;
        let stacked: bool = matches!(item.t, 5 | 6 | 9 | 10 | 12) && item.s.contains('(');
        let changed: bool = item.r;
        let mut revert: bool = false;
        let pinned: bool = ui.data(|d| d.get_temp::<Vec<String>>(egui::Id::new("insp_pins"))).is_some_and(|p| p.contains(&item.n));
        let edge: f32 = ui.clip_rect().right() - 6.0;
        let whole: f32 = ui.available_width().min(edge - ui.cursor().left()).max(60.0);
        let label_width: f32 = (whole * 0.36).clamp(80.0, 128.0);
        let axes: usize = if matches!(item.t, 5 | 6) { 2 } else { 3 };
        let too_wide: bool = stacked && (axes > 2 || whole - label_width < 150.0);
        let linkable: bool = stacked && (item.n == "scale" || item.n == "zoom");
        let name_column = |ui: &mut egui::Ui, width: f32, acts: &mut Vec<Act>| {
            ui.allocate_ui_with_layout(vec2(width, theme::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(width);
                let room = if linkable { width - 22.0 } else { width };
                let old_note: Option<String> = crate::ember::docs::get()
                    .and_then(|d| d.member(&self.sel_class(), &item.n))
                    .map(|(_, m)| m.deprecated.clone())
                    .filter(|x| !x.is_empty());
                let ink = if old_note.is_some() {
                    theme::DANGER
                } else if changed {
                    theme::EMBER_HI
                } else {
                    theme::BONE2
                };
                let label = ui
                    .allocate_ui_with_layout(vec2(room, theme::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(room);
                        ui.add(
                            egui::Label::new(RichText::new(friendly(&item.n)).color(ink).size(12.0)).truncate().sense(egui::Sense::click()),
                        )
                    })
                    .inner;
                let label = match &old_note {
                    Some(note) => label.on_hover_text(format!("Deprecated: {}", crate::ember::docs::tooltip(note, "", false))),
                    None => label,
                };
                label.context_menu(|ui| {
                    if ui.button(if pinned { "Unpin from Main" } else { "Pin to Main" }).clicked() {
                        ui.data_mut(|d| d.insert_temp(egui::Id::new("insp_pin_ask"), item.n.clone()));
                        ui.close();
                    }
                    if item.t == 24 {
                        ui.separator();
                        self.res_slot_menu(ui, item, acts);
                    }
                });
                if linkable {
                    let id: egui::Id = egui::Id::new(if item.n == "zoom" { "zoom_link" } else { "scale_link" });
                    let mut linked: bool = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(item.n == "zoom");
                    if ui
                        .selectable_label(linked, RichText::new("⇔").size(11.0))
                        .on_hover_text(if linked {
                            "Linked: all sizes change together. Click to unlink"
                        } else {
                            "Link: change all sizes together, keeping their ratio"
                        })
                        .clicked()
                    {
                        linked = !linked;
                        ui.data_mut(|data| data.insert_temp(id, linked));
                    }
                }
            });
        };
        let reset_slot = |ui: &mut egui::Ui| -> bool {
            changed
                && ui
                    .scope(|ui| {
                        ui.spacing_mut().button_padding.x = 3.0;
                        ui.spacing_mut().interact_size.x = 22.0;
                        ui.add_sized([24.0, 24.0], egui::Button::new("↺").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(24.0, 24.0)))
                            .on_hover_text("Back to the default")
                            .clicked()
                    })
                    .inner
        };
        if too_wide {
            ui.horizontal(|ui| {
                name_column(ui, label_width, acts);
                if reset_slot(ui) {
                    revert = true;
                }
            });
            out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
            ui.add_space(3.0);
        } else {
            theme::row(ui, |ui| {
                name_column(ui, label_width, acts);
                let value_width = (ui.available_width().min(edge - ui.cursor().left()) - if changed { 34.0 } else { 2.0 }).max(40.0);
                let area = egui::Rect::from_min_size(ui.cursor().min, vec2(value_width, theme::ROW_H));
                let mut child =
                    ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)));
                {
                    let ui = &mut child;
                    ui.set_clip_rect(
                        ui.clip_rect()
                            .intersect(egui::Rect::from_x_y_ranges(area.left() - 1.0..=area.right() + 1.0, ui.clip_rect().y_range())),
                    );
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().button_padding.x = 6.0;
                    ui.spacing_mut().slider_width = (value_width - 68.0).clamp(24.0, ui.spacing().slider_width.max(24.0));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.set_max_width(value_width);
                    if item.t == 24 && item.res.starts_with("AudioStream") && item.rp.starts_with("res://") {
                        if crate::theme::small(ui, "▶").on_hover_text("Listen").clicked() {
                            acts.push(Act::Call("audio_preview", json!([item.rp]), Rk::Toast));
                        }
                        if crate::theme::small(ui, "■").on_hover_text("Stop").clicked() {
                            acts.push(Act::Call("audio_preview", json!([""]), Rk::Quiet));
                        }
                    }
                    if item.t == 24 && item.h != 34 {
                        ui.menu_button("▾", |ui| self.res_slot_menu(ui, item, acts))
                            .response
                            .on_hover_text("New, load, edit, copy or clear this resource");
                    }
                    if item.t == 24 && !item.res.is_empty() {
                        let id = self.inline_flag(&item.n);
                        let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(!item.rp.starts_with("res://"));
                        if crate::theme::small(ui, if open { "▾ here" } else { "▸ here" })
                            .on_hover_text("Show its values under this row")
                            .clicked()
                        {
                            ui.data_mut(|d| d.insert_temp(id, !open));
                        }
                    }
                    out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
                }
                let tall = child.min_rect().height().max(theme::ROW_H);
                ui.allocate_rect(egui::Rect::from_min_size(area.min, vec2(value_width, tall)), egui::Sense::hover());
                if reset_slot(ui) {
                    revert = true;
                }
            });
        }
        if item.t == 24
            && !item.res.is_empty()
            && ui.data(|d| d.get_temp::<bool>(self.inline_flag(&item.n))).unwrap_or(!item.rp.starts_with("res://"))
        {
            self.inline_values(ui, item, acts);
        }
        if revert {
            out = if item.d.is_empty() && item.t == 24 { Out::Clear } else { Out::Set(item.d.clone()) };
        }
        match out {
            Out::Set(text) => acts.push(Act::SetProp(item.n.clone(), text)),
            Out::Push => acts.push(Act::PushSub(item.n.clone())),
            Out::Clear => acts.push(Act::SetProp(item.n.clone(), String::new())),
            Out::NewRes(class) => {
                acts.push(Act::Call("newres", json!([self.sel.clone(), self.sub.clone(), item.n.clone(), class]), Rk::Mut))
            }
            Out::None => {}
        }
    }

    pub(super) fn property_sections<'a>(&self, props: &'a [PropItem], filter: &str) -> Vec<super::inspector_pages::Section<'a>> {
        let filtering: bool = !filter.is_empty();
        let mut sections: Vec<(String, String, Vec<(String, Vec<&PropItem>)>)> = vec![];
        let mut group: String = String::new();
        for item in props {
            if !item.cat.is_empty() {
                let cat = if meaningful(&item.cat) { super::kinds::pretty(&item.cat) } else { String::new() };
                group.clear();
                sections.push((cat, item.cat.trim().to_string(), vec![]));
                continue;
            }
            if !item.group.is_empty() {
                group = if meaningful(&item.group) { friendly(&item.group) } else { String::new() };
                continue;
            }
            if item.n == "script"
                || (!filtering && item.n == "texture" && self.card_shows_texture())
                || (filtering && !item.n.to_lowercase().replace('_', " ").contains(&filter.replace('_', " ")))
            {
                continue;
            }
            if sections.is_empty() {
                sections.push((String::new(), String::new(), vec![]));
            }
            let groups = &mut sections.last_mut().unwrap().2;
            if groups.last().map(|g| g.0 != group).unwrap_or(true) {
                groups.push((group.clone(), vec![]));
            }
            groups.last_mut().unwrap().1.push(item);
        }
        sections
    }
}

impl Engine {
    fn inline_flag(&self, name: &str) -> egui::Id {
        egui::Id::new(("inline_resource", &self.sel, &self.sub, name))
    }

    pub(super) fn inline_key(&self, name: &str) -> String {
        format!("{}|{}|{}", self.sel, self.sub.join("/"), name)
    }

    fn inline_values(&self, ui: &mut egui::Ui, item: &PropItem, acts: &mut Vec<Act>) {
        let key = self.inline_key(&item.n);
        let mut deeper = self.sub.clone();
        deeper.push(item.n.clone());
        let Some(found) = self.xf.x.inline.get(&key) else {
            ui.label(RichText::new("Loading…").color(theme::BONE3).size(11.0));
            let asked = egui::Id::new(("inline_asked", &key));
            let now = ui.input(|i| i.time);
            if ui.data(|d| d.get_temp::<f64>(asked)).is_none_or(|at| now - at > 1.0) {
                ui.data_mut(|d| d.insert_temp(asked, now));
                acts.push(Act::Call("props", json!([self.sel.clone(), deeper]), Rk::Inline(key)));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        ui.indent(("inline", &key), |ui| {
            for (index, value) in found.iter().enumerate() {
                if value.n == "script" {
                    continue;
                }
                ui.push_id((&key, index), |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [110.0, theme::ROW_H],
                            egui::Label::new(RichText::new(friendly(&value.n)).color(theme::BONE3).size(12.0)).truncate(),
                        );
                        let salt = format!("inline {key} {index}");
                        let mut no_classes = None;
                        let project = self.project().unwrap_or_default();
                        let pick = super::panels::Pk { files: &self.files, proj: &project, tree: None, sel: &self.sel };
                        match prop_edit(ui, value, &salt, &self.resclasses, &mut no_classes, &pick) {
                            Out::Set(text) => acts.push(Act::SetInline(item.n.clone(), value.n.clone(), text)),
                            Out::Clear => acts.push(Act::SetInline(item.n.clone(), value.n.clone(), String::new())),
                            _ => {}
                        }
                    });
                });
            }
        });
    }
}
