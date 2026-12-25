//! The one character grid: every character of the font, by set, drawn or not.
use super::*;
use theme::{look, size};

/// A tile is at least this wide (seven fit the grid's own column, as in the picture) and grows to at most this.
const TILE: (f32, f32) = (44.0, 56.0);

/// Which characters the grid shows, picked in the Sets panel.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(super) enum Show {
    #[default]
    All,
    /// One section, by its name.
    Set(String),
    /// Only what is not drawn yet.
    Missing,
    /// Only what has this mark.
    Marked(marks::Mark),
}

impl Show {
    /// Whether a character that is `drawn` or not, with its `mark`, is among what is shown.
    fn keeps(&self, drawn: bool, mark: Option<marks::Mark>) -> bool {
        match self {
            Show::All | Show::Set(_) => true,
            Show::Missing => !drawn,
            Show::Marked(wanted) => mark == Some(*wanted),
        }
    }
}

/// The sections of the grid under `show`, with only what `keep` keeps of each (by its name and the character), without
/// empty ones. A picked section that is gone shows everything. Pure.
pub(super) fn shown_sections(sections: &[(String, Vec<char>)], show: &Show, keep: impl Fn(&str, char) -> bool) -> Vec<(String, Vec<char>)> {
    let gone = matches!(show, Show::Set(n) if !sections.iter().any(|s| &s.0 == n));
    sections
        .iter()
        .filter(|s| match show {
            Show::Set(n) => gone || &s.0 == n,
            _ => true,
        })
        .map(|(name, chars)| {
            let chars = chars.iter().copied().filter(|c| keep(name, *c)).collect::<Vec<char>>();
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
        let mut act: Option<(char, &'static str)> = None;
        let field = ui.add(theme::kit::TextEdit::search(&mut self.find, "Find a character").desired_width(f32::INFINITY));
        let enter = theme::submitted(ui, &field);
        field.on_hover_text("A letter, a name such as comma or acute, or a code such as U+0052. Enter picks the first one");
        let shown = shown_sections(&self.sections, &self.show, |set, c| {
            self.show.keeps(self.doc.is_drawn(c), self.doc.mark(c)) && find::finds(&self.find, c, &self.doc.label(c), set)
        });
        let searching = !self.find.trim().is_empty();
        if let (true, true, Some(first)) = (enter, searching, shown.first().and_then(|s| s.1.first())) {
            act = Some((*first, "open"));
        }
        ui.add_space(size::GAP_S);
        egui::ScrollArea::vertical().id_salt("font_grid").auto_shrink([false, false]).show(ui, |ui| {
            let gap = size::GAP_S;
            let w = ui.available_width();
            let cols = (((w + gap) / (TILE.0 + gap)).floor() as usize).max(1);
            let side = ((w - gap * (cols as f32 - 1.0)) / cols as f32).floor().min(TILE.1);
            if shown.is_empty() {
                let (icon, title, body) = self.nothing_shown(searching);
                theme::empty_note(ui, icon, title, body);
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

    /// Why the grid is empty: an icon, what is missing and what to do.
    fn nothing_shown(&self, searching: bool) -> (&'static str, &'static str, &'static str) {
        match (searching, &self.show) {
            (true, Show::All) => ("search", "Nothing found", "Try a letter, a name or a code such as U+0052."),
            (true, _) => ("search", "Nothing found here", "Pick All in the Sets panel to search the whole font."),
            (false, Show::Marked(_)) => ("tag", "Nothing has this mark", "Mark a drawn character in the Properties panel."),
            (false, _) => ("font", "Every character is drawn", "Export the font with the button at the top right."),
        }
    }

    /// One character: a click picks it for drawing, the right button gives its actions.
    fn tile(&self, ui: &mut egui::Ui, c: char, side: f32) -> Option<&'static str> {
        let label = self.doc.label(c);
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
            // Only what still needs work stands out; the Sets panel counts the rest.
            if let Some(mark @ marks::Mark::Redraw) = self.doc.mark(c) {
                p.circle_filled(rect.right_top() + vec2(-size::GAP_M, size::GAP_M), sets::DOT_R, mark.ink());
            }
        }
        let mut out = resp.clicked().then_some("open");
        crate::ui::menu::right_click(&resp, |ui| {
            if crate::ui::menu::item(ui, "pen", "Draw").clicked() {
                out = Some("open");
                ui.close();
            }
            if crate::ui::menu::item_if(ui, has, "copy", "Copy drawing").on_disabled_hover_text("This character is not drawn yet").clicked()
            {
                out = Some("copy");
                ui.close();
            }
            if crate::ui::menu::item_if(ui, self.clip.is_some(), "paste", "Paste drawing")
                .on_disabled_hover_text("Copy a drawing first")
                .clicked()
            {
                out = Some("paste");
                ui.close();
            }
            if crate::ui::menu::item_if(ui, has, "clear", "Clear").on_disabled_hover_text("This character is not drawn yet").clicked() {
                out = Some("clear");
                ui.close();
            }
        });
        let name = names::of(c).map_or_else(String::new, |name| format!("\n{name}"));
        let mark = self.doc.mark(c).map_or_else(String::new, |mark| format!("\n{}", mark.name()));
        let state = if has { "Drawn. Click to edit" } else { "Not drawn yet. Click to draw it" };
        resp.on_hover_text(format!("{label}   {}{name}\n{state}{mark}", chars::code(c)));
        out
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/grid/tests.rs"]
mod tests;
