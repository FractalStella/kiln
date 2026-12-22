use super::kind_glyphs;
use super::kinds::Glyph;
use super::panels::{Out, Pk, prop_edit};
use super::*;
use eframe::egui::{RichText, vec2};

pub(super) fn friendly(name: &str) -> String {
    let words: Vec<String> = name
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| match w.to_ascii_lowercase().as_str() {
            "db" => "dB".to_string(),
            "id" | "fps" | "uv" | "uv2" | "hdr" | "url" | "lod" | "aabb" | "gi" | "ssao" | "ssr" | "ssil" | "sdfgi" | "fov" | "msaa"
            | "fxaa" | "taa" | "dof" | "ui" | "h" | "v" => w.to_ascii_uppercase(),
            "2d" | "3d" => w.to_ascii_uppercase(),
            _ => w.to_string(),
        })
        .collect();
    let spaced = words.join(" ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

/// The prefix Godot strips inside a group: the longest start of the group's name (in words) that most rows share, so "Playback Options" strips "playback_".
pub(super) fn group_prefix(group: &str, names: &[&str]) -> String {
    let words: Vec<String> = group.to_lowercase().split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
    for n in (1..=words.len()).rev() {
        let prefix = format!("{}_", words[..n].join("_"));
        let hits = names.iter().filter(|name| name.rsplit('/').next().unwrap_or(name).starts_with(&prefix)).count();
        if hits * 2 >= names.len().max(1) && hits > 0 {
            return prefix;
        }
    }
    format!("{}_", words.join("_"))
}

/// The name a row shows: the part after the last "/", without its group's prefix, as Godot does ("offset_transform_enabled" in Offset Transform reads "Enabled").
pub(super) fn shown_name(ui: &egui::Ui, name: &str) -> String {
    let prefix: String = ui.data(|d| d.get_temp(egui::Id::unique("insp_prefix"))).unwrap_or_default();
    let tail = name.rsplit('/').next().unwrap_or(name);
    if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) && name.contains("surface") {
        return format!("Surface {tail}");
    }
    let short = if !prefix.is_empty() && tail.len() > prefix.len() { tail.strip_prefix(&prefix).unwrap_or(tail) } else { tail };
    friendly(short)
}

fn meaningful(text: &str) -> bool {
    text.chars().any(|letter| letter.is_alphanumeric())
}

pub(super) fn card(ui: &mut egui::Ui, title: &str, glyph: Glyph, add_rows: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, theme::BAR);
    kind_glyphs::paint(painter, rect.left_center() + vec2(14.0, 0.0), glyph, theme::TEXT_SECONDARY);
    painter.text(
        rect.left_center() + vec2(28.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
        theme::TEXT_SECONDARY,
    );
    ui.add_space(4.0);
    egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 0, top: 0, bottom: 2 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add_rows(ui);
    });
}

impl Engine {
    /// A small picture or coloured type badge in front of a resource that is a file of the project.
    fn asset_chip(&self, ui: &mut egui::Ui, rp: &str) {
        let (tile, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
        let ext: String = rp.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let file = self.project().map(|p| p.join(rp.trim_start_matches("res://"))).unwrap_or_default();
        let tint = super::file_kinds::tint(&file);
        let p = ui.painter();
        p.rect_filled(tile, 4.0, theme::BACKGROUND);
        let is_picture = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga");
        let texture = match (is_picture, self.project()) {
            (true, Some(project)) => crate::modules::forge::tabs::forge::library::thumb(ui.ctx(), &project, rp, &mut 1),
            _ => None,
        };
        match texture {
            Some(id) => {
                let shown = crate::modules::forge::tabs::forge::library::fitted(
                    ui.ctx(),
                    &self.project().unwrap_or_default(),
                    rp,
                    tile.shrink(1.0),
                );
                p.image(id, shown, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), crate::theme::NO_TINT);
            }
            None => {
                p.rect_stroke(tile, 4.0, egui::Stroke::new(1.0, tint.gamma_multiply(0.6)), egui::StrokeKind::Inside);
                p.text(
                    tile.center(),
                    egui::Align2::CENTER_CENTER,
                    ext.to_uppercase().chars().take(3).collect::<String>(),
                    egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                    tint,
                );
            }
        }
    }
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
        let stacked: bool = matches!(item.t, 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19) && item.s.contains('(');
        let changed: bool = item.r;
        let mut revert: bool = false;
        let pinned: bool = ui.data(|d| d.get_temp::<Vec<String>>(egui::Id::unique("insp_pins"))).is_some_and(|p| p.contains(&item.n));
        let edge: f32 = ui.clip_rect().right() - 6.0;
        let whole: f32 = ui.available_width().min(edge - ui.cursor().left()).max(60.0);
        let panel = ui.clip_rect();
        let label_width: f32 = ((panel.left() + panel.width() * 0.44) - ui.cursor().left()).clamp(60.0, 400.0);
        let axes: usize = if matches!(item.t, 5 | 6) { 2 } else { 3 };
        let too_wide: bool = stacked && (axes > 2 || whole - label_width < 150.0);
        let linkable: bool = stacked && (item.n == "scale" || item.n == "zoom");
        let name_column = |ui: &mut egui::Ui, width: f32, acts: &mut Vec<Act>| {
            ui.allocate_ui_with_layout(vec2(width, theme::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(width);
                let room = if linkable { width - 32.0 } else { width };
                let old_note: Option<String> = crate::ember::docs::get()
                    .and_then(|d| d.member(&self.sel_class(), &item.n))
                    .map(|(_, m)| m.deprecated.clone())
                    .filter(|x| !x.is_empty());
                let ink = if old_note.is_some() {
                    theme::DANGER
                } else if changed {
                    theme::ACCENT
                } else {
                    theme::TEXT_SECONDARY
                };
                let label = ui
                    .allocate_ui_with_layout(vec2(room, theme::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(room);
                        ui.add(
                            egui::Label::new(RichText::new(shown_name(ui, &item.n)).color(ink).size(crate::theme::text::BODY))
                                .truncate()
                                .sense(egui::Sense::click()),
                        )
                    })
                    .inner;
                let label = match &old_note {
                    Some(note) => label.on_hover_text(format!("Deprecated: {}", crate::ember::docs::tooltip(note, "", false))),
                    None => label,
                };
                crate::ui::menu::right_click(&label, |ui| {
                    let clip_id = egui::Id::unique("insp_clip");
                    if item.t != 24 && crate::ui::menu::item(ui, "duplicate", "Copy Value").clicked() {
                        ui.ctx().copy_text(item.s.clone());
                        ui.data_mut(|d| d.insert_temp(clip_id, (item.t, item.s.clone())));
                        ui.close();
                    }
                    let clip: Option<(i64, String)> = ui.data(|d| d.get_temp(clip_id));
                    if item.t != 24
                        && crate::ui::menu::item_if(ui, clip.as_ref().is_some_and(|c| c.0 == item.t), "import", "Paste Value").clicked()
                    {
                        if let Some((_, value)) = clip {
                            acts.push(Act::SetProp(item.n.clone(), value));
                        }
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "duplicate", "Copy Property Path").clicked() {
                        ui.ctx().copy_text(item.n.clone());
                        ui.close();
                    }
                    ui.separator();
                    if crate::ui::menu::item(ui, "pivot", if pinned { "Unpin from Main" } else { "Pin to Main" }).clicked() {
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique("insp_pin_ask"), item.n.clone()));
                        ui.close();
                    }
                    if item.t == 24 {
                        ui.separator();
                        self.res_slot_menu(ui, item, acts);
                    }
                });
                if linkable {
                    let id: egui::Id = egui::Id::unique(if item.n == "zoom" { "zoom_link" } else { "scale_link" });
                    let mut linked: bool = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(item.n == "zoom");
                    let column = ui.max_rect();
                    let spot = egui::Rect::from_center_size(egui::pos2(column.left() + width - 13.0, column.center().y), vec2(22.0, 20.0));
                    let hit = crate::theme::kit::name(ui, ui.interact(spot, id.with("toggle"), egui::Sense::click()), "Trait link");
                    if linked || hit.hovered() {
                        ui.painter().rect_filled(spot, 4.0, if linked { theme::ACCENT.gamma_multiply(0.25) } else { theme::CONTROL });
                    }
                    ui.painter().text(
                        spot.center(),
                        egui::Align2::CENTER_CENTER,
                        "⇔",
                        egui::FontId::proportional(crate::theme::text::BODY),
                        if linked { theme::ACCENT } else { theme::TEXT_MUTED },
                    );
                    if hit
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
        let keyable: bool = self.show_bottom
            && self.bottom == Bottom::Anim
            && !self.anim_for.is_empty()
            && !self.anim_cur.is_empty()
            && self.sub.is_empty()
            && self.sel != self.anim_for
            && matches!(item.t, 1..=3 | 4 | 5..=20 | 21);
        let key_slot = |ui: &mut egui::Ui, acts: &mut Vec<Act>| {
            if keyable
                && ui
                    .add_sized(
                        [24.0, 24.0],
                        crate::theme::kit::Button::new(RichText::new("◆").size(crate::theme::text::SMALL).color(theme::ACCENT))
                            .min_size(vec2(24.0, 24.0)),
                    )
                    .on_hover_text(format!("Key {} at {:.2} s in {}", item.n, self.anim_time, self.anim_cur))
                    .clicked()
            {
                acts.push(Act::Call(
                    "anim_key",
                    json!([self.anim_for.clone(), self.anim_cur.clone(), self.sel.clone(), item.n.clone(), self.anim_time]),
                    Rk::Toast,
                ));
                acts.push(Act::Call("anims", json!([self.anim_for.clone()]), Rk::Anims));
            }
        };
        // The slot is the same size with or without the button, so no row grows or narrows once a value changes. The
        // button goes in a child that does not report back: placed in the row itself it made the row 2 px taller.
        let reset_slot = |ui: &mut egui::Ui| -> bool {
            let (slot, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
            if !changed {
                return false;
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(slot));
            child.spacing_mut().button_padding.x = 3.0;
            child.spacing_mut().interact_size.x = 22.0;
            child
                .put(slot, crate::theme::kit::Button::new("↺").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(24.0, 24.0)))
                .on_hover_text("Back to the default")
                .clicked()
        };
        if too_wide {
            ui.horizontal(|ui| {
                name_column(ui, label_width, acts);
                if reset_slot(ui) {
                    revert = true;
                }
                key_slot(ui, acts);
            });
            out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
            ui.add_space(3.0);
        } else {
            theme::row(ui, |ui| {
                name_column(ui, label_width, acts);
                let value_width = (ui.available_width().min(edge - ui.cursor().left()) - 34.0 - if keyable { 28.0 } else { 0.0 }).max(40.0);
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
                    let slot = item.t == 24 && item.h != 34 && !item.res.is_empty();
                    let empty_slot = item.t == 24 && item.h != 34 && item.res.is_empty();
                    if item.t == 24 && !item.res.is_empty() {
                        let open: bool = ui.data(|d| d.get_temp(self.inline_flag(&item.n))).unwrap_or(false);
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique(("inline_open", &item.n)), open));
                    }
                    let shows_asset: bool = slot && item.rp.starts_with("res://") && !item.rp.contains("::");
                    if shows_asset {
                        self.asset_chip(ui, &item.rp);
                    }
                    let room = if slot { (ui.available_width() - 28.0).max(40.0) } else { ui.available_width() };
                    if empty_slot {
                        crate::ui::menu::field(ui, "<empty>", |ui| self.res_slot_menu(ui, item, acts));
                    } else {
                        out = ui
                            .allocate_ui_with_layout(vec2(room, theme::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_max_width(room);
                                prop_edit(ui, item, salt, &self.resclasses, want_classes, pk)
                            })
                            .inner;
                    }
                    if slot {
                        crate::theme::kit::menu_button(ui, "▾", |ui| self.res_slot_menu(ui, item, acts))
                            .response
                            .on_hover_text("New, load, edit, copy or clear this resource");
                    }
                }
                let tall = child.min_rect().height().max(theme::ROW_H);
                let spot = ui.allocate_rect(egui::Rect::from_min_size(area.min, vec2(value_width, tall)), egui::Sense::hover());
                let takes_file = item.t == 24 && item.h != 34;
                let takes_node = item.t == 22 || (item.t == 24 && item.h == 34);
                let file_fits = |path: &str| -> bool {
                    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                    let wanted = super::panels::class_exts(&item.hs);
                    path.starts_with("res://")
                        && (wanted.contains(&ext.as_str()) || ext == "tres" || ext == "res" || (wanted.is_empty() && ext != "gd"))
                };
                let hovering = (takes_file && spot.dnd_hover_payload::<String>().is_some_and(|p| file_fits(&p)))
                    || (takes_node && spot.dnd_hover_payload::<super::types::NodeDrop>().is_some());
                if hovering {
                    ui.painter().rect_stroke(spot.rect.expand(1.0), 3.0, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
                }
                if takes_file
                    && let Some(dropped) = spot.dnd_release_payload::<String>()
                    && file_fits(&dropped)
                {
                    acts.push(Act::SetProp(item.n.clone(), dropped.to_string()));
                }
                if takes_node && let Some(dropped) = spot.dnd_release_payload::<super::types::NodeDrop>() {
                    let target = if item.t == 22 && !dropped.path.starts_with('%') {
                        super::panels::relative_path(&self.sel, &dropped.path)
                    } else {
                        dropped.path.clone()
                    };
                    if !(item.t == 24 && target.starts_with('%')) {
                        acts.push(Act::SetProp(item.n.clone(), target));
                    }
                }
                if reset_slot(ui) {
                    revert = true;
                }
                key_slot(ui, acts);
            });
        }
        if matches!(out, Out::Toggle) {
            let id = self.inline_flag(&item.n);
            let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
            ui.data_mut(|d| d.insert_temp(id, !open));
            out = Out::None;
        }
        if item.t == 24 && !item.res.is_empty() && ui.data(|d| d.get_temp::<bool>(self.inline_flag(&item.n))).unwrap_or(false) {
            self.inline_values(ui, item, salt, acts);
        }
        if revert {
            out = if item.d.is_empty() && item.t == 24 { Out::Clear } else { Out::Set(item.d.clone()) };
        }
        match out {
            Out::Set(text) => acts.push(Act::SetProp(item.n.clone(), text)),
            Out::Toggle => {}
            Out::Tool => acts.push(Act::Call("tool_button", json!([self.sel.clone(), self.sub.clone(), item.n.clone()]), Rk::Mut)),
            Out::Clear => acts.push(Act::SetProp(item.n.clone(), String::new())),
            Out::NewRes(class) => acts.push(Act::Call(
                "newres",
                json!([self.sel.clone(), self.sub.clone(), item.n.clone(), self.newres_arg(&class)]),
                Rk::Mut,
            )),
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
            if item.n.is_empty() && item.t == 0 {
                group.clear();
                continue;
            }
            if item.n == "script"
                // The picture card replaces the Texture row for ordinary pictures: showing both pushed Transform off a 900 px window.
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
    pub(super) fn inline_flag(&self, name: &str) -> egui::Id {
        egui::Id::unique(("inline_resource", &self.sel, &self.sub, name))
    }

    pub(super) fn inline_key(&self, name: &str) -> String {
        format!("{}|{}|{}", self.sel, self.sub.join("/"), name)
    }

    fn inline_values(&self, ui: &mut egui::Ui, item: &PropItem, outer: &str, acts: &mut Vec<Act>) {
        let key = self.inline_key(&item.n);
        let mut deeper = self.sub.clone();
        deeper.push(item.n.clone());
        let Some(found) = self.xf.x.inline.get(&key) else {
            ui.label(RichText::new("Loading…").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            let asked = egui::Id::unique(("inline_asked", &key));
            let now = ui.input(|i| i.time);
            if ui.data(|d| d.get_temp::<f64>(asked)).is_none_or(|at| now - at > 1.0) {
                ui.data_mut(|d| d.insert_temp(asked, now));
                acts.push(Act::Call("props", json!([self.sel.clone(), deeper]), Rk::Inline(key)));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        let left = ui.cursor().left();
        let top = ui.cursor().top();
        let edge: f32 = ui.clip_rect().right() - 6.0;
        let panel = ui.clip_rect();
        let label_width: f32 = ((panel.left() + panel.width() * 0.44) - (left + 12.0)).clamp(60.0, 400.0);
        let mut rows: Vec<(usize, &PropItem, String)> = vec![];
        let mut current = String::new();
        for (index, value) in found.iter().enumerate() {
            if !value.cat.is_empty() {
                current = if value.cat == "Resource" { "Resource".to_string() } else { String::new() };
            } else if !value.group.is_empty() {
                current = value.group.clone();
            } else if value.n.is_empty() && value.t == 0 {
                current.clear();
            } else if value.n != "script" && meaningful(&value.n) && value.t != 0 {
                rows.push((index, value, current.clone()));
            }
        }
        {
            let (band, _) = ui.allocate_exact_size(vec2((edge - left).max(40.0), 22.0), egui::Sense::hover());
            let band = egui::Rect::from_min_max(egui::pos2(left + 12.0, band.top()), egui::pos2(edge, band.bottom()));
            ui.painter().rect_filled(band, 2.0, theme::DOCK);
            let class = if item.res.is_empty() { "Resource" } else { item.res.as_str() };
            ui.painter().text(
                band.center(),
                egui::Align2::CENTER_CENTER,
                class,
                egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                theme::TEXT_SECONDARY,
            );
        }
        if rows.is_empty() {
            ui.label(RichText::new("Nothing to set here").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
        }
        let outer_prefix: Option<String> = ui.data_mut(|d| d.remove_temp::<String>(egui::Id::unique("insp_prefix")));
        let mut shown_group = String::new();
        let mut group_open = true;
        for (index, value, group) in rows {
            if group != shown_group {
                shown_group = group.clone();
                ui.data_mut(|d| d.remove::<String>(egui::Id::unique("insp_prefix")));
                group_open = group.is_empty() || {
                    let gid = egui::Id::unique(("inline_group", &key, &group));
                    let open = ui
                        .scope_builder(
                            egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
                                egui::pos2(left + 12.0, ui.cursor().top()),
                                egui::pos2(edge, ui.cursor().top() + 26.0),
                            )),
                            |ui| super::inspector_pages::group_head(ui, gid, &group, false),
                        )
                        .inner;
                    if open {
                        let prefix = format!("{}_", group.to_lowercase().replace(' ', "_"));
                        let prefix = if prefix.len() > 1 { prefix } else { String::new() };
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique("insp_prefix"), prefix));
                    }
                    open
                };
            }
            if !group_open {
                continue;
            }
            ui.push_id((&key, index), |ui| {
                theme::row(ui, |ui| {
                    ui.add_space(12.0);
                    let (cell, _) = ui.allocate_exact_size(vec2(label_width, theme::ROW_H), egui::Sense::hover());
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(cell).layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(shown_name(ui, &value.n)).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY),
                                )
                                .truncate(),
                            );
                        },
                    );
                    let value_width = (edge - ui.cursor().left()).max(40.0);
                    let salt = format!("{outer} inline {key} {index}");
                    let mut no_classes = None;
                    let project = self.project().unwrap_or_default();
                    let pick = super::panels::Pk { files: &self.files, proj: &project, tree: None, sel: &self.sel };
                    let out = ui
                        .allocate_ui_with_layout(vec2(value_width, theme::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_max_width(value_width);
                            prop_edit(ui, value, &salt, &self.resclasses, &mut no_classes, &pick)
                        })
                        .inner;
                    match out {
                        Out::Set(text) => acts.push(Act::SetInline(item.n.clone(), value.n.clone(), text)),
                        Out::Clear => acts.push(Act::SetInline(item.n.clone(), value.n.clone(), String::new())),
                        _ => {}
                    }
                });
            });
        }
        ui.data_mut(|d| match outer_prefix {
            Some(prefix) => {
                d.insert_temp(egui::Id::unique("insp_prefix"), prefix);
            }
            None => {
                d.remove::<String>(egui::Id::unique("insp_prefix"));
            }
        });
        let bottom = ui.cursor().top();
        ui.painter().line_segment(
            [egui::pos2(left + 4.0, top + 2.0), egui::pos2(left + 4.0, bottom - 2.0)],
            egui::Stroke::new(1.0, theme::SEPARATOR),
        );
    }
}
