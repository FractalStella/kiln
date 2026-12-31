//! Picking several things on the artboards: Shift+click and a box dragged over the empty board. What is picked moves
//! together; the nodes of it are also duplicated and deleted together. A canvas is only ever moved: it is never
//! deleted from here.

use std::collections::BTreeSet;

use egui::{Pos2, Rect as ERect, Stroke as EStroke, Vec2, vec2};

use super::links::CANVAS;
use super::{Paint, Tool};
use crate::theme;
use crate::ui::canvas2d::marquee;
use crate::ui::nodekit::{NodeGroup, Picks, SLOT};

/// A press this near a canvas is a stroke that starts off the paper, not a box.
const OFF_PAPER: f32 = 48.0;

#[derive(Default)]
pub(super) struct Picked {
    pub(super) nodes: Picks,
    pub(super) canvases: BTreeSet<u32>,
    /// The box being dragged.
    band: Option<Band>,
    /// What a drag has hold of, and where it was when taken: it joins or leaves a group when let go.
    pub(super) drag: Vec<(u32, ERect)>,
    /// The drag took a group by its title or box.
    pub(super) by_title: bool,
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
    /// All that is picked, as the members of a group are called.
    pub(super) fn members(&self) -> BTreeSet<u32> {
        self.nodes.set.iter().copied().chain(self.canvases.iter().map(|c| c | CANVAS)).collect()
    }
    /// Whether everything in `g` is picked.
    pub(super) fn holds(&self, g: &NodeGroup) -> bool {
        g.things().all(|m| if m & CANVAS != 0 { self.canvases.contains(&(m & !CANVAS)) } else { self.nodes.set.contains(&m) })
    }
    /// Picks these members too.
    pub(super) fn pick(&mut self, members: impl Iterator<Item = u32>) {
        for m in members {
            if m & CANVAS != 0 {
                self.canvases.insert(m & !CANVAS)
            } else {
                self.nodes.set.insert(m)
            };
        }
    }
    /// Lets go of what is in `g`.
    pub(super) fn leave_out(&mut self, g: &NodeGroup) {
        self.nodes.set.retain(|m| !g.members.contains(m));
        self.canvases.retain(|c| !g.members.contains(&(c | CANVAS)));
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
        self.board.board_on && paints && self.off_paper(p)
    }

    /// Whether `p` is further from every canvas of the board than a stroke reaches in from.
    pub(super) fn off_paper(&self, p: Pos2) -> bool {
        !self.board.board_rects.iter().any(|(_, r)| {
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
        let held = self.board.sel.members();
        self.take_hold(held.iter().copied().collect(), false);
        self.move_members(&held, by, pivot);
    }

    /// Moves canvases and nodes, called as the members of a group are, and the empty groups that a drag holds.
    pub(super) fn move_members(&mut self, members: &BTreeSet<u32>, by: [i32; 2], pivot: Option<u32>) {
        self.shift_homes(by);
        let nodes: Vec<u32> = members.iter().copied().filter(|m| m & (CANVAS | SLOT) == 0).collect();
        self.move_nodes(&nodes, by);
        for id in members.iter().filter(|m| *m & CANVAS != 0).map(|m| m & !CANVAS) {
            if let Some(p) = self.board.board_pos.get(&id) {
                self.move_canvas(id, [p[0] + by[0], p[1] + by[1]], pivot);
            }
        }
    }

    pub(super) fn move_nodes(&mut self, ids: &[u32], by: [i32; 2]) {
        for id in ids {
            if let Some(n) = self.joined.edit().node_mut(*id) {
                n.at = [n.at[0] + by[0], n.at[1] + by[1]];
            }
        }
    }

    /// The whole board pixels in a drag of `by` points on screen; what is left over waits for the next frame.
    pub(super) fn board_step(&mut self, by: Vec2) -> [i32; 2] {
        self.board.board_acc += self.from_view(by) / self.view.zoom;
        let step = vec2(self.board.board_acc.x.trunc(), self.board.board_acc.y.trunc());
        self.board.board_acc -= step;
        [step.x as i32, step.y as i32]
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
        let nodes = std::mem::take(&mut self.board.sel.nodes.set);
        self.remove_nodes(&nodes);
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
        if let Some(k) = self.inside_group() {
            self.join_group(&new.iter().copied().collect(), k, false);
        }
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

    /// Follows the box being dragged and marks what is picked; after the canvases and nodes are drawn.
    pub(super) fn picked_ui(&mut self, ui: &egui::Ui) {
        let nodes = &self.joined.links.nodes;
        self.board.sel.nodes.set.retain(|id| nodes.iter().any(|n| n.id == *id));
        let open = &self.canvases.open;
        self.board.sel.canvases.retain(|id| open.contains(id));
        let painter = ui.painter_at(self.view.canvas_rect);
        self.draw_drop_target(&painter, ui.input(|i| crate::ui::pointer::at_or_released(&i.pointer)));
        if let Some(band) = self.board.sel.band.clone() {
            let (down, at) = ui.input(|i| (i.pointer.primary_down(), crate::ui::pointer::at_or_released(&i.pointer)));
            if let Some(at) = at {
                let area = ERect::from_two_pos(band.from, at);
                let mut held = band.nodes;
                let touched = |n: &&super::nodes::Node| self.in_sight(n.id) && area.intersects(self.shown_rect(n));
                held.extend(self.joined.links.nodes.iter().filter(touched).map(|n| n.id));
                self.board.sel.nodes.set = held;
                // A canvas has to be wholly inside, or a box beside a large one would take it along.
                let mut held = band.canvases;
                let inside = self.board.board_rects.iter().filter(|(_, r)| area.contains_rect(self.board_bounds(*r)));
                held.extend(inside.map(|(id, _)| *id));
                self.board.sel.canvases = held;
                // A closed group is picked by its box, whatever is in it.
                let boxed = |k: &usize| self.box_rect(&self.joined.links.groups[*k]).is_some_and(|r| area.intersects(r));
                let groups = &self.joined.links.groups;
                let boxed = (0..groups.len()).filter(|&k| groups[k].collapsed && !self.tucked(k)).filter(boxed);
                let boxed: Vec<u32> = boxed.flat_map(|k| groups[k].things()).collect();
                self.board.sel.pick(boxed.into_iter());
                if down {
                    marquee(&painter, band.from, at, theme::ACCENT);
                }
            }
            if !down {
                self.board.sel.band = None;
            }
        }
        let mark = EStroke::new(2.0, theme::ACCENT);
        let picked = |n: &&super::nodes::Node| self.board.sel.nodes.set.contains(&n.id) && self.stands(n.id);
        for n in self.joined.links.nodes.iter().filter(picked) {
            painter.rect_stroke(self.node_rect(n).expand(3.0), 8.0, mark, egui::StrokeKind::Outside);
        }
        let whole = |g: &&crate::ui::nodekit::NodeGroup| g.collapsed && self.board.sel.holds(g);
        let groups = &self.joined.links.groups;
        let shown = groups.iter().enumerate().filter(|(k, _)| !self.tucked(*k)).map(|(_, g)| g);
        for r in shown.filter(whole).filter_map(|g| self.box_rect(g)) {
            painter.rect_stroke(r.expand(3.0), 8.0, mark, egui::StrokeKind::Outside);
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
