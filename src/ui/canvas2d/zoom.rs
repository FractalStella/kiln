use eframe::egui::Vec2;

pub fn zoom_about(pan: Vec2, anchor: Vec2, old: f32, new: f32) -> Vec2 {
    anchor - (anchor - pan) * (new / old)
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/canvas2d/zoom/tests.rs"]
mod tests;
