//! The bar over the drawing (Draw or Print and scan, the tools and their settings) and the status bar.
use super::*;

/// Under this much room the views lose their names: with them the tools no longer fit on the line.
const ICONS_ONLY_W: f32 = 520.0;
/// The views, the tools and the three stroke sliders in one line.
const STROKE_W: f32 = 900.0;

impl FontTab {
    pub(super) fn status(&self, ui: &mut egui::Ui) {
        let (total, done, ligs) = (self.list.len(), self.drawn(&self.list), self.doc.ligs.len());
        theme::status_bar(
            ui,
            "font",
            |ui| {
                let empty = total - done;
                theme::fact(ui, "characters", crate::util::text::pl(format!("{total} character(s), {empty} empty")));
                if ligs > 0 {
                    theme::fact(ui, "ligatures", crate::util::text::pl(format!("{ligs} ligature(s)")));
                }
            },
            |_| {},
        );
    }

    pub(super) fn draw_bar(&mut self, ui: &mut egui::Ui) {
        let draw = self.view == View::Draw;
        // One line at any width: short of `STROKE_W` the stroke settings go into a ☰, and shorter still the two
        // views are their icons alone.
        let room = ui.available_width();
        let (short, narrow) = (room < STROKE_W, room < ICONS_ONLY_W);
        theme::module_bar(
            ui,
            "font_bar",
            |ui| {
                let views = [
                    (View::Draw, "pen", "Draw", "Draw the picked character with a pen, nib or brush"),
                    (View::Paper, "paper", "Print and scan", "Print boxes, fill them in by hand, scan them back"),
                ];
                let views = views.map(|(v, icon, name, tip)| if narrow { (v, icon, "", tip) } else { (v, "", name, tip) });
                theme::segmented_icons(ui, &mut self.view, &views);
                if !draw {
                    return;
                }
                ui.separator();
                for (t, icon, title, id, desc) in TOOLS {
                    if theme::tool_button(ui, icon, self.tool == t, title, &FONTS.label(id), desc).clicked() {
                        self.tool = t;
                    }
                }
                ui.separator();
                theme::icon_toggle(
                    ui,
                    &mut self.guide_letter,
                    "eye",
                    "Guide letter: the character faintly behind the drawing, to trace. It is not part of the font",
                );
                if matches!(self.tool, Tool::Fill | Tool::Move) {
                    return;
                }
                ui.separator();
                if short {
                    crate::ui::menu::more(ui, "Size and steadiness of the stroke", |ui| self.stroke_settings(ui));
                } else {
                    self.stroke_settings(ui);
                }
            },
            |_| {},
        );
    }

    /// The width, the nib's angle and the steadying of a stroke: in the bar, or its ☰.
    fn stroke_settings(&mut self, ui: &mut egui::Ui) {
        ui.add(theme::slider(&mut self.size, 4.0..=160.0).logarithmic(true).fixed_decimals(0).text("Size")).on_hover_text(format!(
            "Stroke width. {} and {} change it",
            FONTS.label("smaller"),
            FONTS.label("bigger")
        ));
        if self.tool == Tool::Nib {
            ui.add(theme::slider(&mut self.nib_deg, 0.0..=90.0).fixed_decimals(0).suffix("°").text("Angle"))
                .on_hover_text("How the flat nib is held: 0 is flat, 90 is upright");
        }
        ui.add(theme::slider(&mut self.steady, 0.0..=0.9).percent().text("Steady"))
            .on_hover_text("Smooths a shaky hand: the line follows the pointer more slowly");
    }
}
