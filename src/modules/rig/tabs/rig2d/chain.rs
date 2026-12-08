use super::*;
use crate::theme;

pub const SNAP_PX: f32 = 24.0;

impl Rig2d {
    pub(super) fn chain_anchor_overlay(&self, painter: &egui::Painter, origin: Pos2, parent: Option<u32>, to: Option<Pos2>) {
        let Some(b) = parent else { return };
        let Some((_, t, _)) = self.bone_ends(b) else { return };
        let ts = self.w2s(origin, t);
        let col = theme::EMBER_HI;
        painter.circle_stroke(ts, SNAP_PX, Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 165, 90, 90)));
        painter.circle_filled(ts, 3.5, col);
        if let Some(p) = to {
            if (p - ts).length() > 3.0 {
                painter.extend(egui::Shape::dashed_line(&[ts, p], Stroke::new(1.5, col), 5.0, 4.0));
            }
        }
    }
}
