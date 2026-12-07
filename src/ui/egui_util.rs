// Small conversions from Kiln's plain types to egui's.
use eframe::egui::{Color32, Pos2};

pub fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    crate::util::geom::segment_distance([p.x, p.y], [a.x, a.y], [b.x, b.y])
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
