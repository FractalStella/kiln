use super::kinds::{self, Group, Kind};
use super::*;
use eframe::egui::{vec2, Align2, Color32, FontId, Rect, RichText, Stroke, StrokeKind};

pub(super) fn create(parent: &str, kind: &Kind) -> Act {
    Act::Call("add_kind", json!([parent, kind.class, kinds::node_name(kind), kinds::preset_json(kind)]), Rk::Mut)
}

fn group_order(scene3: bool) -> [Group; 5] {
    if scene3 {
        [Group::World, Group::Shapes, Group::Screen, Group::Logic, Group::Flat]
    } else {
        [Group::Flat, Group::Screen, Group::Logic, Group::World, Group::Shapes]
    }
}

pub(super) fn menu(ui: &mut egui::Ui, parent: &str, scene3: bool, acts: &mut Vec<Act>) -> bool {
    let mut want_all: bool = false;
    for group in group_order(scene3) {
        let (title, tip): (&str, &str) = kinds::GROUPS.iter().find(|entry| entry.0 == group).map(|entry| (entry.1, entry.2)).unwrap_or(("", ""));
        ui.menu_button(title, |ui| {
            ui.label(RichText::new(tip).color(theme::BONE3).size(11.0));
            for known in kinds::KINDS.iter().filter(|candidate| candidate.group == group) {
                if ui.button(known.name).on_hover_text(known.blurb).clicked() {
                    acts.push(create(parent, known));
                    ui.close();
                }
            }
        });
    }
    ui.separator();
    if ui.button("Search every kind...").clicked() {
        want_all = true;
        ui.close();
    }
    want_all
}

fn card(ui: &mut egui::Ui, known: &Kind) -> bool {
    let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(126.0, 58.0), egui::Sense::click());
    let painter: egui::Painter = ui.painter().clone();
    let fill: Color32 = if response.hovered() { theme::INK3 } else { theme::INK2 };
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, if response.hovered() { theme::EMBER_DIM } else { theme::INK3 }), StrokeKind::Inside);
    let color: Color32 = kinds::family_color(kinds::family(known.class));
    super::kind_glyphs::paint(&painter, rect.left_center() + vec2(22.0, 0.0), known.glyph, color);
    painter.text(rect.left_center() + vec2(44.0, -8.0), Align2::LEFT_CENTER, known.name, FontId::proportional(12.5), theme::BONE);
    painter.text(rect.left_center() + vec2(44.0, 9.0), Align2::LEFT_CENTER, kinds::pretty(known.class), FontId::proportional(10.0), theme::BONE3);
    response.on_hover_text(known.blurb).clicked()
}

pub(super) fn window(ctx: &egui::Context, parent: &str, query: &mut String, classes: &[(String, i64)], acts: &mut Vec<Act>) -> bool {
    let mut close: bool = false;
    egui::Window::new("Add a part").collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).default_width(600.0).show(ctx, |ui| {
        let qr = ui.add(egui::TextEdit::singleline(query).hint_text("Search: light, button, sound, solid...").desired_width(f32::INFINITY));
        theme::autofocus(&qr);
        if theme::esc_pressed(ctx) { close = true; }
        ui.label(RichText::new(format!("goes under {}", if parent == "." { "the root".to_string() } else { parent.to_string() })).color(theme::BONE3).size(11.5));
        let matches: Vec<&'static Kind> = kinds::search(query);
        egui::ScrollArea::vertical().max_height(430.0).show(ui, |ui| {
            for (group, title, tip) in kinds::GROUPS {
                let shown: Vec<&&Kind> = matches.iter().filter(|candidate| candidate.group == group).collect();
                if shown.is_empty() {
                    continue;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).strong().color(theme::EMBER_HI));
                    ui.label(RichText::new(tip).size(11.0).color(theme::BONE3));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for known in shown {
                        if card(ui, known) {
                            acts.push(create(parent, known));
                            close = true;
                        }
                    }
                });
            }
            if matches.is_empty() {
                ui.label(RichText::new("No matching parts. See Every kind below.").color(theme::BONE3));
            }
            ui.add_space(8.0);
            ui.collapsing("Every kind (advanced)", |ui| {
                let needle: String = query.trim().to_lowercase();
                ui.horizontal_wrapped(|ui| {
                    for (class, _) in classes.iter().filter(|(class, _)| needle.is_empty() || class.to_lowercase().contains(&needle)) {
                        if ui.selectable_label(false, kinds::pretty(class)).on_hover_text(class.as_str()).clicked() {
                            acts.push(Act::Call("add", json!([parent, class, class]), Rk::Mut));
                            close = true;
                        }
                    }
                });
            });
        });
        ui.separator();
        if ui.button("Cancel").clicked() {
            close = true;
        }
    });
    close
}
