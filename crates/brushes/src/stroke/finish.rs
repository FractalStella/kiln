//! The end of a stroke: its last piece, its wet edges, and paint that runs out.

use kiln_layers::{Area, Pixels};

use super::Stroke;
use super::cells::Cells;
use super::tiles::size;
use crate::damp::Damp;
use crate::edges;
use crate::grain::Paper;
use crate::lay::{Paint, Store};
use crate::settings::key;
use crate::tips::built_in;

impl Stroke {
    /// The pen lifted: adds wet edges, and lets a watercolour run out into the paper, further where earlier strokes left it wet.
    /// It wets the paper in turn until its "Stays wet" time is up. `now` is in seconds, on one clock for all strokes.
    pub fn finish(&mut self, c: &mut Pixels, damp: &mut Damp, now: f64) {
        Stroke::finish_together(&mut [self], c, damp, now);
    }

    /// `finish` for the copies of one stroke (one `Group`): each lays its last piece before the paint they share
    /// bleeds, once for all of them.
    pub fn finish_together(copies: &mut [&mut Stroke], c: &mut Pixels, damp: &mut Damp, now: f64) {
        if let Some(s) = copies.first() {
            s.group.with(|g| g.drop_tail(c));
        }
        Stroke::draw_together(copies, c);
        for s in copies.iter_mut() {
            // The last piece waited for a point after it; there is none now.
            s.flush(c);
            s.tap(c);
        }
        let Some(s) = copies.first_mut() else { return };
        let bled = s.bleed(c, damp, now);
        if (bled || edges::has_edges(&s.brush, true))
            && let Some(r) = s.bounds()
        {
            s.group.with(|g| g.laid.clear());
            s.write(c, &[r], true);
        } else {
            s.show_laid(c);
        }
        // A tail that was taken out again can leave squares with nothing in them.
        if let Some(r) = s.bounds() {
            c.tidy(Area::new(r.0, r.1, r.2 - r.0 + 1, r.3 - r.1 + 1));
        }
    }

    /// Watercolour bleed: the stroke's paint runs out past its edge, further into wet paper. The
    /// copies of a stroke share their paint, so one of them bleeds it all. True when it changed the stroke.
    fn bleed(&mut self, c: &Pixels, damp: &mut Damp, now: f64) -> bool {
        let reach = edges::bleed_reach(&self.brush);
        if self.setup.erase || reach < 0.5 {
            return false;
        }
        let Some(r) = self.bounds() else { return false };
        let (cw, ch) = size(c);
        let pad = (reach * edges::WET_REACH).ceil() as i32 * 2 + 2;
        let (x0, y0, x1, y1) = ((r.0 - pad).max(0), (r.1 - pad).max(0), (r.2 + pad).min(cw - 1), (r.3 + pad).min(ch - 1));
        if x0 > x1 || y0 > y1 {
            return false;
        }
        let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
        let at = |i: usize| (x0 + (i % w) as i32, y0 + (i / w) as i32);
        let (mut a, mut col) = (vec![0.0f32; w * h], vec![[0.0f32; 3]; w * h]);
        self.group.with(|g| {
            for i in 0..w * h {
                let (x, y) = at(i);
                if let Some(cell) = g.cells.get(x, y) {
                    (a[i], col[i]) = (cell.px.a, cell.px.c);
                }
            }
        });
        let wet: Vec<f32> = (0..w * h).map(at).map(|(x, y)| damp.wet(x, y, now)).collect();
        let tex = self.texture();
        let rough: Vec<f32> = (0..w * h).map(at).map(|(x, y)| tex.height(x as f32 + 0.5, y as f32 + 0.5)).collect();
        let was = a.clone();
        let changed = edges::bleed(&mut a, &mut col, w, h, reach, &wet, &rough);
        if changed {
            self.group.with(|g| {
                let mut store = Cells { cells: &mut g.cells, canvas: c, within: self.setup.within };
                for i in 0..w * h {
                    if a[i] <= was[i] {
                        continue;
                    }
                    let (x, y) = at(i);
                    // `get` makes the cell (outside the area of the stroke it refuses).
                    if let Some(px) = store.get(x as usize, y as usize) {
                        store.set(x as usize, y as usize, Paint { a: a[i], c: col[i], ..px });
                    }
                }
            });
        }
        damp.add((x0, y0), (w, h), &a, now, self.brush.num(key::WET_TIME));
        changed
    }

    /// The paper the paint settles into: the canvas's, or Kiln's paper when the canvas has none.
    pub(super) fn texture(&self) -> Paper {
        self.setup.paper.clone().unwrap_or_else(|| Paper::builtin(built_in::GRAINS[0], 1.0, 0.0))
    }
}
