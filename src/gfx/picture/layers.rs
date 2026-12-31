use super::buf::{PixBuf, Rect};
pub use crate::util::color::BlendSpace;

mod alone;
mod aside;
mod blend;
mod correction;
mod draw_plan;
mod effects;
mod fill_layer;
mod flats_layer;
mod folders;
mod frames;
mod indexed;
mod kind;
mod linked;
mod mask;
mod merging;
mod panel_folders;
mod picks;
mod rulers;
mod saving;
mod settings;
mod text_layer;
mod undo;
mod wiggle;
pub use super::slots::Slots;
pub use alone::Row;
pub use aside::Aside;
pub use blend::mix;
use blend::{CLEAR, Working, decoded, encoded, fade, mix_at, mix_working, tinted_working};
pub use correction::Correction;
use correction::corrected;
pub use draw_plan::{Draw as PlanDraw, Picture, Step as PlanStep};
pub use effects::distance as edge_distance;
pub use effects::{Effects, MAX_OFFSET as FX_MAX_OFFSET, MAX_RINGS as FX_MAX_RINGS, MAX_SIZE as FX_MAX_SIZE, render as effects_under};
pub use fill_layer::{Fill, KINDS as FILL_KINDS, Kind as FillKind, paint as filled};
pub use flats_layer::{Flats, Ink, Scribble};
pub use folders::Place;
pub use frames::due as frame_due;
pub use kind::{Edit, LayerKind};
pub use linked::Linked;
pub use mask::{mask_value, values_to_mask};
pub use rulers::{Remap, RulerLayer};
pub use saving::{Kept, moves, picture_mark, png_of, put_mark};
use settings::Meta;
pub use text_layer::{TextLayer, default_size as text_default_size, image as text_image};
use undo::Step;
pub use undo::{KEPT, StepRow};
pub use wiggle::{PICTURE_MS as WIGGLE_MS, PICTURES as WIGGLE_PICTURES, Wiggle};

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
    /// A correction layer's settings (`layers/correction.rs`): it recolours what is under it; its pixels stay clear.
    pub correction: Option<std::sync::Arc<Correction>>,
    /// A linked layer's wire and place (`layers/linked.rs`).
    pub linked: Option<Linked>,
    /// It has a dot of its own on the board, to wire it on without the rest of the canvas.
    pub gives: bool,
    /// Shown on its canvas only: it is in no export and goes on to no other canvas. It stays so without its wire.
    pub guide: bool,
    /// Its wire is there: without the canvas it came from it is a picture like any other. `wires.rs` keeps it.
    pub wired: bool,
    /// A flats layer's scribbles (`layers/flats_layer.rs`): its pixels are the flat colours made from them.
    pub flats: Option<std::sync::Arc<Flats>>,
    /// The scribbles its pixels were made from last.
    flats_made: Option<std::sync::Arc<Flats>>,
    pub buf: Option<PixBuf>,
    /// A layer mask (QA-0194): white shows the layer, black hides it, grey in
    /// between. The number of the one in use, 0 for none: `masks` holds its pixels, or the live buffer while it is
    /// painted on. Undo and redo go by the number, so a mask deleted and made again is never taken for the first.
    pub(super) mask_id: u32,
    /// Off: the mask is kept but hides nothing (Shift+click on its preview).
    pub mask_on: bool,
    /// The mask in use and those taken away, kept while a step can bring them back (`Stack::prune_masks`), by number.
    masks: Vec<(u32, PixBuf)>,
    /// The number of the newest mask this layer was given.
    mask_last: u32,
    /// The saved picture and mask that could not be read when the file opened: saved again as they were while the
    /// layer or mask is not drawn on, so nothing is lost for good.
    unread: Option<Vec<u8>>,
    /// With the number of the mask it is.
    mask_unread: Option<(u32, Vec<u8>)>,
    /// A folder that belongs to a comic panel (QA-0303): the panel's number, 0 for none. Its mask is the panel's
    /// shape, made again when the panel changes (panel_folders.rs); `panel_made` is what it was made from.
    pub panel: u32,
    panel_made: Option<panel_folders::Made>,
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
            correction: None,
            linked: None,
            gives: false,
            guide: false,
            wired: false,
            flats: None,
            flats_made: None,
            buf: None,
            mask_id: 0,
            mask_on: true,
            masks: vec![],
            mask_last: 0,
            unread: None,
            mask_unread: None,
            panel: 0,
            panel_made: None,
            effects: Effects::default(),
        }
    }
    /// A folder whose contents mix straight onto what is under it, as if they were not in a folder, its opacity and
    /// mask fading them in. A blend mode, colour, clipping or effects (QA-0262: they follow the folder's own shape)
    /// need the folder's own picture, so they isolate the folder.
    pub fn passes_through(&self) -> bool {
        self.folder && !self.isolated && self.mode == 0 && !self.tint_on && !self.clipped && !self.effects.any()
    }
    pub fn mode_name(&self) -> &'static str {
        MODES[self.mode as usize % MODES.len()]
    }
    fn is_plain(&self) -> bool {
        self.shown
            && self.opacity >= 0.999
            && self.mode == 0
            && !self.clipped
            && !self.tint_on
            && !self.folder
            && self.correction.is_none()
            && !self.guide
            && !self.masked()
            && !self.effects.any()
            && !self.effects.wiggle.on
    }
    /// Nothing a flat picture loses: the default name, no settings, no locks.
    fn keeps_nothing(&self) -> bool {
        self.name == "Layer 1" && self.nothing_set()
    }
    fn nothing_set(&self) -> bool {
        self.is_plain()
            && self.fill.is_none()
            && self.text.is_none()
            && self.linked.is_none()
            && !self.gives
            && self.flats.is_none()
            && !self.keep_alpha
            && !self.lock_pixels
            && !self.lock_pos
            && !self.reference
    }
}

/// Every pixel is the same.
pub fn one_colour(px: &[u8]) -> bool {
    px.get(..4).is_none_or(|first| px.chunks_exact(4).all(|p| p == first))
}

/// The number of a new canvas's only layer.
const FIRST: u32 = 1;

pub struct Stack {
    pub list: Vec<Layer>,
    pub active: usize,
    /// The frame shown last (a uid), for a current layer that is in none.
    frame: u32,
    /// Which copy of the wiggly layers shows now, below `WIGGLE_PICTURES` (`wiggle.rs`).
    pub picture: u8,
    next: u32,
    /// The undo order, each step with the Unix second it was done (the History panel says how long ago).
    history: Vec<(Step, i64)>,
    undone: Vec<(Step, i64)>,
    /// The list as it was when `track` last looked, and which layer was current.
    last: Option<Vec<Meta>>,
    last_active: u32,
    /// Layers an undo took out of the list, kept while a Redo can bring them back.
    limbo: Vec<Layer>,
    /// How many steps are done, also those too old to undo.
    at: u64,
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
    /// The canvas state an undo or redo of a step asks its keeper to put back (`aside.rs`).
    pub applied: Option<std::sync::Arc<dyn Aside>>,
    /// The numbers this canvas blends colours in (card 238): linear light for new canvases, gamma for files saved
    /// before the setting existed, so they keep their look.
    pub blend: BlendSpace,
    /// The slots whose colours the layers hold, when the canvas is indexed (indexed.rs).
    pub colours: Option<std::sync::Arc<Slots>>,
    /// The mark (`picture_mark`) of the picture the canvas opened with, when a layer could not be read.
    mark: Option<u64>,
}

/// The layers a merge took out (their pieces wait in `removed`), tied to the undo step it made (`pos` in
/// `history`), so Undo gives them back and Redo merges again.
struct Merge {
    pos: usize,
    /// Each layer that went, with its place in the list and its settings.
    gone: Vec<(usize, Meta)>,
    /// The layer whose mask the step baked in (the lowest layer of a merge, or Apply mask), with the mask's number.
    low_mask: Option<(u32, u32)>,
    /// The layer whose effects the step baked in, with the effects it had.
    low_fx: Option<(u32, Effects)>,
    /// The layer whose fill, text, wire or flats settings the step dropped (its pixels no longer match them), with what it had.
    low_set: Option<Dropped>,
    /// The merged layer's place and settings before and after: a merge bakes its look in and takes it out of the
    /// folders whose settings it baked.
    look: Option<(u32, Look, Look)>,
}

/// A layer (its uid) and the settings that made its pixels.
type Dropped = (u32, Option<Fill>, Option<TextLayer>, Option<Linked>, Option<std::sync::Arc<Flats>>);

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

/// What the layers' pixels are read from while they are mixed.
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub live: &'a PixBuf,
    /// Each layer's effects picture (`Stack::fx_images`), which goes under the layer.
    pub fx: &'a [Option<std::sync::Arc<Vec<u8>>>],
    /// Pictures to mix in place of the layers' own (`maps`), by layer; one without a picture adds nothing. The layers'
    /// own pixels still say where a clipped layer shows, and what only recolours leaves these alone.
    pub maps: Option<&'a [Option<&'a PixBuf>]>,
    pub space: BlendSpace,
}

impl Default for Stack {
    fn default() -> Self {
        Stack {
            list: vec![Layer::plain(FIRST, "Layer 1")],
            active: 0,
            frame: 0,
            picture: 0,
            next: FIRST,
            history: vec![],
            undone: vec![],
            last: None,
            last_active: 0,
            limbo: vec![],
            at: 0,
            removed: vec![],
            merges: vec![],
            mask_edit: false,
            mask_view: false,
            fx_cache: Default::default(),
            solo_was: None,
            applied: None,
            colours: None,
            mark: None,
            blend: BlendSpace::default(),
        }
    }
}

impl Stack {
    /// The reference layer (Fill and the wand search its picture), when one is set and is not the current layer: its
    /// pixels are then in `list[k].buf`.
    pub fn reference_at(&self) -> Option<usize> {
        self.reference().filter(|k| *k != self.active)
    }
    /// The reference layer, the current layer or not.
    fn reference(&self) -> Option<usize> {
        self.list.iter().position(|l| l.reference && !l.folder)
    }
    pub fn simple(&self) -> bool {
        self.list.len() == 1 && self.list[0].is_plain()
    }
    /// One plain layer with nothing a flat picture would lose (a name, locks, fill or text settings): nothing to save
    /// beside the picture.
    pub fn flat_keeps_all(&self) -> bool {
        self.simple()
            && self.list[0].keeps_nothing()
            // A wire may name it by its number, and a canvas without saved layers starts with this one.
            && self.list[0].uid == FIRST
            // Nor may a new layer get the number of one that is gone.
            && self.next == FIRST
            && self.blend == BlendSpace::default()
            && self.colours.is_none()
            && self.unread().is_empty()
    }
    /// The layers as they are now, without their undo history, for a worker thread to read while the canvas goes on.
    pub fn copy(&self, live: &PixBuf) -> (Stack, PixBuf) {
        let same = |b: &PixBuf| PixBuf::new(b.w, b.h, b.px.clone());
        let mut list: Vec<Layer> = (0..self.list.len())
            .map(|k| {
                let from = &self.list[k];
                let mut l = Layer::plain(from.uid, "");
                Meta::of(from).put(&mut l);
                l.flats_made = from.flats_made.clone();
                l.open = from.open;
                l.wired = from.wired;
                l.buf = Some(same(self.pixels(k, live)));
                l.masks = self.mask_px(k, live).map(|b| (l.mask_id, same(b))).into_iter().collect();
                l.mask_last = from.mask_last;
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
    /// The one pixel `show_into` makes at (x, y), inside the canvas. `changed` is where the live layer changed since the
    /// picture was last composed: its effects are made again there, all of it, as they keep no note of a part left out.
    pub fn shown_at(&self, live: &PixBuf, x: i32, y: i32, changed: Rect) -> [u8; 4] {
        let i = (y as usize * live.w as usize + x as usize) * 4;
        if self.shows_mask() {
            let v = mask_value(&live.px[i..i + 4]);
            return [v, v, v, 255];
        }
        let fx = self.fx_images_in(live, Some(changed.clip(live.w, live.h)));
        encoded(self.seen_in(&self.tree(), &self.source(live, &fx), i, CLEAR, None), self.blend)
    }
    pub(super) fn source<'a>(&self, live: &'a PixBuf, fx: &'a [Option<std::sync::Arc<Vec<u8>>>]) -> Source<'a> {
        Source { live, fx, maps: None, space: self.blend }
    }
    /// The picture of every shown layer in `area`.
    pub fn compose_into(&self, live: &PixBuf, out: &mut [u8], area: Rect) {
        self.compose_part(live, out, area, area);
    }
    /// `compose_into` for a part of `changed`, which is where the live layer changed since the last time: its effects are
    /// made again in all of that at once, as they keep no note of a part left out.
    pub fn compose_part(&self, live: &PixBuf, out: &mut [u8], part: Rect, changed: Rect) {
        let fx = self.fx_images_in(live, Some(changed.clip(live.w, live.h)));
        self.compose_from(&self.source(live, &fx), out, part);
    }
    pub(super) fn compose_from(&self, from: &Source, out: &mut [u8], area: Rect) {
        let r = area.clip(from.live.w, from.live.h);
        let w = from.live.w as usize;
        let tree = self.tree();
        if r.is_empty() {
            return;
        }
        // Rows on every core: with many layers this is most of a painting frame.
        use rayon::prelude::*;
        let rows = &mut out[r.y as usize * w * 4..(r.y + r.h) as usize * w * 4];
        rows.par_chunks_mut(w * 4).enumerate().for_each(|(j, row)| {
            let y = r.y as usize + j;
            for x in r.x as usize..(r.x + r.w) as usize {
                row[x * 4..x * 4 + 4].copy_from_slice(&encoded(self.seen_in(&tree, from, (y * w + x) * 4, CLEAR, None), from.space));
            }
        });
    }
    /// The pixel at byte offset `i` as the shown layers of `nodes` make it over `under`. An isolated folder's
    /// contents are mixed on their own first, then the result is mixed in like one layer, so its opacity and blend
    /// mode act on the whole folder; a pass-through folder's contents mix straight onto what is under them and its
    /// opacity and mask fade that in. A correction layer recolours what is under it. A clipped layer shows only where its base shows, base opacity included.
    /// `only` limits it to the layers a merge takes.
    pub(super) fn seen_in(&self, nodes: &[folders::Node], from: &Source, i: usize, under: Working, only: Option<&Only>) -> Working {
        let (live, space) = (from.live, from.space);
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
                    seen = fade(seen, self.seen_in(inside, from, i, seen, sub), a);
                }
                if base_needed {
                    let alone = self.seen_in(inside, &Source { maps: None, ..*from }, i, CLEAR, sub)[3];
                    base_alpha = if open { 1.0 } else { alone * a };
                }
                continue;
            }
            if let Some(c) = &layer.correction {
                let mut cover = self.mask_seen(k, live, i).unwrap_or(255) as f32 / 255.0;
                if layer.clipped {
                    cover *= base_alpha;
                } else {
                    base_alpha = if open { 1.0 } else { cover * layer.opacity.clamp(0.0, 1.0) };
                }
                if kept && from.maps.is_none() {
                    let place = (i / 4, live.w.max(0) as usize);
                    seen = corrected(seen, c.map(), cover, (layer.opacity, layer.mode), space, place);
                }
                continue;
            }
            let own = |maps: Option<&[Option<&PixBuf>]>| match node {
                folders::Node::Folder(_, inside) => self.seen_in(inside, &Source { maps, ..*from }, i, CLEAR, sub),
                folders::Node::Layer(_) => {
                    let px = maps.map_or(Some(self.pixels(k, live)), |m| m[k]);
                    px.map_or(CLEAR, |px| decoded([px.px[i], px.px[i + 1], px.px[i + 2], px.px[i + 3]], space))
                }
            };
            let mut top = own(from.maps);
            let mask = self.mask_seen(k, live, i).map_or(1.0, |m| m as f32 / 255.0);
            top[3] *= mask;
            if layer.tint_on && from.maps.is_none() {
                // The layer colour is defined on sRGB numbers (as the GPU applies it), whatever the blending space.
                top = tinted_working(top, layer.tint, space);
            }
            if let Some(Some(f)) = from.fx.get(k) {
                top = mix_working(decoded([f[i], f[i + 1], f[i + 2], f[i + 3]], space), top, 1.0, 0);
            }
            if !layer.clipped {
                let shape = if from.maps.is_some() && base_needed { own(None)[3] * mask } else { top[3] };
                base_alpha = if open { 1.0 } else { shape * layer.opacity.clamp(0.0, 1.0) };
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
        let from = self.source(live, &fx);
        let mut out = vec![0u8; live.px.len()];
        out.par_chunks_mut(4)
            .enumerate()
            .for_each(|(p, o)| o.copy_from_slice(&encoded(self.seen_in(nodes, &from, p * 4, CLEAR, only), self.blend)));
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
            encoded(self.seen_in(&nodes, &self.source(live, &fx), (y as usize * live.w as usize + x as usize) * 4, CLEAR, None), self.blend)
        }
    }
    /// The topmost shown layer with paint at (x, y), folders and layers in hidden folders skipped: the layer the Move
    /// tool's Auto-select takes. Paint a mask hides does not count.
    pub fn painted_at(&self, live: &PixBuf, x: i32, y: i32) -> Option<usize> {
        (0..self.list.len()).rev().find(|k| {
            let l = &self.list[*k];
            if l.folder || !l.shown || self.hidden_by_folder(*k) {
                return false;
            }
            let b = self.pixels(*k, live);
            let on = x >= 0 && y >= 0 && x < b.w && y < b.h;
            on && b.get(x, y)[3] > 0 && !self.masked_out(*k, live, ((y * b.w + x) * 4) as usize)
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
        Meta::of(l).hash(h);
        (l.open, self.pixels(k, live).version, self.mask_px(k, live).map(|b| b.version)).hash(h);
    }
    /// The picture that leaves the canvas: every shown layer but the guides.
    pub fn flat(&self, live: &PixBuf) -> Vec<u8> {
        if self.simple() {
            return live.px.clone();
        }
        if let Some(only) = self.but_guides() {
            return self.composed(live, &self.tree(), Some(&only));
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
        self.free_numbered("Layer")
    }
    /// The first `word` with a number after it that no layer is called yet.
    fn free_numbered(&self, word: &str) -> String {
        crate::util::text::free_name(1, |n| format!("{word} {n}"), |name| self.has_name(name))
    }
    fn has_name(&self, name: &str) -> bool {
        self.list.iter().any(|l| l.name == name)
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
        let (settings, made) = (Meta::of(&self.list[from]), self.list[from].flats_made.clone());
        self.add(live, Some(px), Some(name));
        let l = &mut self.list[self.active];
        // It stays where `add` put it, and there is one reference layer at a time.
        let (name, parent) = (l.name.clone(), l.parent);
        settings.put(l);
        l.flats_made = made;
        (l.name, l.parent, l.reference) = (name, parent, false);
        l.copy_mask(mask);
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
    /// Every buffer of the canvas that has undo steps: `live`, every layer and mask, layers kept for bringing back.
    pub fn undo_bufs<'a>(&'a mut self, live: &'a mut PixBuf) -> Vec<&'a mut PixBuf> {
        let mut bufs: Vec<&mut PixBuf> = vec![live];
        let kept = self.removed.iter_mut().flatten().flat_map(|(_, ls)| ls.iter_mut());
        for l in self.list.iter_mut().chain(self.limbo.iter_mut()).chain(kept) {
            bufs.extend(l.buf.as_mut());
            bufs.extend(l.masks.iter_mut().map(|(_, b)| b));
        }
        bufs
    }
    /// Keeps the undo memory of the whole canvas within `budget`, at most `CANVAS_UNDO_BUDGET`.
    pub fn fit_undo(&mut self, live: &mut PixBuf, budget: usize) {
        super::buf::fit_undo(&mut self.undo_bufs(live), budget.min(super::buf::CANVAS_UNDO_BUDGET));
    }
    /// The undo memory of the whole canvas.
    pub fn undo_bytes(&mut self, live: &mut PixBuf) -> usize {
        self.undo_bufs(live).iter().map(|b| b.undo_bytes()).sum()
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
        self.push(match self.edited_mask() {
            0 => Step::Paint(uid),
            mask => Step::Mask(uid, mask),
        });
    }
    /// Puts layers taken out on the "Bring back" stack (`push` trims it, keeping what undo still needs).
    pub(super) fn keep_removed(&mut self, groups: Vec<(usize, Vec<Layer>)>) {
        self.removed.push(groups);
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
            let (uid, mask) = match step {
                Step::Layers(c) => {
                    self.step_layers(live, &c, back);
                    let more = back && c.joined;
                    self.done(Step::Layers(c), at, back);
                    // The step it goes with is undone in the same go.
                    if more {
                        continue;
                    }
                    return true;
                }
                Step::Canvas(mut c) => {
                    self.swap_canvas(live, &mut c);
                    self.applied = c.aside.as_ref().map(|a| aside::wanted(a, back));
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
                Step::Aside(c) => {
                    self.applied = Some(aside::wanted(&c, back));
                    self.done(Step::Aside(c), at, back);
                    return true;
                }
                Step::Text(uid, _) | Step::Fill(uid, _) | Step::Paint(uid) => (uid, 0),
                Step::Mask(uid, mask) | Step::Moved(uid, mask, _) => (uid, mask),
            };
            // A step dropped here leaves the order: `forget_step` keeps the merges after it tied to their steps.
            let Some(here) = self.list.iter().position(|l| l.uid == uid) else {
                self.forget_step(self.history.len());
                continue;
            };
            // Leaving a mask and coming back to it would mark the whole canvas as changed.
            if here != self.active || self.edited_mask() != mask {
                self.switch(live, here);
                if mask != 0 && (self.list[here].mask_id != mask || !self.edit_mask(live, true)) {
                    self.forget_step(self.history.len());
                    continue;
                }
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
                Step::Moved(_, _, c) => self.applied = Some(aside::wanted(c, back)),
                _ => {}
            }
            // The pixels marked what they changed: marking everything composed and copied a whole big canvas for one small
            // stroke (QA-0294). Only layers that come or go with a merge change more.
            let pos = self.history.len();
            if self.merges.iter().any(|m| m.pos == pos) {
                live.dirty = Some(live.full());
            }
            if back {
                self.done(step, at, true);
                self.unmerge(live, pos);
            } else {
                self.remerge(live, pos);
                self.done(step, at, false);
            }
            self.resync();
            // A redo goes on with the step joined to this one.
            if !back && self.undone.last().is_some_and(|(s, _)| s.joined()) {
                continue;
            }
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
    /// Whether anything was done on the canvas since it opened, also when it was undone.
    pub fn touched(&self) -> bool {
        self.has_history() || !self.undone.is_empty()
    }
    /// Nothing is on the canvas: at most one colour in the lowest layer, and every layer over it clear, with no settings.
    pub fn blank(&self, live: &PixBuf) -> bool {
        self.colours.is_none()
            && self.list.iter().enumerate().all(|(k, l)| {
                let read = l.unread.is_none() && l.mask_unread.is_none();
                let plain = l.nothing_set() && l.rulers.is_none() && l.frame.is_none() && read;
                plain && {
                    let px = &self.pixels(k, live).px;
                    if k == 0 { one_colour(px) } else { px.iter().all(|v| *v == 0) }
                }
            })
    }
    /// The History panel's rows: the steps done, oldest first, and the steps undone, next redo first.
    pub fn steps(&self) -> (Vec<StepRow>, Vec<StepRow>) {
        let row = |(s, at): &(Step, i64)| {
            let (glyph, text) = s.label(&self.list);
            StepRow { glyph, text, at: *at }
        };
        // A joined step has no row of its own.
        let own = |s: &&(Step, i64)| !s.0.joined();
        (self.history.iter().filter(own).map(row).collect(), self.undone.iter().rev().filter(own).map(row).collect())
    }
    pub fn undo(&mut self, live: &mut PixBuf) -> bool {
        let done = self.step(live, true);
        self.at = self.at.saturating_sub(u64::from(done));
        done
    }
    pub fn redo(&mut self, live: &mut PixBuf) -> bool {
        let done = self.step(live, false);
        self.at += u64::from(done);
        done
    }
    /// How many steps are done.
    pub fn at(&self) -> u64 {
        self.at
    }
    /// How many of them can no longer be undone, as their pixels are gone.
    pub fn oldest(&self) -> u64 {
        self.at.saturating_sub(self.history.len() as u64)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/layers/tests.rs"]
mod tests;
