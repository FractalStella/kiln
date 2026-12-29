//! The fields for text: a line, a block, a search. All have the soft FIELD fill, a little lighter than the panel, and
//! keep what they hold on the middle line of their row.
use crate::tip::{Words, word_methods};
use crate::{by_hand, dialog};
use egui::{Align2, CursorIcon, FontSelection, Id, Margin, Rect, Response, Sense, TextEdit, TextStyle, Ui, pos2, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::{ICON, gap};
use kiln_look::{Icon, State, states};
use std::borrow::Cow;

/// Room at the left of a search field for its icon, and at the right for the cross that clears it.
const SEARCH_PAD: f32 = ICON + gap::M;

/// What a field is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Line,
    Lines,
    Search,
}

/// ```ignore
/// Field::line(&mut name, "Name").hint("Forest").show(ui);
/// Field::search(&mut words, "Search brushes").show(ui);
/// ```
#[must_use = "call `show`"]
pub struct Field<'a> {
    edit: TextEdit<'a>,
    kind: Kind,
    name: Cow<'a, str>,
    words: Words<'a>,
    wrong: bool,
}
word_methods!(Field<'a>);

impl<'a> Field<'a> {
    /// One line of text. `name` is what it holds: screen readers say it.
    pub fn line(text: &'a mut String, name: impl Into<Cow<'a, str>>) -> Self {
        // egui puts the text at the top of a field taller than one line of it.
        let edit = TextEdit::singleline(text).align(Align2::LEFT_CENTER);
        Field { edit, kind: Kind::Line, name: name.into(), words: Words::default(), wrong: false }
    }
    /// A block of text, `rows` high; it grows with what is typed.
    pub fn lines(text: &'a mut String, rows: usize, name: impl Into<Cow<'a, str>>) -> Self {
        let edit = TextEdit::multiline(text).desired_rows(rows);
        Field { edit, kind: Kind::Lines, name: name.into(), words: Words::default(), wrong: false }
    }
    /// A search or filter: its icon in front, its name while it is empty, and a cross that empties it.
    pub fn search(text: &'a mut String, name: impl Into<Cow<'a, str>>) -> Self {
        let name = name.into();
        let field = Self::line(text, name.clone()).hint(name);
        let pad = SEARCH_PAD as i8;
        Field { kind: Kind::Search, edit: field.edit.margin(Margin { left: pad, right: pad, top: 2, bottom: 2 }), ..field }
    }
    /// What stands in it while it is empty: an example.
    pub fn hint(self, hint: impl Into<Cow<'a, str>>) -> Self {
        let hint = hint.into().into_owned();
        self.with(|edit| edit.hint_text(hint))
    }
    /// This wide; without it, as wide as its place says. `f32::INFINITY` takes all the room.
    pub fn width(self, width: f32) -> Self {
        self.with(|edit| edit.desired_width(width))
    }
    /// Its own id, for a screen that gives it the keyboard.
    pub fn id(self, id: Id) -> Self {
        self.with(|edit| edit.id(id))
    }
    /// Shows dots for what is typed.
    pub fn secret(self) -> Self {
        self.with(|edit| edit.password(true))
    }
    /// Letters all as wide as each other, for a path, a command or a number.
    pub fn code(self) -> Self {
        self.with(|edit| edit.font(FontSelection::Style(TextStyle::Monospace)))
    }
    /// What it holds cannot be used: a red edge. Say why near it.
    pub fn wrong(mut self, wrong: bool) -> Self {
        self.wrong = wrong;
        self
    }
    /// Changes what only egui's own field has: a margin, a font, letters it takes.
    pub fn with(self, change: impl FnOnce(TextEdit<'a>) -> TextEdit<'a>) -> Self {
        Field { edit: change(self.edit), ..self }
    }

    /// Draws it. `changed` says that the text did, `lost_focus` that the typing ended.
    pub fn show(self, ui: &mut Ui) -> Response {
        let Field { edit, kind, name, words, wrong } = self;
        words.around(ui, "", |ui| {
            let edit = match kind {
                Kind::Lines => edit,
                // As tall as the controls beside it, but never past a place of its own (`ui.put`).
                _ => edit.min_size(vec2(0.0, ui.spacing().interact_size.y.min(ui.available_height()))),
            };
            let (out, text) = with_text_selection(ui, |ui| edit.show_returning_text(ui));
            let mut resp = out.response.response;
            ui.ctx().accesskit_node_builder(resp.id, |node| node.set_label(&*name));
            if kind == Kind::Search && search_ends(ui, &resp, !text.as_str().is_empty()) {
                text.clear();
                resp.mark_changed();
            }
            if wrong {
                states::tile_edge(ui.painter(), resp.rect, State::Error);
            }
            dialog::first_field(&resp, kind != Kind::Lines);
            resp
        })
    }
}

/// The icon at the start of a search field and the cross at its end. True when the cross was clicked.
fn search_ends(ui: &Ui, field: &Response, filled: bool) -> bool {
    let end = |left: f32| Rect::from_min_size(pos2(left, field.rect.top()), vec2(SEARCH_PAD, field.rect.height()));
    Icon::Search.draw(ui.painter(), end(field.rect.left()).center(), TEXT_SECONDARY);
    if !filled {
        return false;
    }
    let at = end(field.rect.right() - SEARCH_PAD);
    let cross = ui.interact(at, field.id.with("clear"), Sense::click()).on_hover_cursor(CursorIcon::Default);
    by_hand::say(ui, &cross, "Clear the search");
    Icon::Close.draw(ui.painter(), at.center(), if cross.hovered() { TEXT } else { TEXT_SECONDARY });
    states::focus_ring(ui, &cross);
    cross.clicked()
}

/// Runs `add` with the colour of selected text. egui has one setting for chosen rows and selected text; Kiln's look gives
/// it to the rows, so what holds text that can be selected is drawn through this.
pub fn with_text_selection<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rows = std::mem::replace(&mut ui.visuals_mut().selection.bg_fill, TEXT_SELECTION);
    let out = add(ui);
    ui.visuals_mut().selection.bg_fill = rows;
    out
}

/// A field for a value that is kept in another form than it is typed (a list, a size): while it has the keyboard it
/// keeps the words as they are typed. `field` makes the field for those words. Gives them when they change.
pub fn typed(ui: &mut Ui, id: Id, value: String, field: impl for<'t> FnOnce(&'t mut String) -> Field<'t>) -> (Response, Option<String>) {
    let edit = id.with("field");
    let typing = ui.memory(|m| m.has_focus(edit));
    let mut words = ui.data(|d| d.get_temp::<String>(id)).filter(|_| typing).unwrap_or(value);
    let resp = field(&mut words).id(edit).show(ui);
    if resp.has_focus() || resp.changed() {
        ui.data_mut(|d| d.insert_temp(id, words.clone()));
    }
    let new = resp.changed().then_some(words);
    (resp, new)
}
