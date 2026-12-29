//! Groups on the artboards: a titled frame round nodes (`ui::nodekit`, as the node graphs have them), which can be
//! collapsed to one box. The wires from outside then end on that box, and those between its nodes are not drawn.

use egui::{Align2, Pos2, Rect as ERect, Sense, pos2, vec2};

use super::Paint;
use super::board::TAG_H;
use super::dots_ui::Spot;
use super::links::{End, Way};
use super::nodes::Node;
use super::nodes_ui::{HEAD, PAD, ROW, WIDTH, more_button, node_frame, title, unit};
use crate::theme::{self, text};
use crate::ui::menu;
use crate::ui::nodekit::{self, NodeGroup};

/// The title of a collapsed group, in the units of a node.
pub(super) const BOX_HEAD: f32 = HEAD;
/// A collapsed group's width in board pixels.
const BOX_WIDTH: f32 = 240.0;

impl Paint {
    /// The collapsed group `node` is put away in.
    pub(super) fn collapsed_group(&self, node: u32) -> Option<&NodeGroup> {
        self.joined.links.groups.iter().find(|g| g.collapsed && g.members.contains(&node))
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
    fn box_board_rect(&self, g: &NodeGroup) -> Option<ERect> {
        let members = self.joined.links.nodes.iter().filter(|n| g.members.contains(&n.id));
        let at = members.map(|n| self.node_board_rect(n).min).reduce(|a, b| a.min(b))?;
        let dots = self.box_dots(g);
        let out = dots.iter().filter(|d| d.way.goes_out()).count();
        let tall = BOX_HEAD + (dots.len() - out).max(out).max(1) as f32 * ROW + PAD;
        Some(ERect::from_min_size(at, vec2(BOX_WIDTH, BOX_WIDTH * tall / WIDTH)))
    }

    /// A collapsed group's box on screen.
    pub(super) fn box_rect(&self, g: &NodeGroup) -> Option<ERect> {
        let r = self.box_board_rect(g)?;
        Some(ERect::from_center_size(self.board_centre(r), r.size() * self.view.zoom))
    }

    /// What stands for `node` on the board: itself, or the box it is put away in.
    pub(super) fn shown_board_rect(&self, node: &Node) -> ERect {
        self.collapsed_group(node.id).and_then(|g| self.box_board_rect(g)).unwrap_or_else(|| self.node_board_rect(node))
    }

    /// What stands for `node` on screen: itself, or the box it is put away in.
    pub(super) fn shown_rect(&self, node: &Node) -> ERect {
        self.collapsed_group(node.id).and_then(|g| self.box_rect(g)).unwrap_or_else(|| self.node_rect(node))
    }

    /// A frame round the picked nodes, its name open for writing.
    pub(super) fn group_picked(&mut self) {
        if self.board.sel.nodes.set.is_empty() {
            self.status = "Pick nodes on the artboards first: Shift+click them or drag a box".into();
            return;
        }
        let mut groups = self.joined.links.groups.clone();
        if let Some(k) = nodekit::group(&mut groups, &self.board.sel.nodes.set) {
            self.board.sel.nodes.rename(k, &groups);
            self.joined.edit().groups = groups;
        }
        if !self.board.sel.canvases.is_empty() {
            self.status = "Groups hold nodes only: the canvases stay outside".into();
        }
    }

    /// Where a node and the tag over it are on screen, by its number: what a frame goes round.
    fn rect_of_node(&self, id: u32) -> Option<ERect> {
        let node = self.joined.links.node(id)?;
        let mut r = self.node_rect(node);
        if node.kind.spec().used_for == theme::NodeUse::Export {
            r.min.y -= (TAG_H + PAD * 0.5) * unit(r);
        }
        Some(r)
    }

    /// The size of the frames: with the zoom, but never too small to read or large enough to crowd the board.
    fn frame_scale(&self) -> f32 {
        self.view.zoom.max(0.75).min(1.5)
    }

    /// Whether a group's title or box takes the pointer at `p`.
    pub(super) fn over_group(&self, p: Pos2) -> bool {
        let rect_of = |id| self.rect_of_node(id);
        let takes = |g: &NodeGroup| {
            let rect = if g.collapsed { self.box_rect(g) } else { nodekit::frame_title(g, self.frame_scale(), &rect_of) };
            rect.is_some_and(|r| r.contains(p))
        };
        self.board.board_on && self.joined.links.groups.iter().any(takes)
    }

    /// The frames, under the canvases.
    pub(super) fn draw_groups(&self, painter: &egui::Painter) {
        nodekit::draw_frames(painter, &self.joined.links.groups, self.frame_scale(), &|id| self.rect_of_node(id));
    }

    /// The frames' titles and the collapsed boxes; over the canvases, and before the nodes, which lie on top.
    pub(super) fn groups_ui(&mut self, ui: &mut egui::Ui) {
        let (area, scale) = (self.view.canvas_rect, self.frame_scale());
        // Again over the canvases, so a title that takes the pointer is never hidden.
        let painter = ui.painter_at(area);
        for g in &self.joined.links.groups {
            let rect_of = |id| self.rect_of_node(id);
            if let Some(t) = nodekit::frame_title(g, scale, &rect_of) {
                painter.rect_filled(t, 6.0 * scale, theme::DOCK.lerp_to_gamma(theme::TEXT_MUTED, 0.25));
                nodekit::draw_title(&painter, g, scale, &rect_of);
            }
        }
        let mut groups = self.joined.links.groups.clone();
        let mut picks = std::mem::take(&mut self.board.sel.nodes);
        let frames = nodekit::group_frames(ui, "paint_board", area, &mut groups, &mut picks, &|id| self.rect_of_node(id), scale, true);
        self.board.sel.nodes = picks;
        if frames.changed {
            self.joined.edit().groups = groups;
        }
        if let Some((members, by)) = frames.moves {
            let step = self.board_step(by);
            if step != [0, 0] {
                self.move_nodes(&members, step);
            }
        }
        for g in self.joined.links.groups.clone() {
            if g.collapsed {
                // Nodes out of sight are picked all together or not at all, so none is deleted or moved unseen.
                if !g.members.iter().all(|m| self.board.sel.nodes.set.contains(m)) {
                    self.board.sel.nodes.set.retain(|m| !g.members.contains(m));
                }
                self.box_ui(ui, &g);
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
        if menu::item(ui, "ungroup", "Ungroup").on_hover_text("The nodes stay; only the group goes").clicked() {
            self.set_group(g, |groups, k| _ = groups.remove(k));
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
        node_frame(&painter, rect, theme::TEXT_MUTED, body.hovered());
        let head = title(rect);
        let count = crate::util::text::pl(format!("{} node(s)", g.members.len()));
        let small = egui::FontId::proportional(text::SMALL * k);
        let end = head.right_center() - vec2(HEAD * k, 0.0);
        let said = painter.text(end, Align2::RIGHT_CENTER, count, small, theme::TEXT_SECONDARY);
        let at = pos2(head.left() + PAD * k, head.center().y);
        let room = said.left() - at.x - PAD * k;
        theme::text_fit(&painter, at, Align2::LEFT_CENTER, &g.name, egui::FontId::proportional(text::BODY * k), theme::TEXT, room, false);
        let body = body.on_hover_text(format!("{}\nDouble-click to expand", g.name));

        let picked = g.members.iter().all(|m| self.board.sel.nodes.set.contains(m));
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if (body.clicked() || body.drag_started() || body.secondary_clicked()) && !picked {
            if !shift {
                self.board.sel.clear();
            }
            self.board.sel.nodes.set.extend(g.members.iter().copied());
        }
        if body.dragged_by(egui::PointerButton::Primary) {
            // With the rest of what is picked, as a node's drag.
            let step = self.board_step(body.drag_delta());
            self.move_picked(step, self.canvases.cur);
        }
        if body.double_clicked() {
            self.set_group(g, |groups, k| groups[k].collapsed = false);
        }
        menu::right_click(&body, |ui| self.box_menu(ui, g));
        let more_id = egui::Id::unique(("paint_board_group_more", g.members.clone()));
        if let Some(more) = more_button(ui, &painter, rect, clip, more_id, "More for this group") {
            menu::of(&more).stays_open().show(|ui| self.box_menu(ui, g));
        }
    }
}
