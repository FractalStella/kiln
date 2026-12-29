//! What the nodes that only tell something work out: main colours, steps of a colour, how close canvases are, the check
//! views, and what is wrong with a booklet before it is printed.
use super::super::ops::{self, Img};
use super::{Finding, Made, Matched, Pic, Shares};
use crate::gfx::booklet::pages::{self, Role};
use crate::util::color::{apart, luma, main_colours_by_share};

/// The colours compared between canvases.
pub(super) const MATCHED: usize = 6;
/// Colours further apart than this do not match at all.
const FAR: f32 = 0.35;
/// How far towards white and black the outer steps of a ramp go.
pub(super) const RAMP: [f32; 5] = [0.6, 0.3, 0.0, -0.3, -0.6];
/// The edges between the three tones, as grey from 0 to 255.
const TONE_EDGES: [u8; 2] = [85, 170];
pub(super) const TONES: [u8; 3] = [40, 128, 225];
/// The blur of a picture seen through half-closed eyes, as a part of its longer side.
const BLUR: f32 = 0.02;
/// What a print shop asks for as a rule.
const PRINT_DPI: u32 = 300;
/// A page counts as blank when no pixel is further than this from the first one.
const BLANK_WITHIN: u8 = 3;

/// How a Check view node shows its picture, in the order its setting lists them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Grey,
    Tones,
    Mirrored,
    Blurred,
}

pub(super) const LOOKS: [Look; 4] = [Look::Grey, Look::Tones, Look::Mirrored, Look::Blurred];

/// How close every canvas's colours are to those of the first.
pub(super) fn match_all(pictures: &[&Pic]) -> Option<Vec<Matched>> {
    let all: Vec<(String, Shares)> = pictures.iter().map(|p| (p.name.clone(), main_colours_by_share(&p.small().d, MATCHED))).collect();
    let first = all.first().filter(|_| all.len() > 1)?.1.clone();
    Some(all.into_iter().map(|(name, colours)| Matched { name, close: closeness(&first, &colours), colours }).collect())
}

/// The main colours of several pictures, each picture counting the same whatever its size.
pub(super) fn together(pictures: &[Img], n: usize) -> Option<Shares> {
    if pictures.is_empty() {
        return None;
    }
    if let [one] = pictures {
        return Some(main_colours_by_share(&one.d, n));
    }
    let least = pictures.iter().map(|p| p.d.len() / 4).min().unwrap_or(1).max(1);
    let mut all = Vec::with_capacity(least * 4 * pictures.len());
    for p in pictures {
        let count = p.d.len() / 4;
        for k in 0..least {
            all.extend_from_slice(&p.d[k * count / least * 4..][..4]);
        }
    }
    Some(main_colours_by_share(&all, n))
}

/// A colour's steps, light to dark, with the colour itself in the middle.
pub(super) fn ramp(c: [u8; 3]) -> Vec<[u8; 3]> {
    RAMP.iter()
        .map(|by| {
            let end = if *by > 0.0 { 255.0 } else { 0.0 };
            c.map(|v| (f32::from(v) + (end - f32::from(v)) * by.abs()).round() as u8)
        })
        .collect()
}

/// How close two canvases' colours are, from 0 to 1: every colour looks for its nearest on the other side, and counts for as
/// much of the picture as it takes.
fn closeness(a: &Shares, b: &Shares) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let one_way = |from: &Shares, to: &Shares| -> f32 {
        let far = |c: [u8; 3]| to.iter().map(|t| apart(t.0, c)).fold(f32::MAX, f32::min);
        from.iter().map(|(c, share)| share * (1.0 - (far(*c) / FAR).min(1.0))).sum::<f32>()
            / from.iter().map(|c| c.1).sum::<f32>().max(f32::EPSILON)
    };
    (one_way(a, b) + one_way(b, a)) * 0.5
}

pub(super) fn light([r, g, b]: [u8; 3]) -> f32 {
    luma([r, g, b].map(|v| f32::from(v) / 255.0))
}

/// Gives every pixel a colour of `palette`: the nearest, or the one at its lightness with the palette ordered from dark
/// to light.
pub(super) fn recolour(img: &mut Img, palette: &[[u8; 3]], by_light: bool) {
    use rayon::prelude::*;
    if !by_light || palette.is_empty() {
        return ops::quantize_palette(img, palette);
    }
    let mut ordered = palette.to_vec();
    ordered.sort_by(|a, b| light(*a).total_cmp(&light(*b)));
    img.d.par_chunks_mut(4).with_min_len(4096).for_each(|p| {
        let at = (light([p[0], p[1], p[2]]) * ordered.len() as f32) as usize;
        p[..3].copy_from_slice(&ordered[at.min(ordered.len() - 1)]);
    });
}

pub(super) fn check(mut seen: Img, look: Look) -> Made {
    let mut shares = None;
    match look {
        Look::Grey | Look::Tones => {
            let mut counts = [0usize; 3];
            for p in seen.d.chunks_exact_mut(4) {
                let mut v = (light([p[0], p[1], p[2]]) * 255.0).round() as u8;
                if look == Look::Tones {
                    let tone = TONE_EDGES.iter().filter(|e| v >= **e).count();
                    counts[tone] += usize::from(p[3] > 0);
                    v = TONES[tone];
                }
                p[..3].fill(v);
            }
            let all = counts.iter().sum::<usize>().max(1) as f32;
            shares = (look == Look::Tones).then(|| counts.map(|c| c as f32 / all));
        }
        Look::Mirrored => {
            for row in seen.d.chunks_exact_mut(seen.w.max(1) as usize * 4) {
                let (pixels, _) = row.as_chunks_mut::<4>();
                pixels.reverse();
            }
        }
        Look::Blurred => {
            let radius = seen.w.max(seen.h) as f32 * BLUR;
            ops::blur(&mut seen, radius);
        }
    }
    Made::Picture(seen, shares)
}

fn blank(p: &Pic) -> bool {
    let Some(first) = p.rgba.first_chunk::<4>() else { return true };
    p.rgba.chunks_exact(4).all(|q| q.iter().zip(first).all(|(a, b)| a.abs_diff(*b) <= BLANK_WITHIN))
}

pub(super) fn print_check(book: &[&Pic]) -> Option<Vec<Finding>> {
    use crate::util::text::pl;
    let first = book.iter().find(|p| p.role != Role::Double).or(book.first())?;
    let mut out = vec![];
    let mut say = |good: bool, text: String| out.push(Finding { good, text });
    let roles: Vec<Role> = book.iter().map(|p| p.role).collect();
    let (faces, blanks) = (pages::faces(&roles).len(), pages::blanks_added(&roles));
    match blanks {
        0 => say(true, pl(format!("{faces} page(s) on {} sheet(s)", faces / 4))),
        n => say(false, pl(format!("{n} blank page(s) added to fill {faces}"))),
    }
    let single = |p: &Pic| (if p.role == Role::Double { p.w / 2 } else { p.w }, p.h);
    match book.iter().filter(|p| single(p) != single(first)).count() {
        0 => say(true, format!("All pages are {} × {}", single(first).0, first.h)),
        n => say(false, pl(format!("{n} canvas(es) differ in size from {}", first.name))),
    }
    let low = book.iter().map(|p| p.dpi).min().unwrap_or(PRINT_DPI);
    say(low >= PRINT_DPI, if low >= PRINT_DPI { format!("{low} dpi") } else { format!("{low} dpi, print asks for {PRINT_DPI}") });
    for (role, name) in [(Role::Cover, "cover"), (Role::BackCover, "back cover")] {
        if !roles.contains(&role) {
            say(false, format!("No {name}"));
        }
    }
    let empty: Vec<&str> = book.iter().filter(|p| blank(p)).map(|p| p.name.as_str()).collect();
    match empty.as_slice() {
        [] => {}
        [one] => say(false, format!("{one} is blank")),
        [one, more @ ..] => say(false, format!("{one} and {} more are blank", more.len())),
    }
    Some(out)
}
