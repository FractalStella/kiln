//! Going inside a closed group on the artboards: only what is in it is in sight, with Back, a path and Esc to come out.
//! Nothing is stored for it: the board is drawn as always, and what is in sight says how much of it. A group with
//! canvases is a board like the artboards. With none in sight the board is bare: nodes and closed groups, in place of the
//! canvas, and what comes from outside or goes there at the edges.
use std::collections::BTreeSet;

use egui::{Rect as ERect, Sense, vec2};

use super::aids::Aid;
use super::dots_ui::PORT_SIDE;
use super::links::CANVAS;
use super::nodes::{Kind, Node};
use super::nodes_ui::{WIDTH, WORKS_FROM};
use super::{Doc, Paint, TabCtx};
use crate::theme;
use crate::ui::nodekit::{self, NodeGroup, Setting, Shown};

/// Why something that works on the canvas does nothing in a group.
pub(super) const OUT_FIRST: &str = "Go to a canvas first: this works on one";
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
    /// The view to come back to: the area it had, its zoom and pan, turn and flip.
    area: egui::Vec2,
    zoom: f32,
    pan: egui::Vec2,
    rot: f32,
    flip: bool,
    settles: u8,
}

/// Something that is seen on the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Thing {
    Canvas(u32),
    Node(u32),
    /// A closed group, by its place in the list.
    Group(usize),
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

    /// Whether the group at `k` is `round`, a group one is or could be in, or lies round it.
    pub(super) fn entered(&self, k: usize, round: Option<usize>) -> bool {
        round.is_some_and(|i| i == k || nodekit::inside(&self.joined.links.groups, i, k))
    }

    /// Whether the member `id` is among those one works with now: all of the board's, or those of the group one is in.
    pub(super) fn in_sight(&self, id: u32) -> bool {
        self.board.inside.is_empty() || self.inside_group().is_some_and(|k| self.joined.links.groups[k].members.contains(&id))
    }

    /// Whether the member `id` is drawn itself, not a box that it is put away in.
    pub(super) fn stands(&self, id: u32) -> bool {
        self.in_sight(id) && self.collapsed_group(id).is_none()
    }

    /// Notes which canvases are in sight.
    pub(super) fn see_canvases(&mut self) {
        let seen = |id: u32| self.stands(id | CANVAS);
        let rects = self.board.all_rects.iter().copied().filter(|(id, _)| seen(*id)).collect();
        let bare = self.board.board_on && self.canvases.cur.is_some_and(|c| !seen(c));
        (self.board.board_rects, self.board.bare) = (rects, bare);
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
        let away = |o: usize| groups[o].collapsed && !self.entered(o, self.inside_group()) && nodekit::inside(groups, k, o);
        (!self.board.inside.is_empty() && !self.group_in_sight(&groups[k])) || (0..groups.len()).any(away)
    }

    /// The groups as they look from here: those gone into are open.
    pub(super) fn seen_groups(&self) -> Vec<NodeGroup> {
        let mut groups = self.joined.links.groups.clone();
        for (k, g) in groups.iter_mut().enumerate() {
            g.collapsed &= !self.entered(k, self.inside_group());
        }
        groups
    }

    pub(super) fn go_inside(&mut self, g: &NodeGroup) {
        if !self.canvas_is_busy() {
            self.enter(g);
        }
    }

    /// Whether a filter or transform is open, which has to end before one goes in or out; the status says so.
    fn canvas_is_busy(&mut self) -> bool {
        let busy = self.live.is_some() || self.pick.xform.is_some();
        if busy {
            self.status = "Finish what is open on the canvas first".into();
        }
        busy
    }

    fn enter(&mut self, g: &NodeGroup) {
        let v = &self.view;
        let level = Level {
            group: g.clone(),
            canvas: self.canvases.cur,
            area: v.canvas_rect.size(),
            zoom: v.zoom,
            pan: v.pan,
            rot: v.rot,
            flip: v.flip_view,
            settles: SETTLES,
        };
        self.board.inside.push(level);
        (self.view.rot, self.view.flip_view, self.view.flip_w) = (0.0, false, None);
        self.let_go_of_board();
        self.see_canvases();
    }

    /// Back out until `levels` of the groups gone into are left, to the view and the canvas there were.
    pub(super) fn go_out(&mut self, levels: usize) {
        let was = self.come_out(levels);
        if let Some(id) = was.filter(|id| self.canvases.open.contains(id) && self.stands(id | CANVAS)) {
            let pan = self.view.pan;
            self.work_on(id);
            // The place that was kept is that of the view with this canvas.
            self.view.pan = pan;
            self.see_canvases();
        }
    }

    /// The same, but the current canvas stays: gives the one there was.
    fn come_out(&mut self, levels: usize) -> Option<u32> {
        let back = self.board.inside.drain(levels.min(self.board.inside.len())..).next()?;
        (self.view.zoom, self.view.pan, self.view.rot, self.view.flip_view) = (back.zoom, back.pan, back.rot, back.flip);
        // The path bar goes, or was already there: the next frame pans by half of what the area grows from now.
        self.view.pan += (self.view.canvas_rect.size() - back.area) * 0.5;
        self.view.flip_w = back.flip.then_some(self.view.page_px.x);
        self.let_go_of_board();
        self.see_canvases();
        back.canvas
    }

    /// Drops what is picked, held or half done on the board.
    fn let_go_of_board(&mut self) {
        self.board.sel.clear();
        self.board.sel.nodes.let_go();
        self.board.sel.drag.clear();
        self.links_let_go();
        self.joined.writing = None;
    }

    /// Before the frame: keeps the canvas worked on and what is in sight together. Goes where the canvas is when another
    /// was picked, or something that began on it has to be seen; else, once its group is closed or left, works on one that
    /// is in sight, if there is any.
    pub(super) fn follow_canvas(&mut self) {
        let to_canvas = std::mem::take(&mut self.board.to_canvas) || self.live.is_some() || self.pick.xform.is_some();
        let Some(cur) = self.canvases.cur.filter(|_| self.board.board_on) else {
            self.come_out(0);
            return;
        };
        for n in 0..self.board.inside.len() {
            let Some(k) = self.place_of(&self.board.inside[n]) else {
                self.go_out(n);
                break;
            };
            self.board.inside[n].group = self.joined.links.groups[k].clone();
        }
        if to_canvas && self.out_of_sight(cur) {
            self.go_to_canvas(cur);
        } else {
            self.stay_in_sight();
        }
    }

    /// A new canvas has no place yet, and gets one where one is (`place_on_board`).
    fn out_of_sight(&self, canvas: u32) -> bool {
        self.board.board_on && self.board.board_pos.contains_key(&canvas) && !self.stands(canvas | CANVAS)
    }

    /// Goes on with the last used canvas that is in sight, if there is any, when the current one no longer is.
    pub(super) fn stay_in_sight(&mut self) {
        if !self.canvases.cur.is_some_and(|c| self.out_of_sight(c)) || self.live.is_some() || self.pick.xform.is_some() {
            return;
        }
        let there = self.canvases.open.iter().copied().filter(|id| self.stands(id | CANVAS));
        if let Some(id) = there.max_by_key(|id| self.canvases.used.get(id).copied()) {
            self.work_on(id);
        }
    }

    /// Out of the groups that canvas `id` is not in, and into the closed ones that it is in.
    fn go_to_canvas(&mut self, id: u32) {
        let holds = |g: &NodeGroup| g.members.contains(&(id | CANVAS));
        self.come_out(self.board.inside.iter().take_while(|l| holds(&l.group)).count());
        let round = self.inside_group();
        let groups = self.joined.links.groups.iter().enumerate();
        let mut closed: Vec<NodeGroup> =
            groups.filter(|(k, g)| g.collapsed && holds(g) && !self.entered(*k, round)).map(|(_, g)| g.clone()).collect();
        // The outermost first; of two with the same members that is the one before.
        closed.sort_by_key(|g| std::cmp::Reverse(g.members.len()));
        for g in &closed {
            self.enter(g);
        }
        self.board_reveal(id);
    }

    /// Out of sight a step on the canvas would be undone unseen: the first press goes to the canvas instead, and says so.
    pub(super) fn comes_out_for(&mut self, doc: &Doc, redo: bool) -> bool {
        let Some(step) = doc.stack.next_aside(redo).filter(|_| self.board.bare) else { return false };
        if matches!(step.and_then(Aid::of), Some(Aid::Links(_))) {
            return false;
        }
        self.board.to_canvas = true;
        self.status = format!("The next {} is on the canvas: press again", if redo { "redo" } else { "undo" });
        true
    }

    /// The canvas or the board, under the path when one is in a group. The answer is that of `canvas_ui`.
    pub(super) fn board_room(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>) -> Option<usize> {
        let levels = self.board.inside.len();
        let mut back = None;
        if levels > 0 {
            back = theme::tool_row(ui, "paint_inside_bar", |ui| ui.horizontal(|ui| self.inside_bar(ui)).inner);
        }
        // How high the nodes are is known once they were drawn, so the view is set in the next frames too.
        if let Some(l) = self.board.inside.last_mut().filter(|l| l.settles > 0) {
            l.settles -= 1;
            self.fit_seen(true);
            ui.ctx().request_repaint();
        }
        let mut answer = None;
        if self.board.bare && doc.is_some() {
            let own = self.dialog.is_none() && !self.keys_were.popup && !self.keys_were.field && !self.board.sel.nodes.renaming();
            self.board.esc_leaves = levels > 0 && own && self.joined.writing.is_none() && theme::esc(ui.ctx());
            self.bare_board(ui, cx, doc);
        } else {
            answer = self.canvas_ui(ui, doc);
            self.board_ui(ui, cx);
        }
        if std::mem::take(&mut self.board.esc_leaves) {
            back = back.or(levels.checked_sub(1));
        }
        if let Some(n) = back.filter(|_| !self.canvas_is_busy()) {
            self.go_out(n);
        }
        if back.is_some() || self.board.to_canvas {
            ui.ctx().request_repaint();
        }
        answer
    }

    /// Where one is; the number of levels to go back to, when one of them was clicked.
    fn inside_bar(&self, ui: &mut egui::Ui) -> Option<usize> {
        let mut back = None;
        if theme::btn_icon(ui, "left", "Back").on_hover_text("Back out of this group (Esc)").clicked() {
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

    /// The board with no canvas in sight, in place of the canvas.
    fn bare_board(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>) {
        let rect = ui.available_rect_before_wrap();
        let before = std::mem::replace(&mut self.view.canvas_rect, rect);
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let resp = theme::kit::name(ui, resp, "Artboards");
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::back_fill());
        let ctx = ui.ctx().clone();
        if std::mem::take(&mut self.view.fit_pending) {
            self.fit_seen(false);
        } else if let Some(by) = self.view_resized(before) {
            self.view.pan += by;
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
        // The current canvas is drawn like the others here, in the box it is in.
        let current = doc.take().map(|d| {
            let id = d.id;
            self.canvases.docs.insert(id, d);
            id
        });
        self.board_draw_under(&painter);
        // As on the board: before the nodes and wires, so the move and the change of group are one undo step.
        if !down {
            self.let_go_of_held(ctx.input(|i| crate::ui::pointer::at_or_released(&i.pointer)));
        }
        self.groups_ui(ui, cx);
        self.nodes_ui(ui, cx);
        self.picked_ui(ui);
        self.links_ui(ui, cx);
        *doc = current.and_then(|id| self.canvases.docs.remove(&id));
        if self.seen_board_rect().is_none() {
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

    /// What lies in the group at `round`, or on the artboards, as one sees it there, with its place in board pixels.
    pub(super) fn things_in(&self, round: Option<usize>) -> Vec<(Thing, ERect)> {
        let groups = &self.joined.links.groups;
        let there = |id: u32| round.is_none_or(|k| groups[k].members.contains(&id)) && self.closed_round(id, round).is_none();
        let canvases = self.board.all_rects.iter().filter(|(id, _)| there(id | CANVAS)).map(|(id, r)| (Thing::Canvas(*id), *r));
        let nodes = self.joined.links.nodes.iter().filter(|n| there(n.id)).map(|n| (Thing::Node(n.id), self.node_board_rect(n)));
        let shut = |k: usize| groups[k].collapsed && !self.entered(k, round);
        let boxed = (0..groups.len()).filter(|&k| {
            let within = round.is_none_or(|r| nodekit::inside(groups, k, r));
            within && shut(k) && !(0..groups.len()).any(|o| shut(o) && nodekit::inside(groups, k, o))
        });
        let boxed = boxed.filter_map(|k| Some((Thing::Group(k), self.box_board_rect(&groups[k], &|_| None)?)));
        canvases.chain(nodes).chain(boxed).collect()
    }

    /// Round all that is in sight, on screen.
    pub(super) fn seen_bounds(&self) -> Option<ERect> {
        let on_screen = |(thing, r): (Thing, ERect)| match thing {
            Thing::Canvas(_) => self.board_bounds(r),
            _ => ERect::from_center_size(self.board_centre(r), r.size() * self.view.zoom),
        };
        self.things_in(self.inside_group()).into_iter().map(on_screen).reduce(|a, b| a.union(b))
    }

    /// The same in board pixels.
    pub(super) fn seen_board_rect(&self) -> Option<ERect> {
        self.things_in(self.inside_group()).into_iter().map(|t| t.1).reduce(|a, b| a.union(b))
    }

    /// Fits what is in sight in the view; `large` when one comes in.
    pub(super) fn fit_seen(&mut self, large: bool) {
        if self.board.bare { self.fit_bare(large) } else { self.fit_board() }
    }

    /// How wide a node is that is added in the group one is in: as its widest.
    pub(super) fn inside_width(&self) -> Option<f32> {
        self.inside_nodes().filter(|n| n.kind != Kind::Note).map(|n| n.width as f32).reduce(f32::max)
    }

    /// Puts what is in the group in the view, all of it. When one comes in it is `large` enough to work on at least, and
    /// its upper left shows when there is more than fits.
    fn fit_bare(&mut self, large: bool) {
        let Some(all) = self.seen_board_rect() else { return };
        let [left, right] = self.port_sides().map(|ports| if ports { PORT_SIDE + ROUND } else { ROUND });
        let view = self.view.canvas_rect;
        let area = ERect::from_min_max(view.min + vec2(left, ROUND), view.max - vec2(right, ROUND));
        // Board pixels to a unit of a node.
        let per = self.free_width() / WIDTH;
        let fits = (area.width() / all.width()).min(area.height() / all.height()).min(LARGEST / per);
        self.view.zoom = if large { fits.max(WORKS_FROM / per) } else { fits.max(super::view::ZOOMS[0]) };
        if let Some(shown) = self.seen_bounds() {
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
            if let Some(r) = self.seen_board_rect().filter(|_| empties) {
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
