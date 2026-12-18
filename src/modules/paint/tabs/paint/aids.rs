//! Canvas state that is neither pixels nor layers, kept by Paint per canvas: the selection, the guides and the
//! drawing rulers. Each change is recorded where it is made (`edit_aid`, with the state before it) and becomes one
//! `Step::Aid` in the canvas's history at the end of the frame, so it undoes in order with the strokes.
use super::guides::Guides;
use super::selection::{SelState, same_shape};
use super::*;
use crate::ui::canvas2d::assist::Ruler;

#[derive(Clone)]
pub enum Aid {
    Selection(SelState),
    Guides(Guides),
    Rulers(Vec<Ruler>),
}

impl Aid {
    /// The History panel's icon and words for a step that turned `self` into `after`.
    pub fn label(&self, after: &Aid) -> (&'static str, String) {
        match after {
            Aid::Selection(s) => ("hole", if s.0.is_none() { "Deselect" } else { "Selection" }.to_string()),
            Aid::Guides(_) => ("dashed", "Guides".to_string()),
            Aid::Rulers(_) => ("measure", "Drawing rulers".to_string()),
        }
    }
    fn same(&self, other: &Aid) -> bool {
        match (self, other) {
            (Aid::Selection(a), Aid::Selection(b)) => a.0 == b.0 && same_shape(&a.1, &b.1),
            (Aid::Guides(a), Aid::Guides(b)) => a == b,
            (Aid::Rulers(a), Aid::Rulers(b)) => a == b,
            _ => false,
        }
    }
}

impl Paint {
    /// Canvas `doc`'s state of the same kind as `like`, as it is now.
    fn aid_now(&self, doc: u32, like: &Aid) -> Aid {
        match like {
            Aid::Selection(_) => Aid::Selection((self.sel, self.shape.clone())),
            Aid::Guides(_) => Aid::Guides(self.guides.get(&doc).cloned().unwrap_or_default()),
            Aid::Rulers(_) => Aid::Rulers(self.assist.get(&doc).cloned().unwrap_or_default()),
        }
    }
    pub(super) fn guides_aid(&self, doc: u32) -> Aid {
        self.aid_now(doc, &Aid::Guides(Guides::default()))
    }
    pub(super) fn rulers_aid(&self, doc: u32) -> Aid {
        self.aid_now(doc, &Aid::Rulers(Vec::new()))
    }
    /// Records a change of canvas `doc`'s aid: `before` is how it was. Several edits of one frame make one step.
    pub(super) fn edit_aid(&mut self, doc: u32, before: Aid) {
        let kind = std::mem::discriminant(&before);
        if !self.aid_edits.iter().any(|(d, b)| *d == doc && std::mem::discriminant(b) == kind) {
            self.aid_edits.push((doc, before));
        }
    }
    /// Files this frame's aid edits of canvas `d` as undo steps (each that really changed).
    pub(super) fn flush_aids(&mut self, d: &mut Doc) {
        // A guide or ruler drag is one edit: its step is filed on release. Edits left for a canvas that is no
        // longer the current one can't be filed in order, so they go.
        let (guide_held, ruler_held) = (self.guide_drag.is_some(), self.assist_drag.is_some());
        let mut edits = Vec::new();
        for (doc, before) in std::mem::take(&mut self.aid_edits) {
            let held = (guide_held && matches!(before, Aid::Guides(_))) || (ruler_held && matches!(before, Aid::Rulers(_)));
            if doc != d.id {
                continue;
            }
            if held {
                self.aid_edits.push((doc, before));
            } else {
                edits.push(before);
            }
        }
        for before in edits {
            let now = self.aid_now(d.id, &before);
            if !before.same(&now) {
                d.stack.push_aid(before, now);
            }
        }
        // The selection's tracker counts steps to tell that a change came with another one: these are not that.
        if let Some(seen) = self.sel_seen.as_mut()
            && seen.0 == d.id
        {
            seen.3 = d.stack.pushes;
        }
    }
    /// After an undo or redo: puts back the aid its step held.
    pub(super) fn put_aid(&mut self, d: &mut Doc, aid: Aid) {
        match aid {
            Aid::Selection((sel, shape)) => {
                self.sel = sel;
                self.shape = shape;
                self.float = None;
                self.outline.clear();
            }
            Aid::Guides(g) => {
                self.guides.insert(d.id, g);
                self.guide_drag = None;
            }
            Aid::Rulers(r) => {
                self.assist.insert(d.id, r);
                self.assist_drag = None;
                self.assist_picked = None;
            }
        }
    }
}
