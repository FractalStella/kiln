//! Dragging layers in the list: where the pointer would drop them, what the list shows meanwhile, and the drop itself.
use super::super::layers::{Place, Stack};
use crate::theme::{self, DropEdge, size};
use crate::ui::tree_list::INDENT;
use eframe::egui;

/// A listed layer: its index, its whole row, and where its own nesting level starts from the left.
#[derive(Clone, Copy)]
pub struct Listed {
    pub k: usize,
    pub rect: egui::Rect,
    pub level: f32,
}

/// Where the dragged layers go: next to row `to`, or into it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Landing {
    pub to: usize,
    pub place: Place,
}

/// A drop that happened: the layers' uids and where they go.
pub type Drop = (Vec<u32>, Landing);

/// The part of a folder's row, at its top and at its bottom, that drops beside the folder instead of into it.
const FOLDER_EDGE: f32 = 0.25;
/// The dot that starts the line of a landing, so the level it is at stands out.
const DOT: f32 = 3.0;
/// How far the dragged rows are faded into the dock.
const FADE: u8 = 150;
/// How far the list scrolls a frame while the pointer is at its top or bottom edge.
const SCROLL: f32 = 8.0;

/// The row under height `y`; above the list is the top one, below it the bottom one.
fn row_at(rows: &[Listed], y: f32) -> Option<&Listed> {
    rows.iter().find(|r| y < r.rect.bottom()).or(rows.last())
}

/// Where layers dropped at `at` land. The upper half of a layer's row is over it and the lower half under it; a folder's
/// row takes them in except at its edges. At the end of a folder's contents, moving the pointer left leaves the folder:
/// they land under it, in the folder it is in.
pub fn landing(stack: &Stack, rows: &[Listed], at: egui::Pos2) -> Option<Landing> {
    let row = row_at(rows, at.y)?;
    let down = (at.y - row.rect.top()) / row.rect.height();
    let layer = &stack.list[row.k];
    let place = match (layer.folder, layer.open) {
        (true, _) if down < FOLDER_EDGE => Place::Above,
        (true, false) if down > 1.0 - FOLDER_EDGE => Place::Below,
        (true, _) => Place::Into,
        (false, _) if down < 0.5 => Place::Above,
        (false, _) => Place::Below,
    };
    let mut to = row.k;
    if place == Place::Below {
        let mut level = row.level;
        while at.x < level
            && let Some(folder) = stack.ends_folder(to)
        {
            (to, level) = (folder, level - INDENT);
        }
    }
    Some(Landing { to, place })
}

/// What acts on row `row` acts on: every picked layer when the row is one of two or more picks, else the row alone.
pub fn targets(marks: &[u32], row: u32) -> Vec<u32> {
    if marks.len() > 1 && marks.contains(&row) { marks.to_vec() } else { vec![row] }
}

/// While the layer in `held` is dragged, with the picked `marks` when it is one of them: shows where they would land.
/// The drop, in the frame the pointer lets go. Called after the rows, in their scroll area.
pub fn layers(ui: &mut egui::Ui, stack: &Stack, rows: &[Listed], held: &mut Option<u32>, marks: &[u32]) -> Option<Drop> {
    let uid = (*held)?;
    let ctx = ui.ctx().clone();
    // Esc cancels: the layers stay where they are.
    if theme::esc_pressed(&ctx) {
        *held = None;
        return None;
    }
    let dragged = stack.outermost(&targets(marks, uid));
    let pointer = crate::ui::pointer::Pointer::of(&ctx).pos;
    let landing = pointer.and_then(|p| landing(stack, rows, p)).filter(|l| !stack.holds(&dragged, l.to));
    show(ui, stack, rows, &dragged, landing, pointer);
    if let Some(p) = pointer {
        let list = ui.clip_rect();
        let edge = size::ROW_TALL * 0.5;
        if p.y < list.top() + edge {
            ui.scroll_with_delta(egui::vec2(0.0, SCROLL));
        } else if p.y > list.bottom() - edge {
            ui.scroll_with_delta(egui::vec2(0.0, -SCROLL));
        }
    }
    if ctx.input(|i| i.pointer.any_down()) {
        ctx.request_repaint();
        return None;
    }
    *held = None;
    // Only a release seen this frame moves the layers: one that happened while the list was hidden drops the drag
    // instead of moving them to wherever the pointer is now.
    landing.filter(|_| ctx.input(|i| i.pointer.any_released())).map(|l| (dragged, l))
}

/// The dragged rows faded, the line where they land with the folder that takes them outlined, and what is dragged
/// beside the pointer.
fn show(ui: &egui::Ui, stack: &Stack, rows: &[Listed], dragged: &[u32], landing: Option<Landing>, pointer: Option<egui::Pos2>) {
    let p = ui.painter();
    for r in rows.iter().filter(|r| stack.holds(dragged, r.k)) {
        p.rect_filled(r.rect, 0.0, theme::a(theme::DOCK, FADE));
    }
    if let Some(Landing { to, place }) = landing {
        let into = if place == Place::Into { Some(to) } else { stack.folder_of(to) };
        if let Some(r) = rows.iter().find(|r| Some(r.k) == into) {
            let edge = egui::Stroke::new(size::SELECTED_EDGE, theme::TEXT);
            p.rect_stroke(r.rect.with_min_x(r.level), size::GAP_S, edge, egui::StrokeKind::Inside);
        }
        // Under a folder's contents the line is at the end of its last row, in line with the folder.
        let level = rows.iter().find(|r| r.k == to).map(|r| r.level);
        let start = stack.block(to).start;
        let (row, edge) = match place {
            Place::Into => (None, DropEdge::Above),
            Place::Above => (rows.iter().find(|r| r.k == to), DropEdge::Above),
            Place::Below => (rows.iter().rev().find(|r| (start..=to).contains(&r.k)), DropEdge::Below),
        };
        if let (Some(row), Some(level)) = (row, level) {
            // Just inside the row: at the ends of the list a line outside it would be cut off.
            let area = row.rect.with_min_x(level + size::GAP_S).shrink2(egui::vec2(0.0, size::GAP_S));
            theme::drop_line(p, area, edge);
            let y = if edge == DropEdge::Above { area.top() - size::GAP_S / 2.0 } else { area.bottom() + size::GAP_S / 2.0 };
            p.circle_filled(egui::pos2(area.left(), y), DOT, theme::TEXT);
        }
    }
    let first = dragged.first().and_then(|uid| stack.list.iter().find(|l| l.uid == *uid));
    if let (Some(at), Some(first)) = (pointer, first) {
        let (icon, text) = match (&first.correction, dragged.len()) {
            (_, n) if n > 1 => ("layers", crate::util::text::pl(format!("Move {n} layer(s)"))),
            (Some(c), _) => (c.kind.icon(), first.name.clone()),
            _ => (first.kind().icon(), first.name.clone()),
        };
        let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("layer_ghost")));
        theme::drag_ghost(&over, at, icon, first.kind().colour(), &text);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/panel/drag.rs"]
mod tests;
