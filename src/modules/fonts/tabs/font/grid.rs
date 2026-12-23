//! The one character grid: every character of the font, by set, drawn or not.
use super::*;
use theme::{look, size};

/// A tile is at least this wide (three fit the narrowest column) and grows to at most this.
const TILE: (f32, f32) = (40.0, 56.0);

/// Which characters the grid shows, picked in the Sets panel.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(super) enum Show {
    #[default]
    All,
    /// One section, by its name.
    Set(String),
    /// Only what is not drawn yet.
    Missing,
}

/// The sections of the grid under `show`, without empty ones. A picked section that is gone shows everything. Pure.
pub(super) fn shown_sections(sections: &[(String, Vec<char>)], show: &Show, drawn: impl Fn(char) -> bool) -> Vec<(String, Vec<char>)> {
    let gone = matches!(show, Show::Set(n) if !sections.iter().any(|s| &s.0 == n));
    sections
        .iter()
        .filter(|s| match show {
            Show::Set(n) => gone || &s.0 == n,
            _ => true,
        })
        .map(|(name, chars)| {
            let chars = chars.iter().copied().filter(|c| *show != Show::Missing || !drawn(*c)).collect::<Vec<char>>();
            (name.clone(), chars)
        })
        .filter(|s| !s.1.is_empty())
        .collect()
}

impl FontTab {
    pub(super) fn glyph_grid(&mut self, ui: &mut egui::Ui) {
        if self.list.is_empty() {
            theme::empty_note(ui, "font", "What should the font cover?", "Tick character sets in the Sets panel.");
            return;
        }
        let shown = shown_sections(&self.sections, &self.show, |c| self.masks.contains_key(&c));
        let mut act: Option<(char, &'static str)> = None;
        egui::ScrollArea::vertical().id_salt("font_grid").auto_shrink([false, false]).show(ui, |ui| {
            let gap = size::GAP_S;
            let w = ui.available_width();
            let cols = (((w + gap) / (TILE.0 + gap)).floor() as usize).max(1);
            let side = ((w - gap * (cols as f32 - 1.0)) / cols as f32).floor().min(TILE.1);
            if shown.is_empty() {
                theme::empty_note(ui, "font", "Every character is drawn", "Export the font with the button at the top right.");
            }
            for (title, chars) in &shown {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).font(egui::FontId::new(theme::text::BODY, theme::semibold())).color(theme::TEXT));
                    ui.label(egui::RichText::new(chars.len().to_string()).small().color(theme::TEXT_MUTED));
                });
                for row in chars.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        for &c in row {
                            if let Some(a) = self.tile(ui, c, side) {
                                act = Some((c, a));
                            }
                        }
                    });
                }
                ui.add_space(size::GAP_M);
            }
        });
        if let Some((c, a)) = act {
            self.sel = c;
            if a == "open" {
                self.view = View::Draw;
            } else {
                self.todo.push(a);
            }
        }
    }

    /// One character: a click picks it for drawing, the right button gives its actions.
    fn tile(&self, ui: &mut egui::Ui, c: char, side: f32) -> Option<&'static str> {
        let label = self.label(c);
        let sel = self.sel == c;
        let has = self.thumbs.contains_key(&c);
        let (rect, resp) = theme::kit::hand_drawn_selected(ui, egui::Vec2::splat(side), Sense::click(), &format!("Character {label}"), sel);
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            look::tile(p, rect, look::State::row(sel, resp.hovered()), theme::BAR);
            match self.thumbs.get(&c) {
                Some(t) => {
                    let cx = ((t.ink.0 + t.ink.2 + 1) as f32 * 0.5 / CELL as f32).max(0.39).min(0.61);
                    let uv = Rect::from_min_max(pos2(cx - 0.39, 0.07), pos2(cx + 0.39, 0.85));
                    p.image(t.tex.id(), rect.shrink(size::GAP_S), uv, theme::TEXT);
                }
                None => {
                    let n = label.chars().count().max(1) as f32;
                    let font = egui::FontId::proportional((side * 0.45).min(side * 1.1 / n));
                    p.text(rect.center(), egui::Align2::CENTER_CENTER, &label, font, theme::TEXT_MUTED.gamma_multiply(0.55));
                }
            }
        }
        let mut out = resp.clicked().then_some("open");
        crate::ui::menu::right_click(&resp, |ui| {
            if crate::ui::menu::item(ui, "pen", "Draw").clicked() {
                out = Some("open");
                ui.close();
            }
            if crate::ui::menu::item_if(ui, has, "duplicate", "Copy drawing")
                .on_disabled_hover_text("This character is not drawn yet")
                .clicked()
            {
                out = Some("copy");
                ui.close();
            }
            if crate::ui::menu::item_if(ui, self.clip.is_some(), "import", "Paste drawing")
                .on_disabled_hover_text("Copy a drawing first")
                .clicked()
            {
                out = Some("paste");
                ui.close();
            }
            if crate::ui::menu::item_if(ui, has, "close", "Clear").on_disabled_hover_text("This character is not drawn yet").clicked() {
                out = Some("clear");
                ui.close();
            }
        });
        resp.on_hover_text(format!(
            "{label}   {}\n{}",
            chars::code(c),
            if has { "Drawn. Click to edit" } else { "Not drawn yet. Click to draw it" }
        ));
        out
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/grid/tests.rs"]
mod tests;
