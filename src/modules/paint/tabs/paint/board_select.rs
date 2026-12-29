//! Picking several things on the artboards: Shift+click and a box dragged over the empty board. What is picked moves
//! together; the nodes of it are also duplicated and deleted together. A canvas is only ever moved: it is never
//! deleted from here.

use std::collections::BTreeSet;

use egui::{Pos2, Rect as ERect, Stroke as EStroke, Vec2, vec2};

use super::{Paint, Tool};
use crate::theme;
use crate::ui::canvas2d::draw::marquee;
use crate::ui::nodekit::{self, Picks};

/// A press this near a canvas is a stroke that starts off the paper, not a box.
const OFF_PAPER: f32 = 48.0;

#[derive(Default)]
pub(super) struct Picked {
    pub(super) nodes: Picks,
    pub(super) canvases: BTreeSet<u32>,
    /// The box being dragged.
    band: Option<Band>,
}

#[derive(Clone)]
struct Band {
    from: Pos2,
    /// What stays picked whatever the box holds: the picks from before, when Shift began it.
    nodes: BTreeSet<u32>,
    canvases: BTreeSet<u32>,
}

impl Picked {
    pub(super) fn len(&self) -> usize {
        self.nodes.set.len() + self.canvases.len()
    }
    pub(super) fn clear(&mut self) {
        // A group's name that is being written stays open.
        self.nodes.set.clear();
        self.canvases.clear();
        self.band = None;
    }
}

impl Paint {
    pub(super) fn click_node(&mut self, id: u32, shift: bool) {
        if shift {
            self.board.sel.nodes.click(id, true);
        } else {
            self.board.sel.clear();
            self.board.sel.nodes.set.insert(id);
        }
    }

    /// A node that starts to be dragged, or has its menu opened, is picked: alone, unless it already was or Shift adds it.
    pub(super) fn take_node(&mut self, id: u32, shift: bool) {
        if !self.board.sel.nodes.set.contains(&id) {
            if !shift {
                self.board.sel.clear();
            }
            self.board.sel.nodes.click(id, shift);
        }
    }

    pub(super) fn click_canvas(&mut self, id: u32, shift: bool) {
        if shift {
            if !self.board.sel.canvases.remove(&id) {
                self.board.sel.canvases.insert(id);
            }
        } else {
            self.board.sel.clear();
        }
    }

    pub(super) fn take_canvas(&mut self, id: u32, shift: bool) {
        if shift {
            self.board.sel.canvases.insert(id);
        } else if !self.board.sel.canvases.contains(&id) {
            self.board.sel.clear();
        }
    }

    /// Whether a left press at `p`, which nothing on the board took, begins a box: with a painting tool, on the empty
    /// board well off every canvas. The other tools (Move, selections, shapes) keep their drags that start off the paper.
    pub(super) fn band_starts(&self, p: Pos2) -> bool {
        let paints = matches!(self.tool, Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Fill | Tool::Flats | Tool::Pick);
        self.board.board_on
            && paints
            && !self.board.board_rects.iter().any(|(_, r)| {
                let v = self.turn(p - self.board_centre(*r), -self.view.rot);
                let h = r.size() * self.view.zoom * 0.5 + Vec2::splat(OFF_PAPER);
                v.x.abs() <= h.x && v.y.abs() <= h.y
            })
    }

    pub(super) fn begin_band(&mut self, from: Pos2, shift: bool) {
        let sel = &mut self.board.sel;
        if !shift {
            sel.clear();
        }
        sel.band = Some(Band { from, nodes: sel.nodes.set.clone(), canvases: sel.canvases.clone() });
    }

    /// Moves every picked node and canvas by whole board pixels; `pivot` is the canvas the view turns about.
    pub(super) fn move_picked(&mut self, by: [i32; 2], pivot: Option<u32>) {
        if by == [0, 0] {
            return;
        }
        for id in self.board.sel.nodes.set.clone() {
            if let Some(n) = self.joined.edit().node_mut(id) {
                n.at = [n.at[0] + by[0], n.at[1] + by[1]];
            }
        }
        for id in self.board.sel.canvases.clone() {
            if let Some(p) = self.board.board_pos.get(&id) {
                self.move_canvas(id, [p[0] + by[0], p[1] + by[1]], pivot);
            }
        }
    }

    /// Puts a canvas at `to` on the board.
    pub(super) fn move_canvas(&mut self, id: u32, to: [i32; 2], pivot: Option<u32>) {
        let from = self.board.board_pos.insert(id, to).unwrap_or(to);
        // The board turns and flips about the current canvas: moving that one pans, so the others stay.
        if pivot == Some(id) {
            let by = vec2((to[0] - from[0]) as f32, (to[1] - from[1]) as f32) * self.view.zoom;
            self.view.pan += self.to_view(by) - by;
        }
    }

    /// The Delete key: the picked nodes go, unless the pointer is over a node that is not picked (that one goes then,
    /// as without picks). False when nothing picked is concerned.
    pub(super) fn delete_picked(&mut self, over: Option<u32>) -> bool {
        let sel = &self.board.sel;
        if sel.nodes.set.is_empty() || over.is_some_and(|n| !sel.nodes.set.contains(&n)) {
            return false;
        }
        for id in std::mem::take(&mut self.board.sel.nodes.set) {
            self.joined.edit().remove_node(id);
        }
        if !self.board.sel.canvases.is_empty() {
            self.status = "Canvases stay: Delete only removes nodes".into();
        }
        true
    }

    /// Copies of the picked nodes, which are picked in their place.
    pub(super) fn duplicate_picked(&mut self) {
        let nodes: Vec<u32> = self.board.sel.nodes.set.iter().copied().collect();
        let new = self.joined.edit().duplicate_nodes(&nodes);
        self.board.sel.clear();
        self.board.sel.nodes.set.extend(new);
    }

    /// Puts the picked nodes' previews away, or brings them back.
    pub(super) fn fold_picked(&mut self, folded: bool) {
        let ids = self.board.sel.nodes.set.clone();
        for id in ids {
            let changes = self.joined.links.node(id).is_some_and(|n| n.kind.has_preview() && n.folded != folded);
            if changes && let Some(n) = self.joined.edit().node_mut(id) {
                n.folded = folded;
            }
        }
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

    /// Where a node is on screen, by its number.
    fn rect_of_node(&self, id: u32) -> Option<ERect> {
        self.joined.links.node(id).map(|n| self.node_rect(n))
    }

    /// Whether the title of a group's frame takes the pointer at `p`.
    pub(super) fn over_group(&self, p: Pos2) -> bool {
        let rect_of = |id| self.rect_of_node(id);
        self.board.board_on && self.joined.links.groups.iter().any(|g| nodekit::frame_title(g, &rect_of).is_some_and(|t| t.contains(p)))
    }

    pub(super) fn draw_groups(&self, painter: &egui::Painter) {
        nodekit::draw_frames(painter, &self.joined.links.groups, &|id| self.rect_of_node(id));
    }

    /// The groups' titles; before the nodes, which lie on top.
    pub(super) fn groups_ui(&mut self, ui: &mut egui::Ui) {
        let mut groups = self.joined.links.groups.clone();
        let mut picks = std::mem::take(&mut self.board.sel.nodes);
        let area = self.view.canvas_rect;
        let frames = nodekit::group_frames(ui, "paint_board", area, &mut groups, &mut picks, &|id| self.rect_of_node(id));
        self.board.sel.nodes = picks;
        if frames.changed {
            self.joined.edit().groups = groups;
        }
        if let Some((members, by)) = frames.moves {
            // Whole board pixels; what is left over waits for the next frame.
            self.board.board_acc += self.from_view(by) / self.view.zoom;
            let step = vec2(self.board.board_acc.x.trunc(), self.board.board_acc.y.trunc());
            self.board.board_acc -= step;
            let by = [step.x as i32, step.y as i32];
            if by != [0, 0] {
                for id in members {
                    if let Some(n) = self.joined.edit().node_mut(id) {
                        n.at = [n.at[0] + by[0], n.at[1] + by[1]];
                    }
                }
            }
        }
    }

    /// Follows the box being dragged and marks what is picked; after the canvases and nodes are drawn.
    pub(super) fn picked_ui(&mut self, ui: &egui::Ui) {
        let nodes = &self.joined.links.nodes;
        self.board.sel.nodes.set.retain(|id| nodes.iter().any(|n| n.id == *id));
        let open = &self.canvases.open;
        self.board.sel.canvases.retain(|id| open.contains(id));
        let painter = ui.painter_at(self.view.canvas_rect);
        if let Some(band) = self.board.sel.band.clone() {
            let (down, at) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
            if let Some(at) = at {
                let area = ERect::from_two_pos(band.from, at);
                let mut held = band.nodes;
                held.extend(self.joined.links.nodes.iter().filter(|n| area.intersects(self.node_rect(n))).map(|n| n.id));
                self.board.sel.nodes.set = held;
                // A canvas has to be wholly inside, or a box beside a large one would take it along.
                let mut held = band.canvases;
                let inside = self.board.board_rects.iter().filter(|(_, r)| area.contains_rect(self.board_bounds(*r)));
                held.extend(inside.map(|(id, _)| *id));
                self.board.sel.canvases = held;
                if down {
                    marquee(&painter, band.from, at, theme::ACCENT);
                }
            }
            if !down {
                self.board.sel.band = None;
            }
        }
        let mark = EStroke::new(2.0, theme::ACCENT);
        for n in self.joined.links.nodes.iter().filter(|n| self.board.sel.nodes.set.contains(&n.id)) {
            painter.rect_stroke(self.node_rect(n).expand(3.0), 8.0, mark, egui::StrokeKind::Outside);
        }
        for (_, r) in self.board.board_rects.iter().filter(|(id, _)| self.board.sel.canvases.contains(id)) {
            let out = r.expand(4.0 / self.view.zoom);
            painter.add(egui::Shape::closed_line(self.board_corners(out).to_vec(), mark));
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/board_select/tests.rs"]
mod tests;
