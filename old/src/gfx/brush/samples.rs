//! Small pictures of a brush, made by the engine that paints with it: the sample stroke in Paint's brush list and
//! drop-down and in the Brushes module's set (with their cache), and one stamp of the tip in the brush editor.

use super::engine::{self, Buf, Look, Pics, Planner, Pt};
use super::live::{self, Canvas, Group};
use super::model::Brush;
use super::settings::key;
use super::tips::Mask;
use eframe::egui;
use std::cell::Cell;
use std::collections::HashMap;

/// A clear RGBA picture a sample stroke is painted on.
pub struct Picture {
    w: i32,
    h: i32,
    pub px: Vec<u8>,
}

impl Canvas for Picture {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    fn open(&mut self, _: &[live::Span]) -> &mut [[u8; 4]] {
        self.px.as_chunks_mut().0
    }
}

/// A sample S-shaped stroke with the brush, pressure rising then falling, in `colour` on a clear `w` x `h` picture,
/// the brush at its own size up to `size_max`. The pen leans over with the pressure, so a brush that follows tilt
/// (QA-0145) shows it too.
pub fn stroke(brush: &Brush, colour: [u8; 3], [w, h]: [usize; 2], size_max: f32) -> Picture {
    let mut b = Picture { w: w as i32, h: h as i32, px: vec![0; w * h * 4] };
    let mut brush = brush.clone();
    brush.vals.set(key::SIZE, brush.vals.num(key::SIZE).min(size_max));
    brush.vals.set(key::STABILIZE, 0.0);
    let margin = size_max / 2.0;
    let point = |t: f32| {
        let x = margin + t * (w as f32 - 2.0 * margin);
        let y = h as f32 / 2.0 + (t * std::f32::consts::TAU).sin() * (h as f32 / 2.0 - margin / 2.0).max(1.0);
        (x, y)
    };
    let pressure = |t: f32| (t * std::f32::consts::PI).sin().max(0.2);
    // Smudge and Blur carry no paint, so their sample stroke drags across two stripes of colour.
    // A filter brush gets them too, plain: Paint runs its filter, not the stroke.
    if engine::carries_no_paint(&brush) || live::Paints::of(&brush) == live::Paints::Filter {
        for (i, px) in b.px.as_chunks_mut().0.iter_mut().enumerate() {
            let stripe = (i / w * 4 / h) % 2 == 0;
            *px = if stripe { [236, 120, 70, 255] } else { [70, 130, 210, 255] };
        }
    }
    let mut s = live::Stroke::new(&brush, point(0.0), colour, colour, false, false, &Group::new());
    s.dab(&mut b, point(0.0), pressure(0.0), None);
    const STEPS: usize = 48;
    for k in 1..=STEPS {
        let t = k as f32 / STEPS as f32;
        s.lean(pressure(t), std::f32::consts::FRAC_PI_4 * 3.0);
        // The sample speeds up to the middle and slows down again, so a brush that follows speed shows it.
        s.pace(live::FAST_HAND * pressure(t));
        s.follow(&mut b, point(t), pressure(t), None, false);
    }
    s.finish(&mut b, None);
    b
}

/// What a picture of `b` depends on, short of the picture bytes.
pub fn key_of(b: &Brush) -> String {
    format!("{}|{:?}|{:?}", b.uuid, b.vals, b.pics.iter().map(|p| (&p.builtin, p.png.len())).collect::<Vec<_>>())
}

/// How much of the square a stamp's round tip spans, leaving room for spikes and rough edges.
const STAMP_SPAN: f32 = 0.85;

/// One firm stamp of the brush's tip, `side` pixels square: its shape, roundness, angle and bristles, without what
/// moves or breaks up a stamp along a stroke. Engines that only draw along a line show the tip's own picture.
pub fn tip_stamp(b: &Brush, side: usize) -> Mask {
    let mut one = b.clone();
    one.vals.set(key::SIZE, side as f32 * STAMP_SPAN);
    for (id, v) in [(key::FLOW, 100.0), (key::OPACITY, 100.0)] {
        one.vals.set(id, v);
    }
    for off in [key::SCATTER, key::TAPER_START, key::DUAL_ON, key::GRAIN_ON, key::SMEAR, key::WET_ON] {
        one.vals.set(off, 0.0);
    }
    let look = Look { main: [1.0; 3], second: [1.0; 3], bg: 3 };
    let c = side as f32 / 2.0;
    let at = Pt { x: c, y: c, p: 1.0, ..Pt::default() };
    let mut dabs = vec![];
    let mut planner = Planner::new(&one, 1.0, 0, None, 1);
    planner.walk(&one, &look, at, at, &|_, _| [0.0; 4], &mut dabs);
    planner.tap(&one, &look, &|_, _| [0.0; 4], &mut dabs);
    let mut buf = Buf::new(side, side);
    engine::paint(&one, &Pics::of(&one), &mut buf, &dabs);
    // Stretched to full strength, so a faint brush's tip can still be seen.
    let top = buf.a.iter().copied().fold(0.0_f32, f32::max);
    if top <= 0.0 {
        return b.tip_picture().shrunk(side);
    }
    Mask { w: side, h: side, a: buf.a.iter().map(|a| (a / top * 255.0).clamp(0.0, 255.0) as u8).collect() }
}

/// The most brush samples kept: every setting a slider passes through made one, and none was let go (B17).
pub const PREVIEWS_KEPT: usize = 400;

/// Brush samples by brush setting and size, the least recently shown let go past `PREVIEWS_KEPT`.
#[derive(Default)]
pub struct Previews {
    map: HashMap<String, (egui::TextureHandle, Cell<u64>)>,
    /// Counts lookups: each entry keeps the count of its last one.
    clock: Cell<u64>,
    /// Samples made so far (names their textures).
    made: u64,
}

impl Previews {
    pub fn get(&self, key: &str) -> Option<egui::TextureHandle> {
        let (t, used) = self.map.get(key)?;
        self.clock.set(self.clock.get() + 1);
        used.set(self.clock.get());
        Some(t.clone())
    }
    pub fn put(&mut self, key: String, t: egui::TextureHandle) {
        if self.map.len() >= PREVIEWS_KEPT {
            // A quarter at once, so a full cache is not sorted on every new sample.
            let mut ages: Vec<u64> = self.map.values().map(|(_, u)| u.get()).collect();
            ages.sort_unstable();
            let cut = ages[PREVIEWS_KEPT / 4];
            self.map.retain(|_, (_, u)| u.get() > cut);
        }
        self.clock.set(self.clock.get() + 1);
        self.map.insert(key, (t, Cell::new(self.clock.get())));
        self.made += 1;
    }
    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
    }

    fn slot(brush: &Brush, size: [usize; 2]) -> String {
        format!("{size:?}|{}", key_of(brush))
    }

    /// The sample of `brush` when it was made already.
    pub fn cached(&self, brush: &Brush, size: [usize; 2]) -> Option<egui::TextureHandle> {
        self.get(&Self::slot(brush, size))
    }

    /// The sample of `brush`, `size` pixels with the brush up to `size_max`, made once per brush setting.
    pub fn sized(&mut self, ctx: &egui::Context, brush: &Brush, size: [usize; 2], size_max: f32) -> egui::TextureHandle {
        let slot = Self::slot(brush, size);
        if let Some(t) = self.get(&slot) {
            return t;
        }
        let ink = crate::theme::TEXT;
        let b = stroke(brush, [ink.r(), ink.g(), ink.b()], size, size_max);
        let t = crate::ui::texture::upload(ctx, format!("brush_stroke_{}", self.made), size, &b.px, egui::TextureOptions::LINEAR);
        self.put(slot, t.clone());
        t
    }

    /// `sized` for a long list: a new sample is made only while this frame's `budget` lasts, else another frame is
    /// asked for and there is none yet.
    pub fn budgeted(
        &mut self,
        ctx: &egui::Context,
        brush: &Brush,
        size: [usize; 2],
        size_max: f32,
        budget: &mut usize,
    ) -> Option<egui::TextureHandle> {
        if let Some(t) = self.cached(brush, size) {
            return Some(t);
        }
        if *budget == 0 {
            ctx.request_repaint();
            return None;
        }
        *budget -= 1;
        Some(self.sized(ctx, brush, size, size_max))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/samples/tests.rs"]
mod tests;
