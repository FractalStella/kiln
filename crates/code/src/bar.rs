//! The find and replace bar above the text.
use egui::{Align2, Color32, FontId, Id, Key, Modifiers, Painter, Pos2, Ui};
use kiln_controls::{Button, Field, keyboard};
use kiln_look::Icon;
use kiln_look::colours::{DANGER, TEXT_MUTED};
use kiln_look::keys::OR;
use kiln_look::sizes::{gap, text};

use crate::find::Finder;
use crate::letters::Place;
use crate::text::{Caret, Text};

/// How wide its fields are.
const FIELD: f32 = 240.0;

/// The bar while it is open.
#[derive(Debug, Default)]
pub struct Bar {
    pub finder: Finder,
    /// Shows the row that replaces.
    pub replacing: bool,
    /// Gives the field the keyboard in the next frame.
    pub focus: bool,
}

/// What the bar did.
#[derive(Default)]
pub(crate) struct Done {
    pub close: bool,
    pub replaced: Option<usize>,
}

impl Bar {
    /// Gives the field the keyboard to find words; a line that was asked for before is forgotten.
    pub(crate) fn ask(&mut self) {
        if self.finder.query.is_line() {
            self.finder.query.text.clear();
        }
        self.focus = true;
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, id: Id, text: &mut Text, read_only: bool) -> Done {
        let mut done = Done::default();
        // The next match: Some(true) is the one before.
        let mut step = None;
        // Before the field hears them: it takes Ctrl+H for Backspace.
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            self.ask();
        }
        if !read_only && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::H)) {
            self.replacing = true;
            self.ask();
        }
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(gap::M as i8, gap::S as i8)).show(ui, |ui| {
            self.rows(ui, id, text, read_only, &mut step, &mut done);
        });
        ui.input_mut(|i| {
            // Shift first: a key without modifiers is also found while Shift is down.
            for (held, back) in [(Modifiers::SHIFT, true), (Modifiers::NONE, false)] {
                if i.consume_key(held, Key::F3) {
                    step = Some(back);
                }
            }
        });
        let in_bar = ui.memory(|m| m.focused()).is_none_or(|focused| focused == id);
        done.close |= in_bar && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if let Some(back) = step {
            if let Some(line) = self.finder.query.line() {
                text.set_caret(Caret::at(text.inside(Place::new(line, 0))));
                done.close = true;
            } else {
                self.finder.step(text, back);
            }
        }
        done
    }

    /// The one or two rows of the bar.
    fn rows(&mut self, ui: &mut Ui, id: Id, code: &mut Text, read_only: bool, step: &mut Option<bool>, done: &mut Done) {
        ui.horizontal_wrapped(|ui| {
            let field = Field::line(&mut self.finder.query.text, "Find")
                .hint("Find, or :12 for a line")
                .width(FIELD.min(ui.available_width()))
                .id(id);
            let field = field.show(ui);
            if std::mem::take(&mut self.focus) {
                // The colon that asks for a line stays; other words go when something is typed.
                keyboard::select_from(ui.ctx(), id, usize::from(self.finder.query.is_line()));
            }
            // Taken, as the text may get the keyboard in this very frame.
            if keyboard::submitted_here(&field) {
                *step = Some(ui.input(|i| i.modifiers.shift));
                field.request_focus();
            }
            let query = &mut self.finder.query;
            for (on, sign, name) in [
                (&mut query.case, "Aa", "Match case"),
                (&mut query.word, "W", "Whole word"),
                (&mut query.pattern, ".*", "Regular expression"),
            ] {
                let letters = |p: &Painter, centre: Pos2, ink: Color32| {
                    p.text(centre, Align2::CENTER_CENTER, sign, FontId::monospace(text::BODY), ink);
                };
                Button::icon(Icon::Text, name).drawn(letters).switches(on).show(ui);
            }
            if Button::icon(Icon::Up, "Previous match").keys(format!("Shift+Enter{OR}Shift+F3")).show(ui).clicked() {
                *step = Some(true);
            }
            if Button::icon(Icon::Down, "Next match").keys(format!("Enter{OR}F3")).show(ui).clicked() {
                *step = Some(false);
            }
            if !read_only {
                Button::quiet("With replace").keys("Ctrl+H").switches(&mut self.replacing).show(ui);
            }
            done.close |= Button::icon(Icon::Close, "Close").keys("Esc").show(ui).clicked();
            // Last, as its width changes with every letter that is typed.
            if self.finder.is_bad(code) {
                ui.colored_label(DANGER, "This pattern can't be read");
            } else if !self.finder.query.text.is_empty() && !self.finder.query.is_line() {
                ui.colored_label(TEXT_MUTED, format!("{} found", self.finder.hits(code).len()));
            }
        });
        if self.replacing && !read_only {
            ui.horizontal_wrapped(|ui| {
                Field::line(&mut self.finder.query.with, "Replace with")
                    .hint("Replace with")
                    .width(FIELD.min(ui.available_width()))
                    .show(ui);
                let some = !self.finder.hits(code).is_empty();
                if Button::new("Replace").on_if(some).why_off("Nothing is found").show(ui).clicked() {
                    self.finder.replace(code);
                }
                if Button::new("Replace all").on_if(some).why_off("Nothing is found").show(ui).clicked() {
                    done.replaced = Some(self.finder.replace_all(code));
                }
            });
        }
    }
}
