use super::super::buf::PixBuf;
use super::super::ops::{self, Img};
use super::aside::{self, Aside, Pair};
use super::settings::Meta;
use super::{BlendSpace, Decal, Fill, Flats, Layer, Linked, Merge, Remap, RulerLayer, Slots, Stack, TextLayer};
use std::sync::Arc;

/// One undo step of the layer list: the layers, their order and settings before and after, and which layer was current.
pub(super) struct Change {
    before: Vec<Meta>,
    after: Vec<Meta>,
    from: u32,
    to: u32,
    /// Undone and redone together with the step before it (`Stack::join_step`).
    pub(super) joined: bool,
}

impl Change {
    fn label(&self) -> (&'static str, String) {
        // A frame comes and goes with its layers: the step is named after it.
        let lead = |m: &[Meta]| m.iter().rev().find(|m| m.frame.is_some()).or(m.first()).cloned();
        let name = |m: &[Meta]| lead(m).map_or(String::new(), |m| m.name);
        let gone: Vec<Meta> = self.before.iter().filter(|b| !self.after.iter().any(|a| a.uid == b.uid)).cloned().collect();
        let new: Vec<Meta> = self.after.iter().filter(|a| !self.before.iter().any(|b| b.uid == a.uid)).cloned().collect();
        if !new.is_empty() {
            return (
                "plus",
                format!(
                    "New {}: {}",
                    if new.iter().any(|m| m.frame.is_some()) {
                        "frame"
                    } else if new[0].folder {
                        "folder"
                    } else if new[0].rulers.is_some() {
                        "ruler layer"
                    } else if new[0].correction.is_some() {
                        "correction layer"
                    } else if new[0].linked.is_some() {
                        "linked layer"
                    } else if new[0].flats.is_some() {
                        "flats layer"
                    } else {
                        "layer"
                    },
                    name(&new)
                ),
            );
        }
        if !gone.is_empty() {
            return ("delete", format!("Delete {}", name(&gone)));
        }
        let changed = self.after.iter().find(|a| self.before.iter().find(|b| b.uid == a.uid).is_some_and(|b| b != *a));
        let Some(a) = changed else {
            return ("move", "Move layer".to_string());
        };
        let Some(b) = self.before.iter().find(|b| b.uid == a.uid) else {
            return ("layers", "Change layer".to_string());
        };
        if a.name != b.name {
            ("rename", format!("Rename to {}", a.name))
        } else if a.shown != b.shown {
            ("eye", format!("{} {}", if a.shown { "Show" } else { "Hide" }, a.name))
        } else if a.opacity != b.opacity {
            ("layers", format!("Opacity of {}", a.name))
        } else if a.mode != b.mode {
            ("blend", format!("Blend mode of {}", a.name))
        } else if a.frame != b.frame {
            ("animate", format!("Time of {}", a.name))
        } else if a.isolated != b.isolated {
            ("group", format!("{} {}", if a.isolated { "Isolate" } else { "Pass through" }, a.name))
        } else if (a.keep_alpha, a.lock_pixels, a.lock_pos) != (b.keep_alpha, b.lock_pixels, b.lock_pos) {
            ("lock", format!("Lock on {}", a.name))
        } else if a.mask_id != b.mask_id {
            ("mask", format!("{} mask on {}", if a.mask_id != 0 { "Add" } else { "Delete" }, a.name))
        } else if a.mask_on != b.mask_on {
            ("mask", format!("Turn {} mask {}", a.name, if a.mask_on { "on" } else { "off" }))
        } else if a.fill != b.fill {
            ("bucket", format!("Fill of {}", a.name))
        } else if a.text != b.text {
            ("text", format!("Text of {}", a.name))
        } else if a.decal != b.decal {
            ("decal", format!("Decal {}", a.name))
        } else if a.rulers != b.rulers {
            ("measure", format!("Rulers of {}", a.name))
        } else if a.correction != b.correction {
            ("sliders", format!("Correction of {}", a.name))
        } else if a.linked != b.linked {
            let wire = |m: &Meta| m.linked.as_ref().map(|l| (l.from, l.out));
            let what = match (wire(b), wire(a)) {
                (_, None) => "Cut the wire of",
                (was, now) if was != now => "Wire of",
                _ => "Place",
            };
            ("link", format!("{what} {}", a.name))
        } else if a.guide != b.guide {
            ("onion", format!("{} {}", if a.guide { "Guide:" } else { "No guide:" }, a.name))
        } else if a.gives != b.gives {
            ("nodes", format!("{} {}", if a.gives { "Artboard dot for" } else { "No artboard dot for" }, a.name))
        } else if a.flats != b.flats {
            ("scribble", format!("Scribbles on {}", a.name))
        } else if a.effects != b.effects {
            ("fxlayer", format!("Effects of {}", a.name))
        } else if a.parent != b.parent {
            ("folder", format!("Move {}", a.name))
        } else {
            ("layers", format!("Change {}", a.name))
        }
    }
}

/// How many removals "Bring back" keeps when no undo step needs them.
const REMOVED_KEPT: usize = 32;

/// How many steps the layer list remembers (each layer's pixels keep their own, shorter history: `buf.rs`).
pub const KEPT: usize = 400;

/// One row of the History panel: the step's icon, its words and the Unix second it was done.
#[derive(Clone, Debug, PartialEq)]
pub struct StepRow {
    pub glyph: &'static str,
    pub text: String,
    pub at: i64,
}

/// One entry of the undo order: a stroke on a layer or on its mask, or a change of the layer list.
pub(super) enum Step {
    Paint(u32),
    /// On the mask with this number (`Layer::mask_id`).
    Mask(u32, u32),
    /// A text layer's words or settings changed with its pixels: the settings before and after.
    Text(u32, Box<(TextLayer, TextLayer)>),
    /// A fill layer's settings changed with its pixels: the settings before and after.
    Fill(u32, Box<(Fill, Fill)>),
    Layers(Box<Change>),
    /// A change of the whole canvas (Resize, Crop, Rotate, Flip): every layer's pictures at once.
    Canvas(Box<Canvas>),
    /// A change of canvas state kept outside the layers (selection, guides, drawing rulers): before and after.
    Aside(Pair),
    /// The canvas mixes its colours in other numbers (Linear blending): before and after.
    Blend(BlendSpace, BlendSpace),
    /// Pixels and what is kept outside the layers changed together (a transform kept and its selection), on the layer or on its mask with this number (0 on
    /// the layer): one undo puts both back.
    Moved(u32, u32, Pair),
}

impl Step {
    /// Whether it goes together with the step before it.
    pub(super) fn joined(&self) -> bool {
        matches!(self, Step::Layers(c) if c.joined)
    }
}

/// Which picture of a layer a `Pic` is.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Pixels,
    /// The mask with this number, in use or kept for undo.
    Mask(u32),
}

/// One picture of one layer, as it is on the other side of a `Canvas` step.
struct Pic {
    uid: u32,
    part: Part,
    w: i32,
    h: i32,
    px: Vec<u8>,
}

/// What a layer without paint of its own is made from, by layer uid.
struct Look {
    uid: u32,
    fill: Option<Fill>,
    text: Option<TextLayer>,
    rulers: Option<RulerLayer>,
    linked: Option<Linked>,
    decal: Option<Arc<Decal>>,
    /// The scribbles, and those the pixels were made from.
    flats: [Option<Arc<Flats>>; 2],
}

impl Look {
    fn of(l: &Layer) -> Look {
        Look {
            uid: l.uid,
            fill: l.fill,
            text: l.text.clone(),
            rulers: l.rulers.clone(),
            linked: l.linked.clone(),
            decal: l.decal.clone(),
            flats: [l.flats.clone(), l.flats_made.clone()],
        }
    }
    fn swap(&mut self, l: &mut Layer) {
        std::mem::swap(&mut l.fill, &mut self.fill);
        std::mem::swap(&mut l.text, &mut self.text);
        std::mem::swap(&mut l.rulers, &mut self.rulers);
        std::mem::swap(&mut l.linked, &mut self.linked);
        std::mem::swap(&mut l.decal, &mut self.decal);
        std::mem::swap(&mut l.flats, &mut self.flats[0]);
        std::mem::swap(&mut l.flats_made, &mut self.flats[1]);
    }
}

/// A canvas-wide step: every picture of every layer (those in the list, waiting for redo and in "Bring back") as
/// it is on the other side of the step, swapped in by undo and swapped back by redo. The pixels' own histories
/// keep no entry for it, so their older entries stay at the size they were made at.
pub(super) struct Canvas {
    glyph: &'static str,
    text: &'static str,
    /// The canvas size on the other side.
    size: (i32, i32),
    pics: Vec<Pic>,
    /// Fill, text, ruler and flats layer settings on the other side, which move and scale with the canvas (C6).
    looks: Vec<Look>,
    /// The slots of an indexed canvas on the other side, for a step that changes them (outer None: it does not).
    colours: Option<Option<Arc<Slots>>>,
    /// The step only changed what the slots look like: undo recolours the pictures, so it holds none.
    by_slot: bool,
    /// For a step that leaves the slots as they are: those its pictures are in, as they may change meanwhile.
    slots: Option<Arc<Slots>>,
    /// The guides before and after a step that moved them with the picture.
    pub(super) aside: Option<Pair>,
}

impl Canvas {
    fn bytes(&self) -> usize {
        self.pics.iter().map(|p| p.px.len()).sum()
    }
}

/// How many bytes undo may keep in canvas-wide steps, layers taken out and selections together; past it the oldest
/// go, with every step before them.
const CANVAS_BUDGET: usize = 768 << 20;

/// The pictures of `l`, each with its part.
fn parts(l: &mut Layer) -> impl Iterator<Item = (Part, &mut PixBuf)> {
    l.buf.as_mut().map(|b| (Part::Pixels, b)).into_iter().chain(l.masks.iter_mut().map(|(id, b)| (Part::Mask(*id), b)))
}

impl Step {
    /// The History panel's icon and words for this step; `list` names the layer a stroke was on.
    pub(super) fn label(&self, list: &[Layer]) -> (&'static str, String) {
        match self {
            Step::Moved(uid, _, c) => {
                let (icon, word) = c.0.with_pixels();
                let on = list.iter().find(|l| l.uid == *uid).map_or(String::new(), |l| format!(" on {}", l.name));
                (icon, format!("{word}{on}"))
            }
            Step::Paint(uid) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("brush", format!("Paint on {}", l.name)),
                None => ("brush", "Paint".to_string()),
            },
            Step::Mask(uid, _) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("mask", format!("Paint on the mask of {}", l.name)),
                None => ("mask", "Paint on a mask".to_string()),
            },
            Step::Text(uid, _) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("edit", format!("Edit {}", l.name)),
                None => ("edit", "Edit text".to_string()),
            },
            Step::Fill(uid, _) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("bucket", format!("Fill of {}", l.name)),
                None => ("bucket", "Fill".to_string()),
            },
            Step::Layers(c) => c.label(),
            Step::Canvas(c) => (c.glyph, c.text.to_string()),
            Step::Aside(c) => c.0.label(&*c.1),
            Step::Blend(_, now) => {
                ("blend", if *now == BlendSpace::Linear { "Linear blending on" } else { "Linear blending off" }.to_string())
            }
        }
    }
    /// The big things it holds for state kept outside the layers (`Aside::weighs`).
    fn weighs(&self) -> Vec<(usize, usize)> {
        match self {
            Step::Aside(c) => c.0.weighs(&*c.1),
            Step::Moved(_, _, c) => c.0.weighs(&*c.1),
            _ => vec![],
        }
    }
    fn uses(&self, uid: u32) -> bool {
        match self {
            Step::Paint(_) | Step::Mask(..) | Step::Text(..) | Step::Fill(..) | Step::Aside(_) | Step::Blend(..) | Step::Moved(..) => false,
            Step::Layers(c) => c.before.iter().chain(&c.after).any(|m| m.uid == uid),
            Step::Canvas(c) => c.pics.iter().any(|p| p.uid == uid),
        }
    }
    /// The masks undoing or redoing the step asks for, each as its layer's uid and its own number.
    pub(super) fn masks(&self) -> Vec<(u32, u32)> {
        let all = match self {
            Step::Mask(uid, mask) | Step::Moved(uid, mask, _) => vec![(*uid, *mask)],
            Step::Layers(c) => c.before.iter().chain(&c.after).map(|m| (m.uid, m.mask_id)).collect(),
            _ => vec![],
        };
        all.into_iter().filter(|(_, mask)| *mask != 0).collect()
    }
}

impl Merge {
    /// The masks undoing the merge asks for, as `Step::masks`.
    pub(super) fn masks(&self) -> impl Iterator<Item = (u32, u32)> {
        self.low_mask.into_iter().chain(self.gone.iter().map(|(_, m)| (m.uid, m.mask_id)))
    }
}

impl Stack {
    fn metas(&self) -> Vec<Meta> {
        self.list.iter().map(Meta::of).collect()
    }
    /// Takes the layer list as it is now as the starting point of the next change (after a merge, which has its own
    /// undo step, and after undo or redo).
    pub(super) fn resync(&mut self) {
        self.last = Some(self.metas());
        self.last_active = self.list[self.active].uid;
    }
    /// Layer changes made through the panel (add, delete, move, folders, opacity, blend mode, visibility, colour,
    /// names) are found by comparing the list with how it was at the last call, so every way of making one is
    /// undoable without each tool recording its own. `settled` is false while a pointer is down: a slider drag is
    /// one step, taken when it is let go.
    pub fn track(&mut self, settled: bool) {
        let now = self.metas();
        let Some(last) = &self.last else {
            self.resync();
            return;
        };
        if *last == now {
            self.last_active = self.list[self.active].uid;
            return;
        }
        if !settled {
            return;
        }
        let change = Change { before: last.clone(), after: now, from: self.last_active, to: self.list[self.active].uid, joined: false };
        self.resync();
        self.push(Step::Layers(Box::new(change)));
    }
    /// A change of the selection as one step; `before` and `after` are what undo and redo put back.
    pub fn push_aside(&mut self, before: impl Aside, after: impl Aside) {
        self.push(Step::Aside(aside::pair(before, after)));
    }
    /// The next step of undo, or of `redo`: None without one, else what a `push_aside` step had before, None for a step of
    /// the layers.
    pub fn next_aside(&self, redo: bool) -> Option<Option<&dyn Aside>> {
        let len = self.history.len();
        let steps = if redo { &self.undone } else { &self.history };
        match &steps.last()?.0 {
            Step::Aside(pair) if redo || self.merges.iter().all(|m| m.pos < len) => Some(Some(&*pair.0)),
            _ => Some(None),
        }
    }
    /// Pixels written with a change of the selection, as one step (a transform kept).
    pub fn wrote_moving(&mut self, before: impl Aside, after: impl Aside) {
        let uid = self.list[self.active].uid;
        self.push(Step::Moved(uid, self.edited_mask(), aside::pair(before, after)));
    }
    /// Makes the layer changes not yet filed part of the newest step, so one undo takes both back.
    pub fn join_step(&mut self) {
        let before = self.history.len();
        self.track(true);
        if self.history.len() > before
            && let Some((Step::Layers(c), _)) = self.history.last_mut()
        {
            c.joined = true;
        }
    }
    pub(super) fn push(&mut self, step: Step) {
        let len = self.history.len();
        self.merges.retain(|m| m.pos < len);
        self.history.push((step, crate::util::time::unix_now()));
        if self.history.len() > KEPT {
            self.drop_oldest(1);
        }
        self.at += 1;
        self.undone.clear();
        // What the cleared redo steps would have put back can never come back now.
        for l in self.list.iter_mut() {
            for (_, b) in parts(l) {
                b.drop_redo();
            }
        }
        self.keep_budget(CANVAS_BUDGET);
        self.prune_removed();
    }
    /// Whether an undo or redo step, or a merge still in the order, can ask for layer `uid`.
    fn needs(&self, uid: u32) -> bool {
        self.history.iter().chain(&self.undone).any(|(s, _)| s.uses(uid)) || self.merges.iter().any(|m| m.took(uid))
    }
    /// Whether layer `uid` is here or can still come back.
    pub fn may_show(&self, uid: u32) -> bool {
        let removed = self.removed.iter().flatten().flat_map(|(_, g)| g);
        self.list.iter().chain(&self.limbo).chain(removed).any(|l| l.uid == uid) || self.needs(uid)
    }
    /// Whether no step needs the layers of removal `e` in "Bring back".
    fn spare(&self, e: &[(usize, Vec<Layer>)]) -> bool {
        !e.iter().flat_map(|(_, g)| g).any(|l| self.needs(l.uid))
    }
    /// Forgets the oldest `n` steps.
    pub(super) fn drop_oldest(&mut self, n: usize) {
        let n = n.min(self.history.len());
        if n == 0 {
            return;
        }
        // Never leave a joined step without the one it goes with.
        let n = n + self.history[n..].iter().take_while(|(s, _)| s.joined()).count();
        self.history.drain(..n);
        self.merges.retain_mut(|m| match m.pos.checked_sub(n) {
            Some(p) => {
                m.pos = p;
                true
            }
            None => false,
        });
    }
    /// The bytes undo holds outside the layers in the list: canvas-wide steps, layers, masks and reference images taken
    /// out, and selections (steps share a selection's mask, which counts once). The newest removal does not count
    /// once only "Bring back" keeps it: it always stays, and must not cost the steps their place.
    fn held_bytes(&self) -> usize {
        let layer = |l: &Layer| l.buf.iter().chain(l.masks.iter().map(|(_, b)| b)).map(|b| b.px.len()).sum::<usize>();
        let taken = |l: &Layer| l.masks.iter().filter(|(id, _)| *id != l.mask_id).map(|(_, b)| b.px.len()).sum::<usize>();
        let masks_away: usize = self.list.iter().map(taken).sum();
        let newest = self.removed.len().saturating_sub(1);
        let counted = self.removed.iter().enumerate().filter(|(i, e)| *i < newest || !self.spare(e)).flat_map(|(_, e)| e);
        let away: usize = self.limbo.iter().chain(counted.flat_map(|(_, g)| g)).map(layer).sum();
        let (mut canvases, mut asides) = (0, std::collections::HashMap::new());
        for (step, _) in &self.history {
            if let Step::Canvas(c) = step {
                canvases += c.bytes();
            }
            asides.extend(step.weighs());
        }
        away + masks_away + canvases + asides.values().sum::<usize>()
    }
    /// Past `budget` bytes, first the oldest removals no step needs go, then the oldest steps that hold much, each
    /// with every step before it (those cannot be undone without it). The newest removal and step always stay.
    pub(super) fn keep_budget(&mut self, budget: usize) {
        loop {
            // A merge still in the order needs its layers too: an undone Bring back leaves them in `limbo`.
            let limbo = std::mem::take(&mut self.limbo);
            self.limbo = limbo.into_iter().filter(|l| self.needs(l.uid)).collect();
            self.prune_masks();
            if self.held_bytes() <= budget {
                return;
            }
            if let Some(e) = self.removed.iter().position(|e| self.spare(e)).filter(|e| e + 1 < self.removed.len()) {
                self.removed.remove(e);
                continue;
            }
            let away: Vec<u32> = self.limbo.iter().chain(self.removed.iter().flatten().flat_map(|(_, g)| g)).map(|l| l.uid).collect();
            let last = self.history.len().saturating_sub(1);
            let unused =
                |(uid, mask): (u32, u32)| self.list.iter().any(|l| l.uid == uid && l.mask_id != mask && l.kept_mask(mask).is_some());
            let heavy = |i: &usize| {
                let step = &self.history[*i].0;
                matches!(step, Step::Canvas(_))
                    || step.masks().into_iter().any(unused)
                    || self.merges.iter().any(|m| m.pos == *i && m.masks().any(unused))
                    || !step.weighs().is_empty()
                    || away.iter().any(|uid| step.uses(*uid) || self.merges.iter().any(|m| m.pos == *i && m.took(*uid)))
            };
            let Some(i) = (0..last).find(heavy) else { return };
            self.drop_oldest(i + 1);
        }
    }
    /// "Bring back" keeps the last `REMOVED_KEPT` removals, and longer those an undo or redo step still needs.
    fn prune_removed(&mut self) {
        while self.removed.len() > REMOVED_KEPT {
            let Some(e) = self.removed.iter().position(|e| self.spare(e)) else { return };
            self.removed.remove(e);
        }
    }
    /// Drops the history rows whose pixels their layer no longer keeps (each buffer keeps its own, shorter history:
    /// `PixBuf::trim`), with every row before them, so History lists only steps undo can still do. Called every frame.
    pub fn forget_lost(&mut self, live: &PixBuf) {
        // By layer and, for steps on a mask, the mask's number.
        let mut rows: std::collections::HashMap<(u32, u32), Vec<usize>> = Default::default();
        for (i, (s, _)) in self.history.iter().enumerate() {
            let key = match s {
                Step::Paint(u) | Step::Text(u, _) | Step::Fill(u, _) => (*u, 0),
                Step::Mask(u, mask) | Step::Moved(u, mask, _) => (*u, *mask),
                Step::Layers(_) | Step::Canvas(_) | Step::Aside(_) | Step::Blend(..) => continue,
            };
            rows.entry(key).or_default().push(i);
        }
        let mut cut = 0;
        for ((uid, mask), r) in rows {
            let Some(k) = self.index_of(uid) else { continue };
            let kept = match mask {
                0 => self.pixels(k, live).undo_len(),
                _ if k == self.active && self.edited_mask() == mask => live.undo_len(),
                _ => self.list[k].kept_mask(mask).map_or(0, PixBuf::undo_len),
            };
            if r.len() > kept {
                cut = cut.max(r[r.len() - kept - 1] + 1);
            }
        }
        self.drop_oldest(cut);
    }
    /// Every layer, wherever it is: in the list, waiting for a redo (`limbo`) or in "Bring back".
    pub(super) fn every_layer(&mut self) -> impl Iterator<Item = &mut Layer> + '_ {
        self.list.iter_mut().chain(self.limbo.iter_mut()).chain(self.removed.iter_mut().flatten().flat_map(|(_, g)| g.iter_mut()))
    }
    /// Puts the live buffer back in its layer, off the mask, so every picture is in a layer; `unpark` undoes it.
    fn park(&mut self, live: &mut PixBuf) -> (bool, bool, u64) {
        let (edit, view) = (self.mask_edit, self.mask_view);
        self.edit_mask(live, false);
        live.end();
        let version = live.version;
        self.list[self.active].buf = Some(std::mem::replace(live, PixBuf::new(1, 1, vec![0; 4])));
        (edit, view, version)
    }
    fn unpark(&mut self, live: &mut PixBuf, (edit, view, version): (bool, bool, u64)) {
        if let Some(mut b) = self.list[self.active].buf.take() {
            b.resized = true;
            b.dirty = Some(b.full());
            b.version = b.version.max(version) + 1;
            *live = b;
        }
        if edit && self.edit_mask(live, true) {
            self.mask_view = view;
        }
        if let Ok(mut cache) = self.fx_cache.lock() {
            cache.clear();
        }
    }
    /// Changes every picture of every layer with `f` (Resize, Crop, Rotate, Flip): pixels and masks, the layers
    /// waiting for a redo and those in "Bring back" too, as one undo step named `label` (icon, words). `f` gives
    /// pictures of one size for pictures of one size. No stroke may be open.
    /// `place` is where `f` puts a point: fill, text and ruler settings follow it, in the same step.
    pub fn reshape(&mut self, live: &mut PixBuf, label: (&'static str, &'static str), place: Remap, f: impl Fn(&Img) -> Img) {
        self.track(true);
        let size = (live.w, live.h);
        let looks =
            self.every_layer().filter(|l| l.kind().made() || l.rulers.is_some() || l.linked.is_some()).map(|l| Look::of(l)).collect();
        let colours = self.colours.clone();
        let slots = colours.clone();
        let parked = self.park(live);
        let mut pics = vec![];
        for l in self.every_layer() {
            let uid = l.uid;
            for (part, b) in parts(l) {
                let mut out = f(&b.crop(b.full()));
                // A smooth resize blends colours an indexed canvas does not have.
                if part == Part::Pixels
                    && let Some(c) = &colours
                {
                    c.snap(&mut out);
                }
                let (w, h, px) = b.swap_picture(out.w, out.h, out.d);
                pics.push(Pic { uid, part, w, h, px });
            }
        }
        self.unpark(live, parked);
        // A flip or a turn has no fill or text setting to match it: those keep theirs.
        if let Some((scale, shift)) = place.frame() {
            self.reframe(scale, shift);
        }
        // The next edit of a text layer makes all its pixels again: these only look like its settings.
        for t in self.every_layer().filter_map(|l| l.text.as_mut()) {
            t.stale = true;
        }
        for r in self.every_layer().filter_map(|l| l.rulers.as_mut()) {
            r.follow(&place, size, (live.w, live.h));
        }
        for l in self.every_layer().filter_map(|l| l.linked.as_mut()) {
            l.place(|p| place.at(p));
        }
        self.every_layer().filter_map(|l| l.decal.as_mut()).for_each(|d| Decal::follow(d, &place));
        // The pixels went along, so they still are what the scribbles make: they are not made again, which on a cropped or
        // smaller picture could come out otherwise.
        for l in self.every_layer().filter(|l| l.flats.is_some()) {
            l.follow_flats(|f| f.moved(&place));
        }
        self.push(Step::Canvas(Box::new(Canvas {
            glyph: label.0,
            text: label.1,
            size,
            pics,
            looks,
            colours: None,
            by_slot: false,
            slots,
            aside: None,
        })));
        self.resync();
    }
    /// The canvas-wide step just made also turned `before` into `after`: one undo takes both back.
    pub fn reshaped_with(&mut self, before: impl Aside, after: impl Aside) {
        if let Some((Step::Canvas(c), _)) = self.history.last_mut() {
            c.aside = Some(aside::pair(before, after));
        }
    }
    /// Makes `colours` the canvas's slots and runs `f`, which recolours a picture in place, on every layer's
    /// pixels, as one undo step. Masks stay as they are.
    pub fn repaint(&mut self, live: &mut PixBuf, label: (&'static str, &'static str), colours: Option<Arc<Slots>>, f: impl Fn(&mut Img)) {
        self.track(true);
        let size = (live.w, live.h);
        let looks = self.every_layer().filter(|l| l.kind().made()).map(|l| Look::of(l)).collect();
        let parked = self.park(live);
        let one = |c: [u8; 4]| {
            let mut px = Img { w: 1, h: 1, d: c.to_vec() };
            f(&mut px);
            [px.d[0], px.d[1], px.d[2], px.d[3]]
        };
        // A shared palette recolours pictures without a step (`follow`): this one has to bring back all of them.
        let all = colours.as_ref().is_some_and(|c| c.from.is_some());
        let mut pics = vec![];
        for l in self.every_layer() {
            let uid = l.uid;
            recolour_made(l, one);
            let Some(b) = l.buf.as_mut() else { continue };
            let mut out = b.crop(b.full());
            f(&mut out);
            if all || out.d != b.px {
                let (w, h, px) = b.swap_picture(out.w, out.h, out.d);
                pics.push(Pic { uid, part: Part::Pixels, w, h, px });
            }
        }
        let was = std::mem::replace(&mut self.colours, colours);
        self.lend_all();
        self.unpark(live, parked);
        self.lend_colours(live);
        let (glyph, text) = label;
        let step = Canvas { glyph, text, size, pics, looks, colours: Some(was), by_slot: false, slots: None, aside: None };
        self.push(Step::Canvas(Box::new(step)));
        self.resync();
    }
    /// Gives the slots of an indexed canvas the colours of `to`, which has every one of them, as one undo step; with
    /// `more` as a part of the last one, when that was a change of colours too (a colour being dragged in the picker).
    pub fn recolour(&mut self, live: &mut PixBuf, label: (&'static str, &'static str), to: Arc<Slots>, more: bool) {
        let Some(was) = self.colours.clone() else { return };
        self.track(true);
        let (glyph, text) = label;
        let last = self.history.last().is_some_and(|(s, _)| matches!(s, Step::Canvas(c) if c.by_slot && c.text == text));
        let looks = self.every_layer().filter(|l| l.kind().made()).map(|l| Look::of(l)).collect();
        self.carry(live, to);
        if !(more && last && self.undone.is_empty()) {
            let (size, colours) = ((live.w, live.h), Some(Some(was)));
            let step = Canvas { glyph, text, size, pics: vec![], looks, colours, by_slot: true, slots: None, aside: None };
            self.push(Step::Canvas(Box::new(step)));
        }
        self.resync();
    }
    /// Recolours every layer's pixels and settings from the slots there are to `to`, with no undo step.
    pub(super) fn carry(&mut self, live: &mut PixBuf, to: Arc<Slots>) {
        let Some(was) = self.colours.clone() else { return };
        self.track(true);
        let by = was.changes(&to);
        let parked = self.park(live);
        for l in self.every_layer() {
            // A setting may have a colour between the slots: it goes with the one its pixels are in.
            recolour_made(l, |c| {
                let [r, g, b, a] = was.nearest(c);
                let [r, g, b] = by.one([r, g, b]);
                [r, g, b, a]
            });
            if let Some(b) = l.buf.as_mut() {
                b.recolour(&by);
            }
        }
        self.colours = Some(to);
        self.lend_all();
        self.unpark(live, parked);
        self.lend_colours(live);
    }
    /// Moves every layer of folder `k`, the folder included (pixels and masks), by `dx`, `dy` as one undo step: Move
    /// on a folder (audit D19). Paint pushed off the canvas is cut, as Move does on one layer; text settings move with
    /// their pixels. Fill layers stay: they cover the whole canvas, so a moved one would leave an empty strip. Masks
    /// move too, showing what comes in.
    pub fn shift_folder(&mut self, live: &mut PixBuf, k: usize, dx: i32, dy: i32) {
        if (dx, dy) == (0, 0) || !self.list.get(k).is_some_and(|l| l.folder) {
            return;
        }
        self.track(true);
        let size = (live.w, live.h);
        let uids: Vec<u32> = self.block(k).map(|j| self.list[j].uid).collect();
        let inside = |l: &Layer| uids.contains(&l.uid) && l.fill.is_none();
        let made = |l: &Layer| l.text.is_some() || l.linked.is_some() || l.flats.is_some() || l.decal.is_some();
        let looks = self.list.iter().filter(|l| inside(l) && made(l)).map(|l| Look::of(l)).collect();
        let parked = self.park(live);
        let place = Remap::framed((1.0, 1.0), (dx, dy));
        let mut pics = vec![];
        for l in self.list.iter_mut().filter(|l| inside(l)) {
            let uid = l.uid;
            for (part, b) in parts(l) {
                // A mask's new strip shows (white), like a new mask; pixels come in clear.
                let fill = if part == Part::Pixels { [0; 4] } else { [255; 4] };
                let out = shifted(&b.crop(b.full()), dx, dy, fill);
                let (w, h, px) = b.swap_picture(out.w, out.h, out.d);
                pics.push(Pic { uid, part, w, h, px });
            }
            if let Some(t) = l.text.as_mut() {
                t.reframe([1.0; 2], [dx as f32, dy as f32]);
                // What was off the canvas and comes into view has no pixels yet.
                t.stale = true;
            }
            if let Some(l) = l.linked.as_mut() {
                l.place(|(x, y)| (x + dx as f32, y + dy as f32));
            }
            if let Some(d) = l.decal.as_mut() {
                Decal::follow(d, &place);
            }
            l.follow_flats(|f| f.moved(&place));
        }
        self.unpark(live, parked);
        let slots = self.colours.clone();
        let step = Canvas { glyph: "move", text: "Move folder", size, pics, looks, colours: None, by_slot: false, slots, aside: None };
        self.push(Step::Canvas(Box::new(step)));
        self.resync();
    }
    /// Undo or redo of a canvas-wide step: swaps its pictures with the layers' own, so the same step does the other
    /// one next. A picture it does not hold (a layer made since, now waiting for its redo) is cropped or padded to
    /// fit and kept in the step as it was.
    pub(super) fn swap_canvas(&mut self, live: &mut PixBuf, c: &mut Canvas) {
        let size = (live.w, live.h);
        let parked = self.park(live);
        let (tw, th) = c.size;
        let mut held = std::mem::take(&mut c.pics);
        // The palette may have changed since, without a step here: a canvas that follows a node.
        if let Some(was) = c.slots.take()
            && let Some(now) = self.colours.clone()
        {
            let by = was.changes(&now);
            held.iter_mut().filter(|p| p.part == Part::Pixels).for_each(|p| by.run(&mut p.px));
            c.slots = Some(now);
        }
        let mut back = Vec::with_capacity(held.len());
        for l in self.every_layer() {
            let uid = l.uid;
            if let Some(look) = c.looks.iter_mut().find(|k| k.uid == uid) {
                look.swap(l);
            }
            for (part, b) in parts(l) {
                let (w, h, px) = match held.iter().position(|p| p.uid == uid && p.part == part) {
                    Some(i) => {
                        let p = held.swap_remove(i);
                        b.swap_picture(p.w, p.h, p.px)
                    }
                    None if (b.w, b.h) != (tw, th) => {
                        let out = ops::crop_pad(&b.crop(b.full()), tw, th, 0, 0);
                        b.swap_picture(out.w, out.h, out.d)
                    }
                    None => continue,
                };
                back.push(Pic { uid, part, w, h, px });
            }
        }
        c.pics = back;
        c.size = size;
        if let Some(colours) = &mut c.colours {
            std::mem::swap(colours, &mut self.colours);
            if c.by_slot
                && let Some(by) = colours.as_ref().zip(self.colours.as_ref()).map(|(was, now)| was.changes(now))
            {
                self.every_layer().filter_map(|l| l.buf.as_mut()).for_each(|b| b.recolour(&by));
            }
            self.lend_all();
        }
        self.unpark(live, parked);
        self.lend_colours(live);
    }
    fn take_removed(&mut self, uid: u32) -> Option<Layer> {
        for e in 0..self.removed.len() {
            for g in 0..self.removed[e].len() {
                if let Some(i) = self.removed[e][g].1.iter().position(|l| l.uid == uid) {
                    let l = self.removed[e][g].1.remove(i);
                    self.removed[e].retain(|(_, layers)| !layers.is_empty());
                    self.removed.retain(|e| !e.is_empty());
                    return Some(l);
                }
            }
        }
        None
    }
    /// Layer `uid` out of wherever a layer that left the list waits: `limbo`, or "Bring back".
    pub(super) fn take_away(&mut self, uid: u32) -> Option<Layer> {
        match self.limbo.iter().position(|l| l.uid == uid) {
            Some(i) => Some(self.limbo.remove(i)),
            None => self.take_removed(uid),
        }
    }
    /// Puts the list back as `shot` says: layers that are gone wait in `limbo`, and layers it names come back from
    /// there (or from "Bring back").
    fn apply(&mut self, live: &mut PixBuf, shot: &[Meta], active: u32) {
        self.edit_mask(live, false);
        let (w, h) = (live.w, live.h);
        let parked = std::mem::replace(live, PixBuf::new(1, 1, vec![0; 4]));
        self.list[self.active].buf = Some(parked);
        let mut pool = std::mem::take(&mut self.list);
        pool.append(&mut self.limbo);
        let mut list = Vec::with_capacity(shot.len());
        for m in shot {
            let found = match pool.iter().position(|l| l.uid == m.uid) {
                Some(i) => Some(pool.remove(i)),
                None => self.take_removed(m.uid),
            };
            if let Some(mut l) = found {
                m.put(&mut l);
                list.push(l);
            }
        }
        self.limbo = pool;
        if list.is_empty() {
            list.push(self.limbo.pop().unwrap_or_else(|| Layer::plain(1, "Layer 1")));
        }
        for l in &mut list {
            l.use_mask(l.mask_id, w, h);
        }
        self.list = list;
        let at = self.list.iter().position(|l| l.uid == active).unwrap_or(0);
        let mut incoming = self.list[at].buf.take().unwrap_or_else(|| PixBuf::new(w, h, vec![0; (w * h * 4) as usize]));
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        *live = incoming;
        self.active = at;
        self.lend_colours(live);
        self.resync();
    }
    /// Undo (`back`) or redo of a layer list change.
    pub(super) fn step_layers(&mut self, live: &mut PixBuf, change: &Change, back: bool) {
        let (shot, active) = if back { (&change.before, change.from) } else { (&change.after, change.to) };
        self.apply(live, shot, active);
    }
}

/// Changes the colours a fill, text or flats layer makes its pixels again from.
fn recolour_made(l: &mut Layer, one: impl Fn([u8; 4]) -> [u8; 4]) {
    if let Some(fill) = &mut l.fill {
        (fill.ink, fill.paper) = (one(fill.ink), one(fill.paper));
    }
    if let Some(t) = &mut l.text {
        t.each_ink(|c| *c = one(*c));
    }
    l.follow_flats(|f| f.recoloured(|c| one([c[0], c[1], c[2], u8::MAX])[..3].try_into().unwrap_or(c)));
}

/// `img` moved by `dx`, `dy` on a picture of the same size; what moves off it is cut, what comes in is `fill`.
fn shifted(img: &Img, dx: i32, dy: i32, fill: [u8; 4]) -> Img {
    let mut out = Img { w: img.w, h: img.h, d: fill.repeat((img.w * img.h) as usize) };
    let (x0, x1) = (dx.max(0), (img.w + dx).min(img.w));
    if x0 >= x1 {
        return out;
    }
    for y in 0..img.h {
        let from = y - dy;
        if from < 0 || from >= img.h {
            continue;
        }
        let (src, dst) = (((from * img.w + x0 - dx) * 4) as usize, ((y * img.w + x0) * 4) as usize);
        let n = ((x1 - x0) * 4) as usize;
        out.d[dst..dst + n].copy_from_slice(&img.d[src..src + n]);
    }
    out
}
