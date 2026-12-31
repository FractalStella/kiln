//! The brush cursor's shape: the soft brush's tip edge, flat, angled or from a picture, instead of always a circle.
use super::Paint;
use crate::gfx::brush::settings::key;
use eframe::egui::{Pos2, pos2};

impl Paint {
    /// The edge of what the soft brush's tip visibly lays around `at`, `r` screen pixels from the middle to the wide side, squashed by the
    /// brush's roundness and turned by its angle, as the stamp is. The tool's own brush: the smooth eraser has its own.
    pub(super) fn tip_edge(&mut self, at: Pos2, r: f32) -> Vec<Pos2> {
        let brush = self.tool_brush();
        // The ring goes where the stamp is plainly seen, not out to where a soft edge has faded away (QA-0292).
        let r = r * crate::gfx::brush::seen::seen_reach(brush);
        let (vals, pic) = (&brush.vals, &brush.pics[0]);
        let key = (
            pic.builtin.clone(),
            {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                pic.png.hash(&mut h);
                h.finish()
            },
            usize::from(vals.pick(key::TIP_KIND) == 1),
            vals.num(key::HARDNESS).to_bits(),
        );
        let (sin, cos) = vals.num(key::ANGLE).to_radians().sin_cos();
        let round = (vals.num(key::ROUNDNESS) / 100.0).clamp(0.01, 1.0);
        let fresh = self.tip_cursor.as_ref().is_none_or(|(k, _)| *k != key).then(|| brush.tip_outline());
        if let Some(mut edge) = fresh {
            if edge.iter().all(|p| p.0 == 0.0 && p.1 == 0.0) {
                edge = (0..48).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (c, s)).collect();
            }
            self.tip_cursor = Some((key, edge));
        }
        let Some((_, edge)) = self.tip_cursor.as_ref() else { return Vec::new() };
        edge.iter()
            .map(|&(x, y)| {
                let (x, y) = (x * r, y * r * round);
                pos2(at.x + x * cos - y * sin, at.y + x * sin + y * cos)
            })
            .collect()
    }
}
