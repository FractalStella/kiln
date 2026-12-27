//! Fonts' panels on the shared dock host (crate::ui::dock::host): the sets and the one character grid at the left,
//! the picked character and the whole font at the right, the type test below. Also the module's menu.
use super::*;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::menu;
use theme::size;

pub(super) const SETS: &str = "sets";
pub(super) const CHARS: &str = "chars";
pub(super) const PROPS: &str = "props";
pub(super) const INFO: &str = "info";
pub(super) const TEST: &str = "test";

const fn tab(glyph: &'static str, name: &'static str, colour: Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

const PANELS: [(&str, PanelTab<'static>); 5] = [
    (SETS, tab("layers", "Sets", theme::GROUP_1)),
    (CHARS, tab("font", "Characters", theme::GROUP_3)),
    (PROPS, tab("fit", "Properties", theme::GROUP_5)),
    (INFO, tab("gear", "Font", theme::GROUP_5)),
    (TEST, tab("text", "Type test", theme::GROUP_4)),
];
/// Narrow enough that both sides still dock in a small window.
const COLUMN: size::DockSize = size::DockSize { default: 220.0, min: 150.0, max: 460.0 };
/// The type test: its field and one line of text at least.
const ROW: size::DockSize = size::DockSize { default: 190.0, min: 120.0, max: 400.0 };
const HOST: Host<'static> = Host { module: "font", panels: &PANELS, column: COLUMN, row: ROW, fixed: 0.0 };
/// From this window width the sets and the grid stand side by side, as in the picture. Narrower, the grid goes under
/// the sets: two columns would squeeze the sets until their names are cut.
pub(super) const SIDE_BY_SIDE: f32 = 1600.0;
/// Side by side: the sets wide enough for their names, the grid for seven characters.
const SETS_W: f32 = 230.0;
const CHARS_W: f32 = 380.0;
/// One column of both, under `SIDE_BY_SIDE`.
const STACKED_W: f32 = 270.0;
/// The grid is a place of work like the drawing, so the drawing keeps less of the width than a canvas elsewhere.
const DRAWING_SHARE: f32 = 0.37;

/// The first layout in a window `width` wide.
pub(super) fn default_tree(width: f32) -> Tree {
    let mut t = Tree::default();
    let (sets, chars) = (Node::tabs(&[SETS]), Node::tabs(&[CHARS]));
    let (left, wide) = if width >= SIDE_BY_SIDE {
        let both = SETS_W + CHARS_W;
        (Node::Split { axis: Axis::Row, kids: vec![(SETS_W / both, sets), (CHARS_W / both, chars)] }, both)
    } else {
        (Node::Split { axis: Axis::Column, kids: vec![(0.4, sets), (0.6, chars)] }, STACKED_W)
    };
    t.set_edge(Side::Left, left, wide);
    t.set_edge(Side::Right, Node::tabs(&[PROPS, INFO]), size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&[TEST]), ROW.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone.
fn home(panel: &str) -> Drop {
    match panel {
        TEST => Drop::Edge(Side::Bottom),
        SETS | CHARS => Drop::Edge(Side::Left),
        _ => Drop::Edge(Side::Right),
    }
}

impl Content for FontTab {
    fn work_share(&self) -> f32 {
        DRAWING_SHARE
    }
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
            SETS => self.sets_panel(ui),
            CHARS => self.glyph_grid(ui),
            TEST => self.type_test(ui),
            _ => {
                egui::ScrollArea::vertical().id_salt(("font_panel", panel)).auto_shrink([false, false]).show(ui, |ui| {
                    if panel == INFO {
                        self.info_panel(ui);
                    } else {
                        self.props_panel(ui);
                    }
                });
            }
        });
    }
    fn least_body(&self, panel: &str) -> f32 {
        match panel {
            TEST => ROW.min - size::HEADER,
            // A field or a few rows and a list under them.
            SETS | CHARS => size::CONTROL + size::ROW * 4.0,
            _ => host::LEAST_BODY,
        }
    }
}

impl FontTab {
    /// The panels around the drawing, which goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui) {
        let width = ui.ctx().content_rect().width();
        let hidden = crate::ui::dock::adaptive::tab_hides(ui.ctx());
        HOST.show(ui, move || default_tree(width), hidden, self);
    }

    /// The module's part of Kiln's ☰.
    pub(super) fn menu_rows(&mut self, ui: &mut egui::Ui) {
        if menu::item(ui, "build", "Build missing accented letters").clicked() {
            self.todo.push("accents");
            ui.close();
        }
        ui.separator();
        let width = ui.ctx().content_rect().width();
        menu::named(ui, "docks", "Show", |ui| {
            HOST.show_rows(ui, move || default_tree(width), |_, p| home(p), |_| "");
            ui.separator();
            HOST.reset_row(ui, move || default_tree(width));
        });
        menu::named(ui, "gear", "Settings", |ui| {
            menu::check(ui, &mut self.pen_pressure, "Pen pressure")
                .on_hover_text("Stroke width follows pen force when the tablet reports it");
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/docks/tests.rs"]
mod tests;
