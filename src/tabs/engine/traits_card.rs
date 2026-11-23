use super::kind_glyphs;
use super::kinds::Glyph;
use super::panels::{prop_edit, Out, Pk};
use super::*;
use eframe::egui::{vec2, Color32, RichText};

const PLACE: [&str; 4] = ["position", "rotation", "scale", "size"];
const LOOK: [&str; 11] = ["visible", "modulate", "self_modulate", "z_index", "texture", "mesh", "material_override", "text", "color", "light_energy", "light_color"];
const BEHAVE: [&str; 2] = ["script", "process_mode"];

fn friendly(name: &str) -> String {
    let spaced: String = name.replace('_', " ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

fn is_plain(item: &PropItem) -> bool {
    item.cat.is_empty() && item.group.is_empty()
}

fn card(ui: &mut egui::Ui, title: &str, glyph: Glyph, add_rows: impl FnOnce(&mut egui::Ui)) {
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
    ui.add_space(6.0);
}

impl Engine {
    fn trait_row(&self, ui: &mut egui::Ui, item: &PropItem, salt: &str, want_classes: &mut Option<String>, pk: &Pk, acts: &mut Vec<Act>) {
        let mut out: Out = Out::None;
        ui.horizontal(|ui| {
            ui.add_sized([104.0, 18.0], egui::Label::new(RichText::new(friendly(&item.n)).color(theme::BONE2).size(12.0)).truncate());
            out = prop_edit(ui, item, salt, &self.resclasses, want_classes, pk);
            let changed: bool = !item.d.is_empty() && item.d != item.s && item.res.is_empty();
            if changed && ui.small_button("↺").on_hover_text("Back to the default").clicked() {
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
        let carded: Vec<&str> = PLACE.iter().chain(LOOK.iter()).chain(BEHAVE.iter()).copied().collect();
        let filtering: bool = !filter.is_empty();
        egui::ScrollArea::vertical().id_salt("eng_props").auto_shrink([false, false]).show(ui, |ui| {
            if !filtering {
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
            }
            let mut skip_group: bool = false;
            egui::CollapsingHeader::new(RichText::new("All traits").color(theme::BONE2)).id_salt("all_traits").open(if filtering { Some(true) } else { None }).show(ui, |ui| {
                for item in &self.props {
                    if !item.cat.is_empty() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(super::kinds::pretty(&item.cat)).strong().color(theme::EMBER_HI));
                        skip_group = false;
                        continue;
                    }
                    if !item.group.is_empty() {
                        ui.label(RichText::new(&item.group).color(theme::BONE2).size(11.5));
                        continue;
                    }
                    if skip_group || (filtering && !item.n.to_lowercase().contains(filter)) || (!filtering && carded.contains(&item.n.as_str())) {
                        continue;
                    }
                    self.trait_row(ui, item, salt, want_classes, pk, acts);
                }
            });
        });
        let _ = Color32::WHITE;
    }
}
