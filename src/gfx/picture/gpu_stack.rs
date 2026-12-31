//! Paint's layers composed on the GPU for the canvas (GPU drawing): every layer's pixels, mask and effects picture
//! stay on the GPU as textures, only what changed is copied up, and Kiln's layer compositor (`gfx::gpu::Compositor`,
//! shared with Rig 2D) mixes them by `Stack::draw_plan`. A whole-canvas change (an opacity, a layer shown, an undone
//! filter) then costs a draw instead of composing every pixel on the CPU and uploading the picture.
//! The CPU picture (`Doc::view`) stays the reference for picking, merging, publishing and saving.
use super::buf::{PixBuf, Rect};
use super::layers::{Picture, PlanDraw, PlanStep, Stack, mask_value};
use crate::gfx::gpu::{Compositor, DrawLayer, GRP_BEGIN, GRP_END, Gpu, GpuMask, GpuTex, LayerGeo, write_rect};
use crate::gfx::rig2d::model::Blend;
use eframe::wgpu;
use std::collections::HashMap;

/// Paint's blend modes (`layers::MODES`, by saved number) as the compositor and the layered files name them.
pub const BLENDS: [Blend; 25] = [
    Blend::Normal,
    Blend::Multiply,
    Blend::Screen,
    Blend::Overlay,
    Blend::LinearDodge,
    Blend::Darken,
    Blend::Lighten,
    Blend::ColorDodge,
    Blend::ColorBurn,
    Blend::LinearBurn,
    Blend::SoftLight,
    Blend::HardLight,
    Blend::VividLight,
    Blend::LinearLight,
    Blend::Difference,
    Blend::Exclusion,
    Blend::Subtract,
    Blend::Divide,
    Blend::Hue,
    Blend::Saturation,
    Blend::Color,
    Blend::Luminosity,
    Blend::DarkerColor,
    Blend::LighterColor,
    Blend::Dissolve,
];
/// The compositor's and the files' blend mode for a Paint mode number.
pub fn blend_of(mode: u8) -> Blend {
    BLENDS.get(mode as usize).copied().unwrap_or(Blend::Normal)
}
/// Paint's number for a blend mode. PinLight and HardMix have no Paint mode and show as Normal.
pub fn mode_of(b: Blend) -> u8 {
    BLENDS.iter().position(|m| *m == b).unwrap_or(0) as u8
}

/// A layer picture on the GPU and what it was copied from.
struct Held {
    kept: Kept,
    /// The buffer's pixel storage when copied: another buffer for the same layer means copy it all.
    from: usize,
    size: (i32, i32),
    /// The serial of a picture Paint makes (`copy_made`); 0 for pixels and masks.
    serial: u64,
    seen: bool,
}
enum Kept {
    Colour(GpuTex),
    Mask(GpuMask),
}

pub struct GpuStack {
    g: Gpu,
    comp: Compositor,
    quad: LayerGeo,
    held: HashMap<(u32, Picture), Held>,
    /// The grid of each wiggly layer by uid: the pictures of one draw may not share a grid that is bent differently.
    bent: HashMap<u32, LayerGeo>,
    /// The steps the display texture was last drawn from.
    drawn: Option<Vec<PlanStep>>,
    /// Bytes copied to the GPU so far (tests and the benchmark read it).
    pub uploaded_bytes: u64,
    /// What this `sync` copied: None = nothing, Some(None) = a whole picture, Some(Some(r)) = only inside `r`.
    changed: Option<Option<Rect>>,
}

/// The most GPU memory the compositor's targets may take before the CPU draws the canvas instead: one folder level
/// on an 8192 px canvas (2.25 GB), eight on a 4096 px one.
const TARGET_BUDGET: u64 = 5 << 29;

/// How deep the plan's folders nest (0 for none).
pub fn plan_depth(plan: &[PlanStep]) -> usize {
    let (mut open, mut deepest) = (0usize, 0usize);
    for step in plan {
        match step {
            PlanStep::Begin { .. } => {
                open += 1;
                deepest = deepest.max(open);
            }
            PlanStep::End => open = open.saturating_sub(1),
            PlanStep::Draw(_) => {}
        }
    }
    deepest
}

/// The bytes of the compositor's targets for a `w` by `h` canvas with folders `depth` deep: per level a stage and a
/// scratch texture of 8 bytes a pixel, plus the 4-byte display.
pub fn targets_bytes(w: u64, h: u64, depth: usize) -> u64 {
    w * h * (16 * (depth as u64 + 1) + 4)
}

/// The bytes a `GpuStack` takes to draw `stack`, whether it does now or not; 0 for one it leaves to the CPU
/// (but for a canvas bigger than a texture of this card may be, which only `sync` knows).
pub fn needed_bytes(stack: &mut Stack, live: &mut PixBuf) -> u64 {
    if stack.simple() {
        return 0;
    }
    let Some(plan) = stack.draw_plan(live) else { return 0 };
    let (w, h) = (live.w.max(0) as u64, live.h.max(0) as u64);
    let targets = targets_bytes(w, h, plan_depth(&plan));
    if targets > TARGET_BUDGET {
        return 0;
    }
    let effects = stack.list.iter().filter(|l| l.effects.any()).count() as u64 * 4;
    let pictures: u64 = stack.picture_bufs(live).iter().map(|(_, picture, _)| if *picture == Picture::Mask { 1 } else { 4 }).sum();
    w * h * (effects + pictures) + targets
}

impl GpuStack {
    pub fn new(g: &Gpu) -> Self {
        GpuStack {
            g: g.clone(),
            comp: Compositor::new(g),
            quad: LayerGeo::new(g, 1, 1),
            held: HashMap::new(),
            bent: HashMap::new(),
            drawn: None,
            uploaded_bytes: 0,
            changed: None,
        }
    }
    /// The composed picture, premultiplied by alpha (the compositor's transparent output). Valid after `sync`
    /// returned true.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.comp.display_view.as_ref()
    }
    /// Copies what changed and draws the picture again if anything did. False when the GPU cannot draw this
    /// stack (the canvas is bigger than a texture may be, or `draw_plan` needs the CPU): the caller composes it on
    /// the CPU this frame.
    pub fn sync(&mut self, stack: &mut Stack, live: &mut PixBuf) -> bool {
        let max = self.g.device.limits().max_texture_dimension_2d as i32;
        if live.w <= 0 || live.h <= 0 || live.w > max || live.h > max {
            self.held.clear();
            self.fall_back();
            return false;
        }
        let Some(plan) = stack.draw_plan(live) else {
            // Kept for the layers still there, so coming back copies only what changed meanwhile.
            self.held.retain(|(uid, _), _| stack.list.iter().any(|l| l.uid == *uid));
            self.fall_back();
            return false;
        };
        if targets_bytes(live.w as u64, live.h as u64, plan_depth(&plan)) > TARGET_BUDGET {
            // Too much GPU memory for the folder levels on this canvas: the CPU draws it (B15).
            self.fall_back();
            return false;
        }
        let before = self.uploaded_bytes;
        self.changed = None;
        // Read before the pixel copies clear it: the effects picture of the current layer changed this far out.
        let live_changed = live.px_dirty.map(|d| stack.fx_area(d));
        let fx = stack.fx_pictures(live, live_changed);
        for h in self.held.values_mut() {
            h.seen = false;
        }
        for (k, picture) in fx.iter().enumerate() {
            if let Some((px, serial, patched)) = picture {
                self.copy_made((stack.list[k].uid, Picture::Effects), px, *serial, (live.w, live.h), *patched);
            }
        }
        for step in &plan {
            if let PlanStep::Draw(PlanDraw { uid, picture, correction: Some(c), .. }) = step {
                let table = c.map().table();
                self.copy_made((*uid, *picture), &table, c.mark(), (table.len() as i32 / 4, 1), None);
            }
        }
        for (uid, picture, buf) in stack.picture_bufs(live) {
            self.copy_buf(uid, picture, buf);
        }
        self.held.retain(|_, h| h.seen);
        let linear = stack.blend == super::layers::BlendSpace::Linear;
        if self.comp.linear != linear {
            // Every pixel of the kept picture was blended the other way: draw it all again.
            self.comp.linear = linear;
            self.drawn = None;
        }
        if self.uploaded_bytes == before && self.drawn.as_ref() == Some(&plan) && self.comp.size == (live.w as u32, live.h as u32) {
            return true;
        }
        let same = self.drawn.as_ref() == Some(&plan) && self.comp.size == (live.w as u32, live.h as u32);
        // Only the copied area is drawn again when the layers are the same: a dab on a big canvas costs its size (B2).
        let reach = stack.wiggle_reach();
        let area =
            if same { self.changed.flatten().map(|r| Rect::new(r.x - reach, r.y - reach, r.w + 2 * reach, r.h + 2 * reach)) } else { None };
        if !self.draw(&plan, live.w as u32, live.h as u32, area) {
            return false;
        }
        self.drawn = Some(plan);
        true
    }
    /// Notes that rectangle `r` of a picture was copied (None = all of it).
    fn note(&mut self, r: Option<Rect>) {
        self.changed = Some(match (self.changed, r) {
            (None, r) => r,
            (Some(Some(a)), Some(b)) => Some(a.union(&b)),
            _ => None,
        });
    }
    /// Lets go of the compositor's targets while the CPU draws the canvas (they are made again on the next draw).
    fn fall_back(&mut self) {
        self.comp.free_targets();
        self.drawn = None;
    }
    /// Makes the texture for `key` hold `buf`, copying only `px_dirty` when the same buffer was copied before.
    fn copy_buf(&mut self, uid: u32, picture: Picture, buf: &mut PixBuf) {
        let key = (uid, picture);
        let from = buf.px.as_ptr() as usize;
        let size = (buf.w, buf.h);
        let area = match self.held.get(&key) {
            Some(h) if h.from == from && h.size == size => buf.px_dirty.map(|d| d.clip(buf.w, buf.h)),
            _ => {
                self.held.remove(&key);
                Some(buf.full())
            }
        };
        buf.px_dirty = None;
        if let Some(r) = area.filter(|r| !r.is_empty()) {
            match self.held.get(&key) {
                Some(h) => self.write(&h.kept, &buf.px, buf.w, r),
                None => {
                    let kept = self.make(picture, &buf.px, buf.w, buf.h);
                    self.held.insert(key, Held { kept, from, size, serial: 0, seen: true });
                }
            }
            self.note(Some(r));
            self.uploaded_bytes += (r.w * r.h) as u64 * if picture == Picture::Mask { 1 } else { 4 };
        }
        if let Some(h) = self.held.get_mut(&key) {
            h.seen = true;
        }
    }
    /// As `copy_buf` for a picture Paint makes (effects, a correction's table): `serial` changes when it is made again,
    /// `patch` is the part changed since.
    fn copy_made(&mut self, key: (u32, Picture), px: &[u8], serial: u64, size: (i32, i32), patch: Option<Rect>) {
        let same = self.held.get(&key).is_some_and(|h| h.serial == serial && h.size == size);
        let area = if same { patch.map(|r| r.clip(size.0, size.1)) } else { Some(Rect::new(0, 0, size.0, size.1)) };
        if !same {
            let kept = self.make(key.1, px, size.0, size.1);
            self.held.insert(key, Held { kept, from: 0, size, serial, seen: true });
        } else if let Some(r) = area.filter(|r| !r.is_empty())
            && let Some(h) = self.held.get(&key)
        {
            self.write(&h.kept, px, size.0, r);
        }
        if let Some(r) = area.filter(|r| !r.is_empty()) {
            self.note(Some(r));
            self.uploaded_bytes += (r.w * r.h * 4) as u64;
        }
        if let Some(h) = self.held.get_mut(&key) {
            h.seen = true;
        }
    }
    /// A new texture from RGBA pixels: colour as it is, a mask as one value per pixel (`mask_value`).
    fn make(&self, picture: Picture, px: &[u8], w: i32, h: i32) -> Kept {
        if picture == Picture::Mask {
            let values: Vec<u8> = px.chunks_exact(4).map(mask_value).collect();
            Kept::Mask(GpuMask { tex: GpuTex::r8(&self.g, w as u32, h as u32, &values), x: 0, y: 0, init: 1.0 })
        } else {
            Kept::Colour(GpuTex::rgba8(&self.g, w as u32, h as u32, px))
        }
    }
    /// Copies rectangle `r` of RGBA pixels `px` (rows `w` wide) into `kept`.
    fn write(&self, kept: &Kept, px: &[u8], w: i32, r: Rect) {
        let rect = [r.x as u32, r.y as u32, r.w as u32, r.h as u32];
        match kept {
            Kept::Colour(t) => t.write_rgba8_rect(&self.g, px, w as u32, rect),
            Kept::Mask(m) => {
                let mut values = Vec::with_capacity((r.w * r.h) as usize);
                for y in r.y..r.y + r.h {
                    let i = ((y * w + r.x) * 4) as usize;
                    values.extend(px[i..i + (r.w * 4) as usize].chunks_exact(4).map(mask_value));
                }
                write_rect(&self.g.queue, &m.tex.tex, &values, r.w as u32, rect);
            }
        }
    }
    /// Where the grid of every wiggly layer in `plan` goes, each with a grid of its own in `bent`.
    fn bend(&mut self, plan: &[PlanStep], w: i32, h: i32) -> HashMap<u32, Vec<[f32; 2]>> {
        let mut to = HashMap::new();
        for step in plan {
            let PlanStep::Draw(PlanDraw { uid, wiggle: Some((wiggle, picture)), .. }) = step else { continue };
            if to.contains_key(uid) {
                continue;
            }
            let bend = wiggle.bend(w, h, *picture);
            let (cols, rows) = bend.cells();
            if self.bent.get(uid).is_none_or(|g| (g.cols, g.rows) != (cols, rows)) {
                self.bent.insert(*uid, LayerGeo::new(&self.g, cols, rows));
            }
            to.insert(*uid, bend.positions());
        }
        self.bent.retain(|uid, _| to.contains_key(uid));
        to
    }
    /// Draws `plan` into the display texture, only inside `area` when given. False when a picture it names is
    /// missing.
    fn draw(&mut self, plan: &[PlanStep], w: u32, h: u32, area: Option<Rect>) -> bool {
        // New targets hold nothing yet: the whole picture is drawn.
        let area = if self.comp.resize(w, h) { None } else { area };
        let bends = self.bend(plan, w as i32, h as i32);
        let (wf, hf) = (w as f32, h as f32);
        let whole = [0.0, 0.0, wf, hf];
        let colour = |uid: u32, picture: Picture| match self.held.get(&(uid, picture)).map(|h| &h.kept) {
            Some(Kept::Colour(t)) => Some(t),
            _ => None,
        };
        let quad = &self.quad;
        let layer = |color, opacity, mode, grp| whole_layer(color, quad, (wf, hf), opacity, mode, grp);
        let Some(any) = self.held.values().find_map(|h| match &h.kept {
            Kept::Colour(t) => Some(t),
            Kept::Mask(_) => None,
        }) else {
            // Nothing to draw from yet (every layer hidden on a fresh stack): an empty picture.
            self.comp.compose(&[], [0.0; 3], true);
            return true;
        };
        let mut layers = Vec::with_capacity(plan.len());
        for step in plan {
            match step {
                // The group's own picture is the compositor's; `color` only fills the field.
                PlanStep::Begin { opacity, mode } => layers.push(layer(any, *opacity, *mode, GRP_BEGIN)),
                PlanStep::End => layers.push(layer(any, 1.0, 0, GRP_END)),
                PlanStep::Draw(d) => {
                    let PlanDraw { uid, picture, opacity, mode, tint, masked, clip, correction, wiggle, .. } = d;
                    let Some(color) = colour(*uid, *picture) else { return false };
                    let mut l = layer(color, *opacity, *mode, 0);
                    l.correct = correction.as_ref().map(|c| c.map());
                    if wiggle.is_some()
                        && let (Some(geo), Some(to)) = (self.bent.get(uid), bends.get(uid))
                    {
                        (l.geo, l.positions, l.smooth) = (geo, to.clone(), true);
                    }
                    if let Some(t) = tint {
                        l.tint = t.map(|c| c as f32 / 255.0);
                        l.tint_as_colour = true;
                    }
                    if *masked {
                        match self.held.get(&(*uid, Picture::Mask)).map(|h| &h.kept) {
                            Some(Kept::Mask(m)) => l.masks.push(m),
                            _ => return false,
                        }
                    }
                    if let Some(base) = clip {
                        let Some(t) = colour(*base, Picture::Pixels) else { return false };
                        l.clip = Some((t, whole));
                    }
                    layers.push(l);
                }
            }
        }
        let area = area.map(|r| [r.x.max(0) as u32, r.y.max(0) as u32, (r.x + r.w).max(0) as u32, (r.y + r.h).max(0) as u32]);
        self.comp.compose_in(&layers, [0.0; 3], true, area);
        true
    }
    /// The display texture read back (tests).
    #[cfg(test)]
    pub fn read(&self) -> Vec<u8> {
        self.comp.read_display()
    }
}

/// `color` over the whole canvas, as one compositor layer.
fn whole_layer<'a>(color: &'a GpuTex, quad: &'a LayerGeo, (w, h): (f32, f32), opacity: f32, mode: u8, grp: u8) -> DrawLayer<'a> {
    DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        color,
        geo: quad,
        positions: vec![[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]],
        src: [0.0, 0.0, w, h],
        opacity,
        blend: blend_of(mode),
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: None,
        grp,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/gpu_stack/tests.rs"]
mod tests;
