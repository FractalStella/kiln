//! Procreate brushes: a `.brush` is a zip with `Brush.archive` (the settings), `Shape.png` (the tip, white paints) and
//! `Grain.png`; a `.brushset` holds one such folder per brush, in the order `brushset.plist` gives. The names and
//! ranges of the settings are the ones Kiln's own writer of these files used (removed in UI plan 5.6); what each does
//! is from Procreate's handbook.

use super::MOST;
use super::bplist::Keyed;
use super::{Import, blank, fits, grain, picture_tip, pressed, round_tip, second_tip, set, set_dyn, switch};
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::{DIR, Dyn, Key, RAND, TILT, key};
use crate::gfx::brush::tips::Mask;
use crate::util::files::read_up_to;
use rayon::prelude::*;
use std::io::Cursor;

const SETTINGS: &str = "Brush.archive";
/// The most bytes of one of its files, and of all of them: a small zip can unpack to anything.
const FILE_MAX: u64 = 64 << 20;
const TOTAL_MAX: u64 = 1 << 30;

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

/// What the file holds of one brush.
#[derive(Default)]
struct Parts {
    settings: Option<Vec<u8>>,
    shape: Option<Vec<u8>>,
    grain: Option<Vec<u8>>,
}

/// None if this is no Procreate file.
pub fn read(file: &[u8]) -> Option<Import> {
    let mut z = zip::ZipArchive::new(Cursor::new(file)).ok()?;
    let names: Vec<String> = z.file_names().filter_map(|n| Some(n.ok()?.into_owned())).collect();
    // Every folder with settings is a brush, except `Sub01` inside one: that is its second brush.
    let mut folders: Vec<&str> =
        names.iter().filter_map(|n| n.strip_suffix(SETTINGS)).filter(|f| !in_second(f) && !f.starts_with("__MACOSX")).collect();
    if folders.is_empty() {
        return None;
    }
    let order = order(&mut z);
    folders.sort_by_key(|f| order.iter().position(|id| f.trim_end_matches('/').ends_with(id.as_str())).unwrap_or(usize::MAX));
    let left_out = folders.len().saturating_sub(MOST);
    let mut room = TOTAL_MAX;
    let parts: Vec<(Parts, Parts)> =
        folders.iter().take(MOST).map(|f| (load(&mut z, f, &mut room), load(&mut z, &format!("{f}Sub01/"), &mut room))).collect();
    let mut found = Import::of(parts.into_par_iter().map(|(first, second)| brush(&first, &second)).collect());
    found.unread += left_out;
    Some(found)
}

fn in_second(folder: &str) -> bool {
    folder
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .and_then(|f| f.strip_prefix("Sub"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

fn load(z: &mut Zip, folder: &str, room: &mut u64) -> Parts {
    let mut one = |name: &str| {
        let most = FILE_MAX.min(*room);
        let bytes = read_up_to(z.by_name(&format!("{folder}{name}")).ok()?, most).ok();
        // One that is too long was unpacked up to there too.
        *room -= bytes.as_ref().map_or(most, |b| b.len() as u64);
        bytes
    };
    Parts { settings: one(SETTINGS), shape: one("Shape.png"), grain: one("Grain.png") }
}

/// The folder names in the order the set shows its brushes; empty when the file does not say.
fn order(z: &mut Zip) -> Vec<String> {
    let Some(xml) = z.by_name("brushset.plist").ok().and_then(|f| read_up_to(f, FILE_MAX).ok()) else { return vec![] };
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let Some(xml) = std::str::from_utf8(&xml).ok() else { return vec![] };
    let Ok(doc) = roxmltree::Document::parse_with_options(xml, options) else { return vec![] };
    doc.descendants()
        .find(|n| n.has_tag_name("array"))
        .map(|a| a.children().filter_map(|n| n.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect())
        .unwrap_or_default()
}

/// A shape or grain as a mask: light paints, and see-through does not.
fn mask(png: &[u8], inverted: bool) -> Option<Mask> {
    crate::imgfmt::size_of(png).filter(|(w, h)| fits(*w as usize, *h as usize))?;
    let (w, h, px) = crate::imgfmt::decode_rgba(png)?;
    let a = px
        .chunks_exact(4)
        .map(|p| {
            let light = (u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) / 10;
            let light = if inverted { 255 - light } else { light };
            (light * u32::from(p[3]) / 255) as u8
        })
        .collect();
    (w > 0 && h > 0).then_some(Mask { w: w as usize, h: h as usize, a })
}

/// `Dyn::curve` that comes nearest to the curve's points: the bend that passes through its middle.
fn bend(points: Option<Vec<(f64, f64)>>) -> f32 {
    const HALF: f64 = 0.5;
    let Some(points) = points else { return 1.0 };
    let Some(((x0, y0), (x1, y1))) = points.windows(2).map(|w| (w[0], w[1])).find(|(a, b)| (a.0..=b.0).contains(&HALF) && b.0 > a.0) else {
        return 1.0;
    };
    let y = y0 + (y1 - y0) * (HALF - x0) / (x1 - x0);
    // A curve nearly flat at the top or bottom has no bend; these ends give about 0.07 and 4.3.
    (y.clamp(0.05, 0.95).ln() / HALF.ln()) as f32
}

/// Its numbers for the blend modes, in the order of Kiln's (`settings::BLENDS`, without the last two).
const BLENDS: [i64; 17] = [0, 19, 1, 10, 8, 4, 2, 9, 3, 11, 17, 12, 6, 15, 16, 13, 14];
/// The same for the texture modes (`settings::TEX_BLENDS`, up to Hard mix).
const GRAIN_BLENDS: [i64; 8] = [1, 7, 19, 11, 9, 10, 8, 20];
/// And for the second tip ("dual_blend").
const DUAL_BLENDS: [i64; 7] = [1, 19, 11, 9, 10, 8, 20];

fn choose(b: &mut Brush, id: Key, modes: &[i64], number: Option<f64>) -> bool {
    let found = number.and_then(|n| modes.iter().position(|m| *m == n.round() as i64));
    if let Some(i) = found {
        b.vals.set(id, i as f32);
    }
    found.is_some()
}

fn brush(parts: &Parts, second: &Parts) -> Option<Brush> {
    let s = Keyed::open(parts.settings.as_deref()?)?;
    let n = |name: &str| s.number(name).unwrap_or(0.0);
    let on = |name: &str| n(name) >= 0.5;
    let or = |name: &str, default: f64| s.number(name).unwrap_or(default);
    let mut b = blank(&s.text("name").unwrap_or_default(), "Brush");
    let b = &mut b;
    b.author = s.text("authorName").unwrap_or_default();

    // The tip, or a round one: a brush made with one of Procreate's own pictures only names it.
    match parts.shape.as_deref().and_then(|p| mask(p, on("shapeInverted"))) {
        Some(m) => picture_tip(b, &m),
        None => {
            const SOFT: f64 = 80.0;
            round_tip(b, SOFT);
            b.note = "Imported: the file has no tip picture, so the tip is round".into();
        }
    }
    let size = size_of(&s);
    set(b, key::SIZE, size);
    set(b, key::ROUNDNESS, or("shapeRoundness", 1.0) * 100.0);
    // Turned with the line, with the pen's lean, or by chance (its Scatter turns stamps, it does not spread them).
    // Its slider runs to 2 in the file.
    let chance = (n("shapeScatter") / 2.0).clamp(0.0, 1.0);
    let mut turn = Dyn { jitter: chance as f32, ..Dyn::default() };
    if n("shapeRotation").abs() >= 0.5 {
        turn.src |= DIR;
    }
    if on("shapeAzimuth") {
        turn.src |= TILT;
    }
    if chance > 0.02 {
        turn.src |= RAND;
    }
    set_dyn(b, key::ANGLE_DYN, turn);

    // The stroke. A gap of 0 is its smallest, which would only cost time here.
    const LEAST_GAP: f64 = 3.0;
    set(b, key::SPACING, (n("plotSpacing") * 100.0).max(LEAST_GAP));
    set(b, key::SCATTER, n("plotJitter") * 100.0);
    set(b, key::COUNT, (1.0 + n("shapeCount") * 15.0).round());
    set(b, key::COUNT_JITTER, n("shapeCountJitter") * 100.0);
    set(b, key::STABILIZE, n("plotSmoothing") * 100.0);
    let (thin, faint) = (n("pencilTaperSize") > 0.0, n("pencilTaperOpacity") > 0.0);
    if thin || faint {
        set(b, key::TAPER_START, n("pencilTaperStartLength") * 100.0);
        set(b, key::TAPER_END, n("pencilTaperEndLength") * 100.0);
        switch(b, key::TAPER_SIZE, thin);
        switch(b, key::TAPER_OPACITY, faint);
    }

    // The pen. What tilt and speed do is left out: a mouse or an upright pen would draw next to nothing.
    let size_curve = bend(s.curve("dynamicsPressureSizeCurve"));
    set_dyn(b, key::SIZE_DYN, pressed(n("dynamicsPressureSize"), size_curve, n("dynamicsJitterSize")));
    let opacity_curve = bend(s.curve("dynamicsPressureOpacityCurve"));
    set_dyn(b, key::OPACITY_DYN, pressed(n("dynamicsPressureOpacity"), opacity_curve, n("dynamicsJitterOpacity")));
    let flow_curve = bend(s.curve("dynamicsPressureTransferModulationCurve"));
    set_dyn(b, key::FLOW_DYN, pressed(n("dynamicsPressureOpacityTransfer"), flow_curve, 0.0));
    set(b, key::FLOW, or("dynamicsGlazedFlow", 1.0) * 100.0);
    if n("paintOpacity") > 0.0 {
        set(b, key::OPACITY, n("paintOpacity") * 100.0);
    }

    // The colour.
    choose(b, key::BLEND, &BLENDS, s.number("extendedBlend").or(s.number("blendMode")));
    set(b, key::HUE_JIT, n("dynamicsJitterHue") * 100.0);
    set(b, key::SAT_JIT, n("dynamicsJitterSaturation") * 100.0);
    set(b, key::BRI_JIT, n("dynamicsJitterLightness") * 100.0);
    set_dyn(b, key::FGBG_DYN, pressed(n("dynamicsPressureSecondaryColor"), 1.0, n("jitterSecondary")));
    if n("dynamicsMix") > 0.02 {
        switch(b, key::MIX_ON, true);
        set(b, key::PAINT_AMOUNT, (1.0 - n("dynamicsMix")) * 100.0);
    }
    if n("wetEdgesAmount") > 0.02 {
        switch(b, key::WC_ON, true);
        set(b, key::WC_OPACITY, n("wetEdgesAmount") * 100.0);
        set(b, key::WC_DARK, n("burntEdgesAmount") * 100.0);
    }

    let depth = or("grainDepth", 1.0);
    if depth > 0.0 {
        if let Some(m) = parts.grain.as_deref().and_then(|p| mask(p, false)) {
            grain(b, &m, or("textureScale", 1.0) * 100.0);
            set(b, key::GRAIN_DEPTH, depth * 100.0);
            let least = n("grainDepthMinimum").clamp(0.0, 1.0) as f32;
            set_dyn(b, key::GRAIN_DEPTH_DYN, Dyn { min: least, ..pressed(0.0, 1.0, n("grainDepthJitter")) });
            // At full Movement the grain rolls along like paper under the stroke; near 0 it goes with the stamp.
            let moving = or("textureMovement", 1.0) < 0.5;
            switch(b, key::GRAIN_MOVING, moving);
            switch(b, key::GRAIN_TURN, moving && n("textureRotation").abs() >= 0.5);
            switch(b, key::GRAIN_INVERT, on("textureInverted"));
            set(b, key::GRAIN_BRIGHTNESS, n("textureBrightness") * 150.0);
            set(b, key::GRAIN_CONTRAST, n("textureContrast") * 100.0);
            choose(b, key::GRAIN_BLEND, &GRAIN_BLENDS, s.number("grainBlendMode"));
        }
    }

    // The second brush of a dual one, where it cuts into the first as Kiln's does (its other modes paint beside it).
    if let (Some(two), Some(m)) = (second.settings.as_deref().and_then(Keyed::open), second.shape.as_deref()) {
        let mode = s.number("dualBlendMode");
        let cuts = mode.is_some_and(|m| DUAL_BLENDS.contains(&(m.round() as i64)));
        if let (true, Some(m)) = (cuts, mask(m, two.number("shapeInverted") == Some(1.0))) {
            choose(b, key::DUAL_BLEND, &DUAL_BLENDS, mode);
            second_tip(b, &m);
            switch(b, key::DUAL_ON, true);
            set(b, key::DUAL_SIZE, size_of(&two));
            set(b, key::DUAL_SPACING, (two.number("plotSpacing").unwrap_or(0.0) * 100.0).max(LEAST_GAP));
            set(b, key::DUAL_SCATTER, two.number("plotJitter").unwrap_or(0.0) * 100.0);
        }
    }
    Some(std::mem::take(b))
}

/// The size in pixels: where the size slider was left, of the largest size the brush allows. An estimate, as Procreate
/// ties sizes to the canvas.
fn size_of(s: &Keyed) -> f64 {
    /// A brush at full size with the slider at its end.
    const FULL: f64 = 1000.0;
    let (slider, most) = (s.number("paintSize").unwrap_or(0.0), s.number("maxSize").unwrap_or(1.0));
    // A slider left at 0, or never moved, says nothing.
    let slider = if slider > 0.0 { slider } else { 0.25 };
    (slider * most * FULL).max(2.0)
}
