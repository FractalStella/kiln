//! The values of a card as drop-downs, one look for all of them: in the card's panel, in the one for several cards, in
//! the filter and in Board settings.
use super::*;
use crate::ui::menu::{self, Found};
use eframe::egui::{Atoms, Painter, RichText, Ui};

/// What stands in a field when the picked cards differ.
const SEVERAL: &str = "Several";

fn quiet(words: &str) -> RichText {
    RichText::new(words).color(theme::TEXT_MUTED)
}

/// One of a few named things, each with its mark: drawn by `mark`, and listed in `order`. `now` is None when the picked
/// cards differ. Gives the one that was picked.
fn choose(
    ui: &mut Ui,
    names: &[String],
    now: Option<usize>,
    order: impl Iterator<Item = usize>,
    mark: impl Fn(&Painter, Rect, usize),
) -> Option<usize> {
    let mark = &mark;
    let value = match now.and_then(|k| names.get(k).map(|name| (k, name))) {
        Some((k, name)) => Atoms::new((marks::atom(move |p, r| mark(p, r, k)), name.as_str())),
        None => Atoms::new(quiet(SEVERAL)),
    };
    let mut picked = None;
    menu::drop_down(ui, value, |ui| {
        for k in order {
            if menu::badge(ui, &names[k], |p, r| mark(p, r, k)).clicked() {
                picked = Some(k);
                ui.close();
            }
        }
    });
    picked
}

pub(super) fn status(ui: &mut Ui, bd: &Bd, now: Option<usize>) -> Option<usize> {
    let names: Vec<String> = bd.columns.iter().map(|c| c.name.clone()).collect();
    choose(ui, &names, now, 0..names.len(), |p, r, k| bars::dot(p, r, bd.columns[k].color))
}

pub(super) fn priority(ui: &mut Ui, names: &[String], now: Option<u8>) -> Option<u8> {
    let now = now.map(|p| usize::from(p).min(names.len().saturating_sub(1)));
    choose(ui, names, now, (0..names.len()).rev(), |p, r, k| paint_prio(p, r, k as u8)).map(|k| k as u8)
}

pub(super) fn kind(ui: &mut Ui, names: &[String], now: Option<u8>) -> Option<u8> {
    let now = now.map(|k| usize::from(k).min(names.len().saturating_sub(1)));
    choose(ui, names, now, 0..names.len(), |p, r, k| paint_kind(p, r, k as u8)).map(|k| k as u8)
}

/// Everyone a card of `bd` can belong to: the owners it has and the team, by name.
pub(super) fn owners(bd: &Bd) -> Vec<String> {
    let on_cards = bd.columns.iter().flat_map(|c| c.cards.iter()).map(|c| c.who.trim().to_string()).filter(|w| !w.is_empty());
    let mut all: Vec<String> = on_cards.chain(crate::team::load().names()).collect::<HashSet<_>>().into_iter().collect();
    all.sort();
    all
}

/// A person out of `owners`. `none` is the row for nobody in particular, and `typed` what is done with a name that is not
/// in the list ("" when it must be). `now` is None when the picked cards differ.
pub(super) fn owner(ui: &mut Ui, owners: &[String], now: Option<&str>, none: &str, typed: &str) -> Option<String> {
    let value = match now {
        None => Atoms::new(quiet(SEVERAL)),
        Some("") => Atoms::new(quiet(none)),
        Some(who) => Atoms::new((marks::atom(move |p, r| paint_avatar(p, r.center(), who)), who)),
    };
    let mut picked = None;
    menu::drop_down(ui, value, |ui| {
        let row = |ui: &mut Ui, i: usize| menu::badge(ui, &owners[i], |p, r| paint_avatar(p, r.center(), &owners[i]));
        picked = menu::find(ui, "Find a person", typed, owners, row).map(|found| match found {
            Found::Row(i) => owners[i].clone(),
            Found::Typed(name) => name,
        });
        if menu::item(ui, "none", none).clicked() {
            picked = Some(String::new());
        }
        if picked.is_some() {
            ui.close();
        }
    });
    picked
}

/// Another card of the same board, as the lists name it.
pub(super) struct Other {
    pub(super) id: u32,
    pub(super) name: String,
    pub(super) kind: u8,
}

/// The cards of `bd` that can be linked to, epics first: a card is mostly a part of one.
pub(super) fn others(bd: &Bd, but: &[u32]) -> Vec<Other> {
    let cards = bd.columns.iter().flat_map(|c| c.cards.iter()).filter(|c| !c.archived && !but.contains(&c.id));
    let mut all: Vec<Other> = cards.map(|c| Other { id: c.id, name: format!("{}  {}", key(bd, c.id), c.name()), kind: c.kind }).collect();
    all.sort_by_key(|o| o.kind != EPIC);
    all
}

/// The cards that `ids` can be a part of: not themselves, and not their own sub-tasks.
pub(super) fn parents(bd: &Bd, ids: &[u32]) -> Vec<Other> {
    let kids = bd.columns.iter().flat_map(|c| c.cards.iter()).filter(|c| ids.contains(&c.parent)).map(|c| c.id);
    others(bd, &ids.iter().copied().chain(kids).collect::<Vec<_>>())
}

/// The list of cards in an open menu: search, then a line for each. Gives the number of the one picked.
pub(super) fn find_card(ui: &mut Ui, cards: &[Other]) -> Option<u32> {
    let names: Vec<&str> = cards.iter().map(|o| o.name.as_str()).collect();
    let row = |ui: &mut Ui, i: usize| menu::badge(ui, names[i], |p, r| paint_kind(p, r, cards[i].kind));
    match menu::find(ui, "Find a card", "", &names, row) {
        Some(Found::Row(i)) => {
            ui.close();
            Some(cards[i].id)
        }
        _ => None,
    }
}

/// The card this one is part of, 0 for none; `now` is None when the picked cards differ.
pub(super) fn parent(ui: &mut Ui, cards: &[Other], now: Option<u32>) -> Option<u32> {
    let value = match now {
        None => Atoms::new(quiet(SEVERAL)),
        Some(0) => Atoms::new(quiet("Nothing")),
        Some(id) => match cards.iter().find(|o| o.id == id) {
            Some(o) => Atoms::new((marks::atom(move |p, r| paint_kind(p, r, o.kind)), o.name.as_str())),
            None => Atoms::new(format!("#{id}")),
        },
    };
    let mut picked = None;
    menu::drop_down(ui, value, |ui| {
        picked = find_card(ui, cards);
        if menu::item(ui, "none", "Nothing").clicked() {
            picked = Some(0);
            ui.close();
        }
    });
    picked
}

/// The labels of `bd` in an open menu, `on` saying which are ticked, and a new one when its name is typed. The menu stays
/// open, for several in a row.
pub(super) fn find_label(ui: &mut Ui, labels: &[(String, [u8; 3])], on: impl Fn(usize) -> bool) -> Option<Found> {
    let names: Vec<&str> = labels.iter().map(|l| l.0.as_str()).collect();
    menu::find(ui, "Find or add a label", "Add", &names, |ui, i| label_row(ui, names[i], labels[i].1, on(i)))
}

/// A label in a menu: a tick in its colour where the card has it, else a dot.
pub(super) fn label_row(ui: &mut Ui, name: &str, colour: [u8; 3], on: bool) -> egui::Response {
    menu::badge(ui, name, |p, r| {
        if on {
            theme::glyph(p, "check", r.center(), rgb(colour));
        } else {
            bars::dot(p, r, colour);
        }
    })
}

/// The icon of a board, in Board settings.
pub(super) fn board_icon(ui: &mut Ui, bd: &mut Bd) {
    let value = if bd.icon.is_empty() {
        Atoms::new(quiet("None"))
    } else {
        let (icon, ink) = (bd.icon.clone(), rgb(bd.color));
        Atoms::new(marks::atom(move |p, r| marks::paint_icon(p, r, &icon, ink)))
    };
    menu::drop_down(ui, value, |ui| {
        if marks::icon_tiles(ui, &mut bd.icon) {
            ui.close();
        }
    });
}
