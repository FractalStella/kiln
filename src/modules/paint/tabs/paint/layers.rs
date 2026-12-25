use super::buf::{PixBuf, Rect};
use crate::gfx::sprite_sheet::MS_RANGE;
pub use crate::util::color::BlendSpace;

mod draw_plan;
mod effects;
mod fill_layer;
mod folders;
mod frames;
mod kind;
mod locked;
mod mask;
mod picks;
mod rulers;
mod text_layer;
mod undo;
pub use draw_plan::{Draw as PlanDraw, Picture, Step as PlanStep};
pub use effects::{Effects, MAX_OFFSET as FX_MAX_OFFSET, MAX_RINGS as FX_MAX_RINGS, MAX_SIZE as FX_MAX_SIZE};
pub use fill_layer::{Fill, KINDS as FILL_KINDS, Kind as FillKind};
pub use folders::Place;
pub use frames::due as frame_due;
pub use kind::{Edit, LayerKind};
pub use locked::{Locked, swap as swap_colour};
pub use mask::{mask_value, values_to_mask};
pub use rulers::RulerLayer;
pub use text_layer::{Align, FONTS, GAP as TEXT_GAP, MAX_SIZE as TEXT_MAX, TextLayer};
pub use text_layer::{
    covers as text_covers, default_size as text_default_size, image as text_image, line_step as text_line_step, measure as text_measure,
};
use undo::Step;
pub use undo::{KEPT, StepRow};

/// Layer blend modes. The first seven were saved before the rest; new ones go at the end so old saves keep their modes.
pub const MODES: [&str; 25] = [
    "Normal",
    "Multiply",
    "Screen",
    "Overlay",
    "Add",
    "Darken",
    "Lighten",
    "Colour dodge",
    "Colour burn",
    "Linear burn",
    "Soft light",
    "Hard light",
    "Vivid light",
    "Linear light",
    "Difference",
    "Exclusion",
    "Subtract",
    "Divide",
    "Hue",
    "Saturation",
    "Colour",
    "Luminosity",
    "Darker colour",
    "Lighter colour",
    "Dissolve",
];

pub struct Layer {
    pub uid: u32,
    pub name: String,
    pub shown: bool,
    pub opacity: f32,
    pub mode: u8,
    pub clipped: bool,
    pub keep_alpha: bool,
    /// Lock pixels: no paint tool or fill changes this layer (the picker and selections still work).
    pub lock_pixels: bool,
    /// Lock position: Move and the transform leave this layer where it is.
    pub lock_pos: bool,
    /// The reference layer: Fill, the magic wand and Colour range find their regions on it instead of the current layer.
    pub reference: bool,
    /// Layer colour (QA-0081): while on, the layer shows in `tint`, dark parts in the colour and
    /// light parts fading to white, without changing its pixels. Merging down bakes it in, as it is seen.
    pub tint_on: bool,
    pub tint: [u8; 3],
    /// A layer folder (QA-0149): it has no paint of its own (its buffer stays empty) and shows the layers inside it
    /// as one picture, with its own visibility, opacity, blend mode and colour.
    pub folder: bool,
    /// The uid of the folder this layer is in, 0 at the top level. A folder's contents sit right under it in `list`.
    pub parent: u32,
    /// A folder's contents are listed (folded open) in the Layers panel.
    pub open: bool,
    /// A folder mixes its contents on their own first, then mixes that picture in like one layer. Off (pass
    /// through, what new folders start as), its contents mix straight onto what is under it: `passes_through`.
    pub isolated: bool,
    /// A folder at the top level that is an animation frame, and how many milliseconds it shows (frames.rs).
    pub frame: Option<u32>,
    /// A fill layer's settings (QA-0201): its pixels are made from them until it is rasterized.
    pub fill: Option<Fill>,
    /// A text layer's settings (QA-0192): its pixels are made from them until it is rasterized.
    pub text: Option<TextLayer>,
    /// A ruler layer's drawing rulers and symmetry (card 229, `layers/rulers.rs`); its pixels stay clear.
    pub rulers: Option<RulerLayer>,
    pub buf: Option<PixBuf>,
    /// A layer mask (QA-0194): white shows the layer, black hides it, grey in
    /// between. `masked` is the truth; the mask's pixels are in `mask`, or in the live buffer while it is painted on.
    pub masked: bool,
    /// Off: the mask is kept but hides nothing (Shift+click on its preview).
    pub mask_on: bool,
    pub mask: Option<PixBuf>,
    /// A deleted mask, kept so undo can bring it back.
    mask_away: Option<PixBuf>,
    /// The saved picture and mask that could not be read when the file opened: saved again as they were while the
    /// layer or mask is still blank, so nothing is lost for good.
    unread: Option<Vec<u8>>,
    mask_unread: Option<Vec<u8>>,
    /// Outline, drop shadow and glow (QA-0204), drawn under the layer from its shape; they stay editable.
    pub effects: Effects,
}

/// A new layer's colour: blue, the usual first layer colour of painting apps.
pub fn default_tint() -> [u8; 3] {
    let c = crate::theme::GROUP_6;
    [c.r(), c.g(), c.b()]
}

/// `px` as a layer coloured `tint` shows it: its darkness becomes the colour, its alpha stays.
pub fn tinted(px: [u8; 4], tint: [u8; 3]) -> [u8; 4] {
    // Rec. 601 luma weights, in thousandths.
    let light = (299 * px[0] as u32 + 587 * px[1] as u32 + 114 * px[2] as u32) / 1000;
    let c = |k: usize| (tint[k] as u32 + (255 - tint[k] as u32) * light / 255) as u8;
    [c(0), c(1), c(2), px[3]]
}
impl Layer {
    pub fn plain(uid: u32, name: impl Into<String>) -> Layer {
        Layer {
            uid,
            name: name.into(),
            shown: true,
            opacity: 1.0,
            mode: 0,
            clipped: false,
            keep_alpha: false,
            lock_pixels: false,
            lock_pos: false,
            reference: false,
            tint_on: false,
            tint: default_tint(),
            folder: false,
            parent: 0,
            open: true,
            isolated: false,
            frame: None,
            fill: None,
            text: None,
            rulers: None,
            buf: None,
            masked: false,
            mask_on: true,
            mask: None,
            mask_away: None,
            unread: None,
            mask_unread: None,
            effects: Effects::default(),
        }
    }
    /// A folder whose contents mix straight onto what is under it, as if they were not in a folder, its opacity and
    /// mask fading them in. A blend mode, colour, clipping or effects (QA-0262: they follow the folder's own shape)
    /// need the folder's own picture, so they isolate the folder.
    pub fn passes_through(&self) -> bool {
        self.folder && !self.isolated && self.mode == 0 && !self.tint_on && !self.clipped && !self.effects.any()
    }
    fn is_plain(&self) -> bool {
        self.shown
            && self.opacity >= 0.999
            && self.mode == 0
            && !self.clipped
            && !self.tint_on
            && !self.folder
            && !self.masked
            && !self.effects.any()
    }
    /// Nothing a flat picture loses: the default name, no settings, no locks.
    fn keeps_nothing(&self) -> bool {
        self.is_plain()
            && self.name == "Layer 1"
            && self.fill.is_none()
            && self.text.is_none()
            && !self.keep_alpha
            && !self.lock_pixels
            && !self.lock_pos
            && !self.reference
    }
}

/// A canvas's layers as saved: their settings and their pictures (PNG), masks after the layers' own.
pub type Kept = (serde_json::Value, Vec<Vec<u8>>);

pub struct Stack {
    pub list: Vec<Layer>,
    pub active: usize,
    /// The frame shown last (a uid), for a current layer that is in none.
    frame: u32,
    next: u32,
    /// The undo order, each step with the Unix second it was done (the History panel says how long ago).
    history: Vec<(Step, i64)>,
    undone: Vec<(Step, i64)>,
    /// The list as it was when `track` last looked, and which layer was current.
    last: Option<Vec<undo::Meta>>,
    last_active: u32,
    /// Layers an undo took out of the list, kept while a Redo can bring them back.
    limbo: Vec<Layer>,
    /// The last layers taken out (a deleted layer or folder with its contents, a merged layer), with the index the
    /// lowest one had, for "Bring back".
    pub removed: Vec<Vec<(usize, Vec<Layer>)>>,
    merges: Vec<Merge>,
    /// The current layer's mask is in the live buffer, so every tool paints on the mask (its pixels wait in `buf`).
    mask_edit: bool,
    /// While painting on a mask, the canvas shows the mask in grey instead of the picture (Alt+click on its preview).
    pub mask_view: bool,
    /// Each layer's effects picture, kept until its pixels or settings change (`effects::Stack::fx_images`).
    fx_cache: std::sync::Mutex<Vec<effects::Made>>,
    /// The layer shown alone by Alt+click on its eye, and every layer's visibility before, which the next Alt+click
    /// on it puts back.
    solo_was: Option<(u32, Vec<(u32, bool)>)>,
    /// The canvas state an undo or redo of an aid step asks Paint to put back (aids live in Paint, `aids.rs`).
    pub applied: Option<super::aids::Aid>,
    /// The numbers this canvas blends colours in (card 238): linear light for new canvases, gamma for files saved
    /// before the setting existed, so they keep their look.
    pub blend: BlendSpace,
    /// The only colours the layers hold, when the canvas is locked to a palette (locked.rs).
    pub colours: Option<std::sync::Arc<Locked>>,
}

/// The layers a merge took out (their pieces wait in `removed`), tied to the undo step it made (`pos` in
/// `history`), so Undo gives them back and Redo merges again.
struct Merge {
    pos: usize,
    /// Each layer that went, with its place in the list and its settings.
    gone: Vec<(usize, undo::Meta)>,
    /// The layer whose mask the step baked in (the lowest layer of a merge, or Apply mask).
    low_mask: Option<u32>,
    /// The layer whose effects the step baked in, with the effects it had.
    low_fx: Option<(u32, Effects)>,
    /// The layer whose fill or text settings the step dropped (its pixels no longer match them), with what it had.
    low_set: Option<(u32, Option<Fill>, Option<TextLayer>)>,
    /// The merged layer's place and settings before and after: a merge bakes its look in and takes it out of the
    /// folders whose settings it baked.
    look: Option<(u32, Look, Look)>,
}

impl Merge {
    fn took(&self, uid: u32) -> bool {
        self.gone.iter().any(|(_, m)| m.uid == uid)
    }
}

/// Where a layer is and the settings a merge bakes into its pixels.
#[derive(Clone, Copy)]
struct Look {
    at: usize,
    parent: u32,
    shown: bool,
    opacity: f32,
    mode: u8,
    tint_on: bool,
    clipped: bool,
}

/// What a merge composes: only the layers marked in `keep` show (the others still count as clip bases), and the
/// layer at `open_base` counts as covering everything for the layers clipped to it.
pub(super) struct Only {
    keep: Vec<bool>,
    open_base: Option<usize>,
}

/// `over` faded in over `under` by `a` (0..1): a pass-through folder's opacity and mask fading its contents in.
fn fade(under: Working, over: Working, a: f32) -> Working {
    if a >= 1.0 {
        return over;
    }
    if a <= 0.0 {
        return under;
    }
    let (ua, oa) = (under[3], over[3]);
    let out = ua + (oa - ua) * a;
    if out <= 0.0 {
        return CLEAR;
    }
    let c = |k: usize| ((under[k] * ua * (1.0 - a) + over[k] * oa * a) / out).clamp(0.0, 1.0);
    [c(0), c(1), c(2), out]
}
impl Default for Stack {
    fn default() -> Self {
        Stack {
            list: vec![Layer::plain(1, "Layer 1")],
            active: 0,
            frame: 0,
            next: 1,
            history: vec![],
            undone: vec![],
            last: None,
            last_active: 0,
            limbo: vec![],
            removed: vec![],
            merges: vec![],
            mask_edit: false,
            mask_view: false,
            fx_cache: Default::default(),
            solo_was: None,
            applied: None,
            colours: None,
            blend: BlendSpace::default(),
        }
    }
}

/// One channel of a separable blend mode: `under` is what is below, `top` the layer.
fn separable(mode: u8, under: f32, top: f32) -> f32 {
    let overlay = |b: f32, s: f32| if b < 0.5 { 2.0 * b * s } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - s) };
    match mode {
        1 => under * top,
        2 => 1.0 - (1.0 - under) * (1.0 - top),
        3 => overlay(under, top),
        4 => (under + top).min(1.0),
        5 => under.min(top),
        6 => under.max(top),
        7 => {
            if under <= 0.0 {
                0.0
            } else if top >= 1.0 {
                1.0
            } else {
                (under / (1.0 - top)).min(1.0)
            }
        }
        8 => {
            if under >= 1.0 {
                1.0
            } else if top <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - under) / top).min(1.0)
            }
        }
        9 => (under + top - 1.0).max(0.0),
        10 => {
            if top <= 0.5 {
                under - (1.0 - 2.0 * top) * under * (1.0 - under)
            } else {
                let d = if under <= 0.25 { ((16.0 * under - 12.0) * under + 4.0) * under } else { under.sqrt() };
                under + (2.0 * top - 1.0) * (d - under)
            }
        }
        11 => overlay(top, under),
        12 => {
            if top <= 0.5 {
                separable(8, under, 2.0 * top)
            } else {
                separable(7, under, 2.0 * (top - 0.5))
            }
        }
        13 => (under + 2.0 * top - 1.0).clamp(0.0, 1.0),
        14 => (under - top).abs(),
        15 => under + top - 2.0 * under * top,
        16 => (under - top).max(0.0),
        17 => {
            if top <= 0.0 {
                1.0
            } else {
                (under / top).min(1.0)
            }
        }
        _ => top,
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}
fn sat(c: [f32; 3]) -> f32 {
    c.iter().cloned().fold(f32::MIN, f32::max) - c.iter().cloned().fold(f32::MAX, f32::min)
}
/// Pulls an out-of-range colour back into 0..1 around its luminosity (the W3C compositing formulas).
fn clip_colour(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c.iter().cloned().fold(f32::MAX, f32::min);
    let x = c.iter().cloned().fold(f32::MIN, f32::max);
    let mut o = c;
    if n < 0.0 && l - n > 0.0 {
        o = o.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 && x - l > 0.0 {
        o = o.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    o
}
fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_colour(c.map(|v| v + d))
}
fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let (mx, mn) = (c.iter().cloned().fold(f32::MIN, f32::max), c.iter().cloned().fold(f32::MAX, f32::min));
    if mx > mn { c.map(|v| (v - mn) * s / (mx - mn)) } else { [0.0; 3] }
}

/// The colour a layer `top` makes over `under` (both 0..1 RGB) in `mode`, before it is mixed by alpha.
fn blend_rgb(mode: u8, under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    match mode {
        18 => set_lum(set_sat(top, sat(under)), lum(under)),
        19 => set_lum(set_sat(under, sat(top)), lum(under)),
        20 => set_lum(top, lum(under)),
        21 => set_lum(under, lum(top)),
        22 => {
            if lum(top) < lum(under) {
                top
            } else {
                under
            }
        }
        23 => {
            if lum(top) > lum(under) {
                top
            } else {
                under
            }
        }
        _ => std::array::from_fn(|k| separable(mode, under[k], top[k])),
    }
}
/// Dissolve: the layer's colour, each pixel kept or dropped by chance with the alpha as the odds. The chance comes from
/// the pixel's place, so the same picture always dissolves the same way. `pixel` counts pixels in rows `width` wide.
pub fn mix_at(under: Working, top: Working, opacity: f32, mode: u8, pixel: usize, width: usize) -> Working {
    if mode != 24 {
        return mix_working(under, top, opacity, mode);
    }
    let chance = top[3] * opacity.clamp(0.0, 1.0);
    let (x, y) = (pixel % width.max(1), pixel / width.max(1));
    let keep = dissolve_roll(x as i32, y as i32) < chance;
    mix_working(under, [top[0], top[1], top[2], if keep { 1.0 } else { 0.0 }], 1.0, 0)
}
/// Dissolve's chance for the pixel at (`x`, `y`), in 0..1. Must stay identical to `dissolve_roll` in
/// gfx/gpu/layer.wgsl, so the GPU picture drops the same pixels. x and y are hashed apart (not as one index) so a
/// picture of any width, or a Rig 2D part past the canvas edge, gets no repeats or streaks.
pub fn dissolve_roll(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    let h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    let h = (h ^ (h >> 15)).wrapping_mul(0x846C_A68B);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65536.0
}
/// `top` over `under` at `opacity` in blend `mode`, the maths done on `space`'s working values.
pub fn mix(under: [u8; 4], top: [u8; 4], opacity: f32, mode: u8, space: BlendSpace) -> [u8; 4] {
    if top[3] == 0 || opacity <= 0.0 {
        return under;
    }
    encoded(mix_working(decoded(under, space), decoded(top, space), opacity, mode), space)
}

/// A pixel while layers are composed: straight colour as working values of the canvas's `BlendSpace`, and alpha, all
/// 0..1. Kept unrounded from layer to layer, as the GPU's float stage is, and rounded to 8 bits once at the end: an
/// 8-bit step after every layer is magnified by blends that end near black in linear light (card 238).
pub(super) type Working = [f32; 4];
pub(super) const CLEAR: Working = [0.0; 4];
pub(super) fn decoded(px: [u8; 4], space: BlendSpace) -> Working {
    [space.decode(px[0]), space.decode(px[1]), space.decode(px[2]), px[3] as f32 / 255.0]
}
pub(super) fn encoded(w: Working, space: BlendSpace) -> [u8; 4] {
    [space.encode(w[0]), space.encode(w[1]), space.encode(w[2]), (w[3] * 255.0).round().clamp(0.0, 255.0) as u8]
}
/// `tinted` on a working pixel.
fn tinted_working(w: Working, tint: [u8; 3], space: BlendSpace) -> Working {
    let t = tinted(encoded(w, space), tint);
    [space.decode(t[0]), space.decode(t[1]), space.decode(t[2]), w[3]]
}
/// `mix` on working pixels.
pub(super) fn mix_working(under: Working, top: Working, opacity: f32, mode: u8) -> Working {
    let sa = top[3] * opacity.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return under;
    }
    let da = under[3];
    let out = sa + da * (1.0 - sa);
    let (u, t) = ([under[0], under[1], under[2]], [top[0], top[1], top[2]]);
    let b = blend_rgb(mode, u, t);
    let c = |k: usize| ((((1.0 - da) * t[k] + da * b[k]) * sa + u[k] * da * (1.0 - sa)) / out).clamp(0.0, 1.0);
    [c(0), c(1), c(2), out]
}

impl Stack {
    /// The reference layer (Fill and the wand search its picture), when one is set and is not the current layer: its
    /// pixels are then in `list[k].buf`.
    pub fn reference_at(&self) -> Option<usize> {
        self.list.iter().position(|l| l.reference && !l.folder).filter(|k| *k != self.active)
    }
    pub fn simple(&self) -> bool {
        self.list.len() == 1 && self.list[0].is_plain()
    }
    /// One plain layer with nothing a flat picture would lose (a name, locks, fill or text settings): nothing to save
    /// beside the picture.
    pub fn flat_keeps_all(&self) -> bool {
        self.simple()
            && self.list[0].keeps_nothing()
            && self.blend == BlendSpace::default()
            && self.colours.is_none()
            && self.unread().is_empty()
    }
    /// The layers and masks whose saved picture could not be read, in words.
    pub fn unread(&self) -> Vec<String> {
        let mut out = vec![];
        for l in &self.list {
            if l.unread.is_some() {
                out.push(l.name.clone());
            }
            if l.mask_unread.is_some() {
                out.push(format!("the mask of {}", l.name));
            }
        }
        out
    }
    /// The layers as they are now, without their undo history, for a worker thread to read while the canvas goes on.
    pub fn copy(&self, live: &PixBuf) -> (Stack, PixBuf) {
        let same = |b: &PixBuf| PixBuf::new(b.w, b.h, b.px.clone());
        let mut list: Vec<Layer> = (0..self.list.len())
            .map(|k| {
                let from = &self.list[k];
                let mut l = Layer::plain(from.uid, "");
                undo::Meta::of(from).put(&mut l);
                l.open = from.open;
                l.buf = Some(same(self.pixels(k, live)));
                l.mask = self.mask_px(k, live).map(same);
                l
            })
            .collect();
        let pixels = list[self.active].buf.take().unwrap_or_else(|| same(live));
        let stack = Stack {
            list,
            active: self.active,
            frame: self.frame,
            next: self.next,
            blend: self.blend,
            colours: self.colours.clone(),
            ..Stack::default()
        };
        (stack, pixels)
    }
    pub fn pixels<'a>(&'a self, k: usize, live: &'a PixBuf) -> &'a PixBuf {
        if k == self.active && !self.mask_edit { live } else { self.list[k].buf.as_ref().unwrap_or(live) }
    }
    /// The canvas shows the current layer's mask in grey instead of the picture (`mask_view`).
    pub fn shows_mask(&self) -> bool {
        self.mask_edit && self.mask_view
    }
    /// What the canvas shows in `area`: the picture, or the mask in grey while `shows_mask`. Only the screen shows
    /// that mask: everything that leaves the canvas takes the picture (`flat`), or its layers would no longer make
    /// the picture saved beside them.
    pub fn show_into(&self, live: &PixBuf, out: &mut [u8], area: Rect) {
        if !self.shows_mask() {
            return self.compose_into(live, out, area);
        }
        let r = area.clip(live.w, live.h);
        let w = live.w as usize;
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                let i = (y as usize * w + x as usize) * 4;
                let v = mask_value(&live.px[i..i + 4]);
                out[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
    }
    /// The picture of every shown layer in `area`.
    pub fn compose_into(&self, live: &PixBuf, out: &mut [u8], area: Rect) {
        let r = area.clip(live.w, live.h);
        let w = live.w as usize;
        let tree = self.tree();
        let fx = self.fx_images_in(live, Some(r));
        if r.is_empty() {
            return;
        }
        // Rows on every core: with many layers this is most of a painting frame.
        use rayon::prelude::*;
        let rows = &mut out[r.y as usize * w * 4..(r.y + r.h) as usize * w * 4];
        rows.par_chunks_mut(w * 4).enumerate().for_each(|(j, row)| {
            let y = r.y as usize + j;
            for x in r.x as usize..(r.x + r.w) as usize {
                row[x * 4..x * 4 + 4].copy_from_slice(&encoded(self.seen_in(&tree, live, (y * w + x) * 4, &fx, CLEAR, None), self.blend));
            }
        });
    }
    /// The pixel at byte offset `i` as the shown layers of `nodes` make it over `under`. An isolated folder's
    /// contents are mixed on their own first, then the result is mixed in like one layer, so its opacity and blend
    /// mode act on the whole folder; a pass-through folder's contents mix straight onto what is under them and its
    /// opacity and mask fade that in. A clipped layer shows only where its base shows, base opacity included.
    /// `fx` holds each layer's effects picture (`fx_images`), which goes under the layer. `only` limits it to the
    /// layers a merge takes.
    pub(super) fn seen_in(
        &self,
        nodes: &[folders::Node],
        live: &PixBuf,
        i: usize,
        fx: &[Option<std::sync::Arc<Vec<u8>>>],
        under: Working,
        only: Option<&Only>,
    ) -> Working {
        let mut seen = under;
        let mut base_alpha = 0.0f32;
        for (n, node) in nodes.iter().enumerate() {
            let k = node.index();
            let layer = &self.list[k];
            let kept = only.is_none_or(|o| o.keep[k]);
            let open = only.is_some_and(|o| o.open_base == Some(k));
            let base_needed = nodes.get(n + 1).is_some_and(|m| self.list[m.index()].clipped);
            if layer.clipped {
                if !(layer.shown && kept) {
                    continue;
                }
            } else if !layer.shown {
                base_alpha = if open { 1.0 } else { 0.0 };
                continue;
            } else if !kept && !base_needed {
                continue;
            }
            // A layer the merge leaves out still counts as a base, as all of it shows.
            let sub = if kept { only } else { None };
            if let folders::Node::Folder(_, inside) = node
                && layer.passes_through()
            {
                let a = layer.opacity.clamp(0.0, 1.0) * self.mask_seen(k, live, i).unwrap_or(255) as f32 / 255.0;
                if kept {
                    seen = fade(seen, self.seen_in(inside, live, i, fx, seen, sub), a);
                }
                if base_needed {
                    let alone = self.seen_in(inside, live, i, fx, CLEAR, sub)[3];
                    base_alpha = if open { 1.0 } else { alone * a };
                }
                continue;
            }
            let space = self.blend;
            let mut top = match node {
                folders::Node::Folder(_, inside) => self.seen_in(inside, live, i, fx, CLEAR, sub),
                folders::Node::Layer(_) => {
                    let px = self.pixels(k, live);
                    decoded([px.px[i], px.px[i + 1], px.px[i + 2], px.px[i + 3]], space)
                }
            };
            if let Some(m) = self.mask_seen(k, live, i) {
                top[3] *= m as f32 / 255.0;
            }
            if layer.tint_on {
                // The layer colour is defined on sRGB numbers (as the GPU applies it), whatever the blending space.
                top = tinted_working(top, layer.tint, space);
            }
            if let Some(Some(f)) = fx.get(k) {
                top = mix_working(decoded([f[i], f[i + 1], f[i + 2], f[i + 3]], space), top, 1.0, 0);
            }
            if !layer.clipped {
                base_alpha = if open { 1.0 } else { top[3] * layer.opacity.clamp(0.0, 1.0) };
                if !kept {
                    continue;
                }
            } else {
                top[3] *= base_alpha;
            }
            seen = mix_at(seen, top, layer.opacity, layer.mode, i / 4, live.w.max(0) as usize);
        }
        seen
    }
    /// Every pixel as the layers of `nodes` make it over transparency, on every core.
    pub(super) fn composed(&self, live: &PixBuf, nodes: &[folders::Node], only: Option<&Only>) -> Vec<u8> {
        use rayon::prelude::*;
        let fx = self.fx_images(live);
        let mut out = vec![0u8; live.px.len()];
        out.par_chunks_mut(4)
            .enumerate()
            .for_each(|(p, o)| o.copy_from_slice(&encoded(self.seen_in(nodes, live, p * 4, &fx, CLEAR, only), self.blend)));
        out
    }
    /// The pixel at (x, y) as it shows on the canvas, all layers together: what the colour picker takes, so an empty
    /// layer over the Background (QA-0053) still picks the colour seen.
    #[cfg(test)]
    pub fn seen(&self, live: &PixBuf, x: i32, y: i32) -> [u8; 4] {
        self.seer(live)(x, y)
    }
    /// `seen` for many pixels: the folder tree and effects pictures are gathered once.
    pub fn seer<'a>(&'a self, live: &'a PixBuf) -> impl Fn(i32, i32) -> [u8; 4] + 'a {
        let (nodes, fx) = (self.tree(), self.fx_images(live));
        move |x, y| {
            if x < 0 || y < 0 || x >= live.w || y >= live.h {
                return [0; 4];
            }
            encoded(self.seen_in(&nodes, live, (y as usize * live.w as usize + x as usize) * 4, &fx, CLEAR, None), self.blend)
        }
    }
    /// The topmost shown layer with paint at (x, y), folders and layers in hidden folders skipped: the layer the Move
    /// tool's Auto-select takes. `live` holds the current layer's pixels.
    pub fn painted_at(&self, live: &PixBuf, x: i32, y: i32) -> Option<usize> {
        (0..self.list.len()).rev().find(|k| {
            let l = &self.list[*k];
            if l.folder || !l.shown || self.hidden_by_folder(*k) {
                return false;
            }
            let px = if *k == self.active { (!self.editing_mask()).then_some(live) } else { l.buf.as_ref() };
            px.is_some_and(|b| x >= 0 && y >= 0 && x < b.w && y < b.h && b.get(x, y)[3] > 0)
        })
    }
    /// Feeds everything `save` would write into `h`, without encoding a picture: the layers' settings and each
    /// one's pixel version (QA-0122).
    pub fn revision(&self, live: &PixBuf, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        (self.active, self.list.len(), live.w, live.h, self.blend.key(), &self.colours).hash(h);
        self.frame_uid().hash(h);
        for k in 0..self.list.len() {
            self.hash_layer(k, live, h);
        }
        (self.mask_edit, self.mask_view).hash(h);
    }
    /// The part of `revision` layer `k` makes.
    fn hash_layer(&self, k: usize, live: &PixBuf, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let l = &self.list[k];
        (
            l.uid,
            &l.name,
            l.shown,
            l.opacity.to_bits(),
            l.mode,
            l.clipped,
            l.keep_alpha,
            (l.lock_pixels, l.lock_pos, l.reference),
            self.pixels(k, live).version,
        )
            .hash(h);
        (l.tint_on, l.tint, l.folder, l.parent, l.open, l.isolated, l.frame, l.fill).hash(h);
        l.text.hash(h);
        l.effects.hash(h);
        // A ruler has no hash of its own (its points are floats): what the file would hold stands for it.
        l.rulers.as_ref().map(|r| r.json().to_string()).hash(h);
        (l.masked, l.mask_on, self.mask_px(k, live).map(|b| b.version)).hash(h);
    }
    pub fn flat(&self, live: &PixBuf) -> Vec<u8> {
        if self.simple() {
            return live.px.clone();
        }
        let mut out = vec![0u8; live.px.len()];
        self.compose_into(live, &mut out, live.full());
        out
    }

    /// A last guard, called every frame: a stored picture of another size than the canvas is cropped or padded to
    /// it (never stretched) and its own history dropped, as that history no longer fits. Every canvas-wide change
    /// goes through `reshape`, so this should find nothing.
    pub fn same_size(&mut self, w: i32, h: i32) {
        for b in self.stored_bufs() {
            if (b.w, b.h) != (w, h) {
                let out = super::ops::crop_pad(&b.crop(b.full()), w, h, 0, 0);
                b.forget();
                b.swap_picture(w, h, out.d);
            }
        }
    }

    /// A stack made from finished layers (bottom first, every one with a canvas-size buffer, folders after their
    /// contents), with `active` as the current layer: a layered file opened as a canvas.
    pub fn assembled(list: Vec<Layer>, active: usize) -> Option<(Stack, PixBuf)> {
        let active = active.min(list.len().checked_sub(1)?);
        // Other programs composed these files on sRGB numbers: gamma keeps the look they were made with.
        let mut stack = Stack { list, blend: BlendSpace::Gamma, ..Stack::default() };
        stack.next = stack.list.iter().map(|l| l.uid).max().unwrap_or(0);
        stack.tidy();
        let live = stack.list[active].buf.take()?;
        stack.active = active;
        Some((stack, live))
    }
    pub fn switch(&mut self, live: &mut PixBuf, to: usize) {
        self.edit_mask(live, false);
        if to == self.active || to >= self.list.len() {
            return;
        }
        self.frame = self.frame_uid();
        live.end();
        let Some(mut incoming) = self.list[to].buf.take() else { return };
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        let outgoing = std::mem::replace(live, incoming);
        self.list[self.active].buf = Some(outgoing);
        self.active = to;
        self.lend_colours(live);
    }
    /// A new canvas (QA-0053): its fill as a Background layer under an empty Layer 1, which is the one drawn on.
    pub fn with_background(w: i32, h: i32, fill: Vec<u8>) -> (Stack, PixBuf) {
        let mut background = Layer::plain(1, "Background");
        background.buf = Some(PixBuf::new(w, h, fill));
        let stack = Stack { list: vec![background, Layer::plain(2, "Layer 1")], active: 1, next: 2, ..Stack::default() };
        (stack, PixBuf::new(w, h, vec![0; (w * h * 4) as usize]))
    }
    /// The first "Layer N" no layer is called yet, so a canvas with a Background still gets Layer 2 next.
    fn free_name(&self) -> String {
        (1..).map(|n| format!("Layer {n}")).find(|name| self.list.iter().all(|l| l.name != *name)).unwrap_or_default()
    }
    pub fn add(&mut self, live: &mut PixBuf, pixels: Option<Vec<u8>>, name: Option<String>) {
        self.next += 1;
        let mut layer = Layer::plain(self.next, name.unwrap_or_else(|| self.free_name()));
        let px = pixels.filter(|p| p.len() == live.px.len()).unwrap_or_else(|| vec![0u8; live.px.len()]);
        layer.buf = Some(PixBuf::new(live.w, live.h, self.in_colours(live.w, live.h, px)));
        // Over the current layer, beside it; on a folder that is open, at the top of its contents.
        let current = &self.list[self.active];
        let (at, parent) = if current.folder && current.open { (self.active, current.uid) } else { (self.active + 1, current.parent) };
        layer.parent = parent;
        self.list.insert(at, layer);
        if at <= self.active {
            self.active += 1;
        }
        self.switch(live, at);
    }
    pub fn duplicate(&mut self, live: &mut PixBuf) {
        if self.list[self.active].folder {
            self.duplicate_folder(live);
            return;
        }
        self.edit_mask(live, false);
        let (px, name, from) = (live.px.clone(), format!("{} copy", self.list[self.active].name), self.active);
        let mask = self.mask_copy(from, live);
        let mask_on = self.list[from].mask_on;
        let f = &self.list[from];
        let (o, m, c) = (f.opacity, f.mode, f.clipped);
        let (shown, keep_alpha, lock_pixels, lock_pos) = (f.shown, f.keep_alpha, f.lock_pixels, f.lock_pos);
        let (tint_on, tint) = (f.tint_on, f.tint);
        let fill = f.fill;
        let text = f.text.clone();
        let rulers = f.rulers.clone();
        let effects = f.effects;
        self.add(live, Some(px), Some(name));
        let l = &mut self.list[self.active];
        l.fill = fill;
        l.effects = effects;
        l.text = text;
        l.rulers = rulers;
        l.opacity = o;
        l.mode = m;
        l.clipped = c;
        (l.shown, l.keep_alpha, l.lock_pixels, l.lock_pos) = (shown, keep_alpha, lock_pixels, lock_pos);
        l.tint_on = tint_on;
        l.tint = tint;
        (l.masked, l.mask_on, l.mask) = (mask.is_some(), mask_on, mask);
    }
    /// Deletes the current layer, or the current folder with everything in it. Something always stays.
    pub fn remove(&mut self, live: &mut PixBuf) {
        let gone = self.block(self.active);
        let to = if gone.start > 0 {
            gone.start - 1
        } else if gone.end < self.list.len() {
            gone.end
        } else {
            return;
        };
        self.switch(live, to);
        let layers: Vec<Layer> = self.list.drain(gone.clone()).collect();
        if self.active > gone.start {
            self.active -= layers.len();
        }
        self.keep_removed(vec![(gone.start, layers)]);
        self.tidy();
        live.dirty = Some(live.full());
        live.version += 1;
    }
    pub fn restore(&mut self, live: &mut PixBuf) {
        for (at, layers) in self.removed.pop().unwrap_or_default() {
            if layers.is_empty() {
                continue;
            }
            let n = layers.len();
            let parent = layers[n - 1].parent;
            let (at, parent) = self.slot_for(at, parent);
            self.list.splice(at..at, layers);
            self.list[at + n - 1].parent = parent;
            if at <= self.active {
                self.active += n;
            }
            self.switch(live, at + n - 1);
            self.tidy();
        }
    }
    /// Moves the current layer or folder past the next one beside it, up or down, staying in its folder.
    pub fn shift(&mut self, live: &mut PixBuf, up: bool) {
        if let Some(past) = self.shift_target(up) {
            self.move_block(live, self.active, past, if up { Place::Above } else { Place::Below });
        }
    }
    /// The layer a clipped layer `k` is clipped to: the nearest unclipped entry under it in its folder.
    fn clip_base_of(&self, k: usize) -> Option<usize> {
        let parent = self.list[k].parent;
        (0..k).rev().find(|&j| self.list[j].parent == parent && !self.list[j].clipped)
    }
    fn look_of(&self, k: usize) -> Look {
        let l = &self.list[k];
        Look { at: k, parent: l.parent, shown: l.shown, opacity: l.opacity, mode: l.mode, tint_on: l.tint_on, clipped: l.clipped }
    }
    /// Gives layer `uid` the place and settings of `look`; the current layer stays current.
    fn put_look(&mut self, uid: u32, look: Look) {
        let Some(k) = self.index_of(uid) else { return };
        let current = self.list[self.active].uid;
        let mut l = self.list.remove(k);
        (l.parent, l.shown, l.opacity, l.mode, l.tint_on, l.clipped) =
            (look.parent, look.shown, look.opacity, look.mode, look.tint_on, look.clipped);
        self.list.insert(look.at.min(self.list.len()), l);
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
    }
    pub fn merge_down(&mut self, live: &mut PixBuf) {
        if !self.can_merge_down() {
            return;
        }
        self.merge_many(live, &[self.active - 1, self.active]);
    }
    /// What a picture of the layers `at` takes: them and the folders between them and their deepest common folder,
    /// which comes with it (merges, and the picked layers Colour range reads).
    fn only(&self, at: &[usize]) -> (u32, Only) {
        let lca = self.common_folder(at);
        let mut keep = vec![false; self.list.len()];
        for &k in at {
            keep[k] = true;
            let mut p = self.list[k].parent;
            while p != lca
                && let Some(f) = self.index_of(p)
            {
                keep[f] = true;
                p = self.list[f].parent;
            }
        }
        (lca, Only { keep, open_base: None })
    }
    /// Merges the layers at `at` (QA-0151) into the lowest of them, which then holds exactly what they showed
    /// together: their masks, colours, effects, clipping and the settings of the folders they are in baked in, as a
    /// Normal layer at full opacity in the deepest folder holding them all (a clipped lowest layer stays clipped to
    /// its base). The others, and folders left empty, are removed; Undo gives them all back, and so does "Bring
    /// back". Layers in between that are not listed keep their place. Nothing merges into a layer with locked pixels.
    pub fn merge_many(&mut self, live: &mut PixBuf, at: &[usize]) {
        let mut at: Vec<usize> = at.iter().copied().filter(|k| self.list.get(*k).is_some_and(Layer::has_pixels)).collect();
        at.sort_unstable();
        at.dedup();
        let Some(&low) = at.first() else { return };
        if at.len() < 2 || self.list[low].lock_pixels {
            return;
        }
        self.track(true);
        self.edit_mask(live, false);
        let (lca, mut only) = self.only(&at);
        // A clipped lowest layer stays clipped when every merged layer is clipped to the same base beside it.
        let base = self.clip_base_of(low);
        let keep_clip = at.iter().all(|&k| self.list[k].clipped && self.list[k].parent == lca && self.clip_base_of(k) == base);
        only.open_base = if keep_clip { base } else { None };
        let out = self.composed(live, &self.level_nodes(lca), Some(&only));
        // The folders between the lowest layer and `lca`, innermost first: it leaves them.
        let mut wrappers = vec![];
        let mut p = self.list[low].parent;
        while p != lca
            && let Some(f) = self.index_of(p)
        {
            wrappers.push(p);
            p = self.list[f].parent;
        }
        self.switch(live, low);
        let before = self.look_of(low);
        // The lowest layer takes the picture's pixels, so its settings no longer describe them.
        let low_set = self.drop_settings(low);
        let low_mask = self.bake_mask_into(low, &mut []);
        let low_fx = self.fx_off(low);
        live.replace_all(live.w, live.h, out);
        self.wrote();
        // Folders whose every entry is merged (or is such a folder) go with the merged layers.
        let mut gone = vec![false; self.list.len()];
        for &k in &at[1..] {
            gone[k] = true;
        }
        for f in 0..self.list.len() {
            if self.list[f].folder && only.keep[f] && self.block(f).all(|j| j == f || j == low || gone[j]) {
                gone[f] = true;
            }
        }
        let mut groups = vec![];
        for k in (0..self.list.len()).rev() {
            if gone[k] {
                groups.push((k, vec![self.list.remove(k)]));
            }
        }
        groups.reverse();
        let away = groups.iter().map(|(k, l)| (*k, undo::Meta::of(&l[0]))).collect();
        self.keep_removed(groups);
        // Out of the folders it baked: just under the outermost one that is left, or where it is when none is.
        let to = wrappers.iter().rev().find_map(|&uid| self.index_of(uid)).map_or(low, |f| self.block(f).start);
        let uid = self.list[low].uid;
        let after = Look { at: to, parent: lca, shown: true, opacity: 1.0, mode: 0, tint_on: false, clipped: keep_clip };
        self.put_look(uid, after);
        self.merges.push(Merge { pos: self.history.len() - 1, gone: away, low_mask, low_fx, low_set, look: Some((uid, before, after)) });
        self.resync();
        live.dirty = Some(live.full());
        live.version += 1;
    }
    /// Merge visible (QA-0151): every shown layer, outside hidden folders, into the lowest shown one.
    pub fn merge_visible(&mut self, live: &mut PixBuf) {
        let mut shown: Vec<usize> =
            (0..self.list.len()).filter(|k| self.list[*k].shown && self.list[*k].has_pixels() && !self.hidden_by_folder(*k)).collect();
        // With frames, only this frame's: the layers behind every frame would leave the others.
        if let Some(f) = self.frame_at() {
            let uid = self.list[f].uid;
            shown.retain(|k| self.is_inside(*k, uid));
        }
        self.merge_many(live, &shown);
    }
    /// Keeps the undo memory of the whole canvas (`live`, every layer and mask, layers kept for bringing back) within
    /// `CANVAS_UNDO_BUDGET`.
    pub fn fit_undo(&mut self, live: &mut PixBuf) {
        let mut bufs: Vec<&mut PixBuf> = vec![live];
        let kept = self.removed.iter_mut().flatten().flat_map(|(_, ls)| ls.iter_mut());
        for l in self.list.iter_mut().chain(self.limbo.iter_mut()).chain(kept) {
            bufs.extend(l.buf.as_mut());
            bufs.extend(l.mask.as_mut());
            bufs.extend(l.mask_away.as_mut());
        }
        super::buf::fit_undo(&mut bufs, super::buf::CANVAS_UNDO_BUDGET);
    }
    /// Mixes the canvas's colours in `to` from now on, as one undo step.
    pub fn set_blend(&mut self, live: &mut PixBuf, to: BlendSpace) {
        if to == self.blend {
            return;
        }
        self.track(true);
        let was = std::mem::replace(&mut self.blend, to);
        self.push(Step::Blend(was, to));
        live.dirty = Some(live.full());
    }
    pub fn wrote(&mut self) {
        let uid = self.list[self.active].uid;
        self.push(if self.mask_edit { Step::Mask(uid) } else { Step::Paint(uid) });
    }
    /// Turns layer `k` into an ordinary layer (its pixels no longer match its fill or text settings); the uid and
    /// the settings it had, for undo. None when it had none.
    pub(super) fn drop_settings(&mut self, k: usize) -> Option<(u32, Option<Fill>, Option<TextLayer>)> {
        let l = &mut self.list[k];
        let had = (l.uid, l.fill.take(), l.text.take());
        (had.1.is_some() || had.2.is_some()).then_some(had)
    }
    /// Undo of a merge: its layers come back from "Bring back", or from `limbo` when an undo of Bring back put them
    /// there.
    fn unmerge(&mut self, pos: usize) {
        let Some(m) = self.merges.iter().find(|m| m.pos == pos) else { return };
        if let Some(uid) = m.low_mask
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.masked = true;
            l.mask = l.mask_away.take();
        }
        if let Some((uid, fx)) = m.low_fx
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.effects = fx;
        }
        if let Some((uid, fill, text)) = m.low_set.clone()
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.fill = fill;
            l.text = text;
        }
        let (look, gone) = (m.look, m.gone.clone());
        if let Some((uid, before, _)) = look {
            self.put_look(uid, before);
        }
        if gone.is_empty() {
            return;
        }
        let current = self.list[self.active].uid;
        for (at, settings) in gone {
            if let Some(mut l) = self.take_away(settings.uid) {
                settings.put(&mut l);
                self.list.insert(at.min(self.list.len()), l);
            }
        }
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
        self.tidy();
    }
    /// Puts layers taken out on the "Bring back" stack (`push` trims it, keeping what undo still needs).
    pub(super) fn keep_removed(&mut self, groups: Vec<(usize, Vec<Layer>)>) {
        self.removed.push(groups);
    }
    /// Redo of a merge: the layers go out again.
    fn remerge(&mut self, pos: usize) {
        let Some(m) = self.merges.iter().find(|m| m.pos == pos) else { return };
        if let Some(uid) = m.low_mask
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.masked = false;
            l.mask_away = l.mask.take();
        }
        if let Some((uid, _)) = m.low_fx
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            (l.effects.outline.on, l.effects.shadow.on, l.effects.glow.on) = (false, false, false);
        }
        if let Some((uid, ..)) = m.low_set
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            (l.fill, l.text) = (None, None);
        }
        let look = m.look;
        let out: Vec<usize> = (0..self.list.len()).rev().filter(|k| m.took(self.list[*k].uid)).collect();
        let current = self.list[self.active].uid;
        let mut groups: Vec<(usize, Vec<Layer>)> = out.into_iter().map(|k| (k, vec![self.list.remove(k)])).collect();
        groups.reverse();
        if !groups.is_empty() {
            self.keep_removed(groups);
        }
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
        if let Some((uid, _, after)) = look {
            self.put_look(uid, after);
        }
    }
    /// A step that can no longer be undone or redone left the order at `pos`: the merges after it move down one.
    fn forget_step(&mut self, pos: usize) {
        self.merges.retain_mut(|m| {
            if m.pos == pos {
                return false;
            }
            if m.pos > pos {
                m.pos -= 1;
            }
            true
        });
    }
    /// Undo (`back`) or redo of the newest step. Only the steps decide what is undone: a buffer's own entries
    /// without a step are never reached (a redo of them brought back strokes that a new step had dropped).
    fn step(&mut self, live: &mut PixBuf, back: bool) -> bool {
        self.track(true);
        loop {
            let Some((step, at)) = (if back { self.history.pop() } else { self.undone.pop() }) else { return false };
            let (uid, on_mask) = match step {
                Step::Layers(c) => {
                    self.step_layers(live, &c, back);
                    self.done(Step::Layers(c), at, back);
                    return true;
                }
                Step::Canvas(mut c) => {
                    self.swap_canvas(live, &mut c);
                    self.done(Step::Canvas(c), at, back);
                    self.resync();
                    return true;
                }
                Step::Blend(was, now) => {
                    self.blend = if back { was } else { now };
                    self.done(step, at, back);
                    live.dirty = Some(live.full());
                    return true;
                }
                Step::Aid(c) => {
                    self.applied = Some(if back { c.0.clone() } else { c.1.clone() });
                    self.done(Step::Aid(c), at, back);
                    return true;
                }
                Step::Text(uid, _) | Step::Fill(uid, _) | Step::Paint(uid) | Step::Moved(uid, _) => (uid, false),
                Step::Mask(uid) => (uid, true),
            };
            // A step dropped here leaves the order: `forget_step` keeps the merges after it tied to their steps.
            let Some(here) = self.list.iter().position(|l| l.uid == uid) else {
                self.forget_step(self.history.len());
                continue;
            };
            self.switch(live, here);
            if on_mask && !self.edit_mask(live, true) {
                self.forget_step(self.history.len());
                continue;
            }
            if !(if back { live.undo() } else { live.redo() }) {
                // Its pixels are gone (`forget_lost` missed them): it and every step before it can no longer be done.
                if back {
                    self.history.clear();
                    self.merges.clear();
                } else {
                    self.undone.clear();
                }
                self.resync();
                return false;
            }
            // A text or fill edit puts the settings that go with the pixels it just restored.
            match &step {
                Step::Text(_, t) => {
                    let now = if back { t.0.clone() } else { t.1.clone() };
                    if !now.blank() {
                        self.list[here].name = now.title();
                    }
                    self.list[here].text = Some(now);
                }
                Step::Fill(_, f) => self.list[here].fill = Some(if back { f.0 } else { f.1 }),
                Step::Moved(_, c) => self.applied = Some(super::aids::Aid::Selection(if back { c.0.clone() } else { c.1.clone() })),
                _ => {}
            }
            if back {
                self.done(step, at, true);
                self.unmerge(self.history.len());
            } else {
                self.remerge(self.history.len());
                self.done(step, at, false);
            }
            self.resync();
            live.dirty = Some(live.full());
            return true;
        }
    }
    /// Files a step that was just undone (`back`) or redone on the other side.
    fn done(&mut self, step: Step, at: i64, back: bool) {
        if back {
            self.undone.push((step, at));
        } else {
            self.history.push((step, at));
        }
    }
    /// Whether there is anything to undo.
    pub fn has_history(&self) -> bool {
        !self.history.is_empty()
    }
    /// The History panel's rows: the steps done, oldest first, and the steps undone, next redo first.
    pub fn steps(&self) -> (Vec<StepRow>, Vec<StepRow>) {
        let row = |(s, at): &(Step, i64)| {
            let (glyph, text) = s.label(&self.list);
            StepRow { glyph, text, at: *at }
        };
        (self.history.iter().map(row).collect(), self.undone.iter().rev().map(row).collect())
    }
    pub fn undo(&mut self, live: &mut PixBuf) -> bool {
        self.step(live, true)
    }
    pub fn redo(&mut self, live: &mut PixBuf) -> bool {
        self.step(live, false)
    }

    pub fn save(&self, live: &PixBuf) -> Result<Option<Kept>, String> {
        self.save_with(live, &mut png_of)
    }
    /// The layers to keep beside the flat picture; None when the flat picture loses nothing. An error when a picture
    /// could not be encoded: an empty one in its place would lose that layer. `png` makes each layer's and mask's
    /// picture (Paint keeps them by version, B9).
    pub fn save_with(&self, live: &PixBuf, png: &mut dyn FnMut(&PixBuf) -> Result<Vec<u8>, String>) -> Result<Option<Kept>, String> {
        if self.flat_keeps_all() {
            return Ok(None);
        }
        let mut meta = serde_json::json!({ "blend": self.blend.key(), "active": self.active, "layers": self.list.iter().map(|l| serde_json::json!({ "name": l.name, "shown": l.shown, "opacity": l.opacity, "mode": l.mode, "clipped": l.clipped, "keep_alpha": l.keep_alpha, "lock_pixels": l.lock_pixels, "lock_pos": l.lock_pos, "reference": l.reference, "tint_on": l.tint_on, "tint": l.tint, "folder": l.folder, "isolated": l.isolated, "parent": self.index_of(l.parent), "open": l.open, "fill": l.fill.as_ref().map(Fill::json), "text": l.text.as_ref().map(TextLayer::json), "rulers": l.rulers.as_ref().map(RulerLayer::json), "fx": (l.effects != Effects::default()).then(|| l.effects.json()), "mask_on": l.mask_on })).collect::<Vec<_>>() });
        if let Some(c) = &self.colours {
            meta["colours"] = serde_json::to_value(&**c).map_err(|e| e.to_string())?;
        }
        if let Some(f) = self.frame_at() {
            meta["frame"] = f.into();
        }
        for (k, l) in self.list.iter().enumerate() {
            if let Some(ms) = l.frame {
                meta["layers"][k]["frame"] = ms.into();
            }
        }
        let mut masks = vec![];
        for k in 0..self.list.len() {
            if let Some(b) = self.mask_px(k, live) {
                meta["layers"][k]["mask"] = serde_json::json!(self.list.len() + masks.len());
                let kept = self.list[k].mask_unread.as_ref().filter(|_| b.px.iter().all(|v| *v == 255));
                masks.push(match kept {
                    Some(bytes) => bytes.clone(),
                    None => png(b).map_err(|e| format!("the mask of {}: {e}", self.list[k].name))?,
                });
            }
        }
        let mut pictures = (0..self.list.len())
            .map(|k| {
                let b = self.pixels(k, live);
                // What could not be read goes back as it was, unless the layer was drawn on since.
                match self.list[k].unread.as_ref().filter(|_| b.px.iter().all(|v| *v == 0)) {
                    Some(bytes) => Ok(bytes.clone()),
                    None => png(b).map_err(|e| format!("{}: {e}", self.list[k].name)),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        pictures.extend(masks);
        Ok(Some((meta, pictures)))
    }
    /// The saved layers and the current one's pixels. A picture that is missing, damaged or of another size loses only
    /// its own layer's or mask's pixels: that one comes back blank with the saved data beside it (`unread`). None when
    /// no picture fits the canvas, or the layers no longer make `flat`.
    pub fn load(meta: &serde_json::Value, pictures: &[Vec<u8>], flat: &[u8], w: i32, h: i32) -> Option<(Stack, PixBuf)> {
        let list = meta["layers"].as_array()?;
        if list.is_empty() {
            return None;
        }
        let mut stack = Stack {
            list: vec![],
            // Saved as the folder's index; uids here are index + 1.
            frame: meta["frame"].as_u64().map_or(0, |k| k as u32 + 1),
            next: 0,
            colours: Locked::read(&meta["colours"]),
            blend: meta["blend"].as_str().and_then(BlendSpace::from_key).unwrap_or(BlendSpace::Gamma),
            ..Stack::default()
        };
        let read = |k: usize| {
            let (pw, ph, px) = crate::imgfmt::decode_rgba(pictures.get(k)?)?;
            ((pw as i32, ph as i32) == (w, h)).then(|| PixBuf::new(w, h, px))
        };
        let bytes = |k: usize| pictures.get(k).cloned().unwrap_or_default();
        let blank = |v: u8| PixBuf::new(w, h, vec![v; (w * h * 4) as usize]);
        let mut any = false;
        for (k, m) in list.iter().enumerate() {
            stack.next += 1;
            let mut l = Layer::plain(stack.next, m["name"].as_str().unwrap_or("Layer"));
            l.shown = m["shown"].as_bool().unwrap_or(true);
            l.opacity = m["opacity"].as_f64().unwrap_or(1.0) as f32;
            l.mode = m["mode"].as_u64().unwrap_or(0) as u8;
            l.clipped = m["clipped"].as_bool().unwrap_or(false);
            l.keep_alpha = m["keep_alpha"].as_bool().unwrap_or(false);
            l.lock_pixels = m["lock_pixels"].as_bool().unwrap_or(false);
            l.lock_pos = m["lock_pos"].as_bool().unwrap_or(false);
            l.fill = Fill::from_json(&m["fill"]);
            l.text = TextLayer::from_json(&m["text"]);
            l.rulers = RulerLayer::from_json(&m["rulers"]);
            l.effects = Effects::from_json(&m["fx"]);
            l.reference = m["reference"].as_bool().unwrap_or(false);
            l.tint_on = m["tint_on"].as_bool().unwrap_or(false);
            if let Ok(t) = serde_json::from_value::<[u8; 3]>(m["tint"].clone()) {
                l.tint = t;
            }
            l.folder = m["folder"].as_bool().unwrap_or(false);
            l.open = m["open"].as_bool().unwrap_or(true);
            // Folders saved before pass through was there were all isolated: they keep their look.
            l.isolated = m["isolated"].as_bool().unwrap_or(true);
            l.frame = m["frame"].as_u64().map(|ms| (ms as u32).clamp(*MS_RANGE.start(), *MS_RANGE.end()));
            // Saved as the folder's index; uids here are index + 1.
            l.parent = m["parent"].as_u64().map_or(0, |p| p as u32 + 1);
            let buf = read(k);
            any |= buf.is_some();
            // A folder or a ruler layer has no pixels to lose.
            if buf.is_none() && !l.folder && l.rulers.is_none() {
                l.unread = Some(bytes(k));
            }
            l.buf = Some(buf.unwrap_or_else(|| blank(0)));
            l.mask_on = m["mask_on"].as_bool().unwrap_or(true);
            if let Some(at) = m["mask"].as_u64() {
                // Mask pictures follow the layers' own (QA-0194).
                let mask = read(at as usize);
                if mask.is_none() {
                    l.mask_unread = Some(bytes(at as usize));
                }
                l.masked = true;
                l.mask = Some(mask.unwrap_or_else(|| blank(255)));
            }
            stack.list.push(l);
        }
        if !any {
            return None;
        }
        // One reference layer at a time: a hand-edited file with more keeps only the first.
        let mut kept = false;
        for l in stack.list.iter_mut() {
            if l.reference && kept {
                l.reference = false;
            }
            kept |= l.reference;
        }
        stack.tidy();
        let active = (meta["active"].as_u64().unwrap_or(0) as usize).min(stack.list.len() - 1);
        let mut live = stack.list[active].buf.take()?;
        stack.active = active;
        stack.lend_colours(&mut live);
        // Without all its pixels the stack cannot make the saved picture, so there is nothing to compare.
        if !stack.unread().is_empty() {
            return Some((stack, live));
        }
        let made = stack.flat(&live);
        // Layers are kept beside the shared texture: if another module changed the texture, the saved layers no longer match and are dropped (the flat picture wins).
        let close = made.len() == flat.len() && made.iter().zip(flat).all(|(a, b)| a.abs_diff(*b) <= 2);
        close.then_some((stack, live))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/layers/tests.rs"]
mod tests;

/// A layer's or mask's pixels as a PNG file.
pub fn png_of(b: &PixBuf) -> Result<Vec<u8>, String> {
    crate::imgfmt::png(b.w as u32, b.h as u32, &b.px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
}
