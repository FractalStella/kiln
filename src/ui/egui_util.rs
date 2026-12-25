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

/// Takes the fullscreen key of `keymap::RESERVED`. Each window of Kiln asks once a frame.
pub fn fullscreen_key(ctx: &egui::Context) {
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::Enter)) {
        toggle_fullscreen(ctx);
    }
}
