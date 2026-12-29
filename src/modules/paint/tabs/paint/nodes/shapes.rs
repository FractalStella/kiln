//! The nodes that lay pictures together, move and frame them, draw along the edge of a shape, take channels apart, and
//! make plain colours, gradients and patterns.
use super::super::adjust;
use super::super::buf::Rect;
use super::super::gradient::{Ramp, Shape, param};
use super::super::lasso;
use super::super::layers::{BlendSpace, Effects, FILL_KINDS, Fill, FillKind, effects_under, filled, mix};
use super::super::ops::{self, Img};
use super::masks::{Join, Mask, of_shape};
use super::specs::MAX_SIDE;
use rayon::prelude::*;
use std::sync::Arc;

/// Pixels worked on in one go.
const PIECE: usize = 4096;
/// With sharp pixels a line has those that it covers at least this much: beside a straight edge, not round a corner.
const SHARP: u8 = 192;
const GRADIENTS: [Shape; 3] = [Shape::Linear, Shape::Radial, Shape::Diamond];

fn cover(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// `top` of each pixel laid over `under`.
fn laid(mut under: Img, top: impl Fn(usize) -> [u8; 4] + Sync) -> Img {
    under.d.par_chunks_exact_mut(4).with_min_len(PIECE).enumerate().for_each(|(i, p)| {
        p.copy_from_slice(&mix([p[0], p[1], p[2], p[3]], top(i), 1.0, 0, BlendSpace::Gamma));
    });
    under
}

fn pixel(img: &Img, i: usize) -> [u8; 4] {
    img.d[i * 4..].first_chunk().copied().unwrap_or_default()
}

/// `upper` in the middle of `lower`, in blend `mode` (a place in `layers::MODES`), where the mask shows.
pub(super) fn blend(mut lower: Img, upper: &Img, mask: Option<Mask>, mode: u8, opacity: f32) -> Img {
    let upper = ops::crop_pad(upper, lower.w, lower.h, 1, 1);
    let mask = mask.map(|m| m.fitted(lower.w, lower.h));
    lower.d.par_chunks_exact_mut(4).with_min_len(PIECE).enumerate().for_each(|(i, p)| {
        let shown = mask.as_ref().map_or(1.0, |m| f32::from(m.d.get(i).copied().unwrap_or(0)) / 255.0);
        p.copy_from_slice(&mix([p[0], p[1], p[2], p[3]], pixel(&upper, i), opacity * shown, mode, BlendSpace::Gamma));
    });
    lower
}

/// How Transform moves a picture: `turn` is in degrees, clockwise.
pub(super) struct Moved {
    pub by: [f32; 2],
    pub scale: f32,
    pub turn: f32,
    pub flip: [bool; 2],
    pub smooth: bool,
}

/// The picture moved round its middle, on a canvas of the same size.
pub(super) fn transform(img: &Img, how: &Moved) -> Img {
    let (w, h) = (img.w as f32, img.h as f32);
    let (sin, cos) = how.turn.to_radians().sin_cos();
    let side = |flip: bool| if flip { -how.scale } else { how.scale };
    let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| {
        let (x, y) = ((x - w / 2.0) * side(how.flip[0]), (y - h / 2.0) * side(how.flip[1]));
        (x * cos - y * sin + w / 2.0 + how.by[0], x * sin + y * cos + h / 2.0 + how.by[1])
    });
    let (made, x, y) = lasso::warp(img, corners, how.smooth, (img.w, img.h));
    let mut out = Img::new(img.w, img.h);
    adjust::put(&mut out, x, y, &made);
    out
}

pub(super) fn resize(img: &Img, scale: f32, smooth: bool) -> Img {
    let scale = scale.min(MAX_SIDE / img.w.max(img.h).max(1) as f32);
    let [w, h] = [img.w, img.h].map(|v| ((v as f32 * scale).round() as i32).max(1));
    if smooth { ops::resize_bicubic(img, w, h) } else { ops::resize_nearest(img, w, h) }
}

/// The part `[x, y, w, h]` of a picture with `space` clear pixels round it.
pub(super) fn framed(img: &Img, [x, y, w, h]: [u32; 4], space: i32) -> Img {
    let kept = ops::crop_rect(img, Rect::new(x as i32, y as i32, w as i32, h as i32));
    ops::crop_pad(&kept, kept.w + space * 2, kept.h + space * 2, 1, 1)
}

/// The picture so many times across and down, or as often as there is room.
pub(super) fn repeat(img: &Img, times: [i32; 2]) -> Img {
    let fits = |n: i32, side: i32| n.min(MAX_SIDE as i32 / side.max(1)).max(1);
    let (across, down) = (fits(times[0], img.w), fits(times[1], img.h));
    let row = img.w.max(1) as usize * 4;
    let once: Vec<u8> = img.d.chunks_exact(row).flat_map(|r| r.repeat(across as usize)).collect();
    Img { w: img.w * across, h: img.h * down, d: once.repeat(down as usize) }
}

/// A line `width` wide along the edge of the shape in a picture.
pub(super) fn outline(img: &Img, inside: bool, [r, g, b]: [u8; 3], width: f32, sharp: bool) -> Img {
    let shape = of_shape(img);
    let line = if inside { shape.joined(&[shape.grown(-width, 0.0)], Join::TakeAway) } else { shape.grown(width, 0.0) };
    let line = if sharp { line.mapped(|v| if v >= SHARP { 255 } else { 0 }) } else { line };
    let ink = |i: usize| [r, g, b, line.d[i]];
    if inside {
        return laid(img.clone(), ink);
    }
    let under = Img { w: img.w, h: img.h, d: (0..line.d.len()).flat_map(ink).collect() };
    laid(under, |i| pixel(img, i))
}

/// The shadow of the shape in a picture, moved `by` and blurred, under the picture or `alone`.
pub(super) fn shadow(img: &Img, [r, g, b]: [u8; 3], by: [i32; 2], blur: u32, opacity: f32, alone: bool) -> Img {
    let mut fx = Effects::default();
    fx.shadow.on = true;
    fx.shadow.colour = [r, g, b, cover(opacity)];
    (fx.shadow.dx, fx.shadow.dy, fx.shadow.blur) = (by[0], by[1], blur);
    let under = Img { w: img.w, h: img.h, d: effects_under(&fx, &of_shape(img).d, img.w as usize, img.h as usize) };
    if alone { under } else { laid(under, |i| pixel(img, i)) }
}

/// The mask moved by whole pixels; past its edge the last pixel goes on.
fn shifted(m: &Mask, by: [i32; 2]) -> Mask {
    let at = |x: i32, y: i32| m.d[((y - by[1]).max(0).min(m.h - 1) * m.w + (x - by[0]).max(0).min(m.w - 1)) as usize];
    m.with((0..m.h).flat_map(|y| (0..m.w).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect())
}

/// Light on the side of the shape that faces it. `from` is where it comes from, in degrees anticlockwise from the right.
pub(super) fn rim_light(img: &Img, [r, g, b]: [u8; 3], from: f32, [width, soft]: [f32; 2], opacity: f32) -> Img {
    let shape = of_shape(img);
    let (sin, cos) = from.to_radians().sin_cos();
    let away = [-cos * width, sin * width].map(|v| v.round() as i32);
    let edge = shape.joined(&[shifted(&shape, away)], Join::TakeAway).grown(0.0, soft).joined(&[shape], Join::Overlap);
    laid(img.clone(), |i| [r, g, b, cover(f32::from(edge.d[i]) / 255.0 * opacity)])
}

/// Red, green, blue and alpha, each as a mask.
pub(super) fn channels(img: &Img) -> [Mask; 4] {
    [0, 1, 2, 3].map(|k| Mask { w: img.w, h: img.h, d: Arc::new(img.d.iter().skip(k).step_by(4).copied().collect()) })
}

/// A picture of the masks for red, green, blue and alpha, as large as the first there is. A missing colour is black, and
/// without alpha the picture is solid.
pub(super) fn joined(masks: [Option<Mask>; 4]) -> Option<Img> {
    let (w, h) = masks.iter().flatten().next().map(|m| (m.w, m.h))?;
    let fitted = masks.map(|m| m.map(|m| m.fitted(w, h)));
    let of = |k: usize, i: usize| fitted[k].as_ref().map_or(if k == 3 { 255 } else { 0 }, |m| m.d[i]);
    Some(Img { w, h, d: (0..(w * h) as usize).flat_map(|i| [0, 1, 2, 3].map(|k| of(k, i))).collect() })
}

fn whole(size: [f32; 2]) -> (i32, i32) {
    ((size[0] as i32).max(1), (size[1] as i32).max(1))
}

/// Pattern `n` of the fill layers' after the solid colour, or that one.
pub(super) fn pattern(n: Option<usize>, [ink, paper]: [[u8; 4]; 2], cell: u32, size: [f32; 2]) -> Img {
    let kind = n.map_or(FillKind::Solid, |n| FILL_KINDS.get(n + 1).copied().unwrap_or(FillKind::Checker));
    let (w, h) = whole(size);
    Img { w, h, d: filled(&Fill { kind, ink, paper, cell, at: [0, 0] }, w, h) }
}

/// One colour into another over the whole picture, `turn` degrees clockwise from left to right; the others go outwards
/// from the middle.
pub(super) fn gradient(shape: usize, [from, to]: [[u8; 3]; 2], turn: f32, size: [f32; 2]) -> Img {
    let (w, h) = whole(size);
    let shape = GRADIENTS.get(shape).copied().unwrap_or(GRADIENTS[0]);
    let (sin, cos) = turn.to_radians().sin_cos();
    let straight = shape == Shape::Linear;
    let long = if straight { w as f32 * cos.abs() + h as f32 * sin.abs() } else { w.max(h) as f32 / 2.0 };
    let way = (cos * long, sin * long);
    // Straight, it starts at the edge.
    let start = if straight { 0.5 } else { 0.0 };
    let from_start = (w as f32 / 2.0 - way.0 * start, h as f32 / 2.0 - way.1 * start);
    let ramp = Ramp::new(&crate::ui::gradient::two(from, to));
    let mut img = Img::new(w, h);
    img.d.par_chunks_mut(w as usize * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let at = (x as f32 + 0.5 - from_start.0, y as f32 + 0.5 - from_start.1);
            p.copy_from_slice(&ramp.at(param(shape, way, at), 0.0));
        }
    });
    img
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/shapes/tests.rs"]
mod tests;
