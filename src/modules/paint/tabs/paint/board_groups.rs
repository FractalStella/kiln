//! Groups on the artboards: a titled frame round canvases and nodes, which are dragged in and out (`ui::nodekit`, as the node graphs have them), which can be
//! collapsed to one box. The wires from outside then end on that box, and those between its nodes are not drawn.

use egui::{Align2, Pos2, Rect as ERect, Sense, pos2, vec2};

use super::Paint;
use super::board::TAG_H;
use super::dots_ui::Spot;
use super::links::{CANVAS, End, Way};
use super::nodes::Node;
use super::nodes_ui::{HEAD, PAD, ROW, WIDTH, more_button, node_frame, title, unit};
use crate::theme::{self, text};
use crate::ui::menu;
use crate::ui::nodekit::{self, NodeGroup};

/// The title of a collapsed group, in the units of a node.
pub(super) const BOX_HEAD: f32 = HEAD;
/// A collapsed group's width in board pixels.
const BOX_WIDTH: f32 = 240.0;
/// The room inside a group made empty, in board pixels.
const EMPTY: [i32; 2] = [480, 320];

impl Paint {
    /// The outermost collapsed group `node` is put away in.
    pub(super) fn collapsed_group(&self, node: u32) -> Option<&NodeGroup> {
        let holding = self.joined.links.groups.iter().filter(|g| g.collapsed && g.members.contains(&node));
        holding.rev().max_by_key(|g| g.members.len())
    }

    /// The dots of a collapsed group: those of its nodes that have a wire to or from outside it.
    pub(super) fn box_dots(&self, g: &NodeGroup) -> Vec<Spot> {
        let outside = |end: End| !matches!(end, End::Node(id) if g.members.contains(&id));
        let arrows = &self.joined.links.arrows;
        let mut dots = vec![];
        for node in self.joined.links.nodes.iter().filter(|n| g.members.contains(&n.id)) {
            for spot in self.node_dots(node) {
                let crosses = match spot.way {
                    Way::In => spot.wire.is_some_and(|w| outside(w.from)),
                    _ => arrows.iter().any(|a| a.from == spot.end && a.out == spot.dot && outside(a.to)),
                };
                if crosses {
                    dots.push(Spot { inside: false, ..spot });
                }
            }
        }
        dots
    }

    /// Where a collapsed group's box is in board pixels: at the upper left of where its nodes are.
    fn box_board_rect(&self, g: &NodeGroup, held: &dyn Fn(u32) -> Option<ERect>) -> Option<ERect> {
        let members = self.joined.links.nodes.iter().filter(|n| g.members.contains(&n.id));
        let at = members.map(|n| held(n.id).unwrap_or_else(|| self.node_board_rect(n)).min).reduce(|a, b| a.min(b))?;
        let dots = self.box_dots(g);
        let out = dots.iter().filter(|d| d.way.goes_out()).count();
        let tall = BOX_HEAD + (dots.len() - out).max(out).max(1) as f32 * ROW + PAD;
        Some(ERect::from_min_size(at, vec2(BOX_WIDTH, BOX_WIDTH * tall / WIDTH)))
    }

    /// A collapsed group's box on screen.
    pub(super) fn box_rect(&self, g: &NodeGroup) -> Option<ERect> {
        self.box_rect_from(g, &|_| None)
    }

    fn box_rect_from(&self, g: &NodeGroup, held: &dyn Fn(u32) -> Option<ERect>) -> Option<ERect> {
        let r = self.box_board_rect(g, held)?;
        Some(ERect::from_center_size(self.board_centre(r), r.size() * self.view.zoom))
    }

    /// What stands for `node` on the board: itself, or the box it is put away in.
    pub(super) fn shown_board_rect(&self, node: &Node) -> ERect {
        self.collapsed_group(node.id).and_then(|g| self.box_board_rect(g, &|_| None)).unwrap_or_else(|| self.node_board_rect(node))
    }

    /// What stands for `node` on screen: itself, or the box it is put away in.
    pub(super) fn shown_rect(&self, node: &Node) -> ERect {
        self.collapsed_group(node.id).and_then(|g| self.box_rect(g)).unwrap_or_else(|| self.node_rect(node))
    }

    /// A frame round the picked nodes, its name open for writing.
    pub(super) fn group_picked(&mut self) {
        let mut picked = self.board.sel.nodes.set.clone();
        picked.extend(self.board.sel.canvases.iter().map(|c| c | CANVAS));
        if picked.is_empty() {
            self.status = "Pick canvases or nodes on the artboards first: Shift+click them or drag a box".into();
            return;
        }
        let mut groups = self.joined.links.groups.clone();
        if let Some(k) = nodekit::group(&mut groups, &picked) {
            self.board.sel.nodes.rename(k, &groups);
            self.joined.edit().groups = groups;
        }
    }

    /// Where a member of the group `g` is on screen, as its frame goes round it. A group dragged whole follows. One
    /// being dragged about in `g` takes the frame with it while it still touches where the frame was, and `g` grows
    /// round it; dragged clear it counts where it was, so the frame stays put to be left (QA-0297).
    pub(super) fn rect_of_member(&self, g: &NodeGroup, id: u32) -> Option<ERect> {
        let carried = nodekit::carried(&self.joined.links.groups, g, &self.held_ids(), self.board.sel.by_title);
        let was = !carried && self.board.sel.drag.iter().any(|h| h.0 == id) && !self.stays_in(g);
        self.member_screen_rect(id, &|n| if was { self.taken_from(n) } else { None })
    }

    /// Where `id` stood when the drag took hold of it.
    fn taken_from(&self, id: u32) -> Option<ERect> {
        self.board.sel.drag.iter().find(|h| h.0 == id).map(|h| h.1)
    }

    /// Whether something of `g` being dragged still touches `g`'s frame as it was before the drag.
    fn stays_in(&self, g: &NodeGroup) -> bool {
        let groups = &self.joined.links.groups;
        let Some(k) = groups.iter().position(|x| x == g) else { return false };
        let before = |_: &NodeGroup, id| self.member_screen_rect(id, &|n| self.taken_from(n));
        let Some(frame) = nodekit::frame_rect(groups, k, self.frame_scale(), &before) else { return false };
        let held = self.board.sel.drag.iter().filter(|h| g.members.contains(&h.0));
        held.filter_map(|h| self.member_screen_rect(h.0, &|_| None)).any(|r| r.intersects(frame))
    }

    /// A node with the tag over it or a canvas with its header, on screen; `taken` gives the board place to use for
    /// one in place of where it is.
    fn member_screen_rect(&self, id: u32, taken: &dyn Fn(u32) -> Option<ERect>) -> Option<ERect> {
        let at = match taken(id) {
            Some(r) => r,
            None => self.member_board_rect(id)?,
        };
        if let Some(boxed) = self.collapsed_group(id) {
            return self.box_rect_from(boxed, taken);
        }
        if id & CANVAS != 0 {
            return Some(self.board_bounds(at).union(self.header_of(at).bounds()));
        }
        let mut r = ERect::from_center_size(self.board_centre(at), at.size() * self.view.zoom);
        if id & nodekit::SLOT != 0 {
            return Some(r);
        }
        let node = self.joined.links.node(id)?;
        if node.kind.spec().used_for == theme::NodeUse::Export {
            r.min.y -= (TAG_H + PAD * 0.5) * unit(r);
        }
        Some(r)
    }

    fn held_ids(&self) -> std::collections::BTreeSet<u32> {
        self.board.sel.drag.iter().map(|h| h.0).collect()
    }

    /// Makes a group with nothing in it, its upper left at `at` in board pixels, its name open for writing.
    pub(super) fn new_empty_group(&mut self, at: [i32; 2]) {
        let links = self.joined.edit();
        let k = links.add_empty_group([at[0], at[1], EMPTY[0], EMPTY[1]]);
        self.board.sel.nodes.rename(k, &links.groups);
    }

    fn member_board_rect(&self, id: u32) -> Option<ERect> {
        if id & nodekit::SLOT != 0 {
            // Only while its group has nothing else to stand round.
            let groups = &self.joined.links.groups;
            let g = &groups[nodekit::owner(groups, id)?];
            let [x, y, w, h] = g.home.filter(|_| g.is_empty())?.map(|v| v as f32);
            return Some(ERect::from_min_size(pos2(x, y), vec2(w, h)));
        }
        if id & CANVAS != 0 {
            return self.board.board_rects.iter().find(|r| r.0 == id & !CANVAS).map(|r| r.1);
        }
        self.joined.links.node(id).map(|n| self.node_board_rect(n))
    }

    /// Notes what a drag has taken, once, before it first moves.
    pub(super) fn take_hold(&mut self, ids: Vec<u32>, by_title: bool) {
        if self.board.sel.drag.is_empty() {
            let mut ids = ids;
            // An empty group inside one that moves whole goes along, though nothing can pick it.
            let groups = &self.joined.links.groups;
            let held = ids.iter().copied().collect();
            for w in groups.iter().filter(|w| w.moves_whole(&held, by_title)) {
                let slots = w.members.iter().copied().filter(|m| m & nodekit::SLOT != 0);
                ids.extend(slots.filter(|&m| nodekit::owner(groups, m).is_some_and(|k| groups[k].is_empty())));
            }
            self.board.sel.by_title = by_title;
            self.board.sel.drag = ids.into_iter().filter_map(|id| Some((id, self.member_board_rect(id)?))).collect();
        }
    }

    /// The group that would take what is dragged, with the pointer at `p`: its place in the list and on screen.
    pub(super) fn drop_target(&self, p: Pos2) -> Option<(usize, ERect)> {
        let rect_of = |g: &NodeGroup, id| self.rect_of_member(g, id);
        let held = &self.board.sel.drag;
        let groups = &self.joined.links.groups;
        // The smallest frame under the pointer is the innermost.
        let over = groups.iter().enumerate().filter_map(|(k, g)| {
            // A group dragged whole does not take itself, and a box holds no canvases: they would stay in sight.
            let own = nodekit::carried(groups, g, &self.held_ids(), self.board.sel.by_title);
            let refused = g.collapsed && held.iter().any(|h| h.0 & CANVAS != 0);
            let hidden = nodekit::hidden(groups, k);
            let r = if g.collapsed { self.box_rect(g) } else { nodekit::frame_rect(groups, k, self.frame_scale(), &rect_of) };
            r.filter(|r| !own && !refused && !hidden && r.contains(p)).map(|r| (k, r))
        });
        // A group being gone into comes before one grown round what is dragged, then the innermost.
        let holds = |k: usize| held.iter().any(|h| groups[k].members.contains(&h.0));
        over.min_by(|a, b| holds(a.0).cmp(&holds(b.0)).then(a.1.area().total_cmp(&b.1.area())))
    }

    /// Moves where the empty groups being dragged stand.
    pub(super) fn shift_homes(&mut self, by: [i32; 2]) {
        for (slot, _) in self.board.sel.drag.clone() {
            let groups = &self.joined.links.groups;
            if slot & nodekit::SLOT == 0 {
                continue;
            }
            let Some(k) = nodekit::owner(groups, slot).filter(|&k| groups[k].is_empty()) else { continue };
            if let Some(home) = self.joined.edit().groups[k].home.as_mut() {
                *home = [home[0] + by[0], home[1] + by[1], home[2], home[3]];
            }
        }
    }

    /// A group made empty remembers where its things are, so it stays there however it loses the last of them. Not
    /// during a drag, and no undo step of its own.
    fn follow_homes(&mut self) {
        if !self.board.sel.drag.is_empty() {
            return;
        }
        for k in 0..self.joined.links.groups.len() {
            let g = &mut self.joined.links.groups[k];
            // A box of nothing would be drawn nowhere.
            g.collapsed &= !g.is_empty();
            let g = &self.joined.links.groups[k];
            let rects = g.things().filter_map(|m| self.member_board_rect(m));
            if let (Some(_), Some(r)) = (g.home, rects.reduce(|a, b| a.union(b))) {
                self.joined.links.groups[k].home = Some([r.min.x as i32, r.min.y as i32, r.width() as i32, r.height() as i32]);
            }
        }
    }

    /// Ends a drag: what was held joins the group it is let go over, and leaves the one it is let go outside of.
    pub(super) fn let_go_of_held(&mut self, at: Option<Pos2>) {
        if self.board.sel.drag.is_empty() {
            return;
        }
        let target = at.and_then(|p| self.drop_target(p)).map(|t| t.0);
        let held = self.held_ids();
        let by_title = self.board.sel.by_title;
        let mut groups = self.joined.links.groups.clone();
        if at.is_some() && nodekit::drop_into(&mut groups, &held, target, by_title) {
            let canvases = held.iter().copied().filter(|m| m & CANVAS != 0).collect();
            self.joined.edit().groups = groups;
            // A canvas's place is not undone, so neither is the group it was dropped in or out of.
            self.joined.keep_canvases(&canvases);
        }
        self.board.sel.drag.clear();
    }

    /// Puts the new node `id` in the group whose frame or box is under `at` on screen, if any.
    pub(super) fn join_group_at(&mut self, id: u32, at: Pos2) {
        let Some((target, _)) = self.drop_target(at) else { return };
        let mut groups = self.joined.links.groups.clone();
        if nodekit::drop_into(&mut groups, &[id].into(), Some(target), false) {
            self.joined.edit().groups = groups;
        }
    }

    /// An outline round the group that would take what is dragged.
    pub(super) fn draw_drop_target(&self, painter: &egui::Painter, at: Option<Pos2>) {
        if self.board.sel.drag.is_empty() {
            return;
        }
        if let Some((_, r)) = at.and_then(|p| self.drop_target(p)) {
            painter.rect_stroke(r, nodekit::ROUND * self.frame_scale(), egui::Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside);
        }
    }

    /// The size of the frames: with the zoom, but never too small to read or large enough to crowd the board.
    fn frame_scale(&self) -> f32 {
        self.view.zoom.max(0.75).min(1.5)
    }

    /// Whether a group's title or box takes the pointer at `p`.
    pub(super) fn over_group(&self, p: Pos2) -> bool {
        let rect_of = |g: &NodeGroup, id| self.rect_of_member(g, id);
        let groups = &self.joined.links.groups;
        let takes = |k: usize| {
            let g = &groups[k];
            let title = || nodekit::frame_title(groups, k, self.frame_scale(), &rect_of);
            let rect = if g.collapsed { self.box_rect(g).filter(|_| !nodekit::hidden(groups, k)) } else { title() };
            rect.is_some_and(|r| r.contains(p))
        };
        self.board.board_on && (0..groups.len()).any(takes)
    }

    /// The frames, under the canvases.
    pub(super) fn draw_groups(&self, painter: &egui::Painter) {
        nodekit::draw_frames(painter, &self.joined.links.groups, self.frame_scale(), &|g, id| self.rect_of_member(g, id));
    }

    /// The frames' titles and the collapsed boxes; over the canvases, and before the nodes, which lie on top.
    pub(super) fn groups_ui(&mut self, ui: &mut egui::Ui) {
        self.follow_homes();
        let (area, scale) = (self.view.canvas_rect, self.frame_scale());
        // Again over the canvases, so a title that takes the pointer is never hidden.
        let painter = ui.painter_at(area);
        let all = &self.joined.links.groups;
        for k in 0..all.len() {
            let rect_of = |g: &NodeGroup, id| self.rect_of_member(g, id);
            if let Some(t) = nodekit::frame_title(all, k, scale, &rect_of) {
                // Only behind the dot and name, so a canvas lying over them never hides them.
                let font = egui::FontId::proportional(text::BODY * scale);
                let said = painter.layout_no_wrap(all[k].name.clone(), font, theme::TEXT).size().x;
                let back = ERect::from_min_size(t.min, vec2((34.0 * scale + said).min(t.width()), t.height()));
                painter.rect_filled(back.shrink(2.0 * scale), 12.0 * scale, nodekit::title_ground(all, k));
                nodekit::draw_title(&painter, all, k, scale, &rect_of);
            }
        }
        let mut groups = self.joined.links.groups.clone();
        let mut picks = std::mem::take(&mut self.board.sel.nodes);
        let mut save = None;
        let collapses = |g: &NodeGroup| !g.is_empty() && g.members.iter().all(|m| m & CANVAS == 0);
        let rect_of = |g: &NodeGroup, id| self.rect_of_member(g, id);
        let frames = nodekit::group_frames(ui, "paint_board", area, &mut groups, &mut picks, &rect_of, scale, &collapses, &mut |ui, g| {
            if Paint::template_row(ui, g) {
                save = Some(g.clone());
            }
        });
        // A group picked by its title may hold canvases, which are picked apart from the nodes.
        let canvases: std::collections::BTreeSet<u32> = picks.set.iter().filter(|m| *m & CANVAS != 0).map(|m| m & !CANVAS).collect();
        picks.set.retain(|m| m & CANVAS == 0);
        if !canvases.is_empty() {
            self.board.sel.canvases = canvases;
        }
        self.board.sel.nodes = picks;
        if frames.changed {
            self.joined.edit().groups = groups;
        }
        if let Some(g) = save {
            self.save_template(&g);
        }
        if let Some((members, by)) = frames.moves {
            let step = self.board_step(by);
            if step != [0, 0] {
                self.take_hold(members.clone(), true);
                let nodes: Vec<u32> = members.iter().copied().filter(|m| m & (CANVAS | nodekit::SLOT) == 0).collect();
                self.move_nodes(&nodes, step);
                self.shift_homes(step);
                for id in members.iter().filter(|m| *m & CANVAS != 0).map(|m| m & !CANVAS) {
                    if let Some(p) = self.board.board_pos.get(&id) {
                        self.move_canvas(id, [p[0] + step[0], p[1] + step[1]], self.canvases.cur);
                    }
                }
            }
        }
        let groups = self.joined.links.groups.clone();
        for (k, g) in groups.iter().enumerate() {
            if g.collapsed && !nodekit::hidden(&groups, k) {
                // Nodes out of sight are picked all together or not at all, so none is deleted or moved unseen.
                if !g.things().all(|m| self.board.sel.nodes.set.contains(&m)) {
                    self.board.sel.nodes.set.retain(|m| !g.members.contains(m));
                }
                self.box_ui(ui, g);
            }
        }
    }

    fn set_group(&mut self, g: &NodeGroup, change: impl Fn(&mut Vec<NodeGroup>, usize)) {
        if let Some(k) = self.joined.links.groups.iter().position(|x| x == g) {
            change(&mut self.joined.edit().groups, k);
        }
    }

    fn box_menu(&mut self, ui: &mut egui::Ui, g: &NodeGroup) {
        if menu::item(ui, "expand", "Expand").clicked() {
            self.set_group(g, |groups, k| groups[k].collapsed = false);
            ui.close();
        }
        if Paint::template_row(ui, g) {
            self.save_template(g);
        }
        if menu::item(ui, "ungroup", "Ungroup").on_hover_text("What is in it stays; only the group goes").clicked() {
            self.set_group(g, nodekit::ungroup);
            ui.close();
        }
    }

    fn box_ui(&mut self, ui: &mut egui::Ui, g: &NodeGroup) {
        let Some(rect) = self.box_rect(g) else { return };
        let clip = self.view.canvas_rect;
        if !rect.intersects(clip) {
            return;
        }
        let k = unit(rect);
        let painter = ui.painter_at(clip);
        let id = egui::Id::unique(("paint_board_group_box", g.members.clone()));
        let body = ui.interact(rect.intersect(clip), id, Sense::click_and_drag());
        let body = theme::kit::name(ui, body, &format!("{}, collapsed group", g.name));
        let groups = &self.joined.links.groups;
        let colour = groups.iter().position(|x| x == g).map_or(theme::TEXT_MUTED, |k| nodekit::colour_of(groups, k));
        node_frame(&painter, rect, k, colour, body.hovered());
        let head = title(rect, k);
        let count = crate::util::text::pl(format!("{} node(s)", g.things().count()));
        let small = egui::FontId::proportional(text::SMALL * k);
        let end = head.right_center() - vec2(HEAD * k, 0.0);
        let said = painter.text(end, Align2::RIGHT_CENTER, count, small, theme::TEXT_SECONDARY);
        painter.circle_filled(pos2(head.left() + PAD * k + 5.0 * k, head.center().y), 5.0 * k, colour);
        let at = pos2(head.left() + PAD * k + 16.0 * k, head.center().y);
        let room = said.left() - at.x - PAD * k;
        theme::text_fit(&painter, at, Align2::LEFT_CENTER, &g.name, egui::FontId::proportional(text::BODY * k), theme::TEXT, room, false);
        let body = body.on_hover_text(format!("{}\nDouble-click to expand", g.name));

        let picked = g.things().all(|m| self.board.sel.nodes.set.contains(&m));
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if (body.clicked() || body.drag_started() || body.secondary_clicked()) && !picked {
            if !shift {
                self.board.sel.clear();
            }
            self.board.sel.nodes.set.extend(g.things());
        }
        if body.dragged_by(egui::PointerButton::Primary) {
            // With the rest of what is picked, as a node's drag.
            let step = self.board_step(body.drag_delta());
            // A box is dragged as its group, not out of it, so it is taken as by a title.
            if step != [0, 0] {
                let nodes = self.board.sel.nodes.set.iter().copied();
                let held = nodes.chain(self.board.sel.canvases.iter().map(|c| c | CANVAS)).collect();
                self.take_hold(held, true);
            }
            self.move_picked(step, self.canvases.cur);
        }
        if body.double_clicked() {
            self.set_group(g, |groups, k| groups[k].collapsed = false);
        }
        menu::right_click(&body, |ui| self.box_menu(ui, g));
        let more_id = egui::Id::unique(("paint_board_group_more", g.members.clone()));
        if let Some(more) = more_button(ui, &painter, rect, k, clip, more_id, "More for this group") {
            menu::of(&more).stays_open().show(|ui| self.box_menu(ui, g));
        }
    }
}
