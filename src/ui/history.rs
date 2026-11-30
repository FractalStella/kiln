pub struct History<T> {
    last: T,
    undo: Vec<T>,
    redo: Vec<T>,
    cap: usize,
}

impl<T: Clone + PartialEq> History<T> {
    pub fn new(now: T, cap: usize) -> Self {
        History { last: now, undo: Vec::new(), redo: Vec::new(), cap }
    }

    pub fn last(&self) -> &T {
        &self.last
    }

    pub fn last_mut(&mut self) -> &mut T {
        &mut self.last
    }

    pub fn changed(&self, now: &T) -> bool {
        *now != self.last
    }

    pub fn record(&mut self, now: &T) {
        self.undo.push(std::mem::replace(&mut self.last, now.clone()));
        if self.undo.len() > self.cap {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn observe(&mut self, now: &T) -> bool {
        let changed = self.changed(now);
        if changed {
            self.record(now);
        }
        changed
    }

    pub fn step(&mut self, doc: &mut T, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(next) = from.pop() else { return false };
        to.push(std::mem::replace(doc, next));
        self.last = doc.clone();
        true
    }

    pub fn sync(&mut self, now: &T) {
        self.last = now.clone();
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/history.rs"]
mod tests;
