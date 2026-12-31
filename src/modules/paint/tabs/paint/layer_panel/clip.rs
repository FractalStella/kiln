//! What the clipped layers of the list are clipped to: they stand a step to the right, and a line runs from them down
//! to an arrow on the layer they show inside of.
use super::super::layers::Stack;
use crate::gfx::picture::panel::drag::Listed;
use crate::theme::{self, size};
use eframe::egui;

/// The step a clipped layer's row stands to the right, with room for the line.
pub(super) const GUTTER: f32 = size::GAP_L;
const LINE: f32 = 2.0;
/// Half the arrowhead's width, and its height.
const ARROW: f32 = 4.0;

/// How far row `k` stands in for clipping: a step for itself and for every clipped folder it is in.
pub(super) fn inset(stack: &Stack, k: usize) -> f32 {
    let mut steps = u8::from(stack.list[k].clipped);
    let mut at = k;
    while let Some(folder) = stack.folder_of(at) {
        steps += u8::from(stack.list[folder].clipped);
        at = folder;
    }
    f32::from(steps) * GUTTER
}

/// What the clip mark of a clipped layer says.
pub(super) fn tip(base: Option<&str>) -> String {
    match base {
        Some(name) => format!("Clipped to {name}: shows only where that layer has paint"),
        None => "Clipped, with no layer under it in this folder to clip to: nothing of it shows".into(),
    }
}

/// The lines from the clipped layers to their bases, over the rows.
pub(super) fn lines(ui: &egui::Ui, stack: &Stack, rows: &[Listed]) {
    let stroke = egui::Stroke::new(LINE, theme::TEXT_SECONDARY);
    let p = ui.painter();
    for row in rows.iter().filter(|r| stack.list[r.k].clipped) {
        let Some(base) = stack.clip_base_of(row.k).and_then(|b| rows.iter().find(|r| r.k == b)) else { continue };
        let x = base.level + size::GAP_S + GUTTER / 2.0;
        let from = row.rect.center().y;
        let tip = base.rect.top() + size::GAP_M;
        p.hline(x..=row.level + GUTTER + size::GAP_S, from, stroke);
        p.vline(x, from..=tip - ARROW, stroke);
        let head = vec![egui::pos2(x - ARROW, tip - ARROW), egui::pos2(x + ARROW, tip - ARROW), egui::pos2(x, tip)];
        p.add(egui::Shape::convex_polygon(head, stroke.color, egui::Stroke::NONE));
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layer_panel/clip.rs"]
mod tests;
