//! The dots of the board on screen: where each stands beside its canvas or node, its shape and its name. Dots and the
//! names beside a canvas keep their size at every zoom. What a dot takes is in dots.rs, what is done with it in
//! links_ui.rs.
use super::board::HEAD as TAB;
use super::board_groups::BOX_HEAD;
use super::dots::{Carries, Dot};
use super::links::{Arrow, End, Way};
use super::nodes::{Kind, Node};
use super::*;
use crate::theme::{self, Port, text};
use crate::ui::nodekit::NodeGroup;

const DOT_R: f32 = 5.0;
/// A dot under the pointer grows by this.
const DOT_GROWS: f32 = 1.5;
const EDGE: f32 = 2.0;
/// The middle of a dot without a name stands this far from its canvas.
pub(super) const DOT_OUT: f32 = 11.0;
/// The rows of dots beside a canvas, with and without names.
const ROW: f32 = 22.0;
const TIGHT_ROW: f32 = 13.0;
/// The middle of a dot from its canvas with its name in between.
const NAMED_OUT: f32 = 104.0;
/// What the dot that takes one more picture, or mask, is called.
const ADDS: &str = "Add a picture";
const ADDS_MASK: &str = "Add a mask";
const ADDS_TRUTH: &str = "Add a yes or no";
/// The name of a layer that was deleted while a wire leaves from it.
pub(super) const GONE: &str = "Missing layer";
/// The same where the only name is Picture.
const PICTURE_OUT: f32 = 64.0;
const NAME_PAD: f32 = 10.0;
/// How far the dots of what is outside a group stand from its nodes, the least between two, and the room of a name.
const PORT_OUT: f32 = 48.0;
const PORT_ROW: f32 = 26.0;
const PORT_ROOM: f32 = 130.0;
/// The room beside a group's nodes that its ports take, on a side that has any.
pub(super) const PORT_SIDE: f32 = PORT_OUT + PORT_ROOM;
/// Canvases shorter than this on screen have no dots: they would cover them.
const DOTS_FROM: f32 = 48.0;
/// Canvases narrower than this on screen name their dots only when they are the one drawn on.
const NAMES_FROM: f32 = 240.0;
/// How strong a dot is that does not take the wire in hand.
const UNFIT: f32 = 0.25;
/// How strong the wires and dots are while the pen draws.
const FADED: f32 = 0.3;
const FADE_TIME: f32 = 0.15;
/// How far the second square of a dot for frames is off the first, against how large they are.
const BEHIND: f32 = 0.6;
/// The dashes round a dot that adds one, and how many points its circle has.
const DASH: f32 = 2.5;
const ROUND_POINTS: usize = 20;

impl Carries {
    pub(super) fn colour(self) -> Color32 {
        match self {
            Carries::Page => Port::Page,
            Carries::Picture => Port::Picture,
            Carries::Colours => Port::Colour,
            Carries::Mask => Port::Mask,
            Carries::Correction => Port::Correction,
            Carries::Frames => Port::Frames,
            Carries::Number => Port::Number,
            Carries::Truth => Port::Switch,
        }
        .colour()
    }
    /// The corners of its dot, `r` large, with `along` the way the wire goes; none for a round one.
    fn corners(self, at: Pos2, r: f32, along: egui::Vec2) -> Vec<Pos2> {
        let across = along.rot90();
        let shape: &[[f32; 2]] = match self {
            Carries::Page => &[[-1.0, -1.0], [0.3, -1.0], [1.4, 0.0], [0.3, 1.0], [-1.0, 1.0]],
            Carries::Colours => &[[-1.3, 0.0], [0.0, -1.3], [1.3, 0.0], [0.0, 1.3]],
            Carries::Mask | Carries::Frames => &[[-0.9, -0.9], [0.9, -0.9], [0.9, 0.9], [-0.9, 0.9]],
            Carries::Correction => &[[-0.9, -1.1], [1.3, 0.0], [-0.9, 1.1]],
            Carries::Number => &[[-0.6, -1.3], [0.6, -1.3], [0.6, 1.3], [-0.6, 1.3]],
            Carries::Truth => &[[-1.3, 0.0], [-0.6, -1.0], [0.6, -1.0], [1.3, 0.0], [0.6, 1.0], [-0.6, 1.0]],
            Carries::Picture => &[],
        };
        shape.iter().map(|[x, y]| at + (along * *x + across * *y) * r).collect()
    }
}

/// A dot of a canvas or node.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Spot {
    pub(super) end: End,
    pub(super) way: Way,
    pub(super) dot: Dot,
    /// The wire it holds, on the side wires come in. A dot that takes many has a row for each, and one to add more.
    pub(super) wire: Option<Arrow>,
    pub(super) carries: Carries,
    /// The row that adds a wire to a dot that takes many.
    pub(super) adds: bool,
    /// A layer in a folder that is closed in its Layers node: its wires leave from the folder's row, the one before.
    pub(super) inside: bool,
}

impl Spot {
    fn new(end: End, way: Way, dot: Dot, carries: Carries) -> Spot {
        Spot { end, way, dot, wire: None, carries, adds: false, inside: false }
    }
}

/// A dot where it is on screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Placed {
    pub(super) spot: Spot,
    pub(super) at: Pos2,
    /// Which way its wire leaves, away from its canvas or node.
    pub(super) out: egui::Vec2,
    /// The room its name has, 0 without one, and the size of its words.
    room: f32,
    words: f32,
    /// It is of something outside the group one is in, and stands at the edge of what is inside.
    port: bool,
}

impl std::ops::Deref for Placed {
    type Target = Spot;
    fn deref(&self) -> &Spot {
        &self.spot
    }
}

impl Paint {
    /// Works out where every dot is. Called when the board is drawn, and again once the pointer moved what is on it.
    pub(super) fn place_dots(&mut self) {
        let papers: Vec<(u32, ERect)> = self.board.board_rects.iter().map(|(id, r)| (*id, self.board_bounds(*r))).collect();
        let mut dots = vec![];
        for (id, r) in &self.board.board_rects {
            self.place_canvas_dots(*id, *r, &papers, &mut dots);
        }
        for node in self.joined.links.nodes.iter().filter(|n| self.stands(n.id)) {
            self.place_node_dots(node, &mut dots);
        }
        let groups = &self.joined.links.groups;
        for (k, g) in groups.iter().enumerate().filter(|(_, g)| g.collapsed) {
            if !self.tucked(k) {
                self.place_box_dots(g, &mut dots);
            }
        }
        if !self.board.inside.is_empty() {
            self.place_ports(&mut dots);
        }
        self.joined.dots = dots;
    }

    fn place_canvas_dots(&self, id: u32, r: ERect, papers: &[(u32, ERect)], dots: &mut Vec<Placed>) {
        let head = self.header_of(r);
        if r.height() * self.view.zoom < DOTS_FROM {
            return;
        }
        let (origin, along) = (head.point(0.0, 0.0), head.point(1.0, 0.0) - head.point(0.0, 0.0));
        let flip = self.view.flip_view;
        let arrows = &self.joined.links.arrows;
        // `side` is whether it is on the right, how far that is from the left edge, and how far out from there.
        let mut place = |way: Way, dot: Dot, carries: Carries, (right, wide, out): (bool, f32, f32), y: f32, room: f32| {
            let into = |a: &&Arrow| way == Way::In && a.to == End::Canvas(id) && a.into == dot;
            let wire = arrows.iter().find(into).copied();
            // A correction layer takes a correction.
            let carries = wire.and_then(|w| self.joined.links.carries(&w)).unwrap_or(carries);
            let spot = Spot { wire, adds: dot == Dot::NEW_LAYER, ..Spot::new(End::Canvas(id), way, dot, carries) };
            let at = head.point(if right { wide + out } else { -out }, y);
            dots.push(Placed { spot, at, out: if right { along } else { -along }, room, words: text::SMALL, port: false });
        };
        // Which page is next stands beside the name; booklets read from right to left go left.
        for way in [Way::In, Way::Out] {
            let right = way.goes_out() != (self.joined.links.right_to_left != flip);
            place(way, Dot::Main, Carries::Page, (right, head.width, DOT_OUT), TAB * 0.5, 0.0);
        }
        let in_sight = papers.iter().any(|(p, b)| *p == id && b.intersects(self.view.canvas_rect));
        let named = in_sight && (self.canvases.cur == Some(id) || head.edge.x >= NAMES_FROM);
        // Its names, and those of the canvas beside it.
        let free = |right: bool, out: f32| {
            let reach = out + NAMED_OUT;
            let x = if right { [head.edge.x, head.edge.x + reach] } else { [-reach, 0.0] };
            let room = ERect::from_points(&[x[0], x[1]].map(|x| origin + along * x))
                .union(ERect::from_points(&[head.point(x[0], -head.edge.y), head.point(x[1], -head.edge.y)]));
            !papers.iter().any(|(p, b)| *p != id && b.intersects(room))
        };
        let right = !flip;
        // Rows of dots from the top of a side, with `out` as far as their names reach. Many of them stand closer, not
        // below the canvas.
        // The palette it takes is the last row coming in.
        let mut rows = |way: Way, right: bool, out: f32, all: Vec<Dot>| {
            let (out, row, room) = if named && free(right, out) { (out, ROW, out - NAME_PAD) } else { (DOT_OUT, TIGHT_ROW, 0.0) };
            let row = row.min(head.edge.y / all.len() as f32);
            for (n, dot) in all.into_iter().enumerate() {
                let carries = if dot == Dot::Palette { Carries::Colours } else { Carries::Picture };
                place(way, dot, carries, (right, head.edge.x, out), -row * (n as f32 + 0.5), room);
            }
        };
        // The whole picture, then the layers that have a dot of their own.
        let given = self.given_layers(id);
        let out = if given.is_empty() { PICTURE_OUT } else { NAMED_OUT };
        rows(Way::Give, right, out, [Dot::Main].into_iter().chain(given).collect());
        // Its linked layers as the Layers panel lists them, then the dot that adds one.
        let layers = arrows.iter().filter(|a| a.to == End::Canvas(id)).map(|a| a.into).filter(|d| matches!(d, Dot::Layer(_)));
        rows(Way::In, !right, NAMED_OUT, layers.chain([Dot::NEW_LAYER, Dot::Palette]).collect());
    }

    /// The layers of a canvas with a dot beside it: those the Layers panel gave one, and those a wire leaves from.
    fn given_layers(&self, canvas: u32) -> Vec<Dot> {
        let wired = self.wired_layers(End::Canvas(canvas));
        let rows = self.joined.fed.rows.get(&canvas).map_or(&[][..], |r| r);
        let mut all: Vec<Dot> = rows
            .iter()
            .filter(|r| !r.corrects)
            .filter(|r| r.gives || wired.contains(&Dot::Layer(r.uid)))
            .map(|r| Dot::Layer(r.uid))
            .collect();
        all.extend(wired.into_iter().filter(|d| rows.iter().all(|r| Dot::Layer(r.uid) != *d)));
        all
    }

    /// The layer dots of `end` that wires leave from.
    fn wired_layers(&self, end: End) -> Vec<Dot> {
        let mut all = vec![];
        for a in self.joined.links.arrows.iter().filter(|a| a.from == end && a.out.layer().is_some()) {
            if !all.contains(&a.out) {
                all.push(a.out);
            }
        }
        all
    }

    /// The dots of a Layers node: its canvas's layers, those in a folder once it is opened there. A layer that is gone
    /// stays as long as its wire does.
    fn layer_dots(&self, node: &Node) -> Vec<Spot> {
        let end = End::Node(node.id);
        let rows = self.joined.links.listed(node.id).and_then(|c| self.joined.fed.rows.get(&c)).map_or(&[][..], |r| r);
        let mut wired = self.wired_layers(end);
        let mut dots = vec![];
        // How deep the closed folder is that the rows are in.
        let mut closed: Option<usize> = None;
        for r in rows.iter().filter(|r| !r.corrects) {
            let dot = Dot::Layer(r.uid);
            let joined = wired.iter().position(|w| *w == dot).map(|n| wired.remove(n)).is_some();
            let spot = Spot::new(end, Way::Out, dot, Carries::Picture);
            if closed.is_some_and(|depth| r.depth > depth) {
                if joined {
                    dots.push(Spot { inside: true, ..spot });
                }
                continue;
            }
            closed = (r.folder && !node.open.contains(&r.uid)).then_some(r.depth);
            dots.push(spot);
        }
        dots.extend(wired.into_iter().map(|dot| Spot::new(end, Way::Out, dot, Carries::Picture)));
        dots
    }

    /// The dots of a node's settings: those that always show, those that a wire sets, and while a wire is pulled those it
    /// can set.
    fn setting_dots(&self, node: &Node) -> impl Iterator<Item = Spot> {
        let end = End::Node(node.id);
        let pulled = self.pulled_out(end);
        (0..node.kind.spec().sets.len()).filter_map(move |n| {
            let (dot, takes) = (Dot::Set(n as u8), node.kind.set_takes(n));
            let wire = self.joined.links.arrows.iter().find(|a| a.to == end && a.into == dot).copied();
            let shows = wire.is_some() || node.kind.set_shows(n) || takes.iter().any(|w| pulled.contains(w));
            let spot = Spot { wire, ..Spot::new(end, Way::In, dot, *takes.first()?) };
            shows.then_some(spot)
        })
    }

    /// The dots of a node from the top, those that take wires first.
    pub(super) fn node_dots(&self, node: &Node) -> Vec<Spot> {
        let end = End::Node(node.id);
        let links = &self.joined.links;
        let mut dots = vec![];
        for (n, takes) in node.kind.takes().iter().enumerate() {
            let dot = takes.dot(n);
            let spot = |wire: Option<Arrow>, adds: bool| {
                let carries = wire.and_then(|w| links.carries(&w)).unwrap_or(takes.what[0]);
                Spot { wire, adds, ..Spot::new(end, Way::In, dot, carries) }
            };
            let mut wires = links.arrows.iter().filter(|a| a.to == end && a.into == dot).copied();
            if takes.many {
                dots.extend(wires.map(|w| spot(Some(w), false)));
                dots.push(spot(None, true));
            } else {
                dots.push(spot(wires.next(), false));
            }
        }
        dots.extend(self.setting_dots(node));
        let wired = links.arrows.iter().filter(|a| a.from == end).filter_map(|a| a.out.place()).map(|n| n + 1).max().unwrap_or(0);
        // A colour of Flat colours that is gone keeps its dot only while a wire leaves it.
        let inks = self.joined.nodes.inks(node.id).filter(|_| node.kind == Kind::Flats);
        let shows = |n: usize| {
            let gone = n.checked_sub(1).zip(inks).is_some_and(|(k, i)| node.kept.get(k).is_some_and(|c| !i.found.contains(c)));
            !gone || links.arrows.iter().any(|a| a.from == end && a.out == Dot::nth(n))
        };
        let gives = node.gives(wired).iter().enumerate().filter(|(n, _)| shows(*n));
        dots.extend(gives.map(|(n, g)| Spot::new(end, Way::Out, Dot::nth(n), g.what)));
        if node.kind == Kind::Layers {
            dots.extend(self.layer_dots(node));
        }
        dots
    }

    fn place_node_dots(&self, node: &Node, dots: &mut Vec<Placed>) {
        let r = self.node_rect(node);
        let k = nodes_ui::unit_of(node, r);
        // The dots keep their size, so their rows stop closing up where they would touch.
        let (first, row) = (self.dots_from(node, r, k), (nodes_ui::ROW * k).max(TIGHT_ROW));
        let all = self.node_dots(node);
        let both = all.iter().any(|d| d.way.goes_out()) && all.iter().any(|d| !d.way.goes_out() && d.dot.setting().is_none());
        let room = r.width() * if both { 0.5 } else { 1.0 } - NAME_PAD;
        // The names of layers are drawn as a list (`node_body`), under the canvas they are of.
        let list = node.kind == Kind::Layers;
        let mut rows = [0, if list { node.kind.takes().len() } else { 0 }];
        // The colours of Flat colours stand closer, as there can be many.
        let tight = node.kind == Kind::Flats;
        // As close as `node_rows` counts them, so none runs out of the node.
        let close = nodes_ui::INK_ROW * k;
        for spot in all {
            if let Some(n) = spot.dot.setting() {
                // Beside its control, which has its name.
                let right = self.view.flip_view;
                let at = pos2(if right { r.right() } else { r.left() }, r.top() + self.setting_middle(node, n) * k);
                dots.push(Placed {
                    spot,
                    at,
                    out: vec2(if right { 1.0 } else { -1.0 }, 0.0),
                    room: 0.0,
                    words: text::SMALL * k,
                    port: false,
                });
                continue;
            }
            let n: &mut usize = &mut rows[usize::from(spot.way.goes_out())];
            let right = spot.way.goes_out() != self.view.flip_view;
            let ink = tight && spot.way.goes_out() && *n > 0;
            let y = match *n {
                m if ink => first + (nodes_ui::ROW * k + close) * 0.5 + (m - 1) as f32 * close,
                m => first + (m - usize::from(spot.inside)) as f32 * row,
            };
            let at = pos2(if right { r.right() } else { r.left() }, y);
            *n += usize::from(!spot.inside);
            // A colour has its swatch in place of words.
            let room = if ink || (list && spot.way.goes_out()) { 0.0 } else { room };
            dots.push(Placed { spot, at, out: vec2(if right { 1.0 } else { -1.0 }, 0.0), room, words: text::SMALL * k, port: false });
        }
    }

    fn place_box_dots(&self, g: &NodeGroup, dots: &mut Vec<Placed>) {
        let Some(r) = self.box_rect(g) else { return };
        let k = nodes_ui::unit(r);
        let first = r.top() + (BOX_HEAD + nodes_ui::ROW * 0.5) * k;
        let row = (nodes_ui::ROW * k).max(TIGHT_ROW);
        let mut rows = [0, 0];
        for spot in self.box_dots(g) {
            let n = &mut rows[usize::from(spot.way.goes_out())];
            let right = spot.way.goes_out() != self.view.flip_view;
            let at = pos2(if right { r.right() } else { r.left() }, first + *n as f32 * row);
            *n += 1;
            let room = r.width() * 0.5 - NAME_PAD;
            dots.push(Placed { spot, at, out: vec2(if right { 1.0 } else { -1.0 }, 0.0), room, words: text::SMALL * k, port: false });
        }
    }

    /// Whether there are ports at the left, and at the right, of the group one is in.
    pub(super) fn port_sides(&self) -> [bool; 2] {
        [false, true].map(|right| self.joined.dots.iter().any(|d| d.port && (d.out.x < 0.0) == right))
    }

    /// The dot that `arrow` leaves `from`, or the one it goes into, wherever that is.
    pub(super) fn end_of(&self, arrow: &Arrow, from: bool) -> Option<Spot> {
        let carries = self.joined.links.carries(arrow)?;
        Some(match from {
            true => Spot::new(arrow.from, arrow.leaves(), arrow.out, carries),
            false => Spot { wire: Some(*arrow), ..Spot::new(arrow.to, Way::In, arrow.into, carries) },
        })
    }

    /// The other ends of the wires that go into the group one is in or out of it: what comes in at the left of its nodes,
    /// what goes out at the right, each beside the dot it is joined to.
    fn place_ports(&self, dots: &mut Vec<Placed>) {
        let Some(all) = self.seen_bounds() else { return };
        let inner = |end: End| self.in_sight(end.member());
        for goes_out in [true, false] {
            let mut ports: Vec<Placed> = vec![];
            for a in self.joined.links.arrows.iter().filter(|a| (inner(a.to), inner(a.from)) == (goes_out, !goes_out)) {
                let Some(spot) = self.end_of(a, goes_out) else { continue };
                let joined = if goes_out {
                    dots.iter().find(|d| d.wire == Some(*a))
                } else {
                    dots.iter().find(|d| d.end == a.from && d.way == a.leaves() && d.dot == a.out)
                };
                let Some(joined) = joined.filter(|_| ports.iter().all(|p| p.spot != spot)) else { continue };
                let right = goes_out == self.view.flip_view;
                let x = if right { all.right() + PORT_OUT } else { all.left() - PORT_OUT };
                let out = vec2(if right { -1.0 } else { 1.0 }, 0.0);
                ports.push(Placed { spot, at: pos2(x, joined.at.y), out, room: PORT_ROOM, words: text::SMALL, port: true });
            }
            ports.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
            for n in 1..ports.len() {
                ports[n].at.y = ports[n].at.y.max(ports[n - 1].at.y + PORT_ROW);
            }
            dots.extend(ports);
        }
    }

    /// Where `arrow` leaves and where it goes in; None when a canvas of it is not on the board.
    pub(super) fn dots_of(&self, arrow: &Arrow) -> Option<(&Placed, &Placed)> {
        let dots = &self.joined.dots;
        let from = dots.iter().find(|d| d.end == arrow.from && d.way == arrow.leaves() && d.dot == arrow.out)?;
        Some((from, dots.iter().find(|d| d.wire == Some(*arrow))?))
    }

    /// The dot that takes the pointer at `p`. The pen paints on every paper, so a dot behind one is not there.
    pub(super) fn dot_at(&self, p: Pos2, within: f32) -> Option<Placed> {
        let near = |d: &&Placed| d.at.distance(p) <= within;
        let found =
            self.joined.dots.iter().filter(|d| !d.inside).filter(near).min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))?;
        (self.dot_shows(found) && (matches!(found.end, End::Node(_)) || !self.on_paper(p))).then_some(*found)
    }

    /// Whether no paper lies over a canvas's dot. A node lies over the papers, and its dots with it.
    pub(super) fn dot_shows(&self, dot: &Placed) -> bool {
        matches!(dot.end, End::Node(_)) || !self.on_paper(dot.at)
    }

    pub(super) fn on_paper(&self, p: Pos2) -> bool {
        self.board.board_rects.iter().any(|(_, r)| self.board_hit(*r, p))
    }

    /// How strong wires and dots are: they step back while the pen draws.
    pub(super) fn wires_strength(&self, ctx: &egui::Context) -> f32 {
        let drawing = ctx.animate_bool_with_time(egui::Id::unique("paint_board_fade"), self.drag.is_some(), FADE_TIME);
        1.0 + (FADED - 1.0) * drawing
    }

    /// What a dot on screen is called: a port by what is outside.
    pub(super) fn placed_name(&self, dot: &Placed, cx: &TabCtx) -> String {
        match (dot.port, dot.way.goes_out()) {
            (false, _) => self.dot_name(dot, cx),
            (true, true) => self.output_name(dot.end, dot.dot, cx),
            (true, false) => self.end_name(dot.end, cx),
        }
    }

    /// A dot's name: what comes in through it, or what it is for.
    pub(super) fn dot_name(&self, spot: &Spot, cx: &TabCtx) -> String {
        let id = match spot.end {
            End::Node(id) => id,
            End::Canvas(id) => {
                return match spot.dot {
                    _ if spot.carries == Carries::Page => String::new(),
                    Dot::NEW_LAYER => ADDS.into(),
                    Dot::Palette => "Palette".into(),
                    Dot::Layer(uid) => {
                        let name = self.row(id, uid).map_or(GONE, |r| r.name.as_str());
                        if spot.wire.is_some_and(|w| w.guide) { format!("{name}, guide") } else { name.into() }
                    }
                    _ => "Picture".into(),
                };
            }
        };
        if spot.dot.layer().is_some() {
            return self.layer_name(spot.end, spot.dot).unwrap_or(GONE.into());
        }
        let Some(node) = self.joined.links.node(id) else { return String::new() };
        let kind = node.kind;
        if let Some(n) = spot.dot.setting() {
            return kind.spec().sets.get(n).map_or(String::new(), |s| s.name().into());
        }
        let Some(place) = spot.dot.place() else { return String::new() };
        if spot.way.goes_out() {
            if kind == Kind::Variations
                && let Some(n) = place.checked_sub(1)
            {
                return node.variations().get(n).map_or("Missing variation".into(), |v| (*v).into());
            }
            if let Some(c) = self.ink_of(spot.end, spot.dot) {
                let gone = self.joined.nodes.inks(id).is_some_and(|i| !i.found.contains(&c));
                let hex = crate::util::color::rgb_hex(c);
                return if gone { format!("{hex}, no longer scribbled") } else { hex };
            }
            return kind.gives().get(place).map_or(String::new(), |g| g.name.into());
        }
        let Some(takes) = kind.takes().get(place) else { return String::new() };
        match spot.wire.filter(|_| takes.many) {
            Some(wire) => self.output_name(wire.from, wire.out, cx),
            None if spot.adds && self.joined.links.arrows.iter().any(|a| a.to == spot.end && a.into == spot.dot) => match spot.carries {
                Carries::Mask => ADDS_MASK,
                Carries::Truth => ADDS_TRUTH,
                _ => ADDS,
            }
            .into(),
            None => takes.name.into(),
        }
    }

    /// The name of the layer whose dot this is; None for another dot, or when the layer is gone.
    pub(super) fn layer_name(&self, end: End, out: Dot) -> Option<String> {
        let (canvas, layer) = self.joined.links.source_of(end, out)?;
        self.row(canvas, layer?).map(|r| r.name.clone())
    }

    /// What a wire comes from, in words.
    pub(super) fn output_name(&self, end: End, out: Dot, cx: &TabCtx) -> String {
        let end = self.joined.links.source_of(end, out).map_or(end, |(canvas, _)| End::Canvas(canvas));
        match (self.end_name(end, cx), out.layer()) {
            (name, None) => match self.ink_of(end, out) {
                Some(c) => format!("{name}: {}", crate::util::color::rgb_hex(c)),
                None => name,
            },
            (name, Some(_)) => format!("{name}: {}", self.layer_name(end, out).as_deref().unwrap_or(GONE)),
        }
    }

    /// Draws a dot and its name.
    pub(super) fn draw_dot(&self, painter: &egui::Painter, dot: &Placed, name: &str, hot: bool, fits: bool) {
        let strength = self.wires_strength(painter.ctx()) * if fits { 1.0 } else { UNFIT };
        let colour = dot.carries.colour().gamma_multiply(strength);
        let r = if hot { DOT_R + DOT_GROWS } else { DOT_R };
        let along = if dot.way.goes_out() { dot.out } else { -dot.out };
        let mut corners = dot.carries.corners(dot.at, r, along);
        let full = dot.way.goes_out() || dot.wire.is_some();
        let edge = EStroke::new(EDGE, colour);
        if dot.adds {
            if corners.is_empty() {
                let turn = std::f32::consts::TAU / ROUND_POINTS as f32;
                corners.extend((0..ROUND_POINTS).map(|n| dot.at + egui::Vec2::angled(n as f32 * turn) * r));
            }
            corners.push(corners[0]);
            painter.add(egui::Shape::convex_polygon(corners.clone(), theme::DOCK, EStroke::NONE));
            painter.extend(egui::Shape::dashed_line(&corners, EStroke::new(EDGE * 0.75, colour), DASH, DASH));
        } else if corners.is_empty() {
            painter.circle(dot.at, r, if full { colour } else { theme::DOCK }, edge);
        } else {
            let fill = if full { colour } else { theme::DOCK };
            if dot.carries == Carries::Frames {
                // One behind the other.
                let by = (along + along.rot90()) * r * BEHIND;
                painter.add(egui::Shape::convex_polygon(corners.iter().map(|c| *c + by).collect(), theme::DOCK, edge));
            }
            painter.add(egui::Shape::convex_polygon(corners, fill, edge));
        }
        if name.is_empty() || dot.room <= NAME_PAD {
            return;
        }
        if dot.port {
            let font = egui::FontId::new(dot.words, theme::medium());
            let said = theme::elide(painter, name, &font, dot.room - NAME_PAD, false);
            let size = theme::kit::chip_size(painter, &said);
            let left = if dot.out.x > 0.0 { dot.at.x - NAME_PAD - size.x } else { dot.at.x + NAME_PAD };
            theme::kit::chip_at(painter, pos2(left, dot.at.y - size.y * 0.5), &said, theme::TEXT);
            return;
        }
        let ink = if dot.adds { theme::TEXT_MUTED } else { theme::TEXT };
        let font = egui::FontId::proportional(dot.words);
        let said = theme::elide(painter, name, &font, dot.room - NAME_PAD, false);
        let laid = painter.layout_no_wrap(said, font, ink.gamma_multiply(strength));
        // Its words go from the dot towards its canvas or into its node, never upside down.
        let right = dot.out.x >= 0.0;
        let reads = if right { dot.out } else { -dot.out };
        let start = dot.at - dot.out * NAME_PAD - if right { reads * laid.size().x } else { egui::Vec2::ZERO };
        let at = start + reads.rot90() * laid.size().y * 0.5;
        painter.add(egui::epaint::TextShape::new(at, laid, ink).with_angle(reads.angle()));
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/dots_ui/tests.rs"]
mod tests;
