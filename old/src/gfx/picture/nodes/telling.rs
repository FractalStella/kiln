//! What the nodes that only tell something work out: main colours, steps of a colour, how close canvases are, the check
//! views, and what is wrong with a booklet before it is printed.
use super::super::ops::{self, Img};
use super::{Finding, Made, Matched, Pic, Shares};
use crate::gfx::booklet::pages::{self, Role};
use crate::util::color::{BlendSpace, apart, luma, main_colours_by_share, srgb_to_linear, value_of};

/// The colours compared between canvases.
pub(super) const MATCHED: usize = 6;
/// Colours further apart than this do not match at all.
const FAR: f32 = 0.35;
/// How far towards white and black the outer steps of a ramp go.
pub(super) const RAMP: [f32; 5] = [0.6, 0.3, 0.0, -0.3, -0.6];
/// The edges between the three tones, as grey from 0 to 255: a third and two thirds of the way up in lightness (CIELAB
/// L* 33 and 67), which is where the eye puts them.
const TONE_EDGES: [u8; 2] = [79, 162];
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
    Silhouette,
    Saturation,
}

pub(super) const LOOKS: [Look; 6] = [Look::Grey, Look::Tones, Look::Mirrored, Look::Blurred, Look::Silhouette, Look::Saturation];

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

pub(super) fn check(mut seen: Img, look: Look) -> Made {
    let mut shares = None;
    match look {
        Look::Grey | Look::Tones => {
            let mut counts = [0usize; 3];
            for p in seen.d.chunks_exact_mut(4) {
                let mut v = value_of([p[0], p[1], p[2]]);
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
        Look::Silhouette => {
            if seen.d.chunks_exact(4).all(|p| p[3] == 255) {
                return Made::Facts(vec!["Nothing here is see-through".into(), "Join a picture with a see-through background".into()]);
            }
            // The shape in black on white paper.
            for p in seen.d.chunks_exact_mut(4) {
                let v = 255 - p[3];
                p.copy_from_slice(&[v, v, v, 255]);
            }
        }
        // White is the most colourful, black is no colour at all. The spread of the channels, not HSL or HSV saturation,
        // which call a nearly black colour as vivid as a bright one.
        Look::Saturation => {
            for p in seen.d.chunks_exact_mut(4) {
                let v = p[..3].iter().max().zip(p[..3].iter().min()).map_or(0, |(hi, lo)| hi - lo);
                p[..3].fill(v);
            }
        }
    }
    Made::Picture(seen, shares)
}

/// How a picture looks to someone who tells some colours apart badly: red-green (weak green, then weak red) and
/// blue-yellow, each at full strength. The matrices are those of Machado, Oliveira and Fernandes, "A Physiologically-based
/// Model for Simulation of Color Vision Deficiency" (2009), for linear light.
const COLOUR_BLIND: [[[f32; 3]; 3]; 3] = [
    [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
    [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
    [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
];

pub(super) fn colour_blind(mut seen: Img, kind: usize) -> Made {
    let m = COLOUR_BLIND[kind.min(COLOUR_BLIND.len() - 1)];
    for p in seen.d.chunks_exact_mut(4) {
        let lit = [p[0], p[1], p[2]].map(|v| srgb_to_linear(f32::from(v) / 255.0));
        for (out, row) in p.iter_mut().zip(m) {
            *out = BlendSpace::Linear.encode(row[0] * lit[0] + row[1] * lit[1] + row[2] * lit[2]);
        }
    }
    Made::Picture(seen, None)
}

/// Colours are counted up to this many.
const MOST_COLOURS: usize = 100_000;

/// A picture's size, print size, colours and see-through part.
pub(super) fn info(p: &Pic) -> Made {
    use crate::util::text::pl;
    let (w, h) = (p.w, p.h);
    let centimetres = |pixels: u32| pixels as f32 / p.dpi.max(1) as f32 * 2.54;
    let mut colours = std::collections::HashSet::new();
    let mut clear = 0usize;
    for q in p.rgba.as_chunks::<4>().0 {
        if q[3] < 255 {
            clear += 1;
        }
        if q[3] > 0 && colours.len() <= MOST_COLOURS {
            colours.insert([q[0], q[1], q[2]]);
        }
    }
    let colours = match colours.len() {
        n if n > MOST_COLOURS => format!("Over {MOST_COLOURS} colours"),
        n => pl(format!("{n} colour(s)")),
    };
    let part = clear as f32 / (w as f32 * h as f32).max(1.0) * 100.0;
    let see_through = match clear {
        0 => "Nothing see-through".to_string(),
        _ if part < 1.0 => "Under 1% see-through".to_string(),
        _ => format!("{part:.0}% see-through"),
    };
    // Old graphics cards and some texture compression want both sides to be powers of two.
    let power = if w.is_power_of_two() && h.is_power_of_two() { "Power-of-two size" } else { "Not a power-of-two size" };
    Made::Facts(vec![
        format!("{w} × {h} pixels"),
        format!("{:.1} × {:.1} cm at {} dpi", centimetres(w), centimetres(h), p.dpi),
        colours,
        see_through,
        power.to_string(),
    ])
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
