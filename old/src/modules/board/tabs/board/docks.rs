//! Board's panels on the shared dock host (crate::ui::dock::host): the picked card, or several of them, and the filter
//! once it is pinned. The card's panel is only there while a card is picked. It stands beside the columns, which scroll
//! sideways when they need more, and lies over them only where the host has folded its side to icons.
use super::{Act, Board, actions};
use crate::theme::{self, size};
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::popout::{self, Popout};
use crate::ui::dock::tree::{Drop, Side, Tree};
use crate::ui::dock::{PanelTab, adaptive};
use crate::ui::menu;
use eframe::egui::{self, Rect, pos2, vec2};

const CARD: &str = "card";
const FILTER: &str = "filter";
const FILTER_TAB: PanelTab<'static> = PanelTab { glyph: "filter", name: "Filter", colour: theme::GROUP_3 };
const ONE: [(&str, PanelTab<'static>); 2] =
    [(CARD, PanelTab { glyph: "board", name: "Card", colour: theme::GROUP_6 }), (FILTER, FILTER_TAB)];
const MANY: [(&str, PanelTab<'static>); 2] =
    [(CARD, PanelTab { glyph: "board", name: "Picked cards", colour: theme::GROUP_2 }), (FILTER, FILTER_TAB)];
/// What the card needs to be usable in a low window: its title and a few of its rows.
const LEAST_CARD: f32 = size::ROW * 8.0;
/// The panel opened large: lines of text of a readable length, and most of a window high.
const LARGE: egui::Vec2 = vec2(680.0, 800.0);

/// The panels while one card is picked, or `many`: they stand in the same place and only the name differs.
pub(super) fn host(many: bool) -> Host<'static> {
    let panels = if many { &MANY } else { &ONE };
    Host { module: actions::TAB, panels, column: size::DOCK_SIDE, row: size::DOCK_BOTTOM, fixed: 0.0 }
}

pub(super) fn filter<'a>(host: &'a Host<'a>) -> Popout<'a> {
    Popout { host, panel: FILTER, width: size::DROP_NARROW }
}

fn floats(tree: &Tree) -> bool {
    tree.floats.iter().any(|f| f.node.names().iter().any(|p| p == CARD))
}

/// Puts the card's panel large in the middle of the window, or back at the right when it floats.
pub(super) fn toggle_large(ctx: &egui::Context) {
    let mut tree = host(false).load(ctx, Tree::default);
    let to = if floats(&tree) {
        Drop::Edge(Side::Right)
    } else {
        let room = ctx.content_rect();
        let r = Rect::from_center_size(room.center(), LARGE.min(room.size() - egui::Vec2::splat(2.0 * size::GAP_L)));
        Drop::Float([r.left(), r.top(), r.width(), r.height()])
    };
    tree.move_panel(CARD, to, size::DOCK_SIDE.default);
    host::write(ctx, actions::TAB, &tree);
}

/// Board while the host draws its panels: what they do is gathered for the end of the frame.
struct Panels<'a> {
    board: &'a mut Board,
    acts: &'a mut Vec<Act>,
}

impl Content for Panels<'_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        match panel {
            FILTER => popout::scrolled(ui, |ui| self.board.filter_rows(ui)),
            _ => self.board.picked_panel(ui, self.acts),
        }
    }
    fn menu(&mut self, ui: &mut egui::Ui, panel: &str) {
        if panel != CARD {
            return;
        }
        let name = if floats(&host(false).load(ui.ctx(), Tree::default)) { "Back to the side" } else { "Open large" };
        if menu::item(ui, "fit", name).clicked() {
            self.acts.push(Act::Large);
            ui.close();
        }
    }
    fn least_body(&self, panel: &str) -> f32 {
        if panel == CARD { LEAST_CARD } else { host::LEAST_BODY }
    }
}

impl Board {
    /// Keeps the docks in step with the picked cards: brings the panel, lets the cards go when the user closed it, and
    /// puts it away when none is picked.
    fn place_panel(&mut self, ctx: &egui::Context) {
        let host = host(self.picked.len() > 1);
        let shown = host.load(ctx, Tree::default).shown(CARD);
        if self.picked.is_empty() {
            self.panel_up = false;
            if shown {
                host.put_away(ctx, Tree::default, CARD);
            }
        } else if self.panel_up && !shown {
            self.panel_up = false;
            self.picked.clear();
        } else if !self.panel_up && self.drag.is_none() {
            // Not during a drag: the columns would move under the card that is being dropped.
            self.panel_up = true;
            // The columns get narrower beside the panel: the picked card must not be left out of sight.
            self.reveal = self.focus().map(|(_, id)| id);
            host.bring(ctx, Tree::default, CARD, |_| Drop::Edge(Side::Right));
        }
    }

    /// The panels around the board, which goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        self.place_panel(&ctx);
        let host = host(self.picked.len() > 1);
        let closed = adaptive::tab_hides(&ctx);
        let plan = host.show(ui, Tree::default, closed, &mut Panels { board: &mut *self, acts: &mut *acts });
        if closed || !self.panel_up || self.drag.is_some() {
            return;
        }
        let area = ui.available_rect_before_wrap();
        let left = area.right() - size::DOCK_SIDE.default.min(area.width());
        let at = Rect::from_min_max(pos2(left, area.top()), area.max);
        host.keep_in_sight(&ctx, &plan, CARD, at, |ui| self.picked_panel(ui, acts));
    }

    fn picked_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.picked.len() > 1 {
            self.bulk_panel(ui, acts);
        } else if let Some((b, id)) = self.focus() {
            self.card_panel(ui, b, id, acts);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/docks/tests.rs"]
mod tests;
