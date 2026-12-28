//! A selection lifted off the layer and carried around: the piece, and the layer as it is with the piece taken out.
use super::buf::{PixBuf, Rect};
use super::lasso;
use super::ops::Img;
use std::sync::Arc;

/// A picked-up piece. `base` is the whole layer with the piece's source cleared (or left alone for a copy), so
/// moving the piece again puts back what was under it instead of cutting a new hole each time.
#[derive(Clone)]
pub struct Mv {
    pub sx: i32,
    pub sy: i32,
    pub fl: Img,
    pub shaped: Option<lasso::Shape>,
    pub base: Arc<Vec<u8>>,
    /// Where a piece that was cut out came from, and the layer there before: put down there again, it goes back
    /// exactly (its soft edge laid over what stayed would come out thinner). None for a copy.
    pub home: Option<(i32, i32, Arc<Img>)>,
    /// Where the layer now differs from `base`: the piece's place, or the whole canvas for a piece that wraps round.
    pub lies: Rect,
}

/// A lifted piece that stays floating after the drag ends, so the next drag carries it on.
pub struct Float {
    pub doc: u32,
    pub layer: usize,
    /// The layer's `version` when the drag ended: any other change to the layer drops the float.
    pub version: u64,
    pub at: Rect,
    pub mv: Mv,
}

impl Mv {
    pub fn lift(buf: &PixBuf, from: Rect, shaped: Option<lasso::Shape>, copy: bool) -> Mv {
        // Only what lies on the canvas is lifted, so the piece starts at the corner of that part.
        let (area, shaped) = match shaped {
            Some(shape) => match shape.clipped(buf.w, buf.h) {
                Some(shape) => (shape.area, Some(shape)),
                None => (Rect::new(from.x, from.y, 0, 0), None),
            },
            None => (from.clip(buf.w, buf.h), None),
        };
        let mut base = buf.px.clone();
        if !copy {
            for y in area.y..area.y + area.h {
                for x in area.x..area.x + area.w {
                    // The piece takes only the covered share of a soft edge: the rest stays, as when it is cleared.
                    let cover = shaped.as_ref().map_or(255, |s| s.cover(x, y));
                    if cover > 0 {
                        let i = ((y * buf.w + x) * 4) as usize;
                        base[i..i + 4].copy_from_slice(&lasso::left_behind(buf.get(x, y), cover));
                    }
                }
            }
        }
        let home = (!copy).then(|| (area.x, area.y, Arc::new(lasso::crop(buf, area, None))));
        Mv { sx: area.x, sy: area.y, fl: lasso::crop(buf, area, shaped.as_ref()), shaped, base: Arc::new(base), home, lies: area }
    }
}

/// Puts the layer back as `base` has it inside `area`.
pub fn restore(buf: &mut PixBuf, base: &[u8], area: Rect) {
    let area = area.clip(buf.w, buf.h);
    if area.is_empty() || base.len() != buf.px.len() {
        return;
    }
    buf.touch(area);
    for y in area.y..area.y + area.h {
        let i = ((y * buf.w + area.x) * 4) as usize;
        let n = (area.w * 4) as usize;
        buf.px[i..i + n].copy_from_slice(&base[i..i + n]);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/float/tests.rs"]
mod tests;
