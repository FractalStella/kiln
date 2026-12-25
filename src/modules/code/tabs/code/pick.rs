//! The list window of Go to file and Code's commands: a field, the matching rows, the arrows and Enter.
use crate::ui::dialog::{Answer, Dialog};
use eframe::egui::{self, Key};

/// The words of one window.
pub(super) struct Words {
    pub title: &'static str,
    pub verb: &'static str,
    pub hint: &'static str,
    /// Why the button is off with no row.
    pub none: &'static str,
}

/// Shows `rows`, which are those matching `query`. `sel` is the marked row, back at the top once the query changes.
pub(super) fn window(ctx: &egui::Context, words: Words, query: &mut String, sel: &mut usize, rows: &[String]) -> Answer {
    let form = Dialog::new(words.title).main(words.verb).wide().height(crate::theme::size::CARD_H);
    let answer = form.show(ctx, |ui, buttons| {
        buttons.off_when(rows.is_empty(), words.none);
        let r = ui.add(crate::theme::kit::TextEdit::singleline(query).desired_width(f32::INFINITY).hint_text(words.hint));
        r.request_focus();
        if r.changed() {
            *sel = 0;
        }
        let before = if r.changed() { usize::MAX } else { *sel };
        if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
            *sel = (*sel + 1).min(rows.len().saturating_sub(1));
        }
        if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
            *sel = sel.saturating_sub(1);
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) && !rows.is_empty() {
            buttons.pick(Answer::Main);
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (i, label) in rows.iter().enumerate() {
                let row = crate::theme::kit::selectable_label(ui, i == *sel, label);
                if i == *sel && *sel != before {
                    row.scroll_to_me(None);
                }
                if row.clicked() {
                    *sel = i;
                    buttons.pick(Answer::Main);
                }
            }
        });
    });
    *sel = (*sel).min(rows.len().saturating_sub(1));
    answer
}
