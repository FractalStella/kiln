//! Ref's panels on the shared dock host (crate::ui::dock::host): what is on the board, and the colours picked from it.
use super::{Item, RefBoard, actions};
use crate::theme::{self, size, text};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::{menu, tree_list};
use eframe::egui::{self, Align2, FontId, Sense, vec2};

const ITEMS: &str = "items";
const PALETTE: &str = "palette";
const PANELS: [(&str, PanelTab<'static>); 2] = [
    (ITEMS, PanelTab { glyph: "layers", name: "On this board", colour: theme::GROUP_6 }),
    (PALETTE, PanelTab { glyph: "grid", name: "Palette", colour: theme::GROUP_2 }),
];
const HOST: Host<'static> = Host { module: actions::TAB, panels: &PANELS, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 };
/// What the list needs to be usable: the search field and three rows.
const LEAST_LIST: f32 = size::CONTROL + size::GAP_S + size::ROW * 3.0;
/// The list gets most of the column, the colours the rest.
const LIST_SHARE: f32 = 0.7;
const SWATCH_COLUMNS: usize = 4;

/// One column at the right: the list above, the palette below.
fn default_tree() -> Tree {
    let mut t = Tree::default();
    let kids = vec![(LIST_SHARE, Node::tabs(&[ITEMS])), (1.0 - LIST_SHARE, Node::tabs(&[PALETTE]))];
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, size::DOCK_SIDE.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone.
fn home(_: &Tree, _: &str) -> Drop {
    Drop::Edge(Side::Right)
}

/// The bar's Show menu: every panel, on when it shows.
pub(super) fn show_menu(ui: &mut egui::Ui) {
    menu::named(ui, "docks", "Show", |ui| {
        HOST.show_rows(ui, default_tree, home, |_| "");
        ui.separator();
        HOST.reset_row(ui, default_tree);
    });
}

pub(super) fn hex(c: [u8; 3]) -> String {
    crate::util::color::rgb_hex(c).to_uppercase()
}

/// The row name of an item: a picture's file, its comment or its number; a note's first line.
pub(super) fn item_name(it: &Item) -> String {
    let texts = if it.is_note() { [it.text.as_str(), ""] } else { [it.name.as_str(), it.comment.as_str()] };
    let line = texts.iter().filter_map(|s| s.lines().map(str::trim).find(|l| !l.is_empty())).next();
    match line {
        Some(l) => l.to_string(),
        None if it.is_note() => "Empty note".into(),
        None => format!("Picture {}", it.id),
    }
}

/// What stands at the right of a row: a picture's visible size in pixels, "Note" for a note.
pub(super) fn item_size(it: &Item) -> String {
    if it.is_note() {
        return "Note".into();
    }
    let (cw, ch) = ((it.crop[2] - it.crop[0]).max(0.0), (it.crop[3] - it.crop[1]).max(0.0));
    format!("{} \u{d7} {}", (it.w as f32 * cw).round(), (it.h as f32 * ch).round())
}

/// "3 pictures, 1 note": what the board holds.
pub(super) fn counts(items: &[Item]) -> String {
    let notes = items.iter().filter(|i| i.is_note()).count();
    let some = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match (items.len() - notes, notes) {
        (p, 0) => some(p, "picture"),
        (0, n) => some(n, "note"),
        (p, n) => format!("{}, {}", some(p, "picture"), some(n, "note")),
    }
}

impl Content for RefBoard {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
            ITEMS => self.items_dock(ui),
            _ => self.palette_dock(ui),
        });
    }
    fn least_body(&self, panel: &str) -> f32 {
        if panel == ITEMS { LEAST_LIST } else { host::LEAST_BODY }
    }
}

impl RefBoard {
    /// The panels around the board, which goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui) {
        let hidden = crate::ui::dock::adaptive::tab_hides(ui.ctx());
        HOST.show(ui, default_tree, hidden, self);
    }

    fn items_dock(&mut self, ui: &mut egui::Ui) {
        let top = vec2(ui.available_width(), size::CONTROL);
        ui.allocate_ui_with_layout(top, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::icon_btn(ui, "text", &actions::tip(&actions::NOTE)).clicked() {
                self.todo.push(actions::NOTE.id);
            }
            let room = vec2(ui.available_width(), size::CONTROL);
            ui.add_sized(room, theme::kit::TextEdit::search(&mut self.filter, "Search the board"));
        });
        ui.add_space(size::GAP_S);
        let needle = self.filter.trim().to_lowercase();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in 0..self.doc.items.len() {
                let it = &self.doc.items[k];
                let name = item_name(it);
                if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                    continue;
                }
                let id = it.id;
                let row = tree_list::Row::new(egui::Id::unique(("ref_item", id)), &name).selected(self.sel == Some(id));
                let row = row.show(ui, |ui, part| self.row_part(ui, k, part)).row;
                if row.clicked() || row.secondary_clicked() {
                    self.sel = Some(id);
                }
                menu::right_click(&row, |ui| self.item_menu(ui, k));
            }
        });
    }

    /// A row's own parts: a small picture of the item at the left, what it is at the right.
    fn row_part(&self, ui: &mut egui::Ui, k: usize, part: tree_list::Part) {
        let it = &self.doc.items[k];
        match part {
            tree_list::Part::Picture => {
                let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), Sense::hover());
                // The board uploads a picture when it first shows it; until then the row has the icon of its kind.
                match self.pics.get(&it.id).and_then(|p| p.tex.as_ref()) {
                    Some(tex) => {
                        let full = vec2(it.w as f32, it.h as f32);
                        let fitted = full * (size::ICON / full.max_elem().max(1.0));
                        let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                        ui.painter().image(tex.id(), egui::Rect::from_center_size(r.center(), fitted), whole, theme::NO_TINT);
                    }
                    None if it.is_note() => theme::glyph(ui.painter(), "text", r.center(), theme::NOTE),
                    None => theme::glyph(ui.painter(), "paint", r.center(), theme::GROUP_6),
                }
            }
            tree_list::Part::Marks => {
                ui.label(egui::RichText::new(item_size(it)).size(text::SMALL).color(theme::TEXT_MUTED));
            }
            tree_list::Part::Eye | tree_list::Part::Name => {}
        }
    }

    fn palette_dock(&mut self, ui: &mut egui::Ui) {
        if self.doc.picks.is_empty() {
            theme::empty_note(ui, "paint", "No colours yet", "Hold I over a picture and click to keep a colour here");
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let gap = size::GAP_M;
            let w = ((ui.available_width() - gap * (SWATCH_COLUMNS - 1) as f32) / SWATCH_COLUMNS as f32).max(size::ROW);
            let newest_first: Vec<[u8; 3]> = self.doc.picks.iter().rev().copied().collect();
            for row in newest_first.chunks(SWATCH_COLUMNS) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in row {
                        swatch(ui, *c, w);
                    }
                });
                ui.add_space(size::GAP_S);
            }
        });
    }

    /// The line under the board: what there is and what is selected.
    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        let picked = self.sel.and_then(|id| self.doc.items.iter().find(|i| i.id == id));
        theme::status_bar(
            ui,
            "ref",
            |ui| {
                theme::fact(ui, "items", counts(&self.doc.items));
                if let Some(s) = picked.map(Item::size) {
                    theme::fact(ui, "selected", format!("1 selected, {} \u{d7} {} px", s.x.round(), s.y.round()));
                }
            },
            |_| {},
        );
    }
}

fn swatch(ui: &mut egui::Ui, c: [u8; 3], w: f32) {
    let h = hex(c);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = size::GAP_S;
        let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, size::ROW_TALL), Sense::click(), "Colour");
        crate::ui::colour::swatch(ui.painter(), r, Some(crate::ui::colour::opaque(c)));
        ui.painter().text(
            egui::pos2(r.center().x, r.bottom() + size::GAP_S + size::ICON / 2.0),
            Align2::CENTER_CENTER,
            h.trim_start_matches('#'),
            FontId::proportional(text::SMALL),
            theme::TEXT_MUTED,
        );
        ui.allocate_space(vec2(w, text::SMALL + size::GAP_S));
        if resp.on_hover_text(format!("{h}: click to copy")).clicked() {
            ui.ctx().copy_text(h);
        }
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/docks/tests.rs"]
mod tests;
