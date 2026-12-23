use super::kind_glyphs;
use super::kinds::{self, Glyph};
use super::panels::Pk;
use super::*;
use eframe::egui::{Color32, FontId, RichText, Sense, Stroke, vec2};

const EVERYDAY: [&str; 12] =
    ["position", "rotation", "rotation_degrees", "scale", "size", "visible", "modulate", "z_index", "flip_h", "zoom", "text", "color"];

#[derive(Default)]
pub struct Pages {
    pub page: String,
    node: String,
    pins: Option<Vec<String>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Which {
    Main,
    Class(usize),
    Script,
}

pub(super) struct Stop {
    pub which: Which,
    pub key: String,
    pub glyph: Glyph,
    pub colour: Color32,
}

pub(super) type Section<'a> = (String, String, Vec<(String, Vec<&'a PropItem>)>);

pub(super) fn stops(sections: &[Section]) -> Vec<Stop> {
    let mut out = vec![Stop { which: Which::Main, key: "main".into(), glyph: Glyph::Scene, colour: theme::TEXT }];
    for (index, section) in sections.iter().enumerate() {
        if section.2.iter().all(|g| g.1.is_empty()) {
            continue;
        }
        out.push(Stop {
            which: Which::Class(index),
            key: section.1.clone(),
            glyph: match section.1.as_str() {
                "Node2D" | "Node3D" => Glyph::Marker,
                "Node" => Glyph::Generic,
                "CanvasItem" | "VisualInstance3D" | "GeometryInstance3D" => Glyph::Sprite,
                other => kinds::glyph_of(other),
            },
            colour: kinds::thing_of(&section.1).colour(),
        });
    }
    out.push(Stop { which: Which::Script, key: "script".into(), glyph: Glyph::Script, colour: theme::Thing::Script.colour() });
    out
}

pub(super) fn main_rows<'a>(sections: &[Section<'a>], pins: &[String]) -> (Vec<&'a PropItem>, Vec<&'a PropItem>, Vec<&'a PropItem>) {
    let all: Vec<&'a PropItem> = sections.iter().flat_map(|s| s.2.iter().flat_map(|g| g.1.iter().copied())).collect();
    let changed: Vec<&PropItem> = all.iter().copied().filter(|p| p.listed()).collect();
    let pinned: Vec<&PropItem> = pins.iter().filter_map(|n| all.iter().copied().find(|p| &p.n == n && !p.listed())).collect();
    let everyday: Vec<&PropItem> =
        EVERYDAY.iter().filter_map(|n| all.iter().copied().find(|p| p.n == *n && !p.listed() && !pins.contains(&p.n))).collect();
    (changed, pinned, everyday)
}

/// One salt for the whole General page: a row keeps its edit id when it moves between You changed, Pinned and Common,
/// so a field being typed into or dragged keeps its focus (QA-0113 gave the class copy its own salt).
pub(super) fn main_salt(salt: &str) -> String {
    format!("{salt} main")
}

/// True while the user is in the middle of an edit: a press that started in `area`, any drag, a field inside `area` with the keyboard,
/// or an open dropdown or colour picker. The edit ends on release, focus lost (Enter, Tab out, Esc, a click elsewhere).
pub(super) fn editing(ctx: &egui::Context, area: egui::Rect) -> bool {
    let typing = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| area.intersects(r.rect));
    let pressed_here = ctx.input(|i| i.pointer.press_origin().is_some_and(|p| area.contains(p)));
    typing || pressed_here || ctx.dragged_id().is_some() || ctx.any_popup_open()
}

/// The inspector's layout rule: while an edit runs (`held` is the rows shown when it began) no row appears, leaves or
/// moves, so nothing shifts under the cursor or leaves You changed mid-edit. Values and each row's changed mark and
/// revert button stay live (their slot is always reserved). Rows the host added or dropped wait for the edit to end.
pub(super) fn hold_rows(fresh: &[PropItem], held: Option<&[PropItem]>) -> Vec<PropItem> {
    let Some(old) = held else { return fresh.to_vec() };
    let now: HashMap<(&str, &str, &str), &PropItem> = fresh.iter().map(|p| ((p.n.as_str(), p.cat.as_str(), p.group.as_str()), p)).collect();
    old.iter()
        .map(|o| match now.get(&(o.n.as_str(), o.cat.as_str(), o.group.as_str())) {
            Some(f) => PropItem { held_r: Some(o.listed()), ..(*f).clone() },
            None => o.clone(),
        })
        .collect()
}

/// A group opened because something in it was changed stays open for this node, so setting the last changed
/// field back to its default does not fold the group under the cursor.
fn auto_open(ui: &egui::Ui, id: egui::Id, salt: &str, changed: bool) -> bool {
    let seen = id.with(("auto_open", salt));
    if changed {
        ui.data_mut(|d| d.insert_temp(seen, true));
    }
    changed || ui.data(|d| d.get_temp::<bool>(seen)).unwrap_or(false)
}

fn pins_file() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("inspector_pins.json"))
}

impl Engine {
    pub(super) fn inspector_pins(&mut self) -> Vec<String> {
        self.xf
            .x
            .insp
            .pins
            .get_or_insert_with(|| {
                pins_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
            })
            .clone()
    }
    pub(super) fn toggle_pin(&mut self, name: &str) {
        let mut pins = self.inspector_pins();
        match pins.iter().position(|p| p == name) {
            Some(i) => {
                pins.remove(i);
            }
            None => pins.push(name.to_string()),
        }
        if let Some(file) = pins_file()
            && let Ok(bytes) = serde_json::to_vec(&pins)
        {
            let _ = crate::util::files::save_file(&file, &bytes);
        }
        self.xf.x.insp.pins = Some(pins);
    }

    pub(super) fn page_state(&mut self, stops: &[Stop]) -> String {
        if self.xf.x.insp.node != self.sel {
            self.xf.x.insp.node = self.sel.clone();
        }
        if !stops.iter().any(|s| s.key == self.xf.x.insp.page) {
            self.xf.x.insp.page = "main".into();
        }
        self.xf.x.insp.page.clone()
    }

    fn rows(&self, ui: &mut egui::Ui, items: &[&PropItem], salt: &str, want: &mut Option<String>, pk: &Pk, acts: &mut Vec<Act>) {
        for item in items {
            self.trait_row(ui, item, salt, want, pk, acts);
        }
    }

    fn class_page(
        &self,
        ui: &mut egui::Ui,
        section: &Section,
        salt: &str,
        want: &mut Option<String>,
        pk: &Pk,
        acts: &mut Vec<Act>,
        filtering: bool,
    ) {
        for (name, rows) in &section.2 {
            if rows.is_empty() {
                continue;
            }
            let id = egui::Id::unique(("prop_group", &section.1, name));
            if name.is_empty() {
                self.subgrouped(ui, id, rows, salt, want, pk, acts, filtering);
            } else {
                let changed = auto_open(ui, id, salt, rows.iter().any(|r| r.listed()));
                if group_head(ui, id, name, changed) || filtering {
                    let names: Vec<&str> = rows.iter().map(|r| r.n.as_str()).collect();
                    let told = self
                        .props
                        .iter()
                        .find(|p| !p.group.is_empty() && super::traits_card::friendly(&p.group) == *name)
                        .map(|p| p.hs.clone());
                    let prefix = told.unwrap_or_else(|| super::traits_card::group_prefix(name, &names));
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("insp_prefix"), prefix));
                    ui.indent(id, |ui| self.subgrouped(ui, id, rows, salt, want, pk, acts, filtering));
                    ui.data_mut(|d| d.remove::<String>(egui::Id::unique("insp_prefix")));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn subgrouped(
        &self,
        ui: &mut egui::Ui,
        id: egui::Id,
        rows: &[&PropItem],
        salt: &str,
        want: &mut Option<String>,
        pk: &Pk,
        acts: &mut Vec<Act>,
        filtering: bool,
    ) {
        let mut subgroups: Vec<(String, Vec<&PropItem>)> = vec![];
        for row in rows {
            let sub = row
                .n
                .rsplit_once('/')
                .map(|(head, _)| head.strip_prefix("theme_override_").unwrap_or(head).replace('_', " "))
                .unwrap_or_default();
            match subgroups.last_mut() {
                Some(last) if last.0 == sub => last.1.push(row),
                _ => subgroups.push((sub, vec![row])),
            }
        }
        for (sub, list) in subgroups {
            if sub.is_empty() {
                self.rows(ui, &list, salt, want, pk, acts);
            } else {
                let title = {
                    let mut c = sub.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                };
                let sid = id.with(&sub);
                let changed = auto_open(ui, sid, salt, list.iter().any(|r| r.listed()));
                if group_head(ui, sid, &title, changed) || filtering {
                    ui.indent(sid, |ui| self.rows(ui, &list, salt, want, pk, acts));
                }
            }
        }
    }

    fn metadata_form(&self, ui: &mut egui::Ui, salt: &str, acts: &mut Vec<Act>) {
        ui.add_space(10.0);
        let id: egui::Id = egui::Id::unique(("add_metadata", salt));
        let mut buffer: (String, String) = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
        let shown_id = id.with("shown");
        let shown: bool = ui.data(|d| d.get_temp(shown_id)).unwrap_or(false);
        if !shown {
            if ui.add_sized([ui.available_width(), theme::size::CONTROL], crate::theme::kit::Button::new("+ Add Metadata")).clicked() {
                ui.data_mut(|d| d.insert_temp(shown_id, true));
            }
            return;
        }
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 70.0) * 0.5).max(60.0);
            ui.add(crate::theme::kit::TextEdit::singleline(&mut buffer.0).hint_text("Name").desired_width(w));
            ui.add(crate::theme::kit::TextEdit::singleline(&mut buffer.1).hint_text("Value").desired_width(w));
            if crate::theme::btn(ui, "Add").clicked() && !buffer.0.trim().is_empty() {
                ui.data_mut(|d| d.insert_temp(shown_id, false));
                let text: String = buffer.1.trim().to_string();
                let value: Value = if text == "true" || text == "false" {
                    json!(text == "true")
                } else if let Ok(whole) = text.parse::<i64>() {
                    json!(whole)
                } else if let Ok(real) = text.parse::<f64>() {
                    json!(real)
                } else {
                    json!(text)
                };
                acts.push(Act::Call("meta", json!([self.sel.clone(), buffer.0.trim(), value]), Rk::Mut));
                buffer = (String::new(), String::new());
            }
        });
        ui.data_mut(|data| data.insert_temp(id, buffer));
    }

    pub(super) fn inspector_pages(
        &self,
        ui: &mut egui::Ui,
        sections: &[Section],
        stops: &[Stop],
        page: &str,
        pins: &[String],
        filtering: bool,
        salt: &str,
        want: &mut Option<String>,
        pk: &Pk,
        acts: &mut Vec<Act>,
    ) -> Option<String> {
        let go: Option<String> = None;
        let _ = page;
        let full = ui.available_rect_before_wrap();
        ui.painter().hline(full.x_range(), full.top() + 0.5, Stroke::new(1.0, theme::SEPARATOR));
        let rest = full;
        ui.allocate_rect(full, Sense::hover());
        ui.scope_builder(egui::UiBuilder::new().max_rect(rest).id_salt("insp_page"), |ui| {
            egui::ScrollArea::vertical().id_salt(("eng_props", "all")).auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::NONE.inner_margin(egui::Margin { left: 4, right: 6, top: 0, bottom: 12 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if filtering {
                        let mut any = false;
                        for (index, section) in sections.iter().enumerate() {
                            if section.2.iter().all(|g| g.1.is_empty()) {
                                continue;
                            }
                            any = true;
                            let stop = stops.iter().find(|s| s.which == Which::Class(index));
                            let title = if section.1.is_empty() { "Other" } else { section.1.as_str() };
                            let _ = class_band(
                                ui,
                                egui::Id::unique(("band_filter", salt, title)),
                                title,
                                stop.map_or(Glyph::Generic, |s| s.glyph),
                                stop.map_or(theme::TEXT_SECONDARY, |s| s.colour),
                            );
                            self.class_page(ui, section, salt, want, pk, acts, true);
                        }
                        if !any {
                            ui.add_space(10.0);
                            ui.label(RichText::new("No property has that name").color(theme::TEXT_MUTED));
                        }
                        return;
                    }
                    for stop in stops {
                        match stop.which {
                            Which::Main => {
                                if !class_band(ui, egui::Id::unique(("band", salt, "main")), "General", stop.glyph, theme::ACCENT) {
                                    continue;
                                }
                                self.special_cards(ui, acts);
                                let (changed, pinned, everyday) = main_rows(sections, pins);
                                let main = main_salt(salt);
                                for (title, list, open) in
                                    [("You changed", changed, true), ("Pinned", pinned, true), ("Common", everyday, true)]
                                {
                                    if list.is_empty() {
                                        continue;
                                    }
                                    let id = egui::Id::unique(("main_group", title));
                                    if group_head(ui, id, title, open) {
                                        ui.indent(id, |ui| self.rows(ui, &list, &main, want, pk, acts));
                                    }
                                }
                                ui.add_space(8.0);
                                self.script_card(ui, acts);
                            }
                            Which::Class(i) => {
                                if !class_band(
                                    ui,
                                    egui::Id::unique(("band", salt, &sections[i].1)),
                                    &sections[i].1,
                                    stop.glyph,
                                    stop.colour,
                                ) {
                                    continue;
                                }
                                if matches!(sections[i].1.as_str(), "Sprite2D" | "Sprite3D" | "TextureRect") && self.card_shows_texture() {
                                    self.sprite_card(ui, acts);
                                }
                                self.class_page(ui, &sections[i], salt, want, pk, acts, false);
                            }
                            Which::Script => {
                                if !class_band(ui, egui::Id::unique(("band", salt, "script")), "Script", stop.glyph, stop.colour) {
                                    continue;
                                }
                                self.script_card(ui, acts);
                                self.metadata_form(ui, salt, acts);
                            }
                        }
                    }
                });
            });
        });
        go
    }
}

/// The bold header of a class: click it to fold everything under it. True while it is open.
fn class_band(ui: &mut egui::Ui, id: egui::Id, title: &str, glyph: Glyph, colour: Color32) -> bool {
    crate::theme::kit::Fold::new(title)
        .id_salt(id)
        .default_open(true)
        .icon_with(|painter, at| kind_glyphs::paint(painter, at, glyph, colour))
        .head(ui)
}

pub(super) fn group_head(ui: &mut egui::Ui, id: egui::Id, name: &str, open_by_default: bool) -> bool {
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(open_by_default);
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 24.0), Sense::click(), "Group header");
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, if resp.hovered() { theme::HOVER } else { theme::BAR });
    painter.text(
        rect.left_center() + vec2(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        if open { "▾" } else { "▸" },
        FontId::proportional(crate::theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(rect.left_top(), vec2(2.0, rect.height())),
        1.0,
        if open { theme::SELECTED_EDGE } else { theme::CONTROL },
    );
    painter.text(
        rect.left_center() + vec2(22.0, 0.0),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::new(crate::theme::text::BODY, theme::semibold()),
        theme::TEXT,
    );
    if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    let open = if resp.clicked() { !open } else { open };
    ui.add_space(2.0);
    open
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/inspector_pages/tests.rs"]
mod tests;
