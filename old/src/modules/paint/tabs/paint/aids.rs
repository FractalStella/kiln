//! Canvas state that is neither pixels nor layers, kept by Paint per canvas: the selection, the guides and the
//! reference images (drawing rulers live in ruler layers, card 229). Each change is recorded where it is made
//! (`edit_aid`, with the state before it) and becomes one `Step::Aside` in the canvas's history at the end of the frame, so it undoes in order with the strokes. Every way to
//! change the selection goes through `deselect`, `reshape`, `join_sel` or a drag or transform, which record it.
use super::guides::Guides;
use super::layers::Aside;
use super::selection::{SelState, same_shape};
use super::*;

#[derive(Clone)]
pub enum Aid {
    Selection(SelState),
    Guides(Guides),
    References(Vec<super::references::Reference>),
    /// What is joined on the board: only what changed (links.rs).
    Links(super::links::Part),
}

impl Aside for Aid {
    fn label(&self, after: &dyn Aside) -> (&'static str, String) {
        let Some(after) = Aid::of(after) else { return ("undo", String::new()) };
        match after {
            Aid::Selection(s) => ("hole", if s.0.is_none() { "Deselect" } else { "Selection" }.to_string()),
            Aid::Guides(_) => ("dashed", "Guides".to_string()),
            Aid::References(_) => ("image", "Reference images".to_string()),
            Aid::Links(now) => {
                let what = if let Aid::Links(was) = self { was.label(now) } else { "" };
                ("connector", what.to_string())
            }
        }
    }
    fn with_pixels(&self) -> (&'static str, &'static str) {
        ("scale", "Transform")
    }
    /// Selection masks, and the reference images the step took off the canvas, which only it still holds.
    fn weighs(&self, after: &dyn Aside) -> Vec<(usize, usize)> {
        match (self, Aid::of(after)) {
            (Aid::Selection(a), Some(Aid::Selection(b))) => {
                [&a.1, &b.1].into_iter().flatten().map(|s| (std::sync::Arc::as_ptr(&s.bits) as usize, s.bits.len())).collect()
            }
            (Aid::References(before), Some(Aid::References(after))) => {
                before.iter().filter(|r| !after.iter().any(|a| a.same(r))).map(|r| r.held()).collect()
            }
            _ => vec![],
        }
    }
}

impl Aid {
    /// What the history held, as Paint's own.
    pub fn of(aside: &dyn Aside) -> Option<&Aid> {
        let any: &dyn std::any::Any = aside;
        any.downcast_ref()
    }
    fn same(&self, other: &Aid) -> bool {
        match (self, other) {
            (Aid::Selection(a), Aid::Selection(b)) => a.0 == b.0 && same_shape(&a.1, &b.1),
            (Aid::Guides(a), Aid::Guides(b)) => a == b,
            (Aid::References(a), Aid::References(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same(b)),
            _ => false,
        }
    }
}

/// Debug and test builds only: notices an aid that changed with no edit recorded (a missed `edit_aid`), so a
/// change that would not undo is caught while developing instead of by a user. Each miss is kept in `missed`, which
/// the undo tests assert is empty.
#[derive(Default)]
pub struct AidCheck {
    #[cfg(debug_assertions)]
    seen: Option<(u32, Vec<Aid>)>,
    /// An aid changed this frame on purpose with no step of its own (an undo or redo put it back, a canvas resize
    /// dropped the selection).
    #[cfg(debug_assertions)]
    put: bool,
    #[cfg(debug_assertions)]
    missed: Vec<String>,
}

impl AidCheck {
    pub fn excuse(&mut self) {
        #[cfg(debug_assertions)]
        {
            self.put = true;
        }
    }
    /// What changed with no undo step (always empty in release builds).
    #[cfg(all(test, feature = "m-engine"))]
    pub fn missed(&self) -> &[String] {
        #[cfg(debug_assertions)]
        {
            &self.missed
        }
        #[cfg(not(debug_assertions))]
        {
            &[]
        }
    }
    /// Forgets what was seen: a project was loaded or reset, so every canvas's aids come new.
    pub fn forget(&mut self) {
        #[cfg(debug_assertions)]
        {
            self.seen = None;
        }
    }
}

impl Paint {
    /// Canvas `doc`'s state of the same kind as `like`, as it is now.
    fn aid_now(&self, doc: u32, like: &Aid) -> Aid {
        match like {
            Aid::Selection(_) => Aid::Selection((self.pick.sel, self.pick.shape.clone())),
            Aid::Guides(_) => Aid::Guides(self.rules.guides.get(&doc).cloned().unwrap_or_default()),
            Aid::References(_) => self.references_aid(doc),
            // Filed as it is made (`flush_links`), so nobody asks for the whole of it.
            Aid::Links(_) => Aid::Links(Default::default()),
        }
    }
    pub(super) fn guides_aid(&self, doc: u32) -> Aid {
        self.aid_now(doc, &Aid::Guides(Guides::default()))
    }
    /// The guides follow the picture through the canvas-wide step just made, as part of that step.
    pub(super) fn move_guides(&mut self, d: &mut Doc, place: &layers::Remap) {
        let Some(guides) = self.rules.guides.get_mut(&d.id).filter(|g| !g.is_empty()) else { return };
        let before = Aid::Guides(guides.clone());
        guides.follow(place);
        let after = Aid::Guides(guides.clone());
        d.stack.reshaped_with(before, after);
        self.rules.aid_check.excuse();
    }
    /// Records that the selection is about to change, on the canvas it belongs to.
    pub(super) fn sel_edit(&mut self) {
        if let Some(doc) = self.pick.sel_of.or(self.canvases.cur) {
            self.edit_aid(doc, Aid::Selection((self.pick.sel, self.pick.shape.clone())));
        }
    }
    /// Takes back canvas `doc`'s pending selection edit, for a step that carries the selection itself (a transform).
    pub(super) fn take_sel_edit(&mut self, doc: u32) -> Option<SelState> {
        let at = self.rules.aid_edits.iter().position(|(d, b)| *d == doc && matches!(b, Aid::Selection(_)))?;
        match self.rules.aid_edits.remove(at).1 {
            Aid::Selection(s) => Some(s),
            _ => None,
        }
    }
    /// Records a change of canvas `doc`'s aid: `before` is how it was. Several edits of one frame make one step.
    pub(super) fn edit_aid(&mut self, doc: u32, before: Aid) {
        let kind = std::mem::discriminant(&before);
        if !self.rules.aid_edits.iter().any(|(d, b)| *d == doc && std::mem::discriminant(b) == kind) {
            self.rules.aid_edits.push((doc, before));
        }
    }
    /// Files this frame's aid edits of canvas `d` as undo steps (each that really changed).
    pub(super) fn flush_aids(&mut self, d: &mut Doc) {
        self.flush_links(d);
        // A drag is one edit: its step is filed on release, so is a transform's or an adjustment's. Edits left for
        // a canvas that is no longer the current one can't be filed in order, so they go.
        let guide_held = self.rules.guide_drag.is_some();
        // A polygon lasso being clicked out is one edit too, filed when it closes.
        let sel_held = self.drag.is_some()
            || self.pick.xform.is_some()
            || self.live.is_some()
            || self.layer_list.fx_drag.is_some()
            || !self.pick.outline.is_empty();
        let mut edits = Vec::new();
        for (doc, before) in std::mem::take(&mut self.rules.aid_edits) {
            let held = match before {
                Aid::Selection(_) => sel_held,
                Aid::Guides(_) => guide_held,
                Aid::References(_) | Aid::Links(_) => false,
            };
            if doc != d.id {
                continue;
            }
            if held {
                self.rules.aid_edits.push((doc, before));
            } else {
                edits.push(before);
            }
        }
        #[cfg(debug_assertions)]
        let recorded: Vec<_> = edits.iter().chain(self.rules.aid_edits.iter().map(|(_, b)| b)).map(std::mem::discriminant).collect();
        for before in edits {
            let now = self.aid_now(d.id, &before);
            if !before.same(&now) {
                d.stack.push_aside(before, now);
            }
        }
        #[cfg(debug_assertions)]
        self.check_aids(d.id, &recorded);
    }
    #[cfg(debug_assertions)]
    fn check_aids(&mut self, doc: u32, recorded: &[std::mem::Discriminant<Aid>]) {
        let mut now = vec![self.guides_aid(doc)];
        if self.pick.sel_of == Some(doc) {
            now.push(Aid::Selection((self.pick.sel, self.pick.shape.clone())));
        }
        if let Some((was_doc, was)) = &self.rules.aid_check.seen
            && *was_doc == doc
            && !self.rules.aid_check.put
        {
            for n in &now {
                let kind = std::mem::discriminant(n);
                if !recorded.contains(&kind) && was.iter().any(|w| std::mem::discriminant(w) == kind && !w.same(n)) {
                    let (_, what) = n.label(n);
                    let miss = format!("{what} changed on canvas {doc} with no undo step (missing edit_aid)");
                    eprintln!("Paint: {miss}");
                    self.rules.aid_check.missed.push(miss);
                }
            }
        }
        self.rules.aid_check.seen = Some((doc, now));
        self.rules.aid_check.put = false;
    }
    /// After an undo or redo: puts back the aid its step held.
    pub(super) fn put_aid(&mut self, d: &mut Doc, aid: Aid) {
        self.rules.aid_check.excuse();
        match aid {
            Aid::Selection((sel, shape)) => {
                self.pick.sel = sel;
                self.pick.shape = shape;
                self.pick.float = None;
                self.pick.outline.clear();
            }
            Aid::Guides(g) => {
                self.rules.guides.insert(d.id, g);
                self.rules.guide_drag = None;
            }
            Aid::References(list) => self.put_references(d.id, list),
            Aid::Links(part) => self.joined.put(&part),
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/aids/tests.rs"]
mod tests;
