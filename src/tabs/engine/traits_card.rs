use super::kind_glyphs;
use super::kinds::Glyph;
use super::panels::{prop_edit, Out, Pk};
use super::*;
use eframe::egui::{vec2, Color32, RichText};

const PLACE: [&str; 4] = ["position", "rotation", "scale", "size"];
const LOOK: [&str; 11] = ["visible", "modulate", "self_modulate", "z_index", "texture", "mesh", "material_override", "text", "color", "light_energy", "light_color"];
const BEHAVE: [&str; 1] = ["process_mode"];

struct Spec {
    ancestor: &'static str,
    title: &'static str,
    glyph: Glyph,
    names: &'static [&'static str],
}

const SPECS: &[Spec] = &[
    Spec { ancestor: "Light3D", title: "Light", glyph: Glyph::Lamp, names: &["light_color", "light_energy", "light_indirect_energy", "light_specular", "shadow_enabled", "shadow_contact_shadows_allow", "shadow_contact_shadows_blur", "omni_range", "spot_range", "spot_angle", "directional_shadow_mode"] },
    Spec { ancestor: "Camera3D", title: "Lens", glyph: Glyph::Camera, names: &["fov", "near", "far", "projection", "size", "current", "keep_aspect"] },
    Spec { ancestor: "Camera2D", title: "Lens", glyph: Glyph::Camera, names: &["zoom", "offset", "anchor_mode", "position_smoothing_enabled", "position_smoothing_speed", "limit_left", "limit_top", "limit_right", "limit_bottom"] },
    Spec { ancestor: "CollisionObject3D", title: "Physics", glyph: Glyph::Solid, names: &["collision_layer", "collision_mask", "mass", "gravity_scale", "linear_damp", "angular_damp", "freeze", "lock_rotation", "can_sleep"] },
    Spec { ancestor: "CollisionObject2D", title: "Physics", glyph: Glyph::Solid, names: &["collision_layer", "collision_mask", "mass", "gravity_scale", "linear_damp", "angular_damp", "freeze", "lock_rotation", "can_sleep"] },
    Spec { ancestor: "Area3D", title: "Zone", glyph: Glyph::Zone, names: &["monitoring", "monitorable", "priority", "gravity_space_override"] },
    Spec { ancestor: "Area2D", title: "Zone", glyph: Glyph::Zone, names: &["monitoring", "monitorable", "priority", "gravity_space_override"] },
    Spec { ancestor: "AudioStreamPlayer3D", title: "Sound", glyph: Glyph::Sound, names: &["stream", "volume_db", "pitch_scale", "autoplay", "max_distance", "unit_size", "bus"] },
    Spec { ancestor: "AudioStreamPlayer2D", title: "Sound", glyph: Glyph::Sound, names: &["stream", "volume_db", "pitch_scale", "autoplay", "max_distance", "bus"] },
    Spec { ancestor: "AudioStreamPlayer", title: "Sound", glyph: Glyph::Sound, names: &["stream", "volume_db", "pitch_scale", "autoplay", "bus"] },
    Spec { ancestor: "Label", title: "Text", glyph: Glyph::Text, names: &["text", "horizontal_alignment", "vertical_alignment", "autowrap_mode", "resize_font_to_fit", "minimum_font_size", "maximum_font_size", "uppercase"] },
    Spec { ancestor: "RichTextLabel", title: "Text", glyph: Glyph::Text, names: &["text", "bbcode_enabled", "fit_content", "scroll_active", "autowrap_mode", "resize_font_to_fit", "minimum_font_size", "maximum_font_size"] },
    Spec { ancestor: "BaseButton", title: "Button", glyph: Glyph::Button, names: &["text", "icon", "disabled", "toggle_mode", "flat"] },
    Spec { ancestor: "Sprite2D", title: "Picture", glyph: Glyph::Sprite, names: &["centered", "offset", "flip_h", "flip_v", "hframes", "vframes", "frame", "region_enabled"] },
    Spec { ancestor: "Sprite3D", title: "Picture", glyph: Glyph::Sprite, names: &["centered", "offset", "flip_h", "flip_v", "billboard", "pixel_size", "hframes", "vframes", "frame"] },
    Spec { ancestor: "AnimatedSprite2D", title: "Frames", glyph: Glyph::Sprite, names: &["sprite_frames", "animation", "autoplay", "speed_scale", "centered", "flip_h", "flip_v"] },
    Spec { ancestor: "AnimationPlayer", title: "Animator", glyph: Glyph::Animator, names: &["current_animation", "autoplay", "speed_scale", "playback_default_blend_time"] },
    Spec { ancestor: "Timer", title: "Timer", glyph: Glyph::Timer, names: &["wait_time", "one_shot", "autostart"] },
    Spec { ancestor: "Trail3D", title: "Trail", glyph: Glyph::Path, names: &["emitting", "lifetime", "max_length", "width", "color", "limit_mode"] },
    Spec { ancestor: "TileMapLayer", title: "Tiles", glyph: Glyph::Tiles, names: &["tile_set", "collision_enabled", "y_sort_enabled"] },
    Spec { ancestor: "Control", title: "Layout", glyph: Glyph::Panel, names: &["custom_minimum_size", "size_flags_horizontal", "size_flags_vertical", "mouse_filter", "focus_mode"] },
];

fn friendly(name: &str) -> String {
    let spaced: String = name.replace('_', " ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

fn meaningful(text: &str) -> bool {
    text.chars().any(|letter| letter.is_alphanumeric())
}

fn is_plain(item: &PropItem) -> bool {
    item.cat.is_empty() && item.group.is_empty()
}

pub(super) fn card(ui: &mut egui::Ui, title: &str, glyph: Glyph, add_rows: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(theme::INK2).corner_radius(3.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
            kind_glyphs::paint(ui.painter(), rect.center(), glyph, theme::EMBER_HI);
            ui.label(RichText::new(title).strong().size(12.5).color(theme::EMBER_HI));
        });
        ui.add_space(4.0);
        add_rows(ui);
    });
    ui.add_space(theme::GAP);
}

impl Engine {
    fn trait_row(&self, ui: &mut egui::Ui, item: &PropItem, salt: &str, want_classes: &mut Option<String>, pk: &Pk, acts: &mut Vec<Act>) {
        let mut out: Out = Out::None;
        let stacked: bool = matches!(item.t, 5 | 6 | 9 | 10 | 12) && item.s.contains('(');
        let changed: bool = item.r;
        let mut revert: bool = false;
        if stacked {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(friendly(&item.n)).color(theme::BONE2).size(12.0));
                if item.n == "scale" || item.n == "zoom" {
                    let id: egui::Id = egui::Id::new(if item.n == "zoom" { "zoom_link" } else { "scale_link" });
                    let mut linked: bool = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(item.n == "zoom");
                    if ui.selectable_label(linked, RichText::new(if linked { "Linked" } else { "Link" }).size(11.0)).on_hover_text("Change all sizes together, keeping their ratio").clicked() {
                        linked = !linked;
                        ui.data_mut(|data| data.insert_temp(id, linked));
                    }
                }
                if changed && theme::sbtn(ui, "↺").on_hover_text("Back to the default").clicked() {
                    revert = true;
                }
            });
            out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
            ui.add_space(2.0);
        } else {
            theme::row(ui, |ui| {
                let label = ui.add_sized([(ui.available_width() * 0.28).clamp(64.0, 112.0), theme::ROW_H], egui::Label::new(RichText::new(friendly(&item.n)).color(theme::BONE2).size(12.0)).truncate().sense(egui::Sense::click()));
                if item.t == 24 { label.context_menu(|ui| self.res_slot_menu(ui, item, acts)); }
                if changed && theme::sbtn(ui, "↺").on_hover_text("Back to the default").clicked() {
                    revert = true;
                }
                if item.t == 24 && item.res.starts_with("AudioStream") && item.rp.starts_with("res://") {
                    if ui.small_button("▶").on_hover_text("Listen").clicked() {
                        acts.push(Act::Call("audio_preview", json!([item.rp]), Rk::Toast));
                    }
                    if ui.small_button("■").on_hover_text("Stop").clicked() {
                        acts.push(Act::Call("audio_preview", json!([""]), Rk::Quiet));
                    }
                }
                if item.t == 24 && item.h != 34 {
                    ui.menu_button("▾", |ui| self.res_slot_menu(ui, item, acts)).response.on_hover_text("New, load, edit, copy or clear this resource");
                }
                out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
            });
        }
        if revert {
            out = if item.d.is_empty() && item.t == 24 { Out::Clear } else { Out::Set(item.d.clone()) };
        }
        match out {
            Out::Set(text) => acts.push(Act::SetProp(item.n.clone(), text)),
            Out::Push => acts.push(Act::PushSub(item.n.clone())),
            Out::Clear => acts.push(Act::SetProp(item.n.clone(), String::new())),
            Out::NewRes(class) => acts.push(Act::Call("newres", json!([self.sel.clone(), self.sub.clone(), item.n.clone(), class]), Rk::Mut)),
            Out::None => {}
        }
    }

    pub(super) fn traits_body(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, filter: &str, salt: &str, want_classes: &mut Option<String>, pk: &Pk) {
        let filtering: bool = !filter.is_empty();
        let fold: Option<bool> = ui.data_mut(|data| data.remove_temp::<bool>(egui::Id::new("props_fold_all")));
        let open_by_default = |name: &str| matches!(name.to_lowercase().as_str(), "transform" | "visibility" | "process" | "collision" | "motion" | "light" | "shadow" | "lens" | "mesh" | "text");
        let mut sections: Vec<(String, String, Vec<(String, Vec<&PropItem>)>)> = vec![];
        let mut cat: String = String::new();
        let mut group: String = String::new();
        for item in &self.props {
            if !item.cat.is_empty() {
                cat = if meaningful(&item.cat) { super::kinds::pretty(&item.cat) } else { String::new() };
                group.clear();
                sections.push((cat.clone(), item.cat.trim().to_string(), vec![]));
                continue;
            }
            if !item.group.is_empty() {
                group = if meaningful(&item.group) { friendly(&item.group) } else { String::new() };
                continue;
            }
            if item.n == "script" || (!filtering && item.n == "texture" && self.card_shows_texture()) || (filtering && !item.n.to_lowercase().replace('_', " ").contains(&filter.replace('_', " "))) {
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
        egui::ScrollArea::vertical().id_salt("eng_props").auto_shrink([false, false]).show(ui, |ui| {
            if !filtering {
                self.script_card(ui, acts);
                self.special_cards(ui, acts);
            }
            for (head, raw_class, groups) in &sections {
                if groups.iter().all(|g| g.1.is_empty()) {
                    continue;
                }
                if !head.is_empty() {
                    ui.add_space(4.0);
                    egui::Frame::new().fill(theme::INK0).stroke(egui::Stroke::new(1.0, theme::LINE)).corner_radius(2.0).inner_margin(egui::Margin::symmetric(6, 5)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let width: f32 = ui.painter().layout_no_wrap(head.clone(), egui::FontId::proportional(12.5), theme::BONE).size().x + 22.0;
                            ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
                            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                            kind_glyphs::paint(ui.painter(), rect.center(), super::kinds::glyph_of(raw_class), super::kinds::family_color(super::kinds::family(raw_class)));
                            ui.label(RichText::new(head).strong().size(12.5).color(theme::BONE));
                        });
                    });
                    ui.add_space(2.0);
                }
                for (name, rows) in groups {
                    if rows.is_empty() {
                        continue;
                    }
                    if name.is_empty() {
                        for item in rows {
                            self.trait_row(ui, item, salt, want_classes, pk, acts);
                        }
                    } else {
                        egui::CollapsingHeader::new(RichText::new(name).strong().color(theme::BONE)).id_salt(("prop_group", salt, head, name)).default_open(open_by_default(name)).open(if filtering { Some(true) } else { fold }).show(ui, |ui| {
                            for item in rows {
                                self.trait_row(ui, item, salt, want_classes, pk, acts);
                            }
                        });
                    }
                }
            }
            if !filtering && !self.sel.is_empty() {
                ui.add_space(8.0);
                let id: egui::Id = egui::Id::new(("add_metadata", salt));
                let mut buffer: (String, String) = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut buffer.0).hint_text("Metadata name").desired_width(110.0));
                    ui.add(egui::TextEdit::singleline(&mut buffer.1).hint_text("value").desired_width(90.0));
                    if ui.button("+ Add Metadata").clicked() && !buffer.0.trim().is_empty() {
                        let text: String = buffer.1.trim().to_string();
                        let value: Value = if text == "true" || text == "false" { json!(text == "true") } else if let Ok(whole) = text.parse::<i64>() { json!(whole) } else if let Ok(real) = text.parse::<f64>() { json!(real) } else { json!(text) };
                        acts.push(Act::Call("meta", json!([self.sel.clone(), buffer.0.trim(), value]), Rk::Mut));
                        buffer = (String::new(), String::new());
                    }
                });
                ui.data_mut(|data| data.insert_temp(id, buffer));
            }
        });
        let _ = Color32::WHITE;
    }
}
