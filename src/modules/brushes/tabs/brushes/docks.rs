//! Brushes' panels on the shared dock host (crate::ui::dock::host): the set and My brushes at the left, the brush's
//! settings at the right. The strokes are the work area between them.
use super::{Brushes, EditorHost};
use crate::gfx::brush::editor::panel;
use crate::modules::{Level, notify};
use crate::theme::{self, size};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Drop, Node, Side, Tree};
use crate::ui::menu;
use crate::ui::tree_list::Row;
use eframe::egui;

use super::model::PRESETS;

const SET: &str = "set";
const SETTINGS: &str = "settings";
const PANELS: [(&str, PanelTab<'static>); 2] = [
    (SET, PanelTab { glyph: "brush", name: "Brush set", colour: theme::GROUP_2 }),
    (SETTINGS, PanelTab { glyph: "brush", name: "Settings", colour: theme::GROUP_4 }),
];
/// Both panels are always wanted here, and strokes to try need little room: all three stand from 1024 px on.
const STROKES_SHARE: f32 = 0.47;
const HOST: Host<'static> = Host { module: "brushes", panels: &PANELS, column: size::DOCK_NARROW, row: size::DOCK_BOTTOM, fixed: 0.0 };
/// What the set needs to be usable: its heading and a few brushes.
const LEAST_SET: f32 = size::ROW * 6.0;
/// What the settings need: name, author, search and a few rows.
const LEAST_SETTINGS: f32 = size::CONTROL * 3.0 + size::ROW * 5.0;

fn default_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Left, Node::tabs(&[SET]), size::DOCK_NARROW.default);
    t.set_edge(Side::Right, Node::tabs(&[SETTINGS]), size::DOCK_SIDE.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone.
fn home(_: &Tree, panel: &str) -> Drop {
    Drop::Edge(if panel == SET { Side::Left } else { Side::Right })
}

/// The bar's Show menu: every panel, on when it shows.
pub(super) fn show_menu(ui: &mut egui::Ui) {
    menu::named(ui, "docks", "Show", |ui| {
        HOST.show_rows(ui, default_tree, home, |_| "");
        ui.separator();
        HOST.reset_row(ui, default_tree);
    });
}

/// Shows the settings, where the brush's name is (F2).
pub(super) fn bring_settings(ctx: &egui::Context) {
    HOST.bring(ctx, default_tree, SETTINGS, |t| home(t, SETTINGS));
}

impl Content for Brushes {
    fn work_share(&self) -> f32 {
        STROKES_SHARE
    }
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        match panel {
            SET => self.set_panel(ui),
            _ => self.settings_panel(ui),
        }
    }
    fn least_body(&self, panel: &str) -> f32 {
        match panel {
            SET => LEAST_SET,
            SETTINGS => LEAST_SETTINGS,
            _ => host::LEAST_BODY,
        }
    }
}

impl Brushes {
    /// The panels around the strokes.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui) {
        let hidden = crate::ui::dock::adaptive::tab_hides(ui.ctx());
        HOST.show(ui, default_tree, hidden, self);
    }

    /// The brush's name with Save beside it and its author, over the shared editor.
    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        let cur = self.set.get(self.info.cur).cloned();
        let unsaved = cur.is_some_and(|c| self.saved().iter().find(|(_, x)| x.uuid == c.uuid).is_some_and(|(_, x)| *x != c));
        let (label, tip) = if unsaved {
            ("Save •", "Unsaved changes: save them to My brushes, where Paint picks them up (stored in Kiln, listed with the set)")
        } else {
            ("Save", "Save to My brushes: keep this brush for every set (stored in Kiln, listed with the set)")
        };
        let mut save = false;
        let b = &mut self.set[self.info.cur];
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                save = theme::quiet_button(ui, label, tip).clicked();
                ui.add(
                    theme::kit::TextEdit::singleline(&mut b.name)
                        .id(egui::Id::unique("brushes_name"))
                        .desired_width(ui.available_width())
                        .hint_text("Brush name")
                        .font(egui::FontId::new(theme::text::BODY, theme::semibold())),
                )
                .on_hover_text("The brush's name (F2)");
            });
        });
        theme::kit::prop_row(ui, "Author", "Who made this brush: written into the saved brush file", |ui| {
            ui.add(theme::kit::TextEdit::singleline(&mut b.author).hint_text("Author"));
        });
        ui.add_space(size::GAP_S);
        panel::panel(ui, b, &mut self.editor, &mut EditorHost);
        if save {
            self.todo.push("save_lib".into());
        }
    }

    /// The brushes of this set, then My brushes.
    fn set_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            theme::section(ui, "This set");
            for i in 0..self.set.len() {
                // The set may hold a brush twice, so a row goes by its place.
                let row = Row::new(egui::Id::unique(("brushes_set_row", i)), &self.set[i].name).selected(i == self.info.cur);
                if row.show(ui, |_, _| {}).row.clicked() {
                    self.info.cur = i;
                }
            }
            if self.set.len() > 1 {
                if theme::delete_here(ui) {
                    self.todo.push("del".into());
                }
            }
            ui.add_space(crate::theme::size::GAP_S);
            crate::ui::menu::named(ui, "plus", "New brush", |ui| {
                if crate::ui::menu::item(ui, "brush", "Empty brush").clicked() {
                    self.todo.push("new".into());
                    ui.close();
                }
                ui.separator();
                ui.label(egui::RichText::new("Start from").small().color(theme::TEXT_MUTED));
                for p in PRESETS {
                    if crate::ui::menu::item(ui, "", &p).clicked() {
                        self.todo.push(format!("preset:{p}"));
                        ui.close();
                    }
                }
            });
            theme::section(ui, "My brushes");
            let mut add = None;
            let mut del = None;
            let shelf = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load).clone();
            let mut star = None;
            let list: Vec<(std::path::PathBuf, String, String)> = {
                let saved = self.saved();
                shelf
                    .arrange(saved.iter().map(|(_, b)| b).collect())
                    .iter()
                    .filter_map(|b| saved.iter().find(|(_, x)| x.uuid == b.uuid).map(|(p, x)| (p.clone(), x.name.clone(), x.uuid.clone())))
                    .collect()
            };
            if list.is_empty() {
                ui.label(egui::RichText::new("None yet").small().color(theme::TEXT_MUTED));
            }
            for (p, n, u) in list.iter() {
                ui.horizontal(|ui| {
                    if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add to this set").clicked() {
                        add = Some(u.clone());
                    }
                    ui.label(n);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::icon_btn(ui, "close", "").on_hover_text("Remove from My brushes").clicked() {
                            del = Some(p.clone());
                        }
                        let mut fav = shelf.is_favourite(u);
                        let tip =
                            if fav { "Favourite in Paint's brush library: click to unstar" } else { "Star it in Paint's brush library" };
                        if crate::theme::icon_toggle(ui, &mut fav, "star", tip).clicked() {
                            star = Some(u.clone());
                        }
                    });
                });
            }
            if let Some(u) = star {
                let sh = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load);
                sh.toggle_favourite(&u);
                if let Err(e) = sh.save() {
                    notify(Level::Error, format!("{e:#}"));
                }
            }
            if let Some(u) = add {
                let found = self.saved().iter().find(|(_, b)| b.uuid == u).map(|(_, b)| b.clone());
                let Some(b) = found else { return };
                // The working copy keeps the brush's id: saving writes the same library file, which Paint follows live (QA-0241).
                if let Some(i) = self.set.iter().position(|x| x.uuid == b.uuid) {
                    self.info.cur = i;
                } else {
                    self.set.push(b);
                    self.info.cur = self.set.len() - 1;
                }
            }
            if let Some(p) = del {
                if let Err(e) = crate::gfx::brush::library::remove(&p) {
                    notify(Level::Error, format!("{e:#}"));
                }
                self.saved = None;
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/brushes/tabs/brushes/docks/tests.rs"]
mod tests;
