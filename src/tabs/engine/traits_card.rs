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
    egui::Frame::new().fill(theme::INK2).corner_radius(10.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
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
        theme::row(ui, |ui| {
            let label = ui.add_sized([(ui.available_width() * 0.32).clamp(78.0, 112.0), theme::ROW_H], egui::Label::new(RichText::new(friendly(&item.n)).color(theme::BONE2).size(12.0)).truncate().sense(egui::Sense::click()));
            if item.t == 24 { label.context_menu(|ui| self.res_slot_menu(ui, item, acts)); }
            out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
            let changed: bool = !item.d.is_empty() && item.d != item.s && item.res.is_empty();
            if changed && theme::sbtn(ui, "↺").on_hover_text("Back to the default").clicked() {
                out = Out::Set(item.d.clone());
            }
        });
        match out {
            Out::Set(text) => acts.push(Act::SetProp(item.n.clone(), text)),
            Out::Push => acts.push(Act::PushSub(item.n.clone())),
            Out::Clear => acts.push(Act::SetProp(item.n.clone(), String::new())),
            Out::NewRes(class) => acts.push(Act::Call("newres", json!([self.sel.clone(), self.sub.clone(), item.n.clone(), class]), Rk::Mut)),
            Out::None => {}
        }
    }

    pub(super) fn traits_body(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, filter: &str, salt: &str, want_classes: &mut Option<String>, pk: &Pk) {
        let mut carded: Vec<&str> = PLACE.iter().chain(LOOK.iter()).chain(BEHAVE.iter()).copied().collect();
        let matching: Vec<&Spec> = SPECS.iter().filter(|spec| super::kinds::is_a(&self.props_cls, spec.ancestor)).collect();
        for spec in &matching {
            carded.extend(spec.names.iter().copied());
        }
        carded.push("script");
        let filtering: bool = !filter.is_empty();
        egui::ScrollArea::vertical().id_salt("eng_props").auto_shrink([false, false]).show(ui, |ui| {
            if !filtering {
                self.script_card(ui, acts);
                for (title, glyph, names) in [("Place", Glyph::Marker, &PLACE[..]), ("Look", Glyph::Sprite, &LOOK[..]), ("Behaviour", Glyph::Script, &BEHAVE[..])] {
                    let rows: Vec<&PropItem> = names.iter().filter_map(|name| self.props.iter().find(|item| is_plain(item) && item.n == *name)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    card(ui, title, glyph, |ui| {
                        for item in rows {
                            self.trait_row(ui, item, salt, want_classes, pk, acts);
                        }
                    });
                }
                for spec in &matching {
                    let rows: Vec<&PropItem> = spec.names.iter().filter_map(|name| self.props.iter().find(|item| is_plain(item) && item.n == *name)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    card(ui, spec.title, spec.glyph, |ui| {
                        for item in rows {
                            self.trait_row(ui, item, salt, want_classes, pk, acts);
                        }
                    });
                }
                self.special_cards(ui, acts);
            }
            let mut skip_group: bool = false;
            let mut cat_head: Option<String> = None;
            let mut group_head: Option<String> = None;
            egui::CollapsingHeader::new(RichText::new("All traits").color(theme::BONE2)).id_salt("all_traits").open(if filtering { Some(true) } else { None }).show(ui, |ui| {
                for item in &self.props {
                    if !item.cat.is_empty() {
                        cat_head = meaningful(&item.cat).then(|| super::kinds::pretty(&item.cat));
                        group_head = None;
                        skip_group = false;
                        continue;
                    }
                    if !item.group.is_empty() {
                        group_head = meaningful(&item.group).then(|| friendly(&item.group));
                        continue;
                    }
                    if skip_group || (filtering && !item.n.to_lowercase().contains(filter)) || (!filtering && carded.contains(&item.n.as_str())) {
                        continue;
                    }
                    if let Some(head) = cat_head.take() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(head).strong().color(theme::EMBER_HI));
                    }
                    if let Some(head) = group_head.take() {
                        ui.label(RichText::new(head).color(theme::BONE2).size(11.5));
                    }
                    self.trait_row(ui, item, salt, want_classes, pk, acts);
                }
            });
        });
        let _ = Color32::WHITE;
    }
}
