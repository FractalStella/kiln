//! Photoshop brushes (`.abr`). Files since Photoshop 7 (versions 6 to 10) are sections: `samp` the tips, `patt` the
//! textures and `desc` the settings, as a descriptor like the ones in a PSD; versions 1 and 2 are a plain list of tips.
//! Adobe describes the descriptor and pattern layouts in its PSD specification; the rest is from Kiln's own writer of
//! these files (removed in UI plan 5.6), checked against ag-psd's reader (MIT), whose code is not used here.

use super::{Import, MOST, blank, fits, grain, picture_tip, round_tip, second_tip, set, set_dyn, switch};
use crate::formats::import::psd::decode_plane;
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::{DIR, Dyn, FADE, Key, PRESS, RAND, TILT, key};
use crate::gfx::brush::tips::Mask;
use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use std::collections::HashMap;

/// How deep a descriptor may hold others, so a hostile file cannot use up the stack.
const DEPTH_MAX: usize = 24;

struct Bytes<'a> {
    b: &'a [u8],
}
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, rest) = self.b.split_at_checked(n).context("the file ends too soon")?;
        self.b = rest;
        Ok(a)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into()?)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.array()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }
    fn f64(&mut self) -> Result<f64> {
        Ok(f64::from_be_bytes(self.array()?))
    }
    /// A length, then that many bytes; what follows starts at a multiple of 4.
    fn padded(&mut self) -> Result<Bytes<'a>> {
        let n = self.u32()? as usize;
        let b = self.take(n)?;
        // The last one may go without its padding.
        self.b = self.b.get(n.wrapping_neg() % 4..).unwrap_or_default();
        Ok(Bytes { b })
    }
    /// A text in UTF-16 with its length first, up to its closing zero.
    fn text(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        let units: Vec<u16> = self
            .take(n.checked_mul(2).context("a text too long")?)?
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        Ok(String::from_utf16_lossy(&units))
    }
    /// An id: a length and that many letters, or 0 and four letters.
    fn id(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.take(if n == 0 { 4 } else { n })?).into_owned())
    }
    /// A text with one byte of length first.
    fn short_text(&mut self) -> Result<String> {
        let n = usize::from(self.u8()?);
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

/// A value of a descriptor.
#[derive(Debug)]
enum Value {
    Object(Object),
    List(Vec<Value>),
    Number(f64),
    Text(String),
    /// A choice by its id.
    Choice(String),
    Other,
}
#[derive(Debug, Default)]
struct Object {
    class: String,
    fields: HashMap<String, Value>,
}
impl Object {
    fn read(r: &mut Bytes, depth: usize) -> Result<Object> {
        r.text()?;
        let class = r.id()?;
        let mut fields = HashMap::new();
        for _ in 0..r.u32()? {
            let name = r.id()?;
            fields.insert(name, Value::read(r, depth + 1)?);
        }
        Ok(Object { class, fields })
    }
    fn number(&self, name: &str) -> Option<f64> {
        if let Value::Number(n) = self.fields.get(name)? { n.is_finite().then_some(*n) } else { None }
    }
    fn or(&self, name: &str, default: f64) -> f64 {
        self.number(name).unwrap_or(default)
    }
    fn on(&self, name: &str) -> bool {
        self.or(name, 0.0) != 0.0
    }
    fn text(&self, name: &str) -> Option<&str> {
        if let Value::Text(t) = self.fields.get(name)? { Some(t) } else { None }
    }
    fn choice(&self, name: &str) -> &str {
        if let Some(Value::Choice(t)) = self.fields.get(name) { t.trim_end() } else { "" }
    }
    fn object(&self, name: &str) -> Option<&Object> {
        if let Value::Object(o) = self.fields.get(name)? { Some(o) } else { None }
    }
}
impl Value {
    fn read(r: &mut Bytes, depth: usize) -> Result<Value> {
        if depth > DEPTH_MAX {
            bail!("settings nested too deep");
        }
        Ok(match &r.array::<4>()? {
            b"Objc" | b"GlbO" => Value::Object(Object::read(r, depth)?),
            b"VlLs" => {
                let n = r.u32()?;
                // Grows as it reads: the count comes from the file.
                let mut list = vec![];
                for _ in 0..n {
                    list.push(Value::read(r, depth + 1)?);
                }
                Value::List(list)
            }
            b"doub" => Value::Number(r.f64()?),
            // The unit (percent, pixels, degrees) is the one its name always has.
            b"UntF" => {
                r.take(4)?;
                Value::Number(r.f64()?)
            }
            b"UnFl" => {
                r.take(4)?;
                Value::Number(f64::from(f32::from_be_bytes(r.array()?)))
            }
            b"long" => Value::Number(f64::from(r.i32()?)),
            b"comp" => Value::Number(i64::from_be_bytes(r.array()?) as f64),
            b"bool" => Value::Number(f64::from(r.u8()?)),
            b"TEXT" => Value::Text(r.text()?),
            b"enum" => {
                r.id()?;
                Value::Choice(r.id()?)
            }
            b"type" | b"GlbC" => {
                r.text()?;
                r.id()?;
                Value::Other
            }
            b"alis" | b"tdta" | b"Pth " => {
                let n = r.u32()? as usize;
                r.take(n)?;
                Value::Other
            }
            t => bail!("a setting of an unknown kind ({})", String::from_utf8_lossy(t)),
        })
    }
}

/// Top, left, bottom and right as width and height.
fn sides(r: &mut Bytes) -> Result<(usize, usize)> {
    let [top, left, bottom, right] = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
    let side = |from: i32, to: i32| to.checked_sub(from).and_then(|n| usize::try_from(n).ok());
    side(left, right).zip(side(top, bottom)).filter(|(w, h)| fits(*w, *h)).context("a picture of no size, or too large")
}

/// A picture of one channel: its sides, depth, whether it is packed, and its bytes.
fn plane(r: &mut Bytes) -> Result<Mask> {
    let (w, h) = sides(r)?;
    let (depth, packed) = (usize::from(r.u16()?), r.u8()?);
    if !matches!(depth, 8 | 16) || packed > 1 {
        bail!("a picture of an unknown kind");
    }
    // Two packed bytes give at most 128, so a small file cannot ask for a huge picture.
    if r.b.len().saturating_mul(if packed == 1 { 64 } else { 1 }) < w * h * depth / 8 {
        bail!("a picture cut short");
    }
    let data = [&[0, packed], r.b].concat();
    let mut a = decode_plane(&data, w, h, depth, false).context("a picture that cannot be unpacked")?;
    // Photoshop's own 16-bit numbers end at 32768, so their upper byte ends at 128.
    if depth == 16 && a.iter().all(|v| *v <= 128) {
        a.iter_mut().for_each(|v| *v = v.saturating_mul(2));
    }
    Ok(Mask { w, h, a })
}

/// The tips of a `samp` section by id, still packed, in the order of the file.
fn samples<'a>(mut r: Bytes<'a>, minor: u16) -> Vec<(String, Bytes<'a>)> {
    let mut all = vec![];
    while let Ok(mut one) = r.padded() {
        // Before the picture: bounds and a number, or (minor version 2) the head of a list of channels.
        let skip = if minor == 1 { 10 } else { 264 };
        if all.len() == MOST {
            break;
        }
        if let (Ok(id), Ok(_)) = (one.short_text(), one.take(skip)) {
            all.push((id, one));
        }
    }
    all
}

/// A texture, still packed: its colour mode and what follows its id.
#[derive(Clone, Copy)]
struct Texture<'a> {
    mode: u32,
    rest: &'a [u8],
}

/// A texture's id and the rest of it.
fn pattern(mut r: Bytes) -> Result<(String, Texture)> {
    if r.u32()? != 1 {
        bail!("an unknown texture version");
    }
    let mode = r.u32()?;
    r.take(4)?;
    r.text()?;
    Ok((r.short_text()?, Texture { mode, rest: r.b }))
}

/// The lightness of a texture.
fn lightness(t: Texture) -> Result<Mask> {
    const GREY: u32 = 1;
    const INDEXED: u32 = 2;
    const RGB: u32 = 3;
    const CMYK: u32 = 4;
    let (mode, mut r) = (t.mode, Bytes { b: t.rest });
    let light = |c: &[u8]| ((u32::from(c[0]) * 3 + u32::from(c[1]) * 6 + u32::from(c[2])) / 10) as u8;
    let mut palette = vec![];
    if mode == INDEXED {
        palette = r.take(256 * 3)?.chunks_exact(3).map(light).collect();
        // Some files have 4 more bytes before the pictures, whose list starts with its version, 3.
        if !r.b.starts_with(&3u32.to_be_bytes()) {
            r.take(4)?;
        }
    }
    // The list's version, its length, the bounds and the most channels there can be.
    r.take(8)?;
    let (w, h) = sides(&mut r)?;
    r.u32()?;
    let wanted = match mode {
        GREY | INDEXED => 1,
        RGB | CMYK => 3,
        _ => bail!("a texture in an unknown colour mode"),
    };
    let mut planes: Vec<Mask> = vec![];
    while planes.len() < wanted {
        // A channel that is not there is a single 0.
        if r.u32()? == 0 {
            continue;
        }
        let n = r.u32()? as usize;
        let mut one = Bytes { b: r.take(n)? };
        if n == 0 {
            continue;
        }
        one.u32()?;
        let p = plane(&mut one)?;
        if (p.w, p.h) != (w, h) {
            bail!("a texture whose channels differ in size");
        }
        planes.push(p);
    }
    let a = match planes.as_slice() {
        [one] if mode == INDEXED => one.a.iter().map(|i| palette[usize::from(*i)]).collect(),
        // CMYK is stored with no ink as 255, so three of its channels read as light do.
        [r, g, b] => (0..w * h).map(|i| light(&[r.a[i], g.a[i], b.a[i]])).collect(),
        [one, ..] => one.a.clone(),
        [] => bail!("a texture without a picture"),
    };
    Ok(Mask { w, h, a })
}

/// None if this is no Photoshop brush file.
pub fn read(file: &[u8]) -> Option<Import> {
    let mut r = Bytes { b: file };
    match r.u16().ok()? {
        version @ (1 | 2) => old(r, version),
        6..=10 => sections(r),
        _ => None,
    }
}

fn sections(mut r: Bytes) -> Option<Import> {
    let minor = r.u16().ok().filter(|m| matches!(m, 1 | 2))?;
    let (mut tips, mut textures, mut presets, mut any) = (vec![], HashMap::new(), vec![], false);
    let mut left_out = 0;
    while r.b.starts_with(b"8BIM") {
        r.take(4).ok()?;
        let (Ok(kind), Ok(mut body)) = (r.array::<4>(), r.padded()) else { break };
        any = true;
        match &kind {
            b"samp" => tips = samples(body, minor),
            b"patt" => {
                while let Ok(one) = body.padded() {
                    textures.extend(pattern(one).ok());
                }
            }
            b"desc" => {
                if body.u32().is_ok()
                    && let Ok(mut o) = Object::read(&mut body, 0)
                    && let Some(Value::List(l)) = o.fields.remove("Brsh")
                {
                    presets = l;
                    left_out = presets.len().saturating_sub(MOST);
                    presets.truncate(MOST);
                }
            }
            _ => {}
        }
    }
    if !any {
        return None;
    }
    if presets.is_empty() {
        // Tips alone, or settings that could not be read: the tips still make brushes.
        let made = tips.into_par_iter().enumerate().map(|(i, (_, mut t))| Some(tip_alone("", i, &plane(&mut t).ok()?, None)));
        return Some(Import::of(made.collect()));
    }
    let tips: HashMap<String, Bytes> = tips.into_iter().collect();
    let made = presets.par_iter().enumerate().map(|(i, p)| if let Value::Object(o) = p { preset(o, i, &tips, &textures) } else { None });
    let mut found = Import::of(made.collect());
    found.unread += left_out;
    Some(found)
}

/// A brush of which the file has only the tip (and the gap between stamps).
fn tip_alone(name: &str, index: usize, tip: &Mask, spacing: Option<u16>) -> Brush {
    let mut b = blank(name, &format!("Brush {}", index + 1));
    picture_tip(&mut b, tip);
    set(&mut b, key::SIZE, tip.w.max(tip.h) as f64);
    if let Some(s) = spacing.filter(|s| *s > 0) {
        set(&mut b, key::SPACING, f64::from(s));
    }
    b
}

/// Versions 1 and 2: a count, then each brush as its kind (1 round, 2 a picture), length and settings.
fn old(mut r: Bytes, version: u16) -> Option<Import> {
    let count = r.u16().ok()?;
    let mut found = vec![];
    for i in 0..usize::from(count) {
        let one = (|| {
            let (kind, n) = (r.u16()?, r.u32()? as usize);
            anyhow::Ok((kind, Bytes { b: r.take(n)? }))
        })();
        // Without its length the rest of the file cannot be found either.
        let Ok((kind, body)) = one else {
            found.extend((i..usize::from(count)).map(|_| None));
            break;
        };
        found.push(old_brush(kind, body, version, i).ok());
    }
    // Two bytes tell little: a file with no brush at all is some other kind of file.
    found.iter().any(Option::is_some).then(|| Import::of(found))
}

fn old_brush(kind: u16, mut r: Bytes, version: u16, index: usize) -> Result<Brush> {
    r.take(4)?;
    let spacing = r.u16()?;
    if kind == 1 {
        let [size, roundness, angle, hardness] = [r.u16()?, r.u16()?, r.u16()?, r.u16()?];
        let mut b = blank("", &format!("Brush {}", index + 1));
        round_tip(&mut b, f64::from(hardness));
        set(&mut b, key::SIZE, f64::from(size));
        set(&mut b, key::ROUNDNESS, f64::from(roundness));
        set(&mut b, key::ANGLE, -f64::from(angle as i16));
        if spacing > 0 {
            set(&mut b, key::SPACING, f64::from(spacing));
        }
        return Ok(b);
    }
    if kind != 2 {
        bail!("a brush of an unknown kind");
    }
    let name = if version == 2 { r.text()? } else { String::new() };
    // Smoothing, and the bounds in short numbers; the picture has them again in long ones.
    r.take(1 + 8)?;
    Ok(tip_alone(&name, index, &plane(&mut r)?, Some(spacing)))
}

/// Its names for the blend modes, in the order of Kiln's (`settings::BLENDS`).
const BLENDS: [&str; 19] = [
    "Nrml",
    "Drkn",
    "Mltp",
    "CBrn",
    "linearBurn",
    "Lghn",
    "Scrn",
    "CDdg",
    "linearDodge",
    "Ovrl",
    "SftL",
    "HrdL",
    "Dfrn",
    "H",
    "Strt",
    "Clr",
    "Lmns",
    "Bhnd",
    "Clar",
];
/// The same for the texture modes (`settings::TEX_BLENDS`, up to Height).
const TEXTURE_BLENDS: [&str; 10] = ["Mltp", "Sbtr", "Drkn", "Ovrl", "CDdg", "CBrn", "linearBurn", "hardMix", "linearHeight", "Hght"];
/// And for the second tip ("dual_blend").
const DUAL_BLENDS: [&str; 8] = ["Mltp", "Drkn", "Ovrl", "CDdg", "CBrn", "linearBurn", "hardMix", "linearHeight"];

fn choose(b: &mut Brush, id: Key, modes: &[&str], name: &str) {
    if let Some(i) = modes.iter().position(|m| *m == name) {
        b.vals.set(id, i as f32);
    }
}

/// One of its dynamics (what controls it, the least it leaves, the jitter). `least` is the minimum in percent where
/// the brush keeps it apart. The pen's wheel and barrel turn are left out: Kiln gets neither from most pens, and
/// would then draw at the least all the time.
fn dynamic(o: Option<&Object>, least: Option<f64>) -> Dyn {
    let Some(o) = o else { return Dyn::default() };
    let src = match o.or("bVTy", 0.0) as i64 {
        1 => FADE,
        2 => PRESS,
        3 => TILT,
        // The direction the stroke starts with, and the one it has.
        5 | 6 => DIR,
        _ => 0,
    };
    let jitter = (o.or("jitter", 0.0) / 100.0).clamp(0.0, 1.0) as f32;
    let min = (least.unwrap_or_else(|| o.or("Mnm ", 0.0)) / 100.0).clamp(0.0, 1.0) as f32;
    Dyn { src: if jitter > 0.0 { src | RAND } else { src }, min, jitter, ..Dyn::default() }
}

type Tips<'a> = HashMap<String, Bytes<'a>>;

fn tip_picture(o: &Object, tips: &Tips) -> Option<Mask> {
    let r = tips.get(o.text("sampledData")?)?;
    plane(&mut Bytes { b: r.b }).ok()
}

/// One of the file's brushes; None if it has no tip Kiln can use.
fn preset(o: &Object, index: usize, tips: &Tips, textures: &HashMap<String, Texture>) -> Option<Brush> {
    let tip = o.object("Brsh")?;
    // Photoshop's own brushes are named "$$$/where/it/is=Name".
    let name = o.text("Nm  ").unwrap_or_default();
    let name = if name.starts_with("$$$") { name.split_once('=').map_or(name, |n| n.1) } else { name };
    let mut b = blank(name, &format!("Brush {}", index + 1));
    let b = &mut b;
    match tip.class.as_str() {
        "sampledBrush" => picture_tip(b, &tip_picture(tip, tips)?),
        "computedBrush" => round_tip(b, tip.or("Hrdn", 100.0)),
        _ => {
            // Its bristle, erodible and airbrush tips are models of a brush, not pictures.
            round_tip(b, 100.0);
            b.note = "Imported: round tip in place of the original".into();
        }
    }
    set(b, key::SIZE, tip.or("Dmtr", 24.0));
    set(b, key::ROUNDNESS, tip.or("Rndn", 100.0));
    // Its angles turn against the clock, Kiln's with it.
    set(b, key::ANGLE, -tip.or("Angl", 0.0));
    switch(b, key::FLIP_X, tip.on("flipX"));
    switch(b, key::FLIP_Y, tip.on("flipY"));
    if tip.or("Intr", 1.0) != 0.0 {
        set(b, key::SPACING, tip.or("Spcn", 25.0));
    }

    let mut fades = vec![];
    let mut used = |o: Option<&Object>, least: Option<f64>| {
        let d = dynamic(o, least);
        if d.src & FADE != 0 {
            fades.extend(o.and_then(|o| o.number("fStp")));
        }
        d
    };
    if o.on("useTipDynamics") {
        set_dyn(b, key::SIZE_DYN, used(o.object("szVr"), o.number("minimumDiameter")));
        let turn = o.object("angleDynamics");
        set_dyn(b, key::ANGLE_DYN, used(turn, None));
        const FIRST_DIRECTION: f64 = 5.0;
        switch(b, key::ANGLE_LOCK, turn.is_some_and(|t| t.number("bVTy") == Some(FIRST_DIRECTION)));
        set_dyn(b, key::ROUNDNESS_DYN, used(o.object("roundnessDynamics"), o.number("minimumRoundness")));
    }
    if o.on("useScatter") {
        let spread = o.object("scatterDynamics");
        set(b, key::SCATTER, spread.map_or(0.0, |s| s.or("jitter", 0.0)));
        // Its jitter is how far the stamps go, which is Kiln's Scatter itself.
        let d = used(spread, None);
        set_dyn(b, key::SCATTER_DYN, Dyn { src: d.src & !RAND, ..d });
        set(b, key::COUNT, o.or("Cnt ", 1.0));
        set(b, key::COUNT_JITTER, o.object("countDynamics").map_or(0.0, |c| c.or("jitter", 0.0)));
    }
    if o.on("usePaintDynamics") {
        set_dyn(b, key::OPACITY_DYN, used(o.object("opVr"), None));
        set_dyn(b, key::FLOW_DYN, used(o.object("prVr"), None));
    }
    if o.on("useColorDynamics") {
        set_dyn(b, key::FGBG_DYN, used(o.object("clVr"), None));
        set(b, key::HUE_JIT, o.or("H   ", 0.0));
        set(b, key::SAT_JIT, o.or("Strt", 0.0));
        set(b, key::BRI_JIT, o.or("Brgh", 0.0));
        switch(b, key::COLOR_PER_TIP, o.or("colorDynamicsPerTip", 1.0) != 0.0);
    }
    let texture = o.object("Txtr").filter(|_| o.on("useTexture")).and_then(|t| lightness(*textures.get(t.text("Idnt")?)?).ok());
    if let Some(m) = texture {
        // Light paints, as in Kiln, and the texture stays with the canvas: "each tip" only lets its depth change.
        grain(b, &m, o.or("textureScale", 100.0));
        choose(b, key::GRAIN_BLEND, &TEXTURE_BLENDS, o.choice("textureBlendMode"));
        set(b, key::GRAIN_DEPTH, o.or("textureDepth", 100.0));
        if o.on("TxtC") {
            set_dyn(b, key::GRAIN_DEPTH_DYN, used(o.object("textureDepthDynamics"), o.number("minimumDepth")));
        }
        switch(b, key::GRAIN_INVERT, o.on("InvT"));
        set(b, key::GRAIN_BRIGHTNESS, o.or("textureBrightness", 0.0));
        set(b, key::GRAIN_CONTRAST, o.or("textureContrast", 0.0));
    }
    if let Some(steps) = fades.first() {
        set(b, key::FADE_STEPS, *steps);
    }
    if let Some(two) = o.object("dualBrush").filter(|d| d.on("useDualBrush")) {
        second(b, two, tips);
    }
    switch(b, key::WC_ON, o.on("Wtdg"));
    switch(b, key::BUILD_UP, o.on("Rpt "));
    if let Some(t) = o.object("toolOptions") {
        tool(b, t);
    }
    Some(std::mem::take(b))
}

/// The second tip of a dual brush.
fn second(b: &mut Brush, two: &Object, tips: &Tips) {
    let Some(tip) = two.object("Brsh") else { return };
    let picture = tip_picture(tip, tips).unwrap_or_else(|| {
        let mut round = Brush::default();
        round_tip(&mut round, tip.or("Hrdn", 100.0));
        round.tip_picture()
    });
    second_tip(b, &picture);
    switch(b, key::DUAL_ON, true);
    choose(b, key::DUAL_BLEND, &DUAL_BLENDS, two.choice("BlnM"));
    set(b, key::DUAL_SIZE, tip.or("Dmtr", 20.0));
    set(b, key::DUAL_SPACING, tip.or("Spcn", 25.0));
    switch(b, key::DUAL_FLIP, two.on("Flip"));
    if two.on("useScatter") {
        set(b, key::DUAL_SCATTER, two.object("scatterDynamics").map_or(0.0, |s| s.or("jitter", 0.0)));
        set(b, key::DUAL_COUNT, two.or("Cnt ", 1.0));
        switch(b, key::DUAL_BOTH, two.on("bothAxes"));
    }
}

/// What the brush keeps of the tool it was saved with.
fn tool(b: &mut Brush, t: &Object) {
    set(b, key::OPACITY, t.or("Opct", 100.0));
    set(b, key::FLOW, t.or("flow", 100.0));
    choose(b, key::BLEND, &BLENDS, t.choice("Md  "));
    if t.on("smoothing") {
        set(b, key::STABILIZE, t.or("Smoo", 0.0));
    }
    if t.on("usePressureOverridesSize") {
        set_dyn(b, key::SIZE_DYN, Dyn { src: PRESS, ..Dyn::default() });
    }
    if t.on("usePressureOverridesOpacity") {
        set_dyn(b, key::OPACITY_DYN, Dyn { src: PRESS, ..Dyn::default() });
    }
    match t.class.as_str() {
        "SmTl" => set(b, key::SMEAR, t.or("Prs ", 50.0)),
        "MixB" => {
            switch(b, key::MIX_ON, true);
            set(b, key::PAINT_AMOUNT, 100.0 - t.or("mix", 0.0));
        }
        _ => {}
    }
}
