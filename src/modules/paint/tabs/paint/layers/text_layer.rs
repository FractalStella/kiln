//! Text and panel layers: a `Lettering` (gfx/lettering) with its pixels, which are made again from it at every change
//! until the layer is rasterized.
use super::super::buf::{PixBuf, Rect};
use super::super::ops::Img;
use super::Stack;
use super::undo::Step;
use crate::gfx::lettering::path::Area;
use crate::gfx::lettering::{Align, Block, Lettering, Look, draw, fonts, layout};

/// What a text or panel layer holds.
pub type TextLayer = Lettering;

/// The letter size a new text starts with: about a twentieth of the shorter side, so words land readable on a 1K canvas as
/// on a 4K one.
pub fn default_size(w: i32, h: i32) -> f32 {
    (w.min(h).max(1) as f32 / 20.0).round().clamp(10.0, 400.0)
}

pub fn json(t: &TextLayer) -> serde_json::Value {
    serde_json::to_value(t).unwrap_or_default()
}

pub fn from_json(v: &serde_json::Value) -> Option<TextLayer> {
    let mut t = if v.get("words").is_some() { old_json(v)? } else { serde_json::from_value(v.clone()).ok()? };
    t.mend();
    Some(t)
}

/// A text layer from before the lettering engine: one block, its font by number and its size as the height of a line.
fn old_json(v: &serde_json::Value) -> Option<TextLayer> {
    let ink: [u8; 4] = serde_json::from_value(v["ink"].clone()).ok()?;
    let font = fonts::from_old(usize::try_from(v["font"].as_u64()?).ok()?)?;
    let line = v["size"].as_f64()? as f32;
    let size = fonts::get(&font, false, false).map_or(line, |f| f.letters.em_for_line(line));
    let align = *[Align::Left, Align::Centre, Align::Right].get(usize::try_from(v["align"].as_u64()?).ok()?)?;
    let at = [v["x"].as_i64()? as f32, v["y"].as_i64()? as f32];
    let mut b = Block::new(at, Look { font, size, ink, ..Look::default() });
    b.rewrite(v["words"].as_str()?);
    b.gap = v["gap"].as_u64()? as f32;
    b.mend();
    // A block is held where its lines start, an old one always by its corner.
    layout::in_place(&mut b, |b| b.align = align);
    b.at = b.at.map(f32::round);
    Some(Lettering::of(b))
}

fn area_of(r: Rect) -> Area {
    Area { x: r.x, y: r.y, w: r.w, h: r.h }
}

/// The words of `b` as a picture as big as they are. None when nothing is inked.
pub fn image(b: &Block, smooth: bool) -> Option<Img> {
    /// The largest side of such a picture.
    const MOST: i32 = 8192;
    let t = Lettering::of(b.clone());
    let all = Area { x: -MOST / 2, y: -MOST / 2, w: MOST, h: MOST };
    let area = draw::area(&t, all);
    let mut d = draw::picture(&t, area, all);
    if !smooth {
        d.chunks_exact_mut(4).for_each(|p| p[3] = if p[3] >= 128 { 255 } else { 0 });
    }
    let img = Img { w: area.w, h: area.h, d };
    // The effects' room round the letters goes.
    let r = PixBuf::new(img.w, img.h, img.d.clone()).drawn_area()?;
    Some(super::super::ops::crop_rect(&img, r))
}

impl Stack {
    /// A new text or panel layer above the current one, made from `t`; undo removes it.
    pub fn add_text(&mut self, live: &mut PixBuf, t: TextLayer) {
        let all = live.full();
        let area = draw::area(&t, area_of(all));
        let mut whole = PixBuf::new(all.w, all.h, vec![0; (all.w * all.h * 4) as usize]);
        if !area.is_empty() {
            let img = Img { w: area.w, h: area.h, d: draw::picture(&t, area, area_of(all)) };
            whole.write_img(area.x, area.y, &img);
        }
        self.add(live, Some(whole.px), Some(t.title()));
        self.list[self.active].text = Some(t);
    }
    /// Gives the current text layer new settings and makes the part of its pixels they change again. `undo` makes it one
    /// undo step; the later changes of one edit (keystrokes, a dragged slider) pass false, so the history keeps one step
    /// for the whole edit; when that step is no longer the last one, a new one starts. Does nothing on a layer that is not
    /// a text layer, or whose pixels are locked. The settings it has already make all its pixels again, for a font that
    /// has arrived since.
    pub fn retext(&mut self, live: &mut PixBuf, mut t: TextLayer, undo: bool) {
        t.stale = false;
        let here = &self.list[self.active];
        let (uid, Some(old)) = (here.uid, here.text.clone().filter(|_| !here.lock_pixels)) else { return };
        let undo = undo || !matches!(self.history.last(), Some((Step::Text(u, _), _)) if *u == uid);
        // The words are the layer's pixels, never its mask.
        self.edit_mask(live, false);
        if undo {
            // Settle what came before, so this edit is its own step and Undo puts the old settings back with the
            // old pixels.
            self.track(true);
        }
        let all = area_of(live.full());
        let mut area = if old == t || old.stale {
            draw::area(&t, all).union(live.drawn_area().map(area_of).unwrap_or_default())
        } else {
            draw::changed(&old, &t, all)
        };
        if undo {
            // Pixels an older Kiln made from the same settings may lie a little further out.
            let most = old.blocks.iter().map(Block::size).fold(0.0, f32::max);
            area = if area.is_empty() { area } else { area.grown((most * 0.25) as i32).meet(all) };
        }
        let px = draw::picture(&t, area, all);
        live.replace_rect(Rect::new(area.x, area.y, area.w, area.h), &px, !undo);
        if !t.blank() {
            self.list[self.active].name = t.title();
        }
        self.list[self.active].text = Some(t.clone());
        if undo {
            self.push(Step::Text(uid, Box::new((old, t))));
        } else if let Some((Step::Text(_, pair), _)) = self.history.last_mut() {
            // It belongs to that step: its "after" settings follow.
            pair.1 = t;
        }
        self.resync();
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/text_layer/tests.rs"]
mod tests;
