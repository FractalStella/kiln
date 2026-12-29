//! What is open side by side in a module, as tabs over its work: the canvases of a picture file, the conversations of a
//! story, the notes, or whole files. Closing a tab only puts its thing away.
//!
//! - Parts of one document: keep a list of keys, `settle` it every frame and draw it with `Strip`.
//! - Whole files: every open file of such a module is a copy of the module that the shell keeps (`suite::file_tabs`).
//!   The shell offers the list (`offer`), the module draws it over its bar (`files`), and the shell does what was asked
//!   (`asked`).
use super::{menu, tabs};
use crate::theme::{self, size};
use eframe::egui;
use egui::Ui;
use std::path::PathBuf;

/// The name each thing goes by, for things that have no id: its own, and how many before it have the same.
pub fn by_name<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut seen = std::collections::HashMap::<&str, usize>::new();
    names
        .map(|n| {
            let k = seen.entry(n).or_default();
            *k += 1;
            (n.to_string(), *k - 1)
        })
        .collect()
}

/// Keeps `open` to what there is (`all`) and makes sure `cur` has its tab: in the place of one that is gone, since a
/// thing without an id is another one once it is renamed.
pub fn settle<K: Clone + PartialEq>(open: &mut Vec<K>, all: &[K], cur: Option<&K>) {
    let gone = open.iter().position(|k| !all.contains(k));
    open.retain(|k| all.contains(k));
    if let Some(cur) = cur.filter(|c| all.contains(c) && !open.contains(c)) {
        open.insert(gone.unwrap_or(open.len()).min(open.len()), cur.clone());
    }
}

/// Takes `k` out, and says what to show instead when it is the one that shows. The last one stays.
pub fn close<K: Clone + PartialEq>(open: &mut Vec<K>, k: &K, cur: Option<&K>) -> Option<K> {
    let at = open.iter().position(|o| o == k).filter(|_| open.len() > 1)?;
    open.remove(at);
    (cur == Some(k)).then(|| open[at.min(open.len() - 1)].clone())
}

/// The one `by` places after (or before) `cur`, wrapping round.
pub fn step<K: Clone + PartialEq>(open: &[K], cur: Option<&K>, by: i32) -> Option<K> {
    let at = open.iter().position(|o| Some(o) == cur)?;
    (open.len() > 1).then(|| open[(at as i32 + by).rem_euclid(open.len() as i32) as usize].clone())
}

/// The radius of the dot on a marked picture: small enough to leave the thumbnail readable.
const MARK: f32 = 3.5;

pub enum Picture {
    Glyph(&'static str),
    Image(egui::TextureHandle),
    /// The module draws it, into the square it is given.
    Drawn(Box<dyn Fn(&egui::Painter, egui::Rect)>),
}

impl Picture {
    /// The picture with a dot on its corner, for a state the name does not say.
    pub fn marked(self, ink: egui::Color32) -> Picture {
        Picture::Drawn(Box::new(move |p, r| {
            self.draw(p, r);
            let at = r.right_bottom() - egui::vec2(MARK, MARK);
            p.circle(at, MARK, ink, egui::Stroke::new(1.0, theme::DOCK));
        }))
    }

    /// Draws into the square a tab gives it.
    fn draw(&self, p: &egui::Painter, r: egui::Rect) {
        match self {
            Picture::Glyph(g) => tabs::icon(g)(p, r),
            Picture::Image(t) => {
                p.rect_filled(r, theme::SPACE_XS, theme::BACKGROUND);
                let s = t.size_vec2();
                let at = egui::Rect::from_center_size(r.center(), s * (r.width() / s.x.max(s.y).max(1.0)));
                let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                p.image(t.id(), at, whole, theme::NO_TINT);
            }
            Picture::Drawn(draw) => draw(p, r),
        }
    }
}

pub struct Item {
    pub name: String,
    pub tip: String,
    pub unsaved: bool,
    pub picture: Picture,
}

enum Ask {
    Show(usize),
    Twice(usize),
    Close(usize),
    CloseOthers(usize),
}

/// The tabs over the work, joined to the bar under them. `thing` is what one is ("canvas"); `rows` are the rows of a
/// tab's menu before those that close it. The + at the end is the module's own.
fn tab_row(
    ui: &mut Ui,
    id: &str,
    thing: &str,
    items: &[(usize, Item, bool)],
    rows: &mut dyn FnMut(&mut Ui, usize),
    last_stays: bool,
    plus: impl FnOnce(&mut Ui),
) -> Option<Ask> {
    let closes = items.len() > 1 || !last_stays;
    let only = format!("This is the only open {thing}");
    let mut ask = None;
    theme::edge_bar(ui, id, true, |ui| {
        tabs::strip(ui, |ui| {
            tabs::scroll(ui, id, |ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                for (k, item, open) in items {
                    let tab = tabs::Document { name: &item.name, open: *open, unsaved: item.unsaved, close: closes.then_some("Close tab") };
                    let out = tabs::document(ui, &tab, |p, r| item.picture.draw(p, r));
                    let resp = if item.tip.is_empty() { out.tab } else { out.tab.on_hover_text(&item.tip) };
                    if out.closed {
                        ask = Some(Ask::Close(*k));
                    } else if resp.double_clicked() {
                        ask = Some(Ask::Twice(*k));
                    } else if resp.clicked() {
                        ask = Some(Ask::Show(*k));
                    }
                    menu::right_click(&resp, |ui| {
                        rows(ui, *k);
                        theme::enabled_group(ui, closes, &only, |ui| {
                            if menu::item(ui, "close", "Close tab").clicked() {
                                ask = Some(Ask::Close(*k));
                                ui.close();
                            }
                        });
                        theme::enabled_group(ui, items.len() > 1, &only, |ui| {
                            if menu::item(ui, "close", "Close other tabs").clicked() {
                                ask = Some(Ask::CloseOthers(*k));
                                ui.close();
                            }
                        });
                    });
                }
                plus(ui);
            });
        });
    });
    ask
}

/// Tabs for parts of one document.
pub struct Strip<'a, K> {
    pub id: &'a str,
    /// What one is, for the tips: "canvas".
    pub thing: &'a str,
    pub open: &'a mut Vec<K>,
    pub cur: Option<K>,
}

/// What a `Strip` asks its module to do.
pub struct Out<K> {
    /// Show this one: it was clicked, or the one that showed was closed.
    pub show: Option<K>,
    /// Ask for a new name for this one.
    pub rename: Option<K>,
    /// This one was double-clicked; `show` has it too.
    pub twice: Option<K>,
}

/// What a module's tabs have that others have not.
pub struct Own<'a, K> {
    /// The one that shows beside the current one: its tab looks open too.
    pub beside: Option<K>,
    /// The module's rows in the menu of a tab, in place of Rename.
    pub rows: &'a mut dyn FnMut(&mut Ui, &K),
}

impl<K: Clone + PartialEq> Strip<'_, K> {
    /// `item` says how one looks, None for one that cannot be shown now.
    pub fn show(self, ui: &mut Ui, item: impl Fn(&K) -> Option<Item>, plus: impl FnOnce(&mut Ui)) -> Out<K> {
        let mut rename = None;
        let mut rows = |ui: &mut Ui, k: &K| {
            if menu::item(ui, "rename", "Rename…").clicked() {
                rename = Some(k.clone());
                ui.close();
            }
        };
        let out = self.show_own(ui, item, Own { beside: None, rows: &mut rows }, plus);
        Out { rename, ..out }
    }

    /// `show`, for a module whose tabs have more to them.
    pub fn show_own(self, ui: &mut Ui, item: impl Fn(&K) -> Option<Item>, own: Own<K>, plus: impl FnOnce(&mut Ui)) -> Out<K> {
        let shows = |k: &K| self.cur.as_ref() == Some(k) || own.beside.as_ref() == Some(k);
        let items: Vec<(usize, Item, bool)> = self.open.iter().enumerate().filter_map(|(at, k)| Some((at, item(k)?, shows(k)))).collect();
        let open = &*self.open;
        let mut rows = |ui: &mut Ui, at: usize| (own.rows)(ui, &open[at]);
        let ask = tab_row(ui, self.id, self.thing, &items, &mut rows, true, plus);
        let mut out = Out { show: None, rename: None, twice: None };
        match ask {
            Some(Ask::Show(k)) => out.show = Some(self.open[k].clone()),
            Some(Ask::Twice(k)) => {
                // Two quick clicks on two tabs count as a double-click too, so it shows the tab as one click does.
                out.show = Some(self.open[k].clone());
                out.twice = out.show.clone();
            }
            Some(Ask::Close(k)) => {
                let k = self.open[k].clone();
                out.show = close(self.open, &k, self.cur.as_ref());
            }
            Some(Ask::CloseOthers(k)) => {
                let k = self.open[k].clone();
                self.open.retain(|o| *o == k);
                out.show = Some(k);
            }
            None => {}
        }
        out
    }
}

/// One open file of a module.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub name: String,
    /// The whole path, or that it is not saved yet.
    pub tip: String,
    pub unsaved: bool,
}

/// The open files of the module that is about to be drawn.
#[derive(Clone, Debug, Default)]
pub struct Files {
    pub list: Vec<File>,
    pub cur: usize,
    /// Files opened before, for the + menu.
    pub recent: Vec<PathBuf>,
}

/// What the file tabs ask the shell to do; the numbers are places in `Files::list`.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAsk {
    Show(usize),
    Close(usize),
    CloseOthers(usize),
    New,
    Open,
    Recent(PathBuf),
}

/// Kept per window: a module popped out into its own window has no file tabs, the main window has.
fn key(ctx: &egui::Context, what: &str) -> egui::Id {
    egui::Id::unique(("kiln_file_tabs", what, ctx.viewport_id()))
}

/// The shell's half, before it draws a module: its open files, or None for a module without file tabs.
pub fn offer(ctx: &egui::Context, files: Option<Files>) {
    let k = key(ctx, "list");
    ctx.data_mut(|d| match files {
        Some(f) => {
            d.insert_temp(k, std::sync::Arc::new(f));
        }
        None => d.remove::<std::sync::Arc<Files>>(k),
    });
}

/// The shell's half, after it drew the module: what a file tab or its menu asked for.
pub fn asked(ctx: &egui::Context) -> Option<FileAsk> {
    let k = key(ctx, "ask");
    ctx.data_mut(|d| d.remove_temp::<Option<FileAsk>>(k)).flatten()
}

/// The module's half: its open files as tabs, over its bar. `glyph` is the picture of its files.
pub fn files(ui: &mut Ui, glyph: &'static str) {
    let ctx = ui.ctx().clone();
    let k = key(&ctx, "list");
    let Some(files) = ctx.data(|d| d.get_temp::<std::sync::Arc<Files>>(k)) else { return };
    let items: Vec<(usize, Item, bool)> = files
        .list
        .iter()
        .enumerate()
        .map(|(at, f)| {
            let item = Item { name: f.name.clone(), tip: f.tip.clone(), unsaved: f.unsaved, picture: Picture::Glyph(glyph) };
            (at, item, at == files.cur)
        })
        .collect();
    let mut more = None;
    let ask = tab_row(ui, "kiln_files", "file", &items, &mut |_, _| {}, false, |ui| {
        menu::of(&theme::icon_btn(ui, "plus", "New file, or open another one")).show(|ui| {
            if menu::item(ui, "plus", "New file").clicked() {
                more = Some(FileAsk::New);
                ui.close();
            }
            if menu::item(ui, "open", "Open…").clicked() {
                more = Some(FileAsk::Open);
                ui.close();
            }
            if !files.recent.is_empty() {
                ui.separator();
            }
            for p in &files.recent {
                let name = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
                if menu::item(ui, "history", &name).on_hover_text(p.display().to_string()).clicked() {
                    more = Some(FileAsk::Recent(p.clone()));
                    ui.close();
                }
            }
        });
    });
    let ask = match ask {
        Some(Ask::Show(k) | Ask::Twice(k)) => Some(FileAsk::Show(k)),
        Some(Ask::Close(k)) => Some(FileAsk::Close(k)),
        Some(Ask::CloseOthers(k)) => Some(FileAsk::CloseOthers(k)),
        None => more,
    };
    if ask.is_some() {
        let k = key(&ctx, "ask");
        ctx.data_mut(|d| d.insert_temp(k, ask));
        ctx.request_repaint();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/open_items/tests.rs"]
mod tests;
