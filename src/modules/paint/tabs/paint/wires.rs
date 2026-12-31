//! What goes through the board's wires into the canvases: reads which wires go into each canvas's layers (the linked
//! layers hold them, `layers/linked.rs`), and gives those layers the picture again when the canvas it comes from was
//! published, which is a moment after a stroke there ends. A wire that brings a correction makes a correction layer, which
//! follows its node in the same way.
use super::dots::Dot;
use super::layers::{Linked, Row};
use super::links::{Arrow, End, Links};
use super::nodes::{self, Kind, Passed, Pic, Value};
use super::slots::Slots;
use super::*;
use crate::util::color::rgb_hex;

/// What a linked layer was last made from: whose picture, and which version of it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Source {
    from: End,
    out: Dot,
    rev: u64,
}

/// Where the picture of a linked layer comes from.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Origin {
    /// The canvas to paint it on; None for what a node makes.
    pub(super) canvas: Option<u32>,
    pub(super) name: String,
}

impl Origin {
    /// Says whose picture it is, and so where it can be changed (QA-0288).
    pub(super) fn line(&self) -> String {
        if self.canvas.is_some() { format!("Edited on {}", self.name) } else { format!("Made by {}", self.name) }
    }
}

/// One layer's picture, for the wires that leave from it.
struct Alone {
    key: u64,
    /// The version of the canvas it was looked at in.
    seen: u32,
    rev: u64,
    size: (u32, u32),
    rgba: Arc<Vec<u8>>,
}

/// Linked layers and what they were made from.
#[derive(Default)]
pub(super) struct Fed {
    /// By canvas and layer. The place is None until the canvas is open: the file's pixels are taken as they are.
    made: HashMap<(u32, u32), (Source, Option<(Linked, (i32, i32))>)>,
    /// Canvases opened because a picture for them changed while they were closed: all their linked layers are made again.
    again: Vec<u32>,
    /// What the linked layers come from, by canvas and layer.
    pub(super) from: HashMap<(u32, u32), Origin>,
    /// The layers of each canvas that was open, top first.
    pub(super) rows: HashMap<u32, Vec<Row>>,
    /// The pictures of single layers that wires take, by canvas and layer.
    alone: HashMap<(u32, u32), Alone>,
    /// The version of the pixels of each linked layer without its wire, by canvas and layer.
    loose: HashMap<(u32, u32), u64>,
    /// The palette each canvas with a wire for its colours was last given.
    palettes: HashMap<u32, Arc<Slots>>,
}

/// Makes the wires into the layers and the colours of `canvas` the ones they name; false for each that can't be, in their order.
fn read_into(links: &mut Links, canvas: u32, wires: &[Arrow]) -> Vec<bool> {
    let held = |a: &&Arrow| a.to == End::Canvas(canvas) && a.into.is_held();
    if !links.arrows.iter().filter(held).eq(wires) {
        links.arrows.retain(|a| !held(&a));
        return wires.iter().map(|a| links.join(*a).is_ok()).collect();
    }
    vec![true; wires.len()]
}

/// Whether a layer is still called after its colour, as `rgb_hex` writes it.
fn is_hex(name: &str) -> bool {
    name.strip_prefix('#').is_some_and(|n| n.len() == 6 && n.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Paint {
    /// Reads the wires into the open canvases from their layers, and brings the pictures up to date.
    pub(super) fn feed_wires(&mut self, cx: &TabCtx) {
        self.read_wires(cx);
        // The layers stay as they are under a stroke or an open box.
        if self.drag.is_none() && self.live.is_none() && self.pick.xform.is_none() {
            self.let_painted_go();
            self.make_alone(cx);
            self.feed(cx);
            self.feed_palettes(cx);
        }
    }

    /// What leaves `end` by its dot `out`, as it is now; None while a node has nothing there.
    pub(super) fn value_out(&self, cx: &TabCtx, end: End, out: Dot) -> Option<Passed> {
        let Some((canvas, layer)) = self.joined.links.source_of(end, out) else {
            let End::Node(id) = end else { return None };
            return self.joined.nodes.out(id, out.place()?).cloned();
        };
        let t = cx.shared.texture(canvas)?;
        let role = self.joined.links.role(canvas);
        let whole = Pic { id: t.id, name: t.name.clone(), w: t.w, h: t.h, dpi: t.tags.dpi, role, places: None, rgba: t.rgba.clone() };
        let Some(uid) = layer else {
            return Some(Passed { rev: nodes::canvas_version(t.id, t.rev), value: Value::Picture(whole) });
        };
        let made = self.joined.fed.alone.get(&(canvas, uid))?;
        let name = self.row(canvas, uid).map_or(String::new(), |r| r.name.clone());
        let pic = Pic { name, w: made.size.0, h: made.size.1, rgba: made.rgba.clone(), ..whole };
        Some(Passed { rev: made.rev, value: Value::Picture(pic) })
    }

    /// The picture that leaves `end` by its dot `out`.
    pub(super) fn picture_out(&self, cx: &TabCtx, end: End, out: Dot) -> Option<Pic> {
        if let Value::Picture(p) = self.value_out(cx, end, out)?.value { Some(p) } else { None }
    }

    /// Layer `uid` of a canvas, as it was when the canvas was last open.
    pub(super) fn row(&self, canvas: u32, uid: u32) -> Option<&Row> {
        self.joined.fed.rows.get(&canvas)?.iter().find(|r| r.uid == uid)
    }

    /// Makes the pictures of the single layers that wires take, again only when the layer changed.
    fn make_alone(&mut self, cx: &TabCtx) {
        let links = &self.joined.links;
        let mut wanted: Vec<(u32, u32)> =
            links.arrows.iter().filter_map(|a| links.source_of(a.from, a.out)).filter_map(|(canvas, uid)| Some((canvas, uid?))).collect();
        wanted.sort_unstable();
        wanted.dedup();
        // A node shows layers of a closed canvas too; a linked layer has its picture in its own file.
        let lists = |id: u32| links.node(id).is_some_and(|n| n.kind == Kind::Layers);
        let needs = |a: &&Arrow| matches!(a.to, End::Node(id) if a.out.layer().is_some() || lists(id));
        let away = links.arrows.iter().filter(needs).find_map(|a| match a.from {
            End::Canvas(id) => Some(id).filter(|id| !self.joined.fed.rows.contains_key(id) && cx.shared.texture(*id).is_some()),
            End::Node(_) => None,
        });
        if let Some(id) = away
            && !self.canvases.docs.contains_key(&id)
            && let Some(d) = self.load_doc(cx, id)
        {
            self.canvases.kept.remove(&id);
            self.canvases.docs.insert(id, d);
        }
        let fed = &mut self.joined.fed;
        fed.alone.retain(|k, _| wanted.binary_search(k).is_ok());
        for (canvas, uid) in wanted {
            let (Some(d), Some(t)) = (self.canvases.docs.get(&canvas), cx.shared.texture(canvas)) else { continue };
            if let Some(had) = fed.alone.get(&(canvas, uid))
                && (had.seen == t.rev || d.push_at.get().is_some())
            {
                continue;
            }
            let Some(key) = d.stack.alone_key(&d.buf, uid) else { continue };
            if let Some(had) = fed.alone.get_mut(&(canvas, uid)).filter(|had| had.key == key) {
                had.seen = t.rev;
                continue;
            }
            let Some(px) = d.stack.alone(&d.buf, uid) else { continue };
            let size = (d.buf.w as u32, d.buf.h as u32);
            fed.alone.insert((canvas, uid), Alone { key, seen: t.rev, rev: nodes::new_version(), size, rgba: Arc::new(px) });
        }
    }

    fn read_wires(&mut self, cx: &TabCtx) {
        self.joined.fed.rows.retain(|id, _| cx.shared.texture(*id).is_some());
        for (id, d) in &mut self.canvases.docs {
            d.stack.list_rows(self.joined.fed.rows.entry(*id).or_default());
            let to = End::Canvas(*id);
            let links = &self.joined.links;
            let there = |end: End| match end {
                End::Canvas(c) => cx.shared.texture(c).is_some(),
                End::Node(n) => links.node(n).is_some(),
            };
            let named = d.stack.list.iter().rev().filter_map(|l| l.linked.as_ref().map(|k| (l, k)));
            let mut wires: Vec<Arrow> = named
                .filter(|(_, k)| there(k.from))
                .map(|(l, k)| Arrow { from: k.from, out: k.out, to, into: Dot::Layer(l.uid), guide: l.guide })
                .collect();
            let palette = d.stack.colours.as_ref().and_then(|s| s.from).filter(|(from, _)| there(*from));
            wires.extend(palette.map(|(from, out)| Arrow { from, out, to, into: Dot::Palette, guide: false }));
            if wires.is_empty() && !self.joined.links.arrows.iter().any(|a| a.to == to && a.into.is_held()) {
                d.stack.list.iter_mut().for_each(|l| l.wired = false);
                continue;
            }
            let held = self.joined.read_layers(|links| read_into(links, *id, &wires));
            for l in &mut d.stack.list {
                l.wired = wires.iter().zip(&held).any(|(a, held)| *held && a.into == Dot::Layer(l.uid));
            }
        }
        let into = |a: &Arrow| {
            let End::Canvas(to) = a.to else { return None };
            // Of a canvas's layer only the canvas is told, as the line it stands in is short.
            let origin = match self.joined.links.source_of(a.from, a.out) {
                Some((c, _)) => Origin { canvas: Some(c), name: self.end_name(End::Canvas(c), cx) },
                None => Origin { canvas: None, name: self.output_name(a.from, a.out, cx) },
            };
            Some(((to, a.into.layer()?), origin))
        };
        self.joined.fed.from = self.joined.links.arrows.iter().filter_map(into).collect();
    }

    /// A layer whose wire is off can be painted on. Once it was, it is no longer linked.
    fn let_painted_go(&mut self) {
        let loose = &mut self.joined.fed.loose;
        for (id, d) in self.canvases.docs.iter_mut().filter(|(_, d)| d.peek.is_none()) {
            for k in 0..d.stack.list.len() {
                let l = &d.stack.list[k];
                let key = (*id, l.uid);
                if l.wired || l.linked.is_none() || l.correction.is_some() {
                    loose.remove(&key);
                    continue;
                }
                let version = d.stack.pixels(k, &d.buf).version;
                if *loose.entry(key).or_insert(version) != version {
                    loose.remove(&key);
                    d.stack.let_go(k);
                }
            }
        }
    }

    fn feed(&mut self, cx: &TabCtx) {
        let wires: Vec<Arrow> = self.joined.links.arrows.iter().filter(|a| matches!(a.into, Dot::Layer(_))).copied().collect();
        for a in wires {
            let (End::Canvas(to), Dot::Layer(uid)) = (a.to, a.into) else { continue };
            let Some(t) = self.value_out(cx, a.from, a.out) else { continue };
            let source = Source { from: a.from, out: a.out, rev: t.rev };
            let ink = self.ink_of(a.from, a.out).map(rgb_hex);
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
            let t = match t.value {
                Value::Picture(p) => p,
                Value::Correction(c) => {
                    // Asked every time: undo may have put an older one there.
                    if d.stack.follow_correction(k, &c) {
                        Self::touch_all(d);
                    }
                    self.joined.fed.made.insert(key, (source, None));
                    continue;
                }
                Value::Mask(_) | Value::Colours(_) | Value::Frames(_) | Value::Number(_) | Value::Truth(_) => continue,
            };
            let Some(mut linked) = d.stack.list[k].linked.clone() else { continue };
            // Asked every time: undo may have put an older name there. A layer the user named keeps its name.
            if let Some(ink) = ink.filter(|ink| *ink != d.stack.list[k].name && is_hex(&d.stack.list[k].name)) {
                d.stack.follow_name(k, ink);
            }
            // A layer still empty takes the first picture, whatever it was made from.
            let waits = linked.waits();
            if waits {
                let Some(settled) = d.stack.settle_linked(k, (t.w as i32, t.h as i32)) else { continue };
                linked = settled;
            }
            let canvas = (d.buf.w, d.buf.h);
            let place = Some((linked, canvas));
            let fits = !waits
                && match had {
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

    /// Runs `f` on canvas `id`: the one in hand (`doc`), one that is open beside it, or one that is opened for it.
    fn on_canvas<R>(&mut self, cx: &TabCtx, doc: &mut Option<Doc>, id: u32, f: impl FnOnce(&mut Paint, &mut Doc) -> R) -> Option<R> {
        if let Some(d) = doc.as_mut().filter(|d| d.id == id) {
            // The layer list changes under what is still open on it.
            self.settle(d);
            return Some(f(self, d));
        }
        let mut d = match self.canvases.docs.remove(&id) {
            Some(d) => d,
            None => {
                let d = self.load_doc(cx, id)?;
                self.canvases.kept.remove(&id);
                d
            }
        };
        let out = f(self, &mut d);
        self.canvases.docs.insert(id, d);
        Some(out)
    }

    /// Lays the wire `a` into a canvas: into a layer that is there, or as a new layer (`Dot::NEW_LAYER`). The canvas
    /// becomes the current one, so Undo takes it back.
    pub(super) fn wire_into(&mut self, cx: &TabCtx, doc: &mut Option<Doc>, a: Arrow) {
        if a.into == Dot::Palette {
            return self.wire_palette(cx, doc, a);
        }
        let (End::Canvas(to), Dot::Layer(uid)) = (a.to, a.into) else { return };
        if let Some(Passed { value: Value::Correction(c), .. }) = self.value_out(cx, a.from, a.out) {
            let name = self.end_name(a.from, cx);
            self.on_canvas(cx, doc, to, |_, d| {
                let canvas = (d.buf.w, d.buf.h);
                if a.into == Dot::NEW_LAYER {
                    d.stack.add_linked_correction(&mut d.buf, Linked::new(a.from, a.out, canvas, canvas), &name, c);
                } else {
                    d.stack.relink(uid, |l| *l = Some(Linked::new(a.from, a.out, canvas, canvas)));
                }
                Self::touch_all(d);
            });
            if self.canvases.cur != Some(to) {
                self.select_tex(to);
            }
            return;
        }
        // A layer nothing was wired from yet, or a node that has nothing to give (Recolour without its colours), is wired
        // all the same: the layer stays empty until `feed` has a picture for it.
        let whole = self.joined.links.source_of(a.from, a.out).map(|(canvas, _)| (End::Canvas(canvas), Dot::Main));
        let now = self.picture_out(cx, a.from, a.out);
        let made = matches!(a.from, End::Node(_)).then(|| self.end_name(a.from, cx));
        let ink = || self.ink_of(a.from, a.out).map(rgb_hex);
        let of_canvas = || whole.and_then(|(end, out)| self.picture_out(cx, end, out)).map(|p| p.name);
        let named =
            self.layer_name(a.from, a.out).or_else(ink).or(made).or_else(|| now.as_ref().map(|p| p.name.clone())).or_else(of_canvas);
        let Some(name) = named else {
            self.status = "The canvas this wire comes from is gone".into();
            return;
        };
        // 0 by 0 says that no picture has come in yet.
        let size = now.as_ref().map_or((0, 0), |p| (p.w as i32, p.h as i32));
        self.on_canvas(cx, doc, to, |p, d| {
            let canvas = (d.buf.w, d.buf.h);
            if a.into == Dot::NEW_LAYER {
                let linked = Linked::new(a.from, a.out, size, canvas);
                let px = match &now {
                    Some(p) => linked.picture(&p.rgba, size, canvas),
                    None => vec![0; d.buf.px.len()],
                };
                d.stack.add_linked(&mut d.buf, linked, &name, px);
                if now.is_none() {
                    // No picture has this version, so `feed` opens the canvas for the first one even once it is closed.
                    let none = Source { from: a.from, out: a.out, rev: u64::MAX };
                    p.joined.fed.made.insert((to, d.stack.list[d.stack.active].uid), (none, None));
                }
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

    /// Lays the wire `a` from a palette into a canvas, which is indexed in its colours from now on: a canvas that was not
    /// goes to the nearest, one that was swaps its own for them by place. A Palette node keeps its colours then, so they
    /// do not change with the picture they came from; one without any starts with those of the canvas.
    fn wire_palette(&mut self, cx: &TabCtx, doc: &mut Option<Doc>, a: Arrow) {
        let End::Canvas(to) = a.to else { return };
        let node = if let End::Node(id) = a.from { self.joined.links.node(id).map(|n| (id, n.kind)) } else { None };
        let given = match self.value_out(cx, a.from, a.out).map(|p| p.value) {
            Some(Value::Colours(c)) if !c.colours.is_empty() => Some(Slots::clone(&c)),
            _ => None,
        };
        let given = match (given, node) {
            (Some(c), _) => c,
            (None, Some((_, Kind::Palette))) => {
                let brush = self.col.palette.clone();
                let own = self.on_canvas(cx, doc, to, |_, d| match &d.stack.colours {
                    Some(c) => Slots::clone(c),
                    None => Slots::of(&Self::own_colours(d).filter(|c| !c.is_empty()).unwrap_or(brush)),
                });
                match own.filter(|c| !c.colours.is_empty()) {
                    Some(c) => c,
                    None => return,
                }
            }
            (None, node) => {
                self.status = node.map_or("This node is gone", |(_, kind)| kind.spec().wants).into();
                return;
            }
        };
        if let Some((id, Kind::Palette)) = node
            && let Some(n) = self.joined.links.node_mut(id).filter(|n| !n.holds())
        {
            // No step to undo: the wire is one, and without it the colours do no harm.
            n.hold(given.clone());
        }
        let source = given.taken_from(Some((a.from, a.out)));
        let by = self.on_canvas(cx, doc, to, |_, d| {
            let Some(was) = d.stack.colours.clone() else {
                Self::set_slots(d, "Take a palette", Some(Arc::new(source)));
                return None;
            };
            let used = d.stack.used_colours(&d.buf).into_iter().collect();
            let (new, by) = was.taking(&source, &used);
            Self::put_slots(d, "Take a palette", &was, new, &by);
            Some(by)
        });
        if self.canvases.cur != Some(to) {
            self.select_tex(to);
        }
        if let Some(by) = by.flatten() {
            self.recolour_brush(&by);
        }
    }

    /// Changes the canvases that take their colours from a palette of the board when it changed.
    fn feed_palettes(&mut self, cx: &TabCtx) {
        let wires: Vec<Arrow> = self.joined.links.arrows.iter().filter(|a| a.into == Dot::Palette).copied().collect();
        self.joined.fed.palettes.retain(|id, _| wires.iter().any(|a| a.to == End::Canvas(*id)));
        for a in wires {
            let End::Canvas(to) = a.to else { continue };
            let Some(Passed { value: Value::Colours(source), .. }) = self.value_out(cx, a.from, a.out) else { continue };
            let had = self.joined.fed.palettes.insert(to, source.clone());
            if !self.canvases.docs.contains_key(&to) {
                // The colours of a closed canvas are in its file until its palette changes.
                if had.is_none_or(|had| had == source) {
                    continue;
                }
                let Some(d) = self.load_doc(cx, to) else { continue };
                self.canvases.kept.remove(&to);
                self.canvases.docs.insert(to, d);
            }
            let Some(d) = self.canvases.docs.get_mut(&to) else { continue };
            let Some(by) = d.stack.follow(&mut d.buf, &source) else { continue };
            Self::touch_all(d);
            if self.canvases.cur == Some(to) {
                self.recolour_brush(&by);
            }
        }
    }

    /// Takes the wire `dot` off a canvas: a linked layer goes with its wire (QA-0289), the colours stay as its own.
    pub(super) fn unwire(&mut self, cx: &TabCtx, doc: &mut Option<Doc>, canvas: u32, dot: Dot) {
        self.on_canvas(cx, doc, canvas, |_, d| {
            if let Dot::Layer(uid) = dot {
                d.stack.unplug(&mut d.buf, uid);
                Self::touch_all(d);
            } else if let Some(was) = d.stack.colours.clone() {
                let own = Slots::clone(&was).taken_from(None);
                d.stack.repaint(&mut d.buf, ("cut", "Cut the wire of the palette"), Some(Arc::new(own)), |_| {});
            }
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
        d.stack.turn_guide();
        Self::mark_changed(d);
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/wires/tests.rs"]
mod tests;
