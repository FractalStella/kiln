// A field that sets its value when it is left is `typed` in crates/controls/src/field.rs.
// Small conversions from Kiln's plain types to egui's.
use eframe::egui::{self, Color32, Pos2};

pub fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    crate::util::geom::segment_distance([p.x, p.y], [a.x, a.y], [b.x, b.y])
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Fills the screen with the window that `ctx` draws, or puts it back.
pub fn toggle_fullscreen(ctx: &egui::Context) {
    let now = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
}

/// What was dropped on `target` in this frame, when it is a `T`. For a place that takes several kinds of things: egui's
/// `dnd_release_payload` throws away a payload of another kind, so the question for the next kind finds nothing.
pub fn dropped<T: std::any::Any + Send + Sync>(target: &egui::Response) -> Option<std::sync::Arc<T>> {
    egui::DragAndDrop::has_payload_of_type::<T>(&target.ctx).then(|| target.dnd_release_payload::<T>()).flatten()
}

#[cfg(test)]
#[path = "../../tests/unit/ui/egui_util/tests.rs"]
mod tests;
