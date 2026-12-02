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
        "" => "Other".into(),
        _ => {
            let trimmed = class.trim_end_matches("2D").trim_end_matches("3D");
            let first: String = trimmed.chars().enumerate().take_while(|(i, c)| *i == 0 || !c.is_uppercase()).map(|(_, c)| c).collect();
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

fn subheading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(RichText::new(text.to_uppercase()).font(FontId::new(11.0, theme::semibold())).color(theme::BONE3)).truncate(),
        );
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width().max(0.0), 12.0), Sense::hover());
        if line.width() > 6.0 {
            ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, theme::LINE));
        }
    });
    ui.add_space(2.0);
}

fn page_head(ui: &mut egui::Ui, title: &str, colour: Color32, changed: usize) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STOP_HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect);
    let left = rect.left() + 10.0;
    let note = if changed == 0 { String::new() } else { format!("{changed} changed") };
    let note_width = if note.is_empty() {
        0.0
    } else {
        painter.layout_no_wrap(note.clone(), FontId::proportional(11.0), theme::EMBER_HI).size().x + 10.0
    };
    let room = (rect.width() - 20.0 - note_width).max(20.0);
    let name = theme::elide(&painter, title, &FontId::new(16.0, theme::semibold()), room, false);
    painter.text(pos2(left, rect.center().y), egui::Align2::LEFT_CENTER, name, FontId::new(16.0, theme::semibold()), colour);
    if !note.is_empty() {
        painter.text(
            pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            note,
            FontId::proportional(11.0),
            theme::EMBER_HI,
        );
    }
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, theme::LINE));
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

    fn class_page(&self, ui: &mut egui::Ui, section: &Section, salt: &str, want: &mut Option<String>, pk: &Pk, acts: &mut Vec<Act>) {
        if matches!(section.1.as_str(), "Sprite2D" | "Sprite3D" | "TextureRect") && self.card_shows_texture() {
            ui.add_space(6.0);
            self.sprite_card(ui, acts);
        }
        for (name, rows) in &section.2 {
            if rows.is_empty() {
                continue;
            }
            if name.is_empty() {
                self.rows(ui, rows, salt, want, pk, acts);
            } else if rows.len() > 24 {
                egui::CollapsingHeader::new(RichText::new(name).strong().color(theme::BONE))
                    .id_salt(("prop_group", salt, &section.0, name))
                    .default_open(false)
                    .show(ui, |ui| self.rows(ui, rows, salt, want, pk, acts));
            } else {
                subheading(ui, name);
                self.rows(ui, rows, salt, want, pk, acts);
            }
        }
    }

    fn metadata_form(&self, ui: &mut egui::Ui, salt: &str, acts: &mut Vec<Act>) {
        ui.add_space(10.0);
        let id: egui::Id = egui::Id::new(("add_metadata", salt));
        let mut buffer: (String, String) = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut buffer.0).hint_text("Metadata name").desired_width(100.0));
            ui.add(egui::TextEdit::singleline(&mut buffer.1).hint_text("value").desired_width(80.0));
            if ui.button("+ Add Metadata").clicked() && !buffer.0.trim().is_empty() {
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
            if filtering {
                page_head(ui, "Found", theme::EMBER_HI, 0);
            } else if let Some(stop) = shown {
                match stop.which {
                    Which::Main => page_head(ui, "Main", theme::EMBER_HI, stop.changed),
                    Which::Class(i) => page_head(ui, &sections[i].1, stop.colour, stop.changed),
                    Which::Script => page_head(ui, "Script", stop.colour, 0),
                }
            }
            egui::ScrollArea::vertical().id_salt(("eng_props", page)).auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::NONE.inner_margin(egui::Margin { left: 10, right: 6, top: 2, bottom: 10 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if filtering {
                        let mut any = false;
                        for section in sections.iter().filter(|s| s.2.iter().any(|g| !g.1.is_empty())) {
                            any = true;
                            subheading(ui, if section.1.is_empty() { "Other" } else { &section.1 });
                            for (_, rows) in &section.2 {
                                self.rows(ui, rows, salt, want, pk, acts);
                            }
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
                            ui.add_space(6.0);
                            self.special_cards(ui, acts);
                            let (changed, pinned, everyday) = main_rows(sections, pins);
                            if !changed.is_empty() {
                                subheading(ui, "You changed");
                                self.rows(ui, &changed, salt, want, pk, acts);
                            }
                            if !pinned.is_empty() {
                                subheading(ui, "Pinned");
                                self.rows(ui, &pinned, salt, want, pk, acts);
                            }
                            if !everyday.is_empty() {
                                subheading(ui, "Everyday");
                                self.rows(ui, &everyday, salt, want, pk, acts);
                            }
                            ui.add_space(8.0);
                            self.script_card(ui, acts);
                        }
                        Which::Class(i) => self.class_page(ui, &sections[i], salt, want, pk, acts),
                        Which::Script => {
                            ui.add_space(8.0);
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

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/inspector_pages/tests.rs"]
mod tests;
