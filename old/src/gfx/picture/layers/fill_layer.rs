use super::super::buf::PixBuf;
use super::Stack;
use super::undo::Step;

/// What a fill layer is filled with (QA-0201): a solid colour or a pattern
/// made from two colours and a cell size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Solid,
    Checker,
    Dots,
    Stripes,
    Diagonal,
    Grid,
}

/// The kinds in menu order. A saved kind is its index here, so new kinds go at the end.
pub const KINDS: [Kind; 6] = [Kind::Solid, Kind::Checker, Kind::Dots, Kind::Stripes, Kind::Diagonal, Kind::Grid];

/// The cell size of a new pattern, in pixels.
pub const CELL: u32 = 16;

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Solid => "Solid colour",
            Kind::Checker => "Checker",
            Kind::Dots => "Dots",
            Kind::Stripes => "Stripes",
            Kind::Diagonal => "Diagonal stripes",
            Kind::Grid => "Grid",
        }
    }
}

/// A fill layer's settings. The layer's pixels are made from them and kept like any layer's, so every picture
/// operation reads them as it reads any layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fill {
    pub kind: Kind,
    /// The solid colour, or the pattern's marks.
    pub ink: [u8; 4],
    /// The colour between the marks (a solid fill ignores it).
    pub paper: [u8; 4],
    /// One pattern cell in pixels.
    pub cell: u32,
    /// Where the pattern's first cell starts on the picture, so a crop or resize keeps it where it was.
    pub at: [i32; 2],
}

impl Fill {
    pub fn solid(ink: [u8; 4]) -> Fill {
        Fill { kind: Kind::Solid, ink, paper: ink, cell: CELL, at: [0, 0] }
    }
    pub fn pattern(kind: Kind, ink: [u8; 4], paper: [u8; 4]) -> Fill {
        Fill { kind, ink, paper, cell: CELL, at: [0, 0] }
    }
    pub fn json(&self) -> serde_json::Value {
        let kind = KINDS.iter().position(|k| *k == self.kind).unwrap_or(0);
        serde_json::json!({ "kind": kind, "ink": self.ink, "paper": self.paper, "cell": self.cell, "at": self.at })
    }
    pub fn from_json(v: &serde_json::Value) -> Option<Fill> {
        let kind = *KINDS.get(usize::try_from(v["kind"].as_u64()?).ok()?)?;
        let rgba = |key: &str| -> Option<[u8; 4]> {
            let a = v[key].as_array().filter(|a| a.len() == 4)?;
            let mut c = [0u8; 4];
            for (o, x) in c.iter_mut().zip(a) {
                *o = u8::try_from(x.as_u64()?).ok()?;
            }
            Some(c)
        };
        let cell = u32::try_from(v["cell"].as_u64()?).ok()?.max(1);
        let at = serde_json::from_value::<[i32; 2]>(v["at"].clone()).unwrap_or([0, 0]);
        Some(Fill { kind, ink: rgba("ink")?, paper: rgba("paper")?, cell, at })
    }
}

/// The pixels of `fill` over a `w` by `h` picture, RGBA. Every pattern is a function of the pixel position alone.
pub fn paint(fill: &Fill, w: i32, h: i32) -> Vec<u8> {
    let c = fill.cell.max(1) as i32;
    let (half, radius, line) = (c / 2, (c / 3).max(0), (c / 5).max(1));
    let mut px = Vec::with_capacity((w.max(0) * h.max(0) * 4) as usize);
    for row in 0..h.max(0) {
        for col in 0..w.max(0) {
            let (x, y) = (col - fill.at[0], row - fill.at[1]);
            let (lx, ly) = (x.rem_euclid(c), y.rem_euclid(c));
            let ink = match fill.kind {
                Kind::Solid => true,
                Kind::Checker => (x.div_euclid(c) + y.div_euclid(c)).rem_euclid(2) == 0,
                Kind::Dots => {
                    let (dx, dy) = (lx - half, ly - half);
                    dx * dx + dy * dy <= radius * radius
                }
                Kind::Stripes => y.div_euclid(c).rem_euclid(2) == 0,
                Kind::Diagonal => (x + y).div_euclid(c).rem_euclid(2) == 0,
                Kind::Grid => lx < line || ly < line,
            };
            px.extend_from_slice(&if ink { fill.ink } else { fill.paper });
        }
    }
    px
}

impl Stack {
    /// A new layer above the current one, filled with `fill` (QA-0201). Its pixels are made now; undo removes it.
    pub fn add_fill(&mut self, live: &mut PixBuf, fill: Fill) {
        let name = format!("{} fill", fill.kind.name());
        self.add(live, Some(paint(&fill, live.w, live.h)), Some(name));
        self.list[self.active].fill = Some(fill);
    }
    /// Shows the current fill layer as `fill` would make it, with no step: `refill` it as it was, then as it is to be.
    pub fn show_fill(&mut self, live: &mut PixBuf, fill: Fill) {
        if self.list[self.active].fill.is_some() {
            self.edit_mask(live, false);
            live.replace_quiet(paint(&fill, live.w, live.h));
        }
    }
    /// Gives the current fill layer new settings and makes its pixels again. `fresh` starts a new undo step; the
    /// changes of one slider drag pass false after the first, so the drag is one step and adds no copy per frame.
    /// Does nothing on a layer that is not a fill layer.
    pub fn refill(&mut self, live: &mut PixBuf, fill: Fill, fresh: bool) {
        if self.list[self.active].fill.is_none() {
            return;
        }
        // The fill is the layer's pixels, never its mask.
        self.edit_mask(live, false);
        let px = paint(&fill, live.w, live.h);
        let uid = self.list[self.active].uid;
        let joined = !fresh && matches!(self.history.last(), Some((Step::Fill(u, _), _)) if *u == uid);
        if joined {
            if let Some((Step::Fill(_, pair), _)) = self.history.last_mut() {
                pair.1 = fill;
            }
            self.list[self.active].fill = Some(fill);
            live.replace_quiet(px);
        } else {
            // Settle what came before, so Undo puts these settings back with these pixels.
            self.track(true);
            let before = self.list[self.active].fill.replace(fill);
            live.replace_all(live.w, live.h, px);
            if let Some(before) = before {
                self.push(Step::Fill(uid, Box::new((before, fill))));
            }
        }
        self.resync();
    }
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
    /// Turns the current fill, text, linked, flats or decal layer into an ordinary layer: its pixels stay, its settings go, paint tools
    /// work on it.
    pub fn rasterize(&mut self) {
        self.list[self.active].fill = None;
        self.list[self.active].text = None;
        self.list[self.active].linked = None;
        self.list[self.active].flats = None;
        self.list[self.active].decal = None;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/fill_layer/tests.rs"]
mod tests;
