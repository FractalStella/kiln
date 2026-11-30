use super::*;

pub(super) fn snapped(doc: &Doc, skip: Sel, head: f32, at: f32, len: f32, reach: f32) -> f32 {
    let edges = std::iter::once(0.0)
        .chain(std::iter::once(head))
        .chain(doc.clips.iter().enumerate().filter(|(i, _)| skip != Sel::Clip(*i)).flat_map(|(_, c)| [c.start, c.start + c.len]))
        .chain(doc.titles.iter().enumerate().filter(|(i, _)| skip != Sel::Title(*i)).flat_map(|(_, t)| [t.start, t.start + t.len]))
        .chain(doc.adjust.iter().enumerate().filter(|(i, _)| skip != Sel::Adjust(*i)).flat_map(|(_, a)| [a.start, a.start + a.len]));
    let mut best: Option<(f32, f32)> = None;
    for edge in edges {
        for (from, start) in [(at, edge), (at + len, edge - len)] {
            let d = (from - edge).abs();
            if d <= reach && start >= 0.0 && best.is_none_or(|b| d < b.0) {
                best = Some((d, start));
            }
        }
    }
    best.map_or(at, |b| b.1).max(0.0)
}

pub(super) fn trim(clip: &mut Clip, media: &Media, left: bool, to: f32) {
    const SHORTEST: f32 = 0.1;
    let speed = clip.speed();
    let longest = if media.still || media.dur <= 0.0 { 36000.0 } else { media.dur };
    if left {
        let end = clip.start + clip.len;
        let room = if media.still {
            clip.start
        } else if clip.reverse {
            ((longest - clip.off) / speed - clip.len).max(0.0)
        } else {
            clip.off / speed
        };
        let start = to.clamp((clip.start - room).max(0.0), end - SHORTEST);
        let moved = start - clip.start;
        if !media.still && !clip.reverse {
            clip.off = (clip.off + moved * speed).max(0.0);
        }
        clip.start = start;
        clip.len = end - start;
        for k in &mut clip.keys {
            k.t -= moved;
        }
    } else {
        let most = if media.still {
            36000.0
        } else if clip.reverse {
            clip.len + clip.off / speed
        } else {
            (longest - clip.off) / speed
        };
        let len = (to - clip.start).clamp(SHORTEST, most.max(SHORTEST));
        if clip.reverse && !media.still {
            clip.off = (clip.off - (len - clip.len) * speed).max(0.0);
        }
        clip.len = len;
    }
    clip.fin = clip.fin.min(clip.len);
    clip.fout = clip.fout.min(clip.len);
}

impl Cut {
    pub(super) fn ripple_delete(&mut self) {
        match self.sel {
            Sel::Clip(i) if i < self.doc.clips.len() => {
                let gone = self.doc.clips.remove(i);
                for c in self
                    .doc
                    .clips
                    .iter_mut()
                    .filter(|c| c.track == gone.track && c.layer == gone.layer && c.start >= gone.start + gone.len - 0.02)
                {
                    c.start = (c.start - gone.len).max(0.0);
                }
            }
            Sel::Title(i) if i < self.doc.titles.len() => {
                self.doc.titles.remove(i);
            }
            Sel::Adjust(i) if i < self.doc.adjust.len() => {
                self.doc.adjust.remove(i);
            }
            _ => return,
        }
        self.sel = Sel::None;
    }
    pub(super) fn duplicate(&mut self) {
        match self.sel {
            Sel::Clip(i) if i < self.doc.clips.len() => {
                let mut c = self.doc.clips[i].clone();
                c.start =
                    self.doc.clips.iter().filter(|x| x.track == c.track && x.layer == c.layer).map(|x| x.start + x.len).fold(0.0, f32::max);
                c.trans = None;
                self.doc.clips.push(c);
                self.sel = Sel::Clip(self.doc.clips.len() - 1);
            }
            Sel::Title(i) if i < self.doc.titles.len() => {
                let mut t = self.doc.titles[i].clone();
                t.start += t.len;
                self.doc.titles.push(t);
                self.sel = Sel::Title(self.doc.titles.len() - 1);
            }
            Sel::Adjust(i) if i < self.doc.adjust.len() => {
                let mut a = self.doc.adjust[i].clone();
                a.start += a.len;
                self.doc.adjust.push(a);
                self.sel = Sel::Adjust(self.doc.adjust.len() - 1);
            }
            _ => {}
        }
    }
    pub(super) fn add_adjust(&mut self, effect: &str, at: f32) {
        self.doc.adjust.push(Adjust { start: at.max(0.0), len: 3.0, fx: Fx::new(effect) });
        self.sel = Sel::Adjust(self.doc.adjust.len() - 1);
    }
    pub(super) fn jump(&mut self, forward: bool) {
        let mut cuts: Vec<f32> = self.doc.clips.iter().flat_map(|c| [c.start, c.start + c.len]).chain(std::iter::once(0.0)).collect();
        cuts.sort_by(f32::total_cmp);
        let next = if forward {
            cuts.iter().copied().find(|c| *c > self.head + 0.01)
        } else {
            cuts.iter().rev().copied().find(|c| *c < self.head - 0.01)
        };
        if let Some(at) = next {
            self.head = at;
        }
    }
    pub(super) fn history(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(doc) = from.pop() {
            to.push(std::mem::replace(&mut self.doc, doc));
            self.last = self.doc.clone();
            self.sel = Sel::None;
        }
    }
    pub(super) fn remember(&mut self, settled: bool) {
        if settled && self.doc != self.last {
            self.undo.push(std::mem::replace(&mut self.last, self.doc.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/tabs/cut/editing/tests.rs"]
mod tests;
