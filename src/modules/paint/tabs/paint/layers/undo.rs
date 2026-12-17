use super::super::buf::PixBuf;
use super::{Effects, Fill, Layer, Stack, TextLayer};

/// What undo restores of a layer: everything but its pixels (they have their own history) and its fold state
/// (a panel setting, not work).
#[derive(Clone, PartialEq)]
pub(super) struct Meta {
    uid: u32,
    name: String,
    shown: bool,
    opacity: f32,
    mode: u8,
    clipped: bool,
    keep_alpha: bool,
    lock_pixels: bool,
    lock_pos: bool,
    reference: bool,
    tint_on: bool,
    tint: [u8; 3],
    folder: bool,
    isolated: bool,
    parent: u32,
    fill: Option<Fill>,
    text: Option<TextLayer>,
    effects: Effects,
    masked: bool,
    mask_on: bool,
}

impl Meta {
    fn of(l: &Layer) -> Meta {
        Meta {
            uid: l.uid,
            name: l.name.clone(),
            shown: l.shown,
            opacity: l.opacity,
            mode: l.mode,
            clipped: l.clipped,
            keep_alpha: l.keep_alpha,
            lock_pixels: l.lock_pixels,
            lock_pos: l.lock_pos,
            reference: l.reference,
            tint_on: l.tint_on,
            tint: l.tint,
            folder: l.folder,
            isolated: l.isolated,
            parent: l.parent,
            fill: l.fill,
            text: l.text.clone(),
            effects: l.effects,
            masked: l.masked,
            mask_on: l.mask_on,
        }
    }
    fn put(&self, l: &mut Layer) {
        l.name = self.name.clone();
        l.shown = self.shown;
        l.opacity = self.opacity;
        l.mode = self.mode;
        l.clipped = self.clipped;
        l.keep_alpha = self.keep_alpha;
        l.lock_pixels = self.lock_pixels;
        l.lock_pos = self.lock_pos;
        l.reference = self.reference;
        l.tint_on = self.tint_on;
        l.tint = self.tint;
        l.folder = self.folder;
        l.isolated = self.isolated;
        l.parent = self.parent;
        l.fill = self.fill;
        l.text = self.text.clone();
        l.effects = self.effects;
        l.masked = self.masked;
        l.mask_on = self.mask_on;
    }
}

/// One undo step of the layer list: the layers, their order and settings before and after, and which layer was current.
pub(super) struct Change {
    before: Vec<Meta>,
    after: Vec<Meta>,
    from: u32,
    to: u32,
}

impl Change {
    fn label(&self) -> (&'static str, String) {
        let name = |m: &[Meta]| m.first().map_or(String::new(), |m| m.name.clone());
        let gone: Vec<Meta> = self.before.iter().filter(|b| !self.after.iter().any(|a| a.uid == b.uid)).cloned().collect();
        let new: Vec<Meta> = self.after.iter().filter(|a| !self.before.iter().any(|b| b.uid == a.uid)).cloned().collect();
        if !new.is_empty() {
            return ("plus", format!("New {}: {}", if new[0].folder { "folder" } else { "layer" }, name(&new)));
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
            ("text", format!("Rename to {}", a.name))
        } else if a.shown != b.shown {
            ("eye", format!("{} {}", if a.shown { "Show" } else { "Hide" }, a.name))
        } else if a.opacity != b.opacity {
            ("layers", format!("Opacity of {}", a.name))
        } else if a.mode != b.mode {
            ("blend", format!("Blend mode of {}", a.name))
        } else if a.isolated != b.isolated {
            ("group", format!("{} {}", if a.isolated { "Isolate" } else { "Pass through" }, a.name))
        } else if (a.keep_alpha, a.lock_pixels, a.lock_pos) != (b.keep_alpha, b.lock_pixels, b.lock_pos) {
            ("lock", format!("Lock on {}", a.name))
        } else if a.masked != b.masked {
            ("mask", format!("{} mask on {}", if a.masked { "Add" } else { "Delete" }, a.name))
        } else if a.mask_on != b.mask_on {
            ("mask", format!("Turn {} mask {}", a.name, if a.mask_on { "on" } else { "off" }))
        } else if a.fill != b.fill {
            ("layers", format!("Fill of {}", a.name))
        } else if a.text != b.text {
            ("text", format!("Text of {}", a.name))
        } else if a.effects != b.effects {
            ("fxlayer", format!("Effects of {}", a.name))
        } else if a.parent != b.parent {
            ("folder", format!("Move {}", a.name))
        } else {
            ("layers", format!("Change {}", a.name))
        }
    }
}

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
    Mask(u32),
    /// A text layer's words or settings changed with its pixels: the settings before and after.
    Text(u32, Box<(TextLayer, TextLayer)>),
    Layers(Box<Change>),
}

impl Step {
    /// The History panel's icon and words for this step; `list` names the layer a stroke was on.
    pub(super) fn label(&self, list: &[Layer]) -> (&'static str, String) {
        match self {
            Step::Paint(uid) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("brush", format!("Paint on {}", l.name)),
                None => ("brush", "Paint".to_string()),
            },
            Step::Mask(uid) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("mask", format!("Paint on the mask of {}", l.name)),
                None => ("mask", "Paint on a mask".to_string()),
            },
            Step::Text(uid, _) => match list.iter().find(|l| l.uid == *uid) {
                Some(l) => ("text", format!("Edit {}", l.name)),
                None => ("text", "Edit text".to_string()),
            },
            Step::Layers(c) => c.label(),
        }
    }
    fn uses(&self, uid: u32) -> bool {
        match self {
            Step::Paint(_) | Step::Mask(_) | Step::Text(..) => false,
            Step::Layers(c) => c.before.iter().chain(&c.after).any(|m| m.uid == uid),
        }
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
        let change = Change { before: last.clone(), after: now, from: self.last_active, to: self.list[self.active].uid };
        self.resync();
        self.push(Step::Layers(Box::new(change)));
    }
    pub(super) fn push(&mut self, step: Step) {
        let len = self.history.len();
        self.merges.retain(|m| m.pos < len);
        self.history.push((step, crate::util::time::unix_now()));
        if self.history.len() > KEPT {
            self.history.remove(0);
            self.merges.retain_mut(|m| match m.pos.checked_sub(1) {
                Some(p) => {
                    m.pos = p;
                    true
                }
                None => false,
            });
        }
        self.undone.clear();
        let (history, undone) = (&self.history, &self.undone);
        self.limbo.retain(|l| history.iter().chain(undone).any(|(s, _)| s.uses(l.uid)));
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
    /// Puts the list back as `shot` says: layers that are gone wait in `limbo`, and layers it names come back from
    /// there (or from "Bring back").
    fn apply(&mut self, live: &mut PixBuf, shot: &[Meta], active: u32) {
        self.edit_mask(live, false);
        let (w, h, version) = (live.w, live.h, live.version);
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
            l.settle_mask(w, h);
        }
        self.list = list;
        let at = self.list.iter().position(|l| l.uid == active).unwrap_or(0);
        let mut incoming = self.list[at].buf.take().unwrap_or_else(|| PixBuf::new(w, h, vec![0; (w * h * 4) as usize]));
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        incoming.version = version + 1;
        *live = incoming;
        self.active = at;
        self.same_size(w, h);
        self.resync();
    }
    /// Undo (`back`) or redo of a layer list change.
    pub(super) fn step_layers(&mut self, live: &mut PixBuf, change: &Change, back: bool) {
        let (shot, active) = if back { (&change.before, change.from) } else { (&change.after, change.to) };
        self.apply(live, shot, active);
    }
}
