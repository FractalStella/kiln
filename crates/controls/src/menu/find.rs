//! A long list to pick from, inside a menu that stays open, with a search field.
use super::Item;
use crate::{Field, keyboard};
use egui::{Id, Response, RichText, ScrollArea, Ui};
use kiln_look::Icon;
use kiln_look::colours::TEXT_MUTED;
use kiln_look::sizes::MENU_ROW;

/// The search field, its list before that scrolls, and the most lines it draws.
const WIDTH: f32 = 240.0;
const HEIGHT: f32 = 12.0 * MENU_ROW;
const MOST: usize = 100;

/// What a menu remembers while it is open, under `id`: made by `first` each time it opens, which the answer says too.
/// Give it back with [`keep`].
pub fn kept<T: Clone + Send + Sync + 'static>(ui: &Ui, id: Id, first: impl FnOnce() -> T) -> (T, bool) {
    let now = ui.ctx().cumulative_pass_nr();
    let last: Option<(T, u64)> = ui.data(|d| d.get_temp(id));
    match last.filter(|(_, seen)| seen + 1 >= now) {
        Some((value, _)) => (value, false),
        None => (first(), true),
    }
}

/// Remembers `value` for [`kept`] in the next frame.
pub fn keep<T: Clone + Send + Sync + 'static>(ui: &Ui, id: Id, value: T) {
    let now = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(id, (value, now)));
}

/// What was picked in [`find`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// One of the names, by its place in the list.
    Row(usize),
    /// The words themselves, for a name that is not in the list.
    Typed(String),
}

/// A search field that has the keys at once, then a line for each name with those words. `row` draws the line of name
/// `i`. `typed` says what is done with words that are not in the list ("Add"), or "" when only the list counts. Enter
/// takes the line with exactly that name; else it adds the words where that can be done, and takes the first line where
/// not. The caller closes the menu.
pub fn find(
    ui: &mut Ui,
    name: &str,
    typed: &str,
    names: &[impl AsRef<str>],
    mut row: impl FnMut(&mut Ui, usize) -> Response,
) -> Option<Found> {
    let id = ui.scope_id().with("find");
    let (mut words, fresh) = kept(ui, id, String::new);
    let field = Field::search(&mut words, name).id(id.with("words")).width(WIDTH).show(ui);
    if fresh {
        field.request_focus();
    }
    let hits = matching(names, &words);
    let new = words.trim();
    let known = names.iter().any(|n| n.as_ref().trim().to_lowercase() == new.to_lowercase());
    let new = Some(new).filter(|new| !typed.is_empty() && !new.is_empty() && !known);
    let mut found = None;
    ScrollArea::vertical().id_salt("found").max_height(HEIGHT).show(ui, |ui| {
        for i in hits.iter().copied().take(MOST) {
            if row(ui, i).clicked() {
                found = Some(Found::Row(i));
            }
        }
        if hits.len() > MOST {
            ui.label(RichText::new(format!("{} more: type a part of the name", hits.len() - MOST)).color(TEXT_MUTED));
        }
        if hits.is_empty() && new.is_none() {
            ui.label(RichText::new("Nothing found").color(TEXT_MUTED));
        }
    });
    if let Some(new) = new
        && Item::new(format!("{typed} “{new}”")).icon(Icon::Plus).show(ui).clicked()
    {
        found = Some(Found::Typed(new.to_string()));
    }
    if keyboard::submitted(&field) {
        found = entered(names, &words, !typed.is_empty());
    }
    keep(ui, id, words);
    found
}

/// What Enter picks for `words`; `adds` when a new name can be added.
fn entered(names: &[impl AsRef<str>], words: &str, adds: bool) -> Option<Found> {
    let words = words.trim();
    if words.is_empty() {
        return None;
    }
    let exact = names.iter().position(|n| n.as_ref().trim().to_lowercase() == words.to_lowercase());
    match exact {
        Some(i) => Some(Found::Row(i)),
        None if adds => Some(Found::Typed(words.to_string())),
        None => matching(names, words).first().map(|i| Found::Row(*i)),
    }
}

/// The places in `names` of those with every one of the words, in their order.
fn matching(names: &[impl AsRef<str>], words: &str) -> Vec<usize> {
    let words = words.to_lowercase();
    let has_all = |name: &str| {
        let name = name.to_lowercase();
        words.split_whitespace().all(|w| name.contains(w))
    };
    (0..names.len()).filter(|i| has_all(names[*i].as_ref())).collect()
}
