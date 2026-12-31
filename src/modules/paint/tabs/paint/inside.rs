//! Going inside a collapsed group on the artboards: only its own nodes, with every setting, and the ends of the wires
//! that cross its edge. A pin beside a setting shows it on the group's box too. The nodes, wires and frames are the
//! board's own (nodes_ui.rs, links_ui.rs, board_groups.rs); here is which of them are in sight, and the way in and out.

use std::collections::BTreeSet;

use egui::{Rect as ERect, Sense, vec2};

use super::aids::Aid;
use super::dots_ui::PORT_SIDE;
use super::nodes::{Kind, Node};
use super::nodes_ui::{WIDTH, WORKS_FROM};
use super::{Doc, Paint, TabCtx};
use crate::theme;
use crate::ui::nodekit::{self, NodeGroup, Setting, Shown};

/// Why something that works on the canvas does nothing in a group.
pub(super) const OUT_FIRST: &str = "Go back to the artboards first: this works on the canvas";
/// The view when one goes in is set for this many frames: how high the nodes are is known once they were drawn.
const SETTLES: u8 = 3;
/// The room round the nodes when they are fitted in the view.
const ROUND: f32 = 40.0;
/// How many points of the screen a node's unit is at most when the view is fitted.
const LARGEST: f32 = 1.25;

/// A group one went into.
pub(super) struct Level {
    /// As it was last seen: an undo step may put another in its place, with its name and colour.
    group: NodeGroup,
    canvas: Option<u32>,
    /// The view to come back to: its zoom and pan, turn and flip.
    zoom: f32,
    pan: egui::Vec2,
    rot: f32,
    flip: bool,
    settles: u8,
    /// Undo wants to see the canvas from the next frame on.
    leave: bool,
}

impl Paint {
    /// Where the group is in the list that one is in.
    pub(super) fn inside_group(&self) -> Option<usize> {
        self.place_of(self.board.inside.last()?)
    }

    fn place_of(&self, level: &Level) -> Option<usize> {
        let (groups, was) = (&self.joined.links.groups, &level.group);
        let same = |k: &usize| groups[*k].name == was.name && groups[*k].colour == was.colour;
        // Two may share a name: it is the one with its nodes.
        let shared = |k: &usize| groups[*k].members.iter().filter(|m| was.members.contains(m)).count();
        (0..groups.len()).filter(same).max_by_key(shared)
    }

    /// Whether the group at `k` is the one that one is in, or lies round it.
    pub(super) fn entered(&self, k: usize) -> bool {
        self.inside_group().is_some_and(|i| i == k || nodekit::inside(&self.joined.links.groups, i, k))
    }

    /// Whether node `id` is among those one works with now: all of the board's, or those of the group one is in.
    pub(super) fn in_sight(&self, id: u32) -> bool {
        self.board.inside.is_empty() || self.inside_group().is_some_and(|k| self.joined.links.groups[k].members.contains(&id))
    }

    /// Whether node `id` is drawn itself, not a box that it is put away in.
    pub(super) fn stands(&self, id: u32) -> bool {
        self.in_sight(id) && self.collapsed_group(id).is_none()
    }

    /// Whether `g` lies in the group one is in.
    pub(super) fn group_in_sight(&self, g: &NodeGroup) -> bool {
        let groups = &self.joined.links.groups;
        let place = groups.iter().position(|x| x == g);
        self.inside_group().zip(place).is_some_and(|(round, k)| nodekit::inside(groups, k, round))
    }

    /// Whether the group at `k` is not shown: put away in a box, or not in the group one is in.
    pub(super) fn tucked(&self, k: usize) -> bool {
        let groups = &self.joined.links.groups;
        let away = |o: usize| groups[o].collapsed && !self.entered(o) && nodekit::inside(groups, k, o);
        (!self.board.inside.is_empty() && !self.group_in_sight(&groups[k])) || (0..groups.len()).any(away)
    }

    /// The groups as they look from here: those gone into are open.
    pub(super) fn seen_groups(&self) -> Vec<NodeGroup> {
        let mut groups = self.joined.links.groups.clone();
        for (k, g) in groups.iter_mut().enumerate() {
            g.collapsed &= !self.entered(k);
        }
        groups
    }

    pub(super) fn go_inside(&mut self, g: &NodeGroup) {
        if self.live.is_some() || self.pick.xform.is_some() {
            self.status = "Finish what is open on the canvas first".into();
            return;
        }
        let v = &self.view;
        let level = Level {
            group: g.clone(),
            canvas: self.canvases.cur,
            zoom: v.zoom,
            pan: v.pan,
            rot: v.rot,
            flip: v.flip_view,
            settles: SETTLES,
            leave: false,
        };
        self.board.inside.push(level);
        (self.view.rot, self.view.flip_view, self.view.flip_w) = (0.0, false, None);
        self.let_go_of_board();
    }

    /// Back out until `levels` of the groups gone into are left, to the view there was.
    pub(super) fn go_out(&mut self, levels: usize) {
        let Some(back) = self.board.inside.drain(levels.min(self.board.inside.len())..).next() else { return };
        (self.view.zoom, self.view.pan, self.view.rot, self.view.flip_view) = (back.zoom, back.pan, back.rot, back.flip);
        self.view.flip_w = back.flip.then_some(self.view.page_px.x);
        self.let_go_of_board();
    }

    /// Drops what is picked, held or half done on the board.
    fn let_go_of_board(&mut self) {
        self.board.sel.clear();
        self.board.sel.nodes.let_go();
        self.board.sel.drag.clear();
        self.links_let_go();
        self.joined.writing = None;
    }

    /// Whether one is in a group this frame, with a canvas `open`. Not once the group is gone, or when it is the canvas
    /// that is worked on: another was picked, or a filter or transform began.
    pub(super) fn is_inside(&mut self, open: bool) -> bool {
        let Some(first) = self.board.inside.first() else { return false };
        let other = first.canvas != self.canvases.cur;
        if first.leave || other || !open || !self.board.board_on || self.live.is_some() || self.pick.xform.is_some() {
            self.go_out(0);
            if let Some(id) = self.canvases.cur.filter(|_| other) {
                self.board_reveal(id);
            }
            return false;
        }
        for n in 0..self.board.inside.len() {
            let Some(k) = self.place_of(&self.board.inside[n]) else {
                self.go_out(n);
                break;
            };
            self.board.inside[n].group = self.joined.links.groups[k].clone();
        }
        !self.board.inside.is_empty()
    }

    /// In a group a step on the canvas would be undone unseen: the first press comes out instead, and says so.
    pub(super) fn comes_out_for(&mut self, doc: &Doc, redo: bool) -> bool {
        let (Some(first), Some(step)) = (self.board.inside.first_mut(), doc.stack.next_aside(redo)) else { return false };
        if matches!(step.and_then(Aid::of), Some(Aid::Links(_))) {
            return false;
        }
        first.leave = true;
        self.status = format!("The next {} is on the canvas: press again", if redo { "redo" } else { "undo" });
        true
    }

    /// The group one is in, in place of the canvases.
    pub(super) fn inside_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>) {
        let mut back = theme::tool_row(ui, "paint_inside_bar", |ui| ui.horizontal(|ui| self.inside_bar(ui)).inner);
        let levels = self.board.inside.len();
        // The canvases are not on this board.
        let canvases = std::mem::take(&mut self.board.board_rects);
        self.links_esc(ui.ctx());
        let own = self.dialog.is_none() && !self.keys_were.popup && !self.keys_were.field && !self.board.sel.nodes.renaming();
        if own && self.joined.writing.is_none() && theme::esc(ui.ctx()) {
            back = Some(levels - 1);
        }
        self.inside_board(ui, cx, doc);
        self.board.board_rects = canvases;
        if self.board.inside.first().is_some_and(|l| l.leave) {
            ui.ctx().request_repaint();
        }
        if let Some(n) = back {
            self.go_out(n);
        }
        // A fit asked for in here was of the group.
        self.view.fit_pending &= !self.board.inside.is_empty();
    }

    /// Where one is; the number of levels to go back to, when one of them was clicked.
    fn inside_bar(&self, ui: &mut egui::Ui) -> Option<usize> {
        let mut back = None;
        if theme::btn_icon(ui, "left", "Back").on_hover_text("Out of this group").clicked() {
            back = Some(self.board.inside.len() - 1);
        }
        let names: Vec<&str> = std::iter::once("Artboards").chain(self.board.inside.iter().map(|l| l.group.name.as_str())).collect();
        theme::kit::crumbs(ui, &names, |_, n, resp| {
            if resp.clicked() && n + 1 < names.len() {
                back = Some(n);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| theme::hint(ui, "Esc goes back out"));
        back
    }

    fn inside_board(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>) {
        let rect = ui.available_rect_before_wrap();
        self.view.canvas_rect = rect;
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let resp = theme::kit::name(ui, resp, "Inside the group");
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::back_fill());
        let ctx = ui.ctx().clone();
        let settles = self.board.inside.last_mut().is_some_and(|l| {
            l.settles = l.settles.saturating_sub(1);
            l.settles > 0
        });
        if settles || std::mem::take(&mut self.view.fit_pending) {
            self.fit_inside(settles);
            ctx.request_repaint();
        }
        if resp.contains_pointer() {
            self.scroll_view(&ctx, crate::ui::pointer::Pointer::of(&ctx).pos);
        }
        self.mouse = None;
        self.back_undoes = resp.hovered() && self.dialog.is_none();
        crate::modules::set_back_is_undo(&ctx, self.back_undoes);
        if let Some(d) = doc.as_mut().filter(|_| self.dialog.is_none()) {
            self.handle_keys(ui, d);
            // A mouse's Back and Forward buttons, as over the canvas.
            for button in [egui::PointerButton::Extra1, egui::PointerButton::Extra2] {
                if self.back_undoes && ctx.input(|i| i.pointer.button_pressed(button)) {
                    self.back_button(d, button);
                }
            }
        }
        let (space, shift, down) = ctx.input(|i| {
            (i.key_down(egui::Key::Space) && !self.keys_were.field, i.modifiers.shift || i.modifiers.command, i.pointer.any_down())
        });
        let primary = egui::PointerButton::Primary;
        if resp.dragged_by(egui::PointerButton::Middle) || (space && resp.dragged_by(primary)) {
            self.view.pan += resp.drag_delta();
        } else if let Some(from) = crate::ui::pointer::drag_start(&resp).filter(|_| resp.drag_started_by(primary)) {
            self.begin_band(from, shift);
        } else if resp.clicked() && !shift {
            self.board.sel.clear();
        }
        self.place_dots();
        self.draw_groups(&painter);
        self.draw_wires(&painter);
        // As on the board: before the nodes and wires, so the move and the change of group are one undo step.
        if !down {
            self.let_go_of_held(ctx.input(|i| crate::ui::pointer::at_or_released(&i.pointer)));
        }
        self.groups_ui(ui, cx);
        self.nodes_ui(ui, cx);
        self.picked_ui(ui);
        self.links_ui(ui, cx);
        if self.inside_nodes().next().is_none() {
            if theme::empty_part(ui, rect, "Nothing in this group", "", &["Add node"]).is_some() {
                self.open_board_menu(rect.center());
            }
        }
    }

    /// The nodes of the group one is in; none on the artboards.
    fn inside_nodes(&self) -> impl Iterator<Item = &Node> {
        let nodes = self.joined.links.nodes.iter();
        nodes.filter(|n| !self.board.inside.is_empty() && self.in_sight(n.id))
    }

    /// What there is in the group one is in, on screen.
    pub(super) fn inside_bounds(&self) -> Option<ERect> {
        self.inside_nodes().map(|n| self.shown_rect(n)).reduce(|a, b| a.union(b))
    }

    /// The same in board pixels.
    pub(super) fn inside_board_rect(&self) -> Option<ERect> {
        self.inside_nodes().map(|n| self.shown_board_rect(n)).reduce(|a, b| a.union(b))
    }

    /// How wide a node is that is added in the group one is in: as its widest.
    pub(super) fn inside_width(&self) -> Option<f32> {
        self.inside_nodes().filter(|n| n.kind != Kind::Note).map(|n| n.width as f32).reduce(f32::max)
    }

    /// Puts what is in the group in the view, all of it. When one comes in it is `large` enough to work on at least, and
    /// its upper left shows when there is more than fits.
    pub(super) fn fit_inside(&mut self, large: bool) {
        let Some(all) = self.inside_board_rect() else { return };
        let [left, right] = self.port_sides().map(|ports| if ports { PORT_SIDE + ROUND } else { ROUND });
        let view = self.view.canvas_rect;
        let area = ERect::from_min_max(view.min + vec2(left, ROUND), view.max - vec2(right, ROUND));
        // Board pixels to a unit of a node.
        let per = self.free_width() / WIDTH;
        let fits = (area.width() / all.width()).min(area.height() / all.height()).min(LARGEST / per);
        self.view.zoom = if large { fits.max(WORKS_FROM / per) } else { fits.max(super::view::ZOOMS[0]) };
        if let Some(shown) = self.inside_bounds() {
            let mut to = area.center() - shown.size() * 0.5;
            to = to.max(area.min);
            self.view.pan += to - shown.min;
        }
    }

    /// Takes nodes off the board. The group one is in stays, though it may be empty then.
    pub(super) fn remove_nodes(&mut self, ids: &BTreeSet<u32>) {
        if let Some(k) = self.inside_group() {
            let g = &self.joined.links.groups[k];
            let empties = g.members.iter().all(|m| ids.contains(m));
            if let Some(r) = self.inside_board_rect().filter(|_| empties) {
                let home = [r.min.x, r.min.y, r.width(), r.height()].map(|v| v as i32);
                self.joined.edit().keep_group(k, home);
            }
        }
        for id in ids {
            self.joined.edit().remove_node(*id);
        }
    }

    /// Draws a row of a node's settings. In a group it has a pin before it, which shows the setting on the group's box; a
    /// row that is no setting has the room of one, so that all line up.
    pub(super) fn with_pin(&mut self, ui: &mut egui::Ui, node: u32, set: Option<Setting>, row: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let Some(k) = self.inside_group() else { return row(self, ui) };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
            match set {
                Some(set) => self.pin(ui, k, Shown { node, set }),
                None => _ = ui.allocate_space(vec2(theme::size::ICON_BUTTON, theme::size::ICON_BUTTON)),
            }
            ui.vertical(|ui| {
                ui.spacing_mut().combo_width = ui.available_width();
                row(self, ui);
            });
        });
    }

    fn pin(&mut self, ui: &mut egui::Ui, k: usize, this: Shown) {
        let was = self.joined.links.groups[k].shown.contains(&this);
        let mut on = was;
        let tip = if was { "Take it off the group's box" } else { "Show it on the group's box too" };
        theme::icon_toggle(ui, &mut on, "pin", tip);
        if on != was {
            let shown = &mut self.joined.edit().groups[k].shown;
            if on {
                // Beside the others of its node.
                let at = shown.iter().rposition(|s| s.node == this.node).map_or(shown.len(), |n| n + 1);
                shown.insert(at, this);
            } else {
                shown.retain(|s| *s != this);
            }
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/inside/tests.rs"]
mod tests;
