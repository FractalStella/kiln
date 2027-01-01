//! Fill layers are in `crates/layers`. This waits for resizing and cropping a canvas.
use super::Stack;

impl Stack {
    /// Keeps every fill and text layer's settings on its pixels after the picture was scaled by `scale` and then
    /// moved by `shift` (a resize, crop or pad), so the next edit makes them where they now are, at their new size.
    pub fn reframe(&mut self, scale: (f32, f32), shift: (i32, i32)) {
        let at = |v: i32, s: f32, d: i32| (v as f32 * s).round() as i32 + d;
        // Letters and cells stay square: they take the mean of the two scales.
        let size = |v: u32, max: u32| ((v as f32 * (scale.0 * scale.1).sqrt()).round() as u32).clamp(1, max);
        let kept = self.removed.iter_mut().flat_map(|e| e.iter_mut().flat_map(|(_, g)| g.iter_mut()));
        for l in self.list.iter_mut().chain(self.limbo.iter_mut()).chain(kept) {
            if let Some(f) = l.fill.as_mut() {
                f.at = [at(f.at[0], scale.0, shift.0), at(f.at[1], scale.1, shift.1)];
                f.cell = size(f.cell, u32::MAX);
            }
            if let Some(t) = l.text.as_mut() {
                t.reframe([scale.0, scale.1], [shift.0 as f32, shift.1 as f32]);
            }
        }
    }
}
