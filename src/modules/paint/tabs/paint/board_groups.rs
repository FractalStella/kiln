//! Groups on the artboards: a titled frame round canvases and nodes, which are dragged in and out (`ui::nodekit`, as the node graphs have them), which can be
//! collapsed to one box. The wires from outside then end on that box, and those between its nodes are not drawn.

use egui::{Align2, Pos2, Rect as ERect, Sense, pos2, vec2};

use super::board::{OnScreen, TAG_H};
use super::dots_ui::Spot;
use super::inside::Thing;
use super::links::{CANVAS, End, Way};
use super::nodes::{Kind, Made, Node};
use super::nodes_ui::{HEAD, PAD, ROW, WIDTH, more_button, node_frame, title, unit};
use super::{Paint, TabCtx};
use crate::theme::{self, text};
use crate::ui::menu;
use crate::ui::nodekit::{self, NodeGroup, Setting, Shown};

/// The title of a collapsed group, in the units of a node.
pub(super) const BOX_HEAD: f32 = HEAD;
/// A collapsed group's width in board pixels, with only notes in it.
const BOX_WIDTH: f32 = 240.0;
/// The room inside a group made empty, in board pixels.
const EMPTY: [i32; 2] = [480, 320];

/// How high against its width the picture of what is in a group is at least and at most.
const INSIDE_LOW: f32 = 0.4;
const INSIDE_HIGH: f32 = 1.2;

fn holds_canvases(g: &NodeGroup) -> bool {
    g.members.iter().any(|m| m & CANVAS != 0)
}

impl Paint {
    /// The outermost collapsed group the member `id` is put away in.
    pub(super) fn collapsed_group(&self, id: u32) -> Option<&NodeGroup> {
        self.closed_round(id, self.inside_group())
    }

    /// The same as seen from the group at `round`, or from the artboards.
    pub(super) fn closed_round(&self, id: u32, round: Option<usize>) -> Option<&NodeGroup> {
        let holding = self.joined.links.groups.iter().enumerate();
        let holding = holding.filter(|(k, g)| g.collapsed && g.members.contains(&id) && !self.entered(*k, round));
        holding.rev().map(|(_, g)| g).max_by_key(|g| g.members.len())
    }

    /// The dots of a collapsed group: those of its nodes that have a wire to or from outside it. On a side without any,
    /// the first that is free, so that the box can be joined.
    pub(super) fn box_dots(&self, g: &NodeGroup) -> Vec<Spot> {
        let outside = |end: End| !g.members.contains(&end.member());
        let arrows = &self.joined.links.arrows;
        let mut dots = vec![];
        let mut free: [Option<Spot>; 2] = [None, None];
        for node in self.joined.links.nodes.iter().filter(|n| g.members.contains(&n.id)) {
            for spot in self.node_dots(node) {
                let crosses = match spot.way {
                    Way::In => spot.wire.is_some_and(|w| outside(w.from)),
                    _ => arrows.iter().any(|a| a.from == spot.end && a.out == spot.dot && outside(a.to)),
                };
                if crosses {
                    dots.push(Spot { inside: false, ..spot });
                } else if spot.dot.setting().is_none() && !spot.inside {
                    match spot.way {
                        Way::In if spot.wire.is_none() => free[0] = free[0].or(Some(spot)),
                        // What the last node of all makes is what they make together.
                        Way::Out if !arrows.iter().any(|a| a.from == spot.end) => {
                            free[1] = free[1].filter(|f: &Spot| f.end == spot.end).or(Some(spot));
                        }
                        _ => {}
                    }
                }
            }
        }
        if holds_canvases(g) {
            // A page of a booklet, or a picture that goes on, may be in it.
            for (a, from) in arrows.iter().flat_map(|a| [(a, true), (a, false)]) {
                let (inner, other) = if from { (a.from, a.to) } else { (a.to, a.from) };
                if matches!(inner, End::Canvas(_)) && !outside(inner) && outside(other) {
                    let spot = self.end_of(a, from).filter(|s| !dots.contains(s));
                    dots.extend(spot);
                }
            }
            return dots;
        }
        for (spot, out) in free.into_iter().zip([false, true]) {
            if !dots.iter().any(|d| d.way.goes_out() == out) {
                dots.extend(spot);
            }
        }
        dots
    }

    /// How high against its width the picture of what lies in a group with canvases is, as they were arranged.
    fn box_inside(&self, g: &NodeGroup) -> Option<f32> {
        if let Some((_, high)) = self.board.box_high.iter().find(|(members, _)| *members == g.members) {
            return Some(*high);
        }
        let place = self.joined.links.groups.iter().position(|x| x == g).filter(|_| holds_canvases(g))?;
        let all = self.things_in(Some(place)).into_iter().map(|t| t.1).reduce(|a, b| a.union(b))?;
        Some((all.height() / all.width()).clamp(INSIDE_LOW, INSIDE_HIGH))
    }

    /// Works out how high those pictures are, once a frame: every member's place on the board asks for it.
    pub(super) fn measure_boxes(&mut self) {
        self.board.box_high.clear();
        let mut closed: Vec<NodeGroup> = self.joined.links.groups.iter().filter(|g| g.collapsed).cloned().collect();
        // Those inside others first.
        closed.sort_by_key(|g| g.members.len());
        for g in closed {
            if let Some(high) = self.box_inside(&g) {
                self.board.box_high.push((g.members, high));
            }
        }
    }

    /// The node whose picture a collapsed group shows: the first that something goes out of.
    fn box_picture(&self, g: &NodeGroup) -> Option<(u32, f32)> {
        if holds_canvases(g) {
            return None;
        }
        let End::Node(id) = self.box_dots(g).iter().find(|d| d.way.goes_out())?.end else { return None };
        match self.joined.nodes.made(id)? {
            Made::Picture(img, _) => Some((id, img.h as f32 / img.w.max(1) as f32)),
            _ => None,
        }
    }

    /// The settings a collapsed group shows, those of nodes that are still in it.
    fn box_settings(&self, g: &NodeGroup) -> Vec<Shown> {
        let there = |s: &&Shown| {
            let node = self.joined.links.node(s.node).filter(|_| g.members.contains(&s.node));
            node.is_some_and(|n| match s.set {
                Setting::Nth(k) => usize::from(k) < n.kind.spec().sets.len(),
                Setting::Key(_) => n.adjust.is_some(),
            })
        };
        g.shown.iter().filter(there).cloned().collect()
    }

    /// The number the height of a collapsed group's settings is kept by.
    fn box_key(g: &NodeGroup) -> u32 {
        g.things().min().unwrap_or_default() | nodekit::SLOT
    }

    /// The height of a collapsed group's settings in the units of a node, with the gap under them.
    fn box_form_height(&self, g: &NodeGroup) -> f32 {
        match self.box_settings(g).len() {
            0 => 0.0,
            n => self.joined.forms.get(&Self::box_key(g)).copied().unwrap_or(n as f32 * ROW) + PAD,
        }
    }

    /// The height of the rows of a collapsed group's dots, in the units of a node.
    fn box_rows(&self, g: &NodeGroup) -> f32 {
        let dots = self.box_dots(g);
        let out = dots.iter().filter(|d| d.way.goes_out()).count();
        (dots.len() - out).max(out).max(usize::from(!holds_canvases(g))) as f32 * ROW
    }

    /// Where a collapsed group's box is in board pixels: at the upper left of its canvases, as a node of theirs may be
    /// far off, or of its nodes when it holds no canvas.
    pub(super) fn box_board_rect(&self, g: &NodeGroup, held: &dyn Fn(u32) -> Option<ERect>) -> Option<ERect> {
        let nodes = self.joined.links.nodes.iter().filter(|n| g.members.contains(&n.id));
        // As wide as its canvases or nodes, so that its settings are as easy to use as theirs.
        let wide = nodes.filter(|n| n.kind != Kind::Note).map(|n| n.width as f32);
        let canvases = g.members.iter().filter(|m| *m & CANVAS != 0).filter_map(|m| self.board_rect(m & !CANVAS));
        let wide = wide.chain(canvases.map(|r| r.width())).reduce(f32::max).unwrap_or(BOX_WIDTH);
        let marks = g.things().filter(|m| !holds_canvases(g) || m & CANVAS != 0);
        let at = marks.filter_map(|m| Some(held(m).or_else(|| self.member_board_rect(m))?.min)).reduce(|a, b| a.min(b))?;
        let picture = self.box_picture(g).map(|p| p.1).or_else(|| self.box_inside(g));
        let picture = picture.map_or(0.0, |high| (WIDTH - PAD * 2.0) * high + PAD);
        let tall = BOX_HEAD + self.box_rows(g) + PAD + self.box_form_height(g) + picture;
        Some(ERect::from_min_size(at, vec2(wide, wide * tall / WIDTH)))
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
        let picked = self.board.sel.members();
        if picked.is_empty() {
            self.status = "Pick canvases or nodes on the artboards first: Shift+click them or drag a box".into();
            return;
        }
        let mut groups = self.joined.links.groups.clone();
        let place = nodekit::group(&mut groups, &picked);
        if place.is_some() && groups == self.joined.links.groups && place == self.inside_group() {
            self.status = "These are all the nodes of the group you are in".into();
            return;
        }
        if let Some(k) = place {
            self.board.sel.nodes.rename(k, &groups);
            self.joined.edit().groups = groups;
        }
    }

    /// Where a member of the group `g` is on screen, as its frame goes round it. A group dragged whole follows. One
    /// being dragged about in `g` takes the frame with it while it still touches where the frame was, and `g` grows
    /// round it; dragged clear it counts where it was, so the frame stays put to be left (QA-0297).
    pub(super) fn rect_of_member(&self, g: &NodeGroup, id: u32) -> Option<ERect> {
        if !self.board.inside.is_empty() && !self.group_in_sight(g) {
            return None;
        }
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
        let groups = &self.seen_groups();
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
        let slots = links.groups[k].members.iter().copied().collect();
        if let Some(round) = self.inside_group() {
            self.join_group(&slots, round, true);
        }
        self.board.sel.nodes.rename(k, &self.joined.links.groups);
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
            return self.board_rect(id & !CANVAS);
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
        let groups = &self.seen_groups();
        // The smallest frame under the pointer is the innermost.
        let over = groups.iter().enumerate().filter_map(|(k, g)| {
            // A group dragged whole does not take itself.
            let own = nodekit::carried(groups, g, &self.held_ids(), self.board.sel.by_title);
            let hidden = self.tucked(k);
            let r = if g.collapsed { self.box_rect(g) } else { nodekit::frame_rect(groups, k, self.frame_scale(), &rect_of) };
            r.filter(|r| !own && !hidden && r.contains(p)).map(|r| (k, r))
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
        let target = self.group_for(at);
        let held = self.held_ids();
        let by_title = self.board.sel.by_title;
        let before = self.seen_groups();
        let mut groups = self.joined.links.groups.clone();
        if at.is_some() && nodekit::drop_into(&mut groups, &held, target, by_title) {
            let canvases = held.iter().copied().filter(|m| m & CANVAS != 0).collect();
            self.joined.edit().groups = groups;
            // A canvas's place is not undone, so neither is the group it was dropped in or out of.
            self.joined.keep_canvases(&canvases);
            if let Some(g) = target.map(|k| before[k].clone()).filter(|g| g.collapsed && !held.iter().any(|m| g.members.contains(m))) {
                self.put_beside(&g, &held);
            }
        }
        self.board.sel.drag.clear();
    }

    /// What was let go on the box of `g` goes beside the rest of it: inside, it would lie over that.
    fn put_beside(&mut self, g: &NodeGroup, held: &std::collections::BTreeSet<u32>) {
        let round = |ids: &mut dyn Iterator<Item = u32>| ids.filter_map(|m| self.member_board_rect(m)).reduce(|a, b| a.union(b));
        let (Some(there), Some(new)) = (round(&mut g.things()), round(&mut held.iter().copied())) else { return };
        let gap = super::board::gap(new.width());
        if !holds_canvases(g) && held.iter().any(|m| m & CANVAS != 0) {
            // The box will stand where its first canvas does, so that takes the place of its nodes and they go beside.
            let by = there.min - new.min;
            self.move_members(held, [by.x as i32, by.y as i32], None);
            self.move_nodes(&g.things().collect::<Vec<_>>(), [(new.width() + gap) as i32, 0]);
            return;
        }
        let by = pos2(there.right() + gap, there.top()) - new.min;
        self.move_members(held, [by.x as i32, by.y as i32], None);
    }

    /// Puts canvas `id` in the group at `k`, which as its place on the board is no undo step.
    pub(super) fn put_canvas_in(&mut self, id: u32, k: usize) {
        let new = [id | CANVAS].into();
        self.join_group(&new, k, false);
        self.joined.keep_canvases(&new);
    }

    /// The group that takes what is put down at `at` on screen; what lands on no frame is in the group one is in.
    pub(super) fn group_for(&self, at: Option<Pos2>) -> Option<usize> {
        at.and_then(|p| self.drop_target(p)).map(|t| t.0).or_else(|| self.inside_group())
    }

    /// Puts the new node `id` in the group it was put down in, if any.
    pub(super) fn join_group_at(&mut self, id: u32, at: Option<Pos2>) {
        if let Some(k) = self.group_for(at) {
            self.join_group(&[id].into(), k, false);
        }
    }

    /// Puts `new` in the group at `k`; `whole` when they are groups themselves and stay so.
    pub(super) fn join_group(&mut self, new: &std::collections::BTreeSet<u32>, k: usize, whole: bool) {
        let mut groups = self.joined.links.groups.clone();
        if nodekit::drop_into(&mut groups, new, Some(k), whole) {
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
        let groups = &self.seen_groups();
        let takes = |k: usize| {
            let g = &groups[k];
            let title = || nodekit::frame_title(groups, k, self.frame_scale(), &rect_of);
            let rect = if g.collapsed { self.box_rect(g).filter(|_| !self.tucked(k)) } else { title() };
            rect.is_some_and(|r| r.contains(p))
        };
        self.board.board_on && (0..groups.len()).any(takes)
    }

    /// The frames, under the canvases.
    pub(super) fn draw_groups(&self, painter: &egui::Painter) {
        nodekit::draw_frames(painter, &self.seen_groups(), self.frame_scale(), &|g, id| self.rect_of_member(g, id));
    }

    /// The frames' titles and the collapsed boxes; over the canvases, and before the nodes, which lie on top.
    pub(super) fn groups_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx) {
        self.follow_homes();
        let (area, scale) = (self.view.canvas_rect, self.frame_scale());
        // Again over the canvases, so a title that takes the pointer is never hidden.
        let painter = ui.painter_at(area);
        let all = &self.seen_groups();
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
        let mut groups = self.seen_groups();
        let mut picks = std::mem::take(&mut self.board.sel.nodes);
        let mut save = None;
        let collapses = |g: &NodeGroup| !g.is_empty();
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
            // Those gone into only look open.
            for (_, g) in self.joined.links.groups.iter().enumerate().filter(|(k, _)| self.entered(*k, self.inside_group())) {
                if let Some(x) = groups.iter_mut().find(|x| x.name == g.name && x.colour == g.colour) {
                    x.collapsed = g.collapsed;
                }
            }
            self.joined.edit().groups = groups;
        }
        if let Some(g) = save {
            self.save_template(&g);
        }
        if let Some((members, by)) = frames.moves {
            let step = self.board_step(by);
            if step != [0, 0] {
                self.take_hold(members.clone(), true);
                self.move_members(&members.into_iter().collect(), step, self.canvases.cur);
            }
        }
        let groups = self.joined.links.groups.clone();
        for (k, g) in groups.iter().enumerate() {
            if g.collapsed && !self.tucked(k) {
                // What is out of sight is picked all together or not at all, so none is deleted or moved unseen.
                if !self.board.sel.holds(g) {
                    self.board.sel.leave_out(g);
                }
                self.box_ui(ui, cx, g);
            }
        }
    }

    fn set_group(&mut self, g: &NodeGroup, change: impl Fn(&mut Vec<NodeGroup>, usize)) {
        if let Some(k) = self.joined.links.groups.iter().position(|x| x == g) {
            change(&mut self.joined.edit().groups, k);
        }
    }

    fn box_menu(&mut self, ui: &mut egui::Ui, g: &NodeGroup) {
        if menu::item(ui, "open", "Open group").on_hover_text("Go inside, to all that is in it").clicked() {
            self.go_inside(g);
            ui.close();
        }
        if menu::item(ui, "expand", "Expand").on_hover_text("What is in it in place of the box").clicked() {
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

    fn box_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx, g: &NodeGroup) {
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
        let place = groups.iter().position(|x| x == g);
        let colour = place.map_or(theme::TEXT_MUTED, |k| nodekit::colour_of(groups, k));
        node_frame(&painter, rect, k, colour, body.hovered());
        let head = title(rect, k);
        let count = self.box_count(g);
        let small = egui::FontId::proportional(text::SMALL * k);
        let end = head.right_center() - vec2(HEAD * k, 0.0);
        let said = painter.text(end, Align2::RIGHT_CENTER, count, small, theme::TEXT_SECONDARY);
        painter.circle_filled(pos2(head.left() + PAD * k + 5.0 * k, head.center().y), 5.0 * k, colour);
        let at = pos2(head.left() + PAD * k + 16.0 * k, head.center().y);
        let room = said.left() - at.x - PAD * k;
        theme::text_fit(&painter, at, Align2::LEFT_CENTER, &g.name, egui::FontId::proportional(text::BODY * k), theme::TEXT, room, false);
        let body = body.on_hover_text(format!("{}\nDouble-click to go inside", g.name));
        let cover = self.box_form(ui, cx, g, rect, k);
        if let Some((node, high)) = self.box_picture(g) {
            let wide = rect.width() - PAD * 2.0 * k;
            let shown = ERect::from_min_size(pos2(rect.left() + PAD * k, rect.bottom() - PAD * k - wide * high), vec2(wide, wide * high));
            if let Some(t) = self.joined.nodes.texture(node) {
                super::nodes_ui::checks(&painter, shown);
                painter.image(t.id(), shown, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
            }
        }
        if let (Some(high), Some(n)) = (self.box_inside(g), place) {
            let wide = rect.width() - PAD * 2.0 * k;
            let room = ERect::from_min_size(pos2(rect.left() + PAD * k, rect.bottom() - PAD * k - wide * high), vec2(wide, wide * high));
            self.draw_inside(&painter, n, room);
        }
        // Over the settings of a box too small to use them, the cover is the box.
        let any = |of: &dyn Fn(&egui::Response) -> bool| of(&body) || cover.as_ref().is_some_and(of);

        let picked = self.board.sel.holds(g);
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if any(&|r| r.clicked() || r.drag_started() || r.secondary_clicked()) && !picked {
            if !shift {
                self.board.sel.clear();
            }
            self.board.sel.pick(g.things());
        }
        if any(&|r| r.dragged_by(egui::PointerButton::Primary)) {
            // With the rest of what is picked, as a node's drag.
            // A cover's points are the box's own units.
            let step = self.board_step(body.drag_delta() + cover.as_ref().map_or(egui::Vec2::ZERO, |c| c.drag_delta() * k));
            // A box is dragged as its group, not out of it, so it is taken as by a title.
            if step != [0, 0] {
                self.take_hold(self.board.sel.members().into_iter().collect(), true);
            }
            self.move_picked(step, self.canvases.cur);
        }
        if any(&|r| r.double_clicked()) {
            self.go_inside(g);
        }
        for r in [Some(&body), cover.as_ref()].into_iter().flatten() {
            menu::right_click(r, |ui| self.box_menu(ui, g));
        }
        let more_id = egui::Id::unique(("paint_board_group_more", g.members.clone()));
        if let Some(more) = more_button(ui, &painter, rect, k, clip, more_id, "More for this group") {
            menu::of(&more).stays_open().show(|ui| self.box_menu(ui, g));
        }
    }

    /// What a collapsed group says it holds.
    fn box_count(&self, g: &NodeGroup) -> String {
        let place = self.joined.links.groups.iter().position(|x| x == g);
        let things = place.map(|k| self.things_in(Some(k))).unwrap_or_default();
        let count = |of: &dyn Fn(&Thing) -> bool| things.iter().filter(|t| of(&t.0)).count();
        let all = [
            (count(&|t| matches!(t, Thing::Canvas(_))), "canvas(es)"),
            (count(&|t| matches!(t, Thing::Node(_))), "node(s)"),
            (count(&|t| matches!(t, Thing::Group(_))), "group(s)"),
        ];
        let said = all.iter().filter(|(n, _)| *n > 0).map(|(n, what)| crate::util::text::pl(format!("{n} {what}")));
        said.collect::<Vec<_>>().join(", ")
    }

    /// What lies in the group at `k`, small, as it was arranged.
    fn draw_inside(&mut self, painter: &egui::Painter, k: usize, room: ERect) {
        let things = self.things_in(Some(k));
        let Some(all) = things.iter().map(|t| t.1).reduce(|a, b| a.union(b)) else { return };
        let zoom = (room.width() / all.width()).min(room.height() / all.height());
        let until = std::time::Instant::now() + super::PUBLISH_SLICE;
        for (thing, r) in things {
            let centre = room.center() + (r.center() - all.center()) * zoom;
            let at = ERect::from_center_size(centre, r.size() * zoom);
            match thing {
                Thing::Canvas(id) => self.draw_canvas(painter, id, OnScreen { centre, zoom, rot: 0.0, flip: false, edge: false }, until),
                Thing::Node(id) => {
                    if let Some(n) = self.joined.links.node(id) {
                        node_frame(painter, at, unit(at), n.kind.spec().used_for.colour(), false);
                    }
                }
                Thing::Group(g) => {
                    let (k, groups) = (unit(at), &self.joined.links.groups);
                    node_frame(painter, at, k, nodekit::colour_of(groups, g), false);
                    let (head, font) = (title(at, k), egui::FontId::proportional(text::BODY * k));
                    let start = head.left_center() + vec2(PAD * k, 0.0);
                    let room = head.width() - PAD * 2.0 * k;
                    theme::text_fit(painter, start, Align2::LEFT_CENTER, &groups[g].name, font, theme::TEXT, room, false);
                }
            }
        }
    }

    /// The settings a collapsed group shows, under its dots, with the name of each node over its own when they are of several. As `node_form`, the
    /// answer is the cover over them on a small box.
    fn box_form(&mut self, ui: &mut egui::Ui, cx: &TabCtx, g: &NodeGroup, rect: ERect, k: f32) -> Option<egui::Response> {
        let settings = self.box_settings(g);
        if settings.is_empty() {
            return None;
        }
        let over = self.joined.links.nodes.iter().filter(|n| self.stands(n.id)).map(|n| self.node_rect(n));
        let free = over.filter(|r| r.intersects(rect)).fold(rect.intersect(self.view.canvas_rect), super::nodes_ui::beside);
        let at = rect.min + vec2(PAD, BOX_HEAD + PAD + self.box_rows(g)) * k;
        let named = format!("Settings of {}", g.name);
        let mut nodes: Vec<Node> = vec![];
        let cover = (!super::nodes_ui::open(k)).then_some(named.as_str());
        let cover = self.board_form(ui, Self::box_key(g), (at, k, free, 1.0), cover, |this, ui| {
            for own in settings.chunk_by(|a, b| a.node == b.node) {
                let Some(mut node) = this.joined.links.node(own[0].node).cloned() else { continue };
                ui.push_id(node.id, |ui| {
                    if own.len() < settings.len() {
                        ui.label(egui::RichText::new(node.label()).size(text::SMALL).color(theme::TEXT_SECONDARY));
                    }
                    let keys = own.iter().filter_map(|s| if let Setting::Key(key) = &s.set { Some(key.as_str()) } else { None });
                    let keys: Vec<&str> = keys.collect();
                    if !keys.is_empty() {
                        this.adjust_rows(ui, &mut node, Some(&keys));
                    }
                    for s in own {
                        if let Setting::Nth(n) = s.set
                            && let Some(set) = node.kind.spec().sets.get(usize::from(n))
                        {
                            this.wired_row(ui, cx, &mut node, (usize::from(n), set));
                        }
                    }
                });
                nodes.push(node);
            }
        });
        for node in nodes {
            if let Some(was) = self.joined.links.node(node.id).cloned() {
                self.keep_settings(&was, node);
            }
        }
        cover
    }
}
