//! Brush tips from other places: GIMP brush files (.gbr, and .gih with several frames), the clipboard or a selection
//! (a picture's pixels), and typed text. Written from the public GIMP brush file description (a big-endian header,
//! then the pixels), not from any program's code.

use super::model::Brush;
use super::settings::key;
use super::tips::{Mask, TIP_MAX};

/// One brush read from a .gbr file.
pub struct Gbr {
    pub name: String,
    /// Where the file says the stamps go, in percent of the brush size (0 when it does not say).
    pub spacing: u32,
    pub mask: Mask,
}

/// The most pixels one brush may have (a hostile file must not make a huge allocation).
const MAX_PIXELS: usize = 16 * 1024 * 1024;

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A .gbr at the start of `b` and how many bytes it took (a .gih holds several in a row).
fn gbr_at(b: &[u8]) -> Option<(Gbr, usize)> {
    let (head, version, w, h, depth) =
        (be32(b, 0)? as usize, be32(b, 4)?, be32(b, 8)? as usize, be32(b, 12)? as usize, be32(b, 16)? as usize);
    if !(1..=3).contains(&version) || w == 0 || h == 0 || !(1..=4).contains(&depth) || w.checked_mul(h)? > MAX_PIXELS {
        return None;
    }
    // Version 1 has the name right after the size fields; later ones add the "GIMP" tag and the spacing first.
    let (name_at, spacing) = if version == 1 { (20, 0) } else { (if b.get(20..24)? == b"GIMP" { 28 } else { return None }, be32(b, 24)?) };
    let name_bytes = b.get(name_at..head)?;
    let name = String::from_utf8_lossy(name_bytes.split(|c| *c == 0).next().unwrap_or_default()).trim().to_string();
    let end = head.checked_add(w * h * depth)?;
    let px = b.get(head..end)?;
    let a = px
        .chunks_exact(depth)
        .map(|p| match depth {
            // Grey brushes store ink as dark, so the mask is the other way round.
            1 => 255 - p[0],
            // Grey with see-through: the see-through is the shape.
            2 => p[1],
            // Colour without see-through: dark paints, like an opaque picture.
            3 => 255 - ((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as u8,
            _ => p[3],
        })
        .collect();
    Some((Gbr { name, spacing, mask: Mask { w, h, a } }, end))
}

/// A .gbr file. None if it is not one, or is cut short.
pub fn parse_gbr(b: &[u8]) -> Option<Gbr> {
    gbr_at(b).map(|(g, _)| g)
}

/// A .gih file: a name line, a line that starts with the number of frames, then that many .gbr files one after the
/// other. Returns the name and the frames.
pub fn parse_gih(b: &[u8]) -> Option<(String, Vec<Gbr>)> {
    let nl = |from: usize| b.get(from..)?.iter().position(|c| *c == b'\n').map(|i| from + i);
    let first = nl(0)?;
    let second = nl(first + 1)?;
    let name = String::from_utf8_lossy(&b[..first]).trim().to_string();
    let count: usize = String::from_utf8_lossy(&b[first + 1..second]).split_whitespace().next()?.parse().ok()?;
    if count == 0 || count > 256 {
        return None;
    }
    let mut at = second + 1;
    let mut frames = Vec::new();
    for _ in 0..count {
        let (g, used) = gbr_at(b.get(at..)?)?;
        frames.push(g);
        at += used;
    }
    Some((name, frames))
}

/// Typed words as a tip: the letters are the paint, on a box that fits them (the longest side `TIP_MAX`). None for
/// empty text or a font that does not load.
pub fn text_mask(words: &str) -> Option<Mask> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
    static FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");
    let words = words.trim();
    if words.is_empty() {
        return None;
    }
    let font = FontRef::try_from_slice(FONT).ok()?;
    let scale = PxScale::from(TIP_MAX as f32 / 2.0);
    let scaled = font.as_scaled(scale);
    let (mut x, mut prev, mut glyphs) = (0.0f32, None, Vec::new());
    for c in words.chars().filter(|c| !c.is_control()).take(40) {
        let id = font.glyph_id(c);
        if let Some(p) = prev {
            x += scaled.kern(p, id);
        }
        glyphs.push(id.with_scale_and_position(scale, point(x, scaled.ascent())));
        x += scaled.h_advance(id);
        prev = Some(id);
    }
    let (w, h) = ((x.ceil() as usize + 2).max(1), scaled.height().ceil() as usize + 2);
    let mut a = vec![0u8; w * h];
    for g in glyphs {
        if let Some(o) = font.outline_glyph(g) {
            let r = o.px_bounds();
            o.draw(|gx, gy, v| {
                let (px, py) = (r.min.x as i32 + gx as i32 + 1, r.min.y as i32 + gy as i32 + 1);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let i = py as usize * w + px as usize;
                    a[i] = a[i].max((v * 255.0) as u8);
                }
            });
        }
    }
    Some(Mask { w, h, a }.shrunk(TIP_MAX))
}

/// A tip file or picture as its frames: a .gih gives several, a .gbr or any picture one. None if unreadable.
pub fn read_tip(bytes: &[u8]) -> Option<Vec<Mask>> {
    if let Some((_, g)) = parse_gih(bytes) {
        return Some(g.into_iter().map(|g| g.mask).collect());
    }
    if let Some(g) = parse_gbr(bytes) {
        return Some(vec![g.mask]);
    }
    Mask::from_png(bytes).map(|m| vec![m])
}

/// The brush's tip from `frames` (one picture, or an animation, which also turns "Animated tip" on to one stamp
/// after another unless the brush already picked a way).
pub fn use_as_tip(b: &mut Brush, frames: &[Mask]) {
    let mut pngs = frames.iter().map(|m| m.tip_png()).filter(|p| !p.is_empty());
    let Some(first) = pngs.next() else { return };
    b.vals.set(key::TIP_KIND, 0.0);
    let pic = &mut b.pics[0];
    pic.builtin.clear();
    pic.png = first;
    pic.frames = pngs.collect();
    if !pic.frames.is_empty() && b.vals.pick(key::TIP_ANIM) == 0 {
        b.vals.set(key::TIP_ANIM, 1.0);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/tipfiles/tests.rs"]
pub(crate) mod tests;
