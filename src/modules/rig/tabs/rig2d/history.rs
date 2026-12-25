// Undo steps: each command ends in one, and undo puts the document back as a step had it.
use super::*;

const UNDO_BUDGET: usize = 768 << 20;

impl Rig2d {
    pub(super) fn commit(&mut self) {
        self.end_outgrown_pose();
        if let Some(d) = self.doc.as_mut() {
            d.sync_switches();
        }
        let Some(d) = &self.doc else { return };
        let s = d.snapshot();
        if self.undo.last() != Some(&s) {
            self.undo.push(s);
            self.redo.clear();
            self.multi.undo_rev += 1;
            let mut bytes: usize = self.undo.iter().map(|u| u.len()).sum();
            while self.undo.len() > 2 && (self.undo.len() > 200 || bytes > UNDO_BUDGET) {
                bytes -= self.undo.remove(0).len();
            }
        }
        self.dirty = true;
    }
    /// Makes one undo step of what was committed since `before` was the last one.
    pub(super) fn one_step(&mut self, before: Option<String>) {
        if let Some(i) = before.and_then(|b| self.undo.iter().rposition(|s| *s == b)) {
            if self.undo.len() > i + 2 {
                self.undo.drain(i + 1..self.undo.len() - 1);
            }
        }
    }
    /// After a command changed the document: the pose and the picture follow, and it is an undo step.
    pub(super) fn changed(&mut self) {
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn do_undo(&mut self) {
        self.cancel_drag();
        self.multi.undo_rev += 1;
        if self.undo.len() > 1 {
            let cur = self.undo.pop().unwrap();
            self.redo.push(cur);
            let s = self.undo.last().unwrap().clone();
            self.restore_to(&s);
            self.dirty = true;
            self.fix_sel();
        }
    }
    pub(super) fn do_redo(&mut self) {
        self.cancel_drag();
        self.multi.undo_rev += 1;
        if let Some(s) = self.redo.pop() {
            self.restore_to(&s);
            self.undo.push(s);
            self.dirty = true;
            self.fix_sel();
        }
    }
    /// Puts the document back as `s` had it. A fill's pattern is a picture the history does not keep, so the ones whose
    /// settings change are drawn again.
    pub(super) fn restore_to(&mut self, s: &str) {
        let Some(d) = &mut self.doc else { return };
        let before = d.ext.fills.clone();
        d.restore(&self.gpu, s);
        let changed: Vec<Id> = d.ext.fills.iter().filter(|(i, f)| before.get(*i) != Some(*f)).map(|(i, _)| *i).collect();
        for id in changed {
            self.refill(id);
        }
    }
    pub(super) fn cancel_drag(&mut self) {
        self.drag = None;
        self.multi.band = None;
    }
    pub(super) fn fix_sel(&mut self) {
        let Some(d) = &self.doc else { return };
        match self.sel {
            Sel::Node(i) if i >= d.nodes.len() => self.sel = Sel::None,
            Sel::Bone(b) if !d.bones.iter().any(|x| x.id == b) => self.sel = Sel::None,
            _ => {}
        }
        if let Some(a) = self.anim {
            if !d.anims.iter().any(|x| x.id == a) {
                self.anim = d.anims.first().map(|a| a.id);
            }
        }
        self.x.ksel.clear();
        self.dr.on_restore();
        self.prune_multi();
    }
}
