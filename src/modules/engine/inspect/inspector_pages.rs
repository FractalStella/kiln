use super::kind_glyphs;
use super::kinds::{self, Glyph};
use super::panels::Pk;
use super::*;
use eframe::egui::{Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};

pub(super) const RAIL_WIDTH: f32 = 58.0;
const STOP_HEIGHT: f32 = 54.0;
const RAIL_BG: Color32 = Color32::from_rgb(5, 4, 4);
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
    pub name: String,
    pub glyph: Glyph,
    pub colour: Color32,
    pub changed: usize,
}

pub(super) type Section<'a> = (String, String, Vec<(String, Vec<&'a PropItem>)>);

pub(super) fn short_name(class: &str) -> String {
    match class {
        "Node2D" | "Node3D" => "Move".into(),
        "CanvasItem" => "Draw".into(),
        "Node" => "Node".into(),
        "VisualInstance3D" => "Seen".into(),
        "GeometryInstance3D" => "Surface".into(),
        "CollisionObject2D" | "CollisionObject3D" => "Collide".into(),
        "PhysicsBody2D" | "PhysicsBody3D" => "Physics".into(),
        "Control" => "Layout".into(),
        "CharacterBody2D" | "CharacterBody3D" => "Walker".into(),
        "RigidBody2D" | "RigidBody3D" => "Rigid".into(),
        "StaticBody2D" | "StaticBody3D" => "Static".into(),
        "AnimatedSprite2D" | "AnimatedSprite3D" => "Frames".into(),
        "AnimationPlayer" | "AnimationTree" => "Animate".into(),
        "AnimationMixer" => "Mixer".into(),
        "AudioStreamPlayer" | "AudioStreamPlayer2D" | "AudioStreamPlayer3D" => "Sound".into(),
        "TileMapLayer" | "TileMap" => "Tiles".into(),
        "CanvasLayer" => "Layer".into(),
        "CollisionShape2D" | "CollisionShape3D" => "Shape".into(),
        "GPUParticles2D" | "GPUParticles3D" | "CPUParticles2D" | "CPUParticles3D" => "Sparks".into(),
        "" => "Other".into(),
        _ => {
            let trimmed = class.trim_end_matches("2D").trim_end_matches("3D");
            let chars: Vec<char> = trimmed.chars().collect();
            let caps = chars.iter().take_while(|c| c.is_uppercase()).count();
            let start = if caps > 1 && caps < chars.len() { caps - 1 } else { 0 };
            let first: String = if caps > 1 && caps == chars.len() {
                trimmed.to_string()
            } else {
                chars[start..].iter().enumerate().take_while(|(i, c)| *i == 0 || !c.is_uppercase()).map(|(_, c)| *c).collect()
            };
            if first.chars().count() > 8 { first.chars().take(7).chain(std::iter::once('…')).collect() } else { first }
        }
    }
}

fn changed_in(section: &Section) -> usize {
    section.2.iter().map(|g| g.1.iter().filter(|p| p.r).count()).sum()
}

pub(super) fn stops(sections: &[Section]) -> Vec<Stop> {
    let total: usize = sections.iter().map(changed_in).sum();
    let mut out = vec![Stop {
        which: Which::Main,
        key: "main".into(),
        name: "Main".into(),
        glyph: Glyph::Scene,
        colour: theme::BONE,
        changed: total,
    }];
    let mut used: HashSet<String> = ["Main".to_string(), "Script".to_string()].into();
    for (index, section) in sections.iter().enumerate() {
        if section.2.iter().all(|g| g.1.is_empty()) {
            continue;
        }
        let mut name = short_name(&section.1);
        if used.contains(&name) {
            name = format!("{name} 2");
        }
        used.insert(name.clone());
        out.push(Stop {
            which: Which::Class(index),
            key: section.1.clone(),
            name,
            glyph: match section.1.as_str() {
                "Node2D" | "Node3D" => Glyph::Marker,
                "Node" => Glyph::Generic,
                "CanvasItem" | "VisualInstance3D" | "GeometryInstance3D" => Glyph::Sprite,
                other => kinds::glyph_of(other),
            },
            colour: kinds::family_color(kinds::family(&section.1)),
            changed: changed_in(section),
        });
    }
    out.push(Stop {
        which: Which::Script,
        key: "script".into(),
        name: "Script".into(),
        glyph: Glyph::Script,
        colour: theme::GOLD,
        changed: 0,
    });
    out
}

pub(super) fn main_rows<'a>(sections: &[Section<'a>], pins: &[String]) -> (Vec<&'a PropItem>, Vec<&'a PropItem>, Vec<&'a PropItem>) {
    let all: Vec<&'a PropItem> = sections.iter().flat_map(|s| s.2.iter().flat_map(|g| g.1.iter().copied())).collect();
    let changed: Vec<&PropItem> = all.iter().copied().filter(|p| p.r).collect();
    let pinned: Vec<&PropItem> = pins.iter().filter_map(|n| all.iter().copied().find(|p| &p.n == n && !p.r)).collect();
    let everyday: Vec<&PropItem> =
        EVERYDAY.iter().filter_map(|n| all.iter().copied().find(|p| p.n == *n && !p.r && !pins.contains(&p.n))).collect();
    (changed, pinned, everyday)
}

fn pins_file() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("inspector_pins.json"))
}

fn rail_stop(ui: &mut egui::Ui, stop: &Stop, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(RAIL_WIDTH, STOP_HEIGHT), Sense::click());
    let painter = ui.painter_at(rect);
    if on {
        painter.rect_filled(rect, 0.0, theme::DEEP);
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, stop.colour);
        for y in [rect.top() + 0.5, rect.bottom() - 0.5] {
            painter.hline(rect.x_range(), y, Stroke::new(1.0, theme::LINE));
        }
    } else {
        if response.hovered() {
            painter.rect_filled(rect, 0.0, theme::INK2);
        }
        painter.vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, theme::LINE));
    }
    if stop.which == Which::Script && !on {
        painter.hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, theme::LINE));
    }
    kind_glyphs::paint(&painter, rect.center() - vec2(0.0, 8.0), stop.glyph, stop.colour);
    let ink = if on { theme::BONE } else { theme::BONE2 };
    painter.text(
        rect.center() + vec2(0.0, 15.0),
        egui::Align2::CENTER_CENTER,
        theme::elide(&painter, &stop.name, &FontId::proportional(11.0), RAIL_WIDTH - 6.0, false),
        FontId::proportional(11.0),
        ink,
    );
    if stop.changed > 0 && stop.which != Which::Main {
        painter.circle_filled(pos2(rect.right() - 12.0, rect.top() + 11.0), 3.5, theme::EMBER_HI);
    }
    let label = stop.name.clone();
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, &label));
    let tip = if stop.changed > 0 { format!("{}: {} changed", stop.name, stop.changed) } else { stop.name.clone() };
    response.on_hover_text(tip).clicked()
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
            let _ = crate::project::write_bytes_atomic(&file, &bytes);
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

    fn class_page(&self, ui: &mut egui::Ui, section: &Section, salt: &str, want: &mut Option<String>, pk: &Pk, acts: &mut Vec<Act>, filtering: bool) {
        for (name, rows) in &section.2 {
            if rows.is_empty() {
                continue;
            }
            let id = egui::Id::new(("prop_group", &section.1, name));
            if name.is_empty() {
                self.subgrouped(ui, id, rows, salt, want, pk, acts, filtering);
            } else {
                let changed = rows.iter().any(|r| r.r);
                if group_head(ui, id, name, changed) || filtering {
                    let names: Vec<&str> = rows.iter().map(|r| r.n.as_str()).collect();
                    let told = self.props.iter().find(|p| !p.group.is_empty() && super::traits_card::friendly(&p.group) == *name).map(|p| p.hs.clone());
                    let prefix = told.unwrap_or_else(|| super::traits_card::group_prefix(name, &names));
                    ui.data_mut(|d| d.insert_temp(egui::Id::new("insp_prefix"), prefix));
                    ui.indent(id, |ui| self.subgrouped(ui, id, rows, salt, want, pk, acts, filtering));
                    ui.data_mut(|d| d.remove::<String>(egui::Id::new("insp_prefix")));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn subgrouped(&self, ui: &mut egui::Ui, id: egui::Id, rows: &[&PropItem], salt: &str, want: &mut Option<String>, pk: &Pk, acts: &mut Vec<Act>, filtering: bool) {
        let mut subgroups: Vec<(String, Vec<&PropItem>)> = vec![];
        for row in rows {
            let sub = row.n.rsplit_once('/').map(|(head, _)| head.strip_prefix("theme_override_").unwrap_or(head).replace('_', " ")).unwrap_or_default();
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
                let changed = list.iter().any(|r| r.r);
                if group_head(ui, sid, &title, changed) || filtering {
                    ui.indent(sid, |ui| self.rows(ui, &list, salt, want, pk, acts));
                }
            }
        }
    }

    fn metadata_form(&self, ui: &mut egui::Ui, salt: &str, acts: &mut Vec<Act>) {
        ui.add_space(10.0);
        let id: egui::Id = egui::Id::new(("add_metadata", salt));
        let mut buffer: (String, String) = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
        let shown_id = id.with("shown");
        let shown: bool = ui.data(|d| d.get_temp(shown_id)).unwrap_or(false);
        if !shown {
            if ui.add_sized([ui.available_width(), theme::ROW_H - 2.0], egui::Button::new("+ Add Metadata")).clicked() {
                ui.data_mut(|d| d.insert_temp(shown_id, true));
            }
            return;
        }
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 70.0) * 0.5).max(60.0);
            ui.add(egui::TextEdit::singleline(&mut buffer.0).hint_text("Name").desired_width(w));
            ui.add(egui::TextEdit::singleline(&mut buffer.1).hint_text("Value").desired_width(w));
            if ui.button("Add").clicked() && !buffer.0.trim().is_empty() {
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
        let mut go: Option<String> = None;
        let full = ui.available_rect_before_wrap();
        ui.painter().hline(full.x_range(), full.top() + 0.5, Stroke::new(1.0, theme::LINE));
        let rail = Rect::from_min_max(full.min, pos2(full.min.x + RAIL_WIDTH, full.max.y));
        let rest = Rect::from_min_max(pos2(rail.max.x, full.min.y), full.max);
        ui.allocate_rect(full, Sense::hover());
        ui.painter().rect_filled(rail, CornerRadius { sw: 4, ..Default::default() }, RAIL_BG);
        ui.painter().vline(rail.right() - 0.5, rail.y_range(), Stroke::new(1.0, theme::LINE));
        ui.scope_builder(egui::UiBuilder::new().max_rect(rail).id_salt("insp_rail"), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            egui::ScrollArea::vertical()
                .id_salt("insp_rail_scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for stop in stops {
                        if rail_stop(ui, stop, !filtering && stop.key == page) {
                            go = Some(stop.key.clone());
                        }
                    }
                });
        });
        if !ui.ctx().text_edit_focused() {
            const KEYS: [egui::Key; 9] = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            for (index, stop) in stops.iter().enumerate().take(9) {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, KEYS[index])) {
                    go = Some(stop.key.clone());
                }
            }
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(rest).id_salt("insp_page"), |ui| {
            let shown = stops.iter().find(|s| s.key == page);
            egui::ScrollArea::vertical().id_salt(("eng_props", page)).auto_shrink([false, false]).show(ui, |ui| {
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
                            class_band(ui, title, stop.map_or(Glyph::Generic, |s| s.glyph), stop.map_or(theme::BONE2, |s| s.colour));
                            self.class_page(ui, section, salt, want, pk, acts, true);
                        }
                        if !any {
                            ui.add_space(10.0);
                            ui.label(RichText::new("No property has that name").color(theme::BONE3));
                        }
                        return;
                    }
                    let Some(stop) = shown else { return };
                    match stop.which {
                        Which::Main => {
                            class_band(ui, "Main", stop.glyph, theme::EMBER_HI);
                            self.special_cards(ui, acts);
                            let (changed, pinned, everyday) = main_rows(sections, pins);
                            for (title, list, open) in [("You Changed", changed, true), ("Pinned", pinned, true), ("Everyday", everyday, true)] {
                                if list.is_empty() {
                                    continue;
                                }
                                let id = egui::Id::new(("main_group", title));
                                if group_head(ui, id, title, open) {
                                    ui.indent(id, |ui| self.rows(ui, &list, salt, want, pk, acts));
                                }
                            }
                            ui.add_space(8.0);
                            self.script_card(ui, acts);
                        }
                        Which::Class(i) => {
                            class_band(ui, &sections[i].1, stop.glyph, stop.colour);
                            if matches!(sections[i].1.as_str(), "Sprite2D" | "Sprite3D" | "TextureRect") && self.card_shows_texture() {
                                self.sprite_card(ui, acts);
                            }
                            self.class_page(ui, &sections[i], salt, want, pk, acts, false);
                        }
                        Which::Script => {
                            class_band(ui, "Script", stop.glyph, stop.colour);
                            self.script_card(ui, acts);
                            self.metadata_form(ui, salt, acts);
                        }
                    }
                });
            });
        });
        go
    }
}

fn class_band(ui: &mut egui::Ui, title: &str, glyph: Glyph, colour: Color32) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, theme::INK3);
    let font = FontId::new(13.0, theme::semibold());
    let text_w = painter.layout_no_wrap(title.to_string(), font.clone(), theme::BONE).size().x;
    let start = rect.center().x - (text_w + 22.0) * 0.5;
    kind_glyphs::paint(painter, pos2(start + 8.0, rect.center().y), glyph, colour);
    painter.text(pos2(start + 22.0, rect.center().y), egui::Align2::LEFT_CENTER, title, font, theme::BONE);
    ui.add_space(2.0);
}

pub(super) fn group_head(ui: &mut egui::Ui, id: egui::Id, name: &str, open_by_default: bool) -> bool {
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(open_by_default);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, if resp.hovered() { theme::INK2 } else { theme::INK1 });
    painter.text(rect.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, if open { "▾" } else { "▸" }, FontId::proportional(11.0), theme::BONE3);
    painter.text(rect.left_center() + vec2(22.0, 0.0), egui::Align2::LEFT_CENTER, name, FontId::new(12.0, theme::semibold()), theme::BONE2);
    if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, name));
    let open = if resp.clicked() { !open } else { open };
    ui.add_space(2.0);
    open
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/inspector_pages/tests.rs"]
mod tests;
