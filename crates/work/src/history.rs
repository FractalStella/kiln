//! What a History panel shows, and the Undo and Redo buttons, for the steps of `kiln_undo`. Both answer with how many
//! steps shall be done: give that to `go_to` of `Undo` or `Steps`.
use egui::{Align, Align2, FontId, Label, Layout, Response, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use kiln_base::text::count;
use kiln_base::time::{ago, unix_now};
use kiln_controls::text::one_line;
use kiln_controls::{Button, by_hand, tip};
use kiln_look::colours::{TEXT, TEXT_MUTED};
use kiln_look::sizes::{FOOTER, ICON, ROW, gap, text};
use kiln_look::{Icon, State, states};
use kiln_undo::Past;

/// The keys for Undo and Redo that the tooltips name.
#[derive(Clone, Copy, Debug, Default)]
pub struct UndoKeys<'a> {
    pub undo: &'a str,
    pub redo: &'a str,
}

/// The two buttons of a bar, named after what they undo and redo. `unkept` names a change that is no step yet
/// (`Undo::has_unkept`), such as a name that is still being typed: Undo takes that one back.
pub fn undo_buttons<S>(ui: &mut Ui, past: &Past<S>, unkept: Option<&str>, keys: UndoKeys) -> Option<usize> {
    let done = past.done();
    let mut to = None;
    let mut button = |icon: Icon, verb: &str, what: Option<&str>, keys: &str, why: &str, goes_to: usize| {
        let name = what.map_or(verb.to_string(), |what| format!("{verb}: {what}"));
        if Button::icon(icon, name).keys(keys).on_if(what.is_some()).why_off(why).show(ui).clicked() {
            to = Some(goes_to);
        }
    };
    // Back to the last step that was kept, when something came after it.
    let back = if unkept.is_some() { done } else { done.saturating_sub(1) };
    button(Icon::Undo, "Undo", unkept.or(past.undo_name()), keys.undo, "Nothing to undo", back);
    let redo = past.redo_name().filter(|_| unkept.is_none());
    button(Icon::Redo, "Redo", redo, keys.redo, "Nothing to redo", done + 1);
    to
}

/// The list of a History panel, filling `ui`.
#[must_use = "call `show`"]
pub struct History<'a> {
    /// What the list calls the time before the first step: "Opened".
    pub start: &'a str,
    /// The icon for the name of a step.
    pub icon: &'a dyn Fn(&str) -> Icon,
    pub keys: UndoKeys<'a>,
    /// As for [`undo_buttons`].
    pub unkept: Option<&'a str>,
    /// How far back the steps go, for a tooltip: "The last 200 steps are kept, up to 64 MB".
    pub kept: &'a str,
}

impl History<'_> {
    /// Every step, oldest first, with when it was done; the undone ones greyed. A click goes there.
    pub fn show<S>(self, ui: &mut Ui, past: &Past<S>) -> Option<usize> {
        let (now, done) = (unix_now(), past.done());
        let mut to = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        let help = RichText::new("Click a step to go back to it.").size(text::SMALL);
        ui.add(Label::new(help.color(TEXT_MUTED)).wrap());
        ui.add_space(gap::S);
        let height = (ui.available_height() - FOOTER).max(ROW);
        ScrollArea::vertical().max_height(height).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            let steps = past.list().map(|s| (s.name, (self.icon)(s.name), ago(s.at, now)));
            for (n, (name, icon, when)) in std::iter::once((self.start, Icon::History, String::new())).chain(steps).enumerate() {
                let about = match n {
                    0 => "Undoes every step",
                    n if n > done => "Undone. A click does everything up to here again",
                    _ => "",
                };
                let row = row(ui, icon, name, &when, n == done, n > done);
                let row = if about.is_empty() { row } else { tip::titled(row, name, about) };
                if row.clicked() && n != done {
                    to = Some(n);
                }
            }
        });
        ui.allocate_ui_with_layout(vec2(ui.available_width(), FOOTER), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = gap::S;
            to = undo_buttons(ui, past, self.unkept, self.keys).or(to);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let words = format!("{} kept", count(past.list().count(), "step"));
                let words = ui.add(Label::new(RichText::new(words).size(text::SMALL).color(TEXT_MUTED)).truncate());
                tip::titled(words, "", self.kept);
            });
        });
        to
    }
}

/// One step. `now` is the one the document is at.
fn row(ui: &mut Ui, icon: Icon, name: &str, when: &str, now: bool, undone: bool) -> Response {
    let resp = by_hand::area_chosen(ui, vec2(ui.available_width(), ROW), Sense::click(), name, now);
    let (rect, p) = (resp.rect, ui.painter());
    states::row(p, rect, State::row(now, resp.hovered()));
    states::focus_ring(ui, &resp);
    let ink = if undone { TEXT_MUTED } else { TEXT };
    let middle = rect.center().y;
    icon.draw(p, pos2(rect.left() + gap::M + ICON / 2.0, middle), ink);
    let mut right = rect.right() - gap::M;
    if !when.is_empty() {
        let at = p.text(pos2(right, middle), Align2::RIGHT_CENTER, when, FontId::proportional(text::SMALL), TEXT_MUTED);
        right = at.left() - gap::M;
    }
    let left = rect.left() + gap::M + ICON + gap::M;
    let words = one_line(p, name, FontId::proportional(text::BODY), ink, (right - left).max(0.0));
    p.galley(Align2::LEFT_CENTER.anchor_size(pos2(left, middle), words.size()).min, words, ink);
    resp
}
