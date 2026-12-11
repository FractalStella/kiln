// "Add a module": a full page in place of the wall (not a window over it). Hidden modules are shown
// as cards in their groups; a click puts one back on the wall and goes back to Home, Ctrl+Click adds it and
// stays so several can be added.
use super::*;

const CARD_H: f32 = 64.0;
// The same spacing as the guide and the other full pages, so they line up.
const GAP: f32 = theme::PAGE_GAP;

impl Home {
    pub(super) fn add_page(&mut self, ui: &mut egui::Ui, area: Rect, missing: &[&'static suite::Module], acts: &mut Vec<Act>) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt("home_add").auto_shrink([false, false]).show(ui, |ui| {
                let wide = area.width();
                ui.set_width(wide);
                ui.horizontal(|ui| {
                    if theme::btn(ui, "Back to Home").on_hover_text("Close this page (Esc)").clicked() {
                        self.adding = false;
                    }
                    ui.add_space(GAP);
                    ui.label(egui::RichText::new("Add a module").size(theme::text::TITLE).strong().color(theme::TEXT));
                });
                ui.add_space(GAP * 1.5);
                if missing.is_empty() {
                    ui.label(egui::RichText::new("Every module is already on your wall.").color(theme::TEXT_SECONDARY));
                    return;
                }
                let find = ui.add(
                    egui::TextEdit::singleline(&mut self.add_find)
                        .id(egui::Id::unique("home_add_find"))
                        .hint_text("Search modules: paint, sound, dialogue...")
                        .desired_width(wide.min(560.0))
                        .margin(egui::Margin::symmetric(10, 7)),
                );
                theme::autofocus(&find);
                let f = self.add_find.trim().to_lowercase();
                ui.add_space(GAP);
                let cols = ((wide / 300.0).floor() as usize).max(1);
                let cw = (wide - GAP * (cols as f32 - 1.0)) / cols as f32;
                let mut shown = 0;
                let mut added = false;
                for g in suite::GROUPS {
                    let here = addable(missing, g, &f);
                    if here.is_empty() {
                        continue;
                    }
                    shown += here.len();
                    ui.add_space(GAP * 0.5);
                    ui.label(egui::RichText::new(g.name).size(theme::text::HEADING).strong().color(g.colour));
                    ui.add_space(GAP * 0.5);
                    for row in here.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = GAP;
                            for m in row {
                                added |= add_card(ui, m, cw, acts);
                            }
                        });
                        ui.add_space(GAP);
                    }
                }
                if shown == 0 {
                    ui.label(egui::RichText::new("No module matches that.").color(theme::TEXT_MUTED));
                }
                if added {
                    self.adding = stays_open(ui.input(|i| i.modifiers.ctrl));
                }
            });
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.adding = false;
        }
        if !self.adding {
            self.add_find.clear();
        }
    }
}

// The hidden modules of one group that match the search, Forge first in its group (where to start).
pub(super) fn addable(missing: &[&'static suite::Module], g: &suite::Group, f: &str) -> Vec<&'static suite::Module> {
    let mut here: Vec<&'static suite::Module> = missing
        .iter()
        .copied()
        .filter(|m| m.group == g.id && (f.is_empty() || [m.title, m.tagline, m.blurb, g.name].iter().any(|t| t.to_lowercase().contains(f))))
        .collect();
    here.sort_by_key(|m| m.id != "engine");
    here
}

// A plain click adds the module and returns to Home; Ctrl+Click stays on the page to add more.
pub(super) fn stays_open(ctrl: bool) -> bool {
    ctrl
}

// One card: the module's icon in its group colour, its name, and one line of its description.
fn add_card(ui: &mut egui::Ui, m: &'static suite::Module, w: f32, acts: &mut Vec<Act>) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(w, CARD_H), egui::Sense::click());
    if ui.is_rect_visible(r) {
        let p = ui.painter();
        let hot = resp.hovered();
        let col = hearth::glaze(m.id);
        p.rect_filled(r, 8.0, if hot { theme::SURFACE_RAISED } else { theme::SURFACE });
        hearth::mark(p, m.id, pos2(r.left() + 30.0, r.center().y), 0.9, col);
        let x = r.left() + 58.0;
        let text_w = r.right() - x - 70.0;
        theme::text_fit(
            p,
            pos2(x, r.top() + 22.0),
            egui::Align2::LEFT_CENTER,
            m.title,
            egui::FontId::new(theme::text::BODY, theme::semibold()),
            theme::TEXT,
            text_w,
            false,
        );
        theme::text_fit(
            p,
            pos2(x, r.top() + 42.0),
            egui::Align2::LEFT_CENTER,
            m.blurb,
            egui::FontId::proportional(theme::text::SMALL),
            theme::TEXT_SECONDARY,
            text_w,
            false,
        );
        p.text(
            pos2(r.right() - 14.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            "+ Add",
            egui::FontId::new(theme::text::BODY, theme::semibold()),
            if hot { theme::TEXT } else { theme::ACCENT },
        );
        if !m.reworked {
            crate::theme::not_reworked_corner(p, r);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Add {}", m.title)));
    let mut tip = format!("{}\nClick adds it and goes back to Home. Ctrl+Click adds it and stays here.", m.blurb);
    if !m.reworked {
        tip = format!("{tip}\n{}", crate::theme::NOT_REWORKED_TIP);
    }
    if resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        acts.push(Act::Add(m));
        return true;
    }
    false
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/add.rs"]
mod tests;
