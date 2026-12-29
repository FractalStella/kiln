//! What goes through the board's wires into the canvases: reads which wires go into each canvas's layers (the linked
//! layers hold them, `layers/linked.rs`), and gives those layers the picture again when the canvas it comes from was
//! published, which is a moment after a stroke there ends.
use super::dots::Dot;
use super::layers::Linked;
use super::links::{Arrow, End, Links};
use super::*;

/// What a linked layer was last made from: whose picture, and which version of it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Source {
    from: End,
    out: Dot,
    rev: u32,
}

/// A linked layer's name and that of what it comes from.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Named {
    pub(super) layer: String,
    pub(super) from: String,
}

/// Linked layers and what they were made from.
#[derive(Default)]
pub(super) struct Fed {
    /// By canvas and layer. The place is None until the canvas is open: the file's pixels are taken as they are.
    made: HashMap<(u32, u32), (Source, Option<(Linked, (i32, i32))>)>,
    /// Canvases opened because a picture for them changed while they were closed: all their linked layers are made again.
    again: Vec<u32>,
    /// What the linked layers are called, by canvas and layer.
    pub(super) names: HashMap<(u32, u32), Named>,
}

/// Makes the wires into the layers of `canvas` the ones its layers name; false for each that can't be, in their order.
fn read_into(links: &mut Links, canvas: u32, wires: &[Arrow]) -> Vec<bool> {
    let into_layers = |a: &&Arrow| a.to == End::Canvas(canvas) && matches!(a.into, Dot::Layer(_));
    if !links.arrows.iter().filter(into_layers).eq(wires) {
        links.arrows.retain(|a| !into_layers(&a));
        return wires.iter().map(|a| links.join(*a).is_ok()).collect();
    }
    vec![true; wires.len()]
}

impl Paint {
    /// Reads the wires into the open canvases from their layers, and brings the pictures up to date.
    pub(super) fn feed_wires(&mut self, cx: &TabCtx) {
        self.read_wires(cx);
        // The layers stay as they are under a stroke or an open box.
        if self.drag.is_none() && self.live.is_none() && self.pick.xform.is_none() {
            self.feed(cx);
        }
    }

    fn read_wires(&mut self, cx: &TabCtx) {
        for (id, d) in &mut self.canvases.docs {
            let to = End::Canvas(*id);
            let there = |end: End| matches!(end, End::Canvas(c) if cx.shared.texture(c).is_some());
            let named = d.stack.list.iter().rev().filter_map(|l| l.linked.as_ref().map(|k| (l.uid, k)));
            let wires: Vec<Arrow> = named
                .filter(|(_, k)| there(k.from))
                .map(|(uid, k)| Arrow { from: k.from, out: k.out, to, into: Dot::Layer(uid), guide: k.guide })
                .collect();
            if wires.is_empty() && !self.joined.links.arrows.iter().any(|a| a.to == to && matches!(a.into, Dot::Layer(_))) {
                d.stack.list.iter_mut().for_each(|l| l.wired = false);
                continue;
            }
            let held = self.joined.read_layers(|links| read_into(links, *id, &wires));
            for l in &mut d.stack.list {
                l.wired = wires.iter().zip(&held).any(|(a, held)| *held && a.into == Dot::Layer(l.uid));
                let Some(End::Canvas(from)) = l.linked.as_ref().filter(|_| l.wired).map(|k| k.from) else { continue };
                let Some(t) = cx.shared.texture(from) else { continue };
                let had = self.joined.fed.names.get(&(*id, l.uid));
                if had.is_none_or(|n| n.layer != l.name || n.from != t.name) {
                    self.joined.fed.names.insert((*id, l.uid), Named { layer: l.name.clone(), from: t.name.clone() });
                }
            }
        }
    }

    fn feed(&mut self, cx: &TabCtx) {
        let wires: Vec<Arrow> = self.joined.links.arrows.iter().filter(|a| matches!(a.into, Dot::Layer(_))).copied().collect();
        for a in wires {
            let (End::Canvas(from), End::Canvas(to), Dot::Layer(uid)) = (a.from, a.to, a.into) else { continue };
            let Some(t) = cx.shared.texture(from) else { continue };
            let source = Source { from: a.from, out: a.out, rev: t.rev };
            let key = (to, uid);
            let had = self.joined.fed.made.get(&key);
            if !self.canvases.docs.contains_key(&to) {
                match had {
                    Some((made, _)) if *made != source => {
                        // Closed, but its picture shows this one, and may itself go on to others. Its layers have new
                        // numbers now, so the rest waits for the next frame.
                        if let Some(d) = self.load_doc(cx, to) {
                            self.canvases.kept.remove(&to);
                            self.canvases.docs.insert(to, d);
                        }
                        self.joined.fed.made.retain(|(c, _), _| *c != to);
                        self.joined.fed.again.push(to);
                        return;
                    }
                    Some(_) => {}
                    None => {
                        self.joined.fed.made.insert(key, (source, None));
                    }
                }
                continue;
            }
            let Some(d) = self.canvases.docs.get_mut(&to) else { continue };
            let Some(k) = d.stack.list.iter().position(|l| l.uid == uid) else { continue };
            let Some(linked) = d.stack.list[k].linked.clone() else { continue };
            let canvas = (d.buf.w, d.buf.h);
            let place = Some((linked, canvas));
            let fits = match had {
                Some((made, at)) => *made == source && (at.is_none() || *at == place),
                None => !self.joined.fed.again.contains(&to),
            };
            if !fits && let Some((linked, _)) = &place {
                let px = linked.picture(&t.rgba, (t.w as i32, t.h as i32), canvas);
                if let Some(area) = d.stack.fill_linked(&mut d.buf, k, px) {
                    d.stale = Some(d.stale.map_or(area, |s| s.union(&area)));
                    Self::mark_changed(d);
                }
            }
            self.joined.fed.made.insert(key, (source, place));
        }
        self.joined.fed.again.clear();
    }

    /// Runs `f` on canvas `id`, which is the one in hand (`doc`) or one that is open beside it.
    fn on_canvas<R>(&mut self, doc: &mut Option<Doc>, id: u32, f: impl FnOnce(&mut Paint, &mut Doc) -> R) -> Option<R> {
        if let Some(d) = doc.as_mut().filter(|d| d.id == id) {
            // The layer list changes under what is still open on it.
            self.settle(d);
            return Some(f(self, d));
        }
        let mut d = self.canvases.docs.remove(&id)?;
        let out = f(self, &mut d);
        self.canvases.docs.insert(id, d);
        Some(out)
    }

    /// Lays the wire `a` into a canvas: into a layer that is there, or as a new layer (`Dot::NEW_LAYER`). The canvas
    /// becomes the current one, so Undo takes it back.
    pub(super) fn wire_into(&mut self, cx: &TabCtx, doc: &mut Option<Doc>, a: Arrow) {
        let (End::Canvas(to), Dot::Layer(uid)) = (a.to, a.into) else { return };
        let End::Canvas(from) = a.from else { return };
        let Some(t) = cx.shared.texture(from) else { return };
        let size = (t.w as i32, t.h as i32);
        self.on_canvas(doc, to, |_, d| {
            let canvas = (d.buf.w, d.buf.h);
            if a.into == Dot::NEW_LAYER {
                let linked = Linked::new(a.from, a.out, size, canvas);
                let px = linked.picture(&t.rgba, size, canvas);
                d.stack.add_linked(&mut d.buf, linked, &t.name, px);
            } else {
                d.stack.relink(uid, |l| {
                    if let Some(l) = l {
                        (l.from, l.out) = (a.from, a.out);
                    }
                });
            }
            Self::mark_changed(d);
        });
        if self.canvases.cur != Some(to) {
            self.select_tex(to);
        }
    }

    /// Takes the wire off layer `uid`, which keeps the picture it has and can be painted on.
    pub(super) fn unwire(&mut self, doc: &mut Option<Doc>, canvas: u32, uid: u32) {
        self.on_canvas(doc, canvas, |_, d| {
            d.stack.relink(uid, |l| *l = None);
            Self::mark_changed(d);
        });
        if self.canvases.cur != Some(canvas) {
            self.select_tex(canvas);
        }
    }

    /// Makes the current linked layer only a guide, or no longer one; not when its picture would then go round in a circle.
    pub(super) fn turn_guide(&mut self, d: &mut Doc) {
        let uid = d.stack.list[d.stack.active].uid;
        let into = (End::Canvas(d.id), Dot::Layer(uid));
        let wire = self.joined.links.arrows.iter().find(|a| (a.to, a.into) == into).copied();
        let now = wire.map(|a| Arrow { guide: !a.guide, ..a });
        if let Some(why) = now.and_then(|a| self.joined.links.refuses(&a)) {
            self.status = why.into();
            return;
        }
        d.stack.relink(uid, |l| {
            if let Some(l) = l {
                l.guide = !l.guide;
            }
        });
        Self::mark_changed(d);
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/wires/tests.rs"]
mod tests;
