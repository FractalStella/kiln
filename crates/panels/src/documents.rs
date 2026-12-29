//! What is open side by side in a module, as tabs over its work: canvases, notes, conversations. Closing a tab only puts
//! its thing away.
//!
//! A module keeps the keys of what is open, calls [`settle`] every frame, and draws them with [`Tabs`].
use egui::{Painter, Rect, Ui};
use kiln_controls::menu::{self, Item};
use kiln_controls::{tabs, tip};
use kiln_look::Icon;
use std::collections::HashMap;

/// A key for each of several things that have only a name: the name, and how many before it have the same.
pub fn by_name<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut seen = HashMap::<&str, usize>::new();
    let key = |name: &'a str| {
        let before = seen.entry(name).or_default();
        *before += 1;
        (name.to_string(), *before - 1)
    };
    names.into_iter().map(key).collect()
}

/// Closes the tabs of what is gone from `all`, and opens one for `current`. That takes the place of one that is gone: a
/// thing that is known by its name is another one once it is renamed.
pub fn settle<K: Clone + PartialEq>(open: &mut Vec<K>, all: &[K], current: Option<&K>) {
    let gone = open.iter().position(|key| !all.contains(key));
    open.retain(|key| all.contains(key));
    if let Some(current) = current.filter(|key| all.contains(key) && !open.contains(key)) {
        open.insert(gone.unwrap_or(open.len()).min(open.len()), current.clone());
    }
}

/// Closes a tab, but not the last one. The answer is what to show instead when it was the one that shows.
pub fn close<K: Clone + PartialEq>(open: &mut Vec<K>, key: &K, current: Option<&K>) -> Option<K> {
    let at = open.iter().position(|other| other == key).filter(|_| open.len() > 1)?;
    open.remove(at);
    (current == Some(key)).then(|| open[at.min(open.len() - 1)].clone())
}

/// The tab `by` places after the current one, or before it; after the last comes the first.
pub fn step<K: Clone + PartialEq>(open: &[K], current: Option<&K>, by: i32) -> Option<K> {
    let at = open.iter().position(|key| Some(key) == current)?;
    (open.len() > 1).then(|| open[(at as i32 + by).rem_euclid(open.len() as i32) as usize].clone())
}

/// Draws the picture of a tab in a square.
type Picture<'a> = Box<dyn FnOnce(&Painter, Rect) + 'a>;

/// How a tab looks.
pub struct Look<'a> {
    name: String,
    tip: String,
    unsaved: bool,
    picture: Picture<'a>,
}

impl<'a> Look<'a> {
    /// A tab with this icon and name.
    pub fn new(icon: Icon, name: impl Into<String>) -> Self {
        Self::drawn(name, tabs::icon(icon))
    }

    /// With a picture of the thing, drawn into the square it is given.
    pub fn drawn(name: impl Into<String>, picture: impl FnOnce(&Painter, Rect) + 'a) -> Self {
        Look { name: name.into(), tip: String::new(), unsaved: false, picture: Box::new(picture) }
    }

    /// What pointing at it says: the whole path.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }

    /// It has changes that are not saved.
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }
}

/// The tabs of what is open.
#[must_use = "call `show`"]
pub struct Tabs<'a, K> {
    id: &'a str,
    thing: &'a str,
    open: &'a mut Vec<K>,
    current: Option<K>,
    beside: Option<K>,
    renames: bool,
}

/// What the user asks for.
#[derive(Debug, PartialEq)]
pub enum Asked<K> {
    /// Show this one: it was clicked, or the one that showed was closed.
    Show(K),
    /// It was clicked twice. Show it too: two quick clicks on two tabs count as this.
    Twice(K),
    Rename(K),
}

/// What was done to a tab.
enum Did {
    Show,
    Twice,
    Rename,
    Close,
    CloseOthers,
}

impl<'a, K: Clone + PartialEq> Tabs<'a, K> {
    /// `thing` is what one of them is, for its menu: "canvas".
    pub fn new(id: &'a str, thing: &'a str, open: &'a mut Vec<K>, current: Option<K>) -> Self {
        Tabs { id, thing, open, current, beside: None, renames: false }
    }

    /// One that shows beside the current one: its tab looks open too.
    pub fn beside(mut self, beside: Option<K>) -> Self {
        self.beside = beside;
        self
    }

    /// Each can get another name from its menu.
    pub fn renames(mut self) -> Self {
        self.renames = true;
        self
    }

    /// Draws them over the width of `ui`. `look` says how one looks, `None` for one that cannot show now; `rows` adds rows
    /// of the module to the menu of one; `end` draws what comes after the last, a button for a new one.
    pub fn show<'l>(
        self,
        ui: &mut Ui,
        look: impl Fn(&K) -> Option<Look<'l>>,
        mut rows: impl FnMut(&mut Ui, &K),
        end: impl FnOnce(&mut Ui),
    ) -> Option<Asked<K>> {
        let Tabs { id, thing, open, current, beside, renames } = self;
        let several = open.len() > 1;
        let only = format!("This is the only open {thing}");
        let mut did = None;
        tabs::strip(ui, |ui| {
            tabs::scroll(ui, id, |ui| {
                ui.spacing_mut().item_spacing.x = kiln_look::sizes::gap::S;
                for key in open.iter() {
                    let Some(look) = look(key) else { continue };
                    let is_open = current.as_ref() == Some(key) || beside.as_ref() == Some(key);
                    let tab = tabs::Document {
                        name: &look.name,
                        open: is_open,
                        unsaved: look.unsaved,
                        close: several.then_some("Close tab"),
                        window: None,
                    };
                    let out = tabs::document(ui, &tab, look.picture);
                    let resp = if look.tip.is_empty() { out.tab } else { tip::titled(out.tab, &look.tip, "") };
                    let mut now = match (out.closed, resp.double_clicked(), resp.clicked()) {
                        (true, ..) => Some(Did::Close),
                        (_, true, _) => Some(Did::Twice),
                        (_, _, true) => Some(Did::Show),
                        _ => None,
                    };
                    menu::right_click_under(&resp, |ui| {
                        rows(ui, key);
                        if renames && Item::new("Rename…").icon(Icon::Rename).show(ui).clicked() {
                            now = Some(Did::Rename);
                        }
                        if Item::new("Close tab").icon(Icon::Close).on_if(several).why_off(&*only).show(ui).clicked() {
                            now = Some(Did::Close);
                        }
                        if Item::new("Close other tabs").on_if(several).why_off(&*only).show(ui).clicked() {
                            now = Some(Did::CloseOthers);
                        }
                    });
                    if let Some(now) = now {
                        did = Some((key.clone(), now));
                    }
                }
                end(ui);
            });
        });
        let (key, did) = did?;
        match did {
            Did::Show => Some(Asked::Show(key)),
            Did::Twice => Some(Asked::Twice(key)),
            Did::Rename => Some(Asked::Rename(key)),
            Did::Close => close(open, &key, current.as_ref()).map(Asked::Show),
            Did::CloseOthers => {
                open.retain(|other| *other == key);
                Some(Asked::Show(key))
            }
        }
    }
}
