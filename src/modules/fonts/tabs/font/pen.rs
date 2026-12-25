//! The pen on the drawing: strokes, the fill, and moving the whole character.
use super::*;

pub(super) struct Pen {
    at: Pos2,
    /// How wide the brush is now, as a share of its size.
    f: f32,
    erase: bool,
}

impl FontTab {
    /// A stroke or a move is going on: until it ends nothing else changes the drawing or picks another character.
    pub(super) fn drawing_now(&self) -> bool {
        self.pen.is_some() || self.moving.is_some()
    }
    /// The ink of the picked character, to draw on.
    fn ink(&mut self) -> &mut [u8] {
        Drawing::ink_mut(self.doc.drawings.entry(self.sel).or_insert_with(|| Drawing::new(vec![0; CELL * CELL])))
    }
    fn nib(&self, pen: &Pen) -> (f32, f32, f32) {
        let press = match (self.pen_pressure, self.pressure) {
            (true, Some(p)) => 0.3 + 0.7 * p.clamp(0.0, 1.0),
            _ => 1.0,
        };
        let r = self.size * 0.5 * press;
        if pen.erase || self.tool == Tool::Eraser {
            return (r, r, 0.0);
        }
        match self.tool {
            Tool::Nib => (r, r * 0.22, -self.nib_deg.to_radians()),
            Tool::Brush => (r * pen.f, r * pen.f, 0.0),
            _ => (r, r, 0.0),
        }
    }
    pub(super) fn stroke_to(&mut self, target: Pos2) {
        let Some(mut pen) = self.pen.take() else { return };
        let next = pen.at + (target - pen.at) * (1.0 - self.steady * 0.85);
        let d = next - pen.at;
        let len = d.length();
        if self.tool == Tool::Brush {
            let want = (1.3 - len / (self.size * 0.9).max(1.0)).clamp(0.3, 1.0);
            pen.f += (want - pen.f) * 0.35;
        }
        let (rx, ry, ang) = self.nib(&pen);
        let erase = pen.erase || self.tool == Tool::Eraser;
        let m = self.ink();
        let n = (len / (rx.min(ry) * 0.35).max(0.6)).ceil().max(1.0) as usize;
        for i in 1..=n {
            let q = pen.at + d * (i as f32 / n as f32);
            stamp(m, q.x, q.y, rx, ry, ang, erase);
        }
        pen.at = next;
        self.pen = Some(pen);
    }
    pub(super) fn press(&mut self, at: Pos2, secondary: bool) {
        let inside = at.x >= 0.0 && at.y >= 0.0 && at.x < CELL as f32 && at.y < CELL as f32;
        match self.tool {
            Tool::Fill => {
                let Some(drawing) = self.doc.drawings.get(&self.sel).filter(|_| inside) else { return };
                let mut ink = drawing.to_vec();
                if flood(&mut ink, at.x as usize, at.y as usize, secondary) {
                    self.doc.draw(self.sel, ink);
                } else {
                    notify(Level::Warn, "That area is open, so the fill would spill everywhere. Close the outline first");
                }
            }
            Tool::Move if !secondary => self.moving = self.doc.drawings.get(&self.sel).map(|d| (d.clone(), at)),
            _ => {
                let pen = Pen { at, f: if self.tool == Tool::Brush { 0.45 } else { 1.0 }, erase: secondary };
                let (rx, ry, ang) = self.nib(&pen);
                let erase = pen.erase || self.tool == Tool::Eraser;
                stamp(self.ink(), at.x, at.y, rx, ry, ang, erase);
                self.pen = Some(pen);
            }
        }
    }
    /// The drawing is moved to where the pointer is now.
    pub(super) fn move_to(&mut self, to: Pos2) {
        if let Some((start, from)) = &self.moving {
            let by = to - *from;
            self.doc.drawings.insert(self.sel, Drawing::new(shift(start, by.x.round() as i32, by.y.round() as i32)));
        }
    }
    pub(super) fn release(&mut self) {
        self.moving = None;
        self.pen = None;
        if self.doc.drawings.get(&self.sel).is_some_and(|d| d.is_blank()) {
            self.doc.drawings.remove(&self.sel);
        }
    }
}
