//! Joining things on the board: wires pulled between the dots of canvases and nodes, and the menu that a wire let go
//! over empty space opens. The rules are in links.rs, the dots on screen in dots_ui.rs, the nodes' look in nodes_ui.rs.
use super::actions;
use super::board::{HEAD as TAB, gap, into_view};
use super::dots::{Carries, Dot, in_words};
use super::dots_ui::{DOT_OUT, Placed, Spot};
use super::links::{Arrow, End, Links, Way};
use super::nodes::{self, Job, Kind, Offer};
use super::*;
use crate::gfx::booklet::pages::{self, Role};
use crate::ui::{menu, nodekit};

/// A dot is pressed within this.
const DOT_HIT: f32 = 11.0;
const WIRE: f32 = 2.0;
/// The wire of the pages is wider: it is the one to follow first.
const PAGE_WIRE: f32 = 4.0;
/// The dashes of a wire that is only a guide.
const DASH: f32 = 7.0;
const DASH_GAP: f32 = 5.0;
/// A wire is pressed within this.
const WIRE_HIT: f32 = 6.0;
/// A new node's width beside the canvas it was pulled from.
const NODE_PART: f32 = 0.5;

/// What the board joins, and what is being done with it.
#[derive(Default)]
pub(super) struct Joined {
    pub(super) links: Links,
    /// The links as they were before the edit of this frame or drag, which becomes one undo step (`flush_links`).
    before: Option<Links>,
    /// A node is being dragged or sized, so its step waits.
    pub(super) held: bool,
    /// Read from a file: `sync` drops what names canvases that are not there.
    pub(super) fresh: bool,
    /// The project's canvases, for an undo step that comes back when one is gone.
    known: Vec<u32>,
    pub(super) nodes: nodes::Nodes,
    pull: Option<Pull>,
    /// Why the wire just let go could not be laid, and where.
    refused: Option<(String, Pos2)>,
    drop: Option<DropMenu>,
    /// Where the dots are, as the board was last drawn (`place_dots`).
    pub(super) dots: Vec<Placed>,
    /// What a menu asked for, done once the frame's canvas is at hand (`run_links`).
    pub(super) wanted: Vec<Want>,
    /// The note being written in.
    pub(super) writing: Option<u32>,
    /// The name of a File or Booklet node is being typed, which is one undo step.
    pub(super) naming: bool,
    /// How high the settings of each node were when last drawn (node_form.rs).
    pub(super) forms: HashMap<u32, f32>,
    /// The linked layers (wires.rs).
    pub(super) fed: super::wires::Fed,
    /// Files of the board on their way into a folder.
    pub(super) sending: super::board_files::Sending,
    /// The node the pointer was over when the board was last drawn: Delete is about it.
    pub(super) under_pointer: Option<u32>,
}

/// A dot a wire is pulled from, wherever it is on screen by now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Held {
    end: End,
    way: Way,
    dot: Dot,
}

/// A wire on its way.
struct Pull {
    from: Held,
    /// The wire that was taken off its dot, which goes when it is let go over nothing.
    was: Option<Arrow>,
}

struct DropMenu {
    /// The dot it was asked from; None for a right-click on the empty board, which offers every node (owner, 2026-12-31).
    from: Option<Held>,
    at: Pos2,
    /// Where the wire was let go, in board pixels; None when the dot was clicked.
    place: Option<Pos2>,
    /// The press that opened it is over, so the next one outside closes it.
    ready: bool,
}

pub(super) enum Want {
    Page {
        from: u32,
        way: Way,
        role: Role,
        place: Option<Pos2>,
    },
    Open {
        id: u32,
        from: Held,
        place: Option<Pos2>,
    },
    Palette(Vec<[u8; 3]>),
    /// Lay a wire into a canvas, which makes a layer there or changes where one comes from.
    Link(Arrow),
    /// Take the wire off a layer, or off a canvas's colours.
    Unlink {
        canvas: u32,
        dot: Dot,
    },
    /// A new canvas as large as what the dot `from` belongs to, joined to it.
    Canvas {
        from: Held,
        place: Option<Pos2>,
    },
    /// The picture of a node, as a canvas of its own.
    Copy(u32),
}

impl Want {
    /// The dot of the node it needs.
    fn out(&self) -> Dot {
        match self {
            Want::Link(a) => a.out,
            Want::Canvas { from, .. } => from.dot,
            _ => Dot::Main,
        }
    }
    /// The node whose work it needs.
    fn needs(&self) -> Option<u32> {
        match self {
            Want::Link(Arrow { from: End::Node(id), .. }) | Want::Copy(id) => Some(*id),
            Want::Canvas { from: Held { end: End::Node(id), way, .. }, .. } if way.goes_out() => Some(*id),
            _ => None,
        }
    }
}

impl Joined {
    /// The links, to change them as one undo step.
    pub(super) fn edit(&mut self) -> &mut Links {
        if self.before.is_none() {
            self.before = Some(self.links.clone());
        }
        &mut self.links
    }
    /// The links, to read into them what the layers say, which is no undo step of the links.
    pub(super) fn read_layers<R>(&mut self, read: impl Fn(&mut Links) -> R) -> R {
        if let Some(before) = &mut self.before {
            read(before);
        }
        read(&mut self.links)
    }
    /// Takes the wire `was` off and lays `new`. A wire into a canvas belongs to a layer or the colours there, so that waits until the
    /// canvas is at hand (`run_links`).
    fn rewire(&mut self, was: Option<Arrow>, new: Option<Arrow>) {
        if was == new {
            return;
        }
        // A layer that gets another picture keeps its place.
        let kept = was.zip(new).is_some_and(|(was, new)| (was.to, was.into) == (new.to, new.into));
        match was {
            Some(Arrow { to: End::Canvas(canvas), into: dot, .. }) if dot.is_held() => {
                if !kept {
                    self.wanted.push(Want::Unlink { canvas, dot });
                }
            }
            Some(was) => self.edit().cut(was),
            None => {}
        }
        match new {
            Some(new) if new.into.is_held() => self.wanted.push(Want::Link(new)),
            // `wire_to` asked the rules.
            Some(new) => _ = self.edit().join(new),
            None => {}
        }
    }
    /// Another project opens.
    /// Makes which group each of `canvases` is in part of where the undo step began, not of the step.
    pub(super) fn keep_canvases(&mut self, canvases: &std::collections::BTreeSet<u32>) {
        let Some(before) = &mut self.before else { return };
        for g in &mut before.groups {
            g.members.retain(|m| !canvases.contains(m));
            if let Some(now) = self.links.groups.iter().find(|n| n.name == g.name && n.colour == g.colour) {
                g.members.extend(now.members.iter().filter(|m| canvases.contains(m)));
            }
        }
        before.groups.retain(nodekit::NodeGroup::stays);
    }

    pub(super) fn load(&mut self, links: Links) {
        *self = Joined { links, fresh: true, ..Default::default() };
    }
    /// The project's canvases this frame.
    pub(super) fn sync(&mut self, ids: &[u32]) {
        self.known = ids.to_vec();
        if std::mem::take(&mut self.fresh) {
            self.links.tidy(|id| ids.contains(&id));
        }
    }
    pub(super) fn forget_canvas(&mut self, id: u32) {
        self.links.remove_canvas(id);
        if let Some(before) = &mut self.before {
            before.remove_canvas(id);
        }
    }
    pub(super) fn put(&mut self, part: &links::Part) {
        let known = &self.known;
        self.links.put(part, |id| known.contains(&id));
        self.writing = None;
    }
}

impl Paint {
    /// Files the frame's change of the links as an undo step of the canvas in hand.
    pub(super) fn flush_links(&mut self, d: &mut Doc) {
        // A drag and a note being written are one step each. An edit that went to another canvas (a new page) is that
        // canvas's, where Undo is pressed next.
        if self.joined.held || self.joined.writing.is_some() || self.canvases.cur != Some(d.id) {
            return;
        }
        if let Some((before, after)) = self.joined.before.take().and_then(|b| b.change(&self.joined.links)) {
            d.stack.push_aid(aids::Aid::Links(before), aids::Aid::Links(after));
        }
    }

    /// Esc drops the arrow in hand or closes the menu, before the canvas takes the key for itself.
    pub(super) fn links_esc(&mut self, ctx: &egui::Context) {
        if (self.joined.pull.is_some() || self.joined.drop.is_some()) && crate::theme::esc(ctx) {
            self.joined.pull = None;
            self.joined.drop = None;
        }
        if self.board.sel.len() > 0 && !self.board.sel.nodes.renaming() && crate::theme::esc(ctx) {
            self.board.sel.clear();
        }
    }

    /// An arrow or its menu has the pointer, so nothing under it does.
    pub(super) fn links_busy(&self) -> bool {
        self.joined.pull.is_some() || self.joined.drop.is_some()
    }

    /// Whether a dot, a node or a wire takes the pointer at `p`.
    pub(super) fn over_links(&self, p: Pos2) -> bool {
        self.links_busy() || self.dot_at(p, DOT_HIT).is_some() || self.node_at(p).is_some() || self.wire_at(p).is_some()
    }

    pub(super) fn end_name(&self, end: End, cx: &TabCtx) -> String {
        match end {
            End::Canvas(id) => cx.shared.texture(id).map_or(String::new(), |t| t.name.clone()),
            End::Node(id) => self.joined.links.node(id).map_or(String::new(), |n| n.label().to_string()),
        }
    }

    /// What can go through a dot.
    fn passes(&self, held: Held) -> &'static [Carries] {
        match held.end {
            End::Canvas(_) if held.way == Way::Give => &[Carries::Picture],
            End::Canvas(_) if held.dot == Dot::Palette => &[Carries::Colours],
            End::Canvas(_) if held.dot == Dot::NEW_LAYER => &[Carries::Picture, Carries::Correction],
            End::Canvas(id) if held.dot.layer().is_some() => {
                let corrects = held.dot.layer().and_then(|uid| self.row(id, uid)).is_some_and(|r| r.corrects);
                if corrects { &[Carries::Correction] } else { &[Carries::Picture] }
            }
            End::Canvas(_) => &[Carries::Page],
            End::Node(id) => {
                if held.dot.layer().is_some() {
                    return &[Carries::Picture];
                }
                let Some((kind, place)) = self.joined.links.node(id).map(|n| n.kind).zip(held.dot.place()) else { return &[] };
                if held.way.goes_out() {
                    kind.gives().get(place).map_or(&[][..], |g| std::slice::from_ref(&g.what))
                } else {
                    kind.takes().get(place).map_or(&[][..], |t| t.what)
                }
            }
        }
    }

    /// The wire between the dot `held` and `end`: at its dot `dot`, else at the first that fits, a free one before one
    /// that is taken. Else why there is none.
    fn wire_to(&self, held: Held, end: End, dot: Option<Dot>) -> Result<Arrow, String> {
        let links = &self.joined.links;
        let passes = self.passes(held);
        let fits = |what: &[Carries]| what.iter().any(|w| passes.contains(w));
        let there = match end {
            _ if end == held.end => return Err("A wire joins two different things: drop it on another canvas or node".into()),
            End::Canvas(_) if held.way.goes_out() => match dot.filter(|d| matches!(d, Dot::Layer(_))) {
                _ if passes.contains(&Carries::Page) => Dot::Main,
                _ if passes == [Carries::Colours] => Dot::Palette,
                _ if !passes.iter().any(|w| w.makes_layer()) => {
                    return Err("A canvas takes only pictures, corrections and palettes: join this to a node instead".into());
                }
                Some(dot) if !fits(self.passes(Held { end, way: Way::In, dot })) => {
                    return Err("Pictures go to picture layers, corrections to correction layers: drop it on Add a picture".into());
                }
                layer => layer.unwrap_or(Dot::NEW_LAYER),
            },
            End::Canvas(_) if !fits(&[Carries::Page, Carries::Picture]) => {
                return Err(format!("A canvas gives only pictures: drag to a node that gives {}", in_words(passes)));
            }
            End::Canvas(_) => dot.filter(|d| d.layer().is_some() && passes.contains(&Carries::Picture)).unwrap_or(Dot::Main),
            End::Node(id) => {
                let Some((kind, name)) = links.node(id).map(|n| (n.kind, n.label())) else { return Err("This node is gone".into()) };
                let named = |n: usize| dot.is_none_or(|d| d == Dot::nth(n));
                let found = if held.way.goes_out() {
                    let taken = |n: usize| links.arrows.iter().any(|a| a.to == end && a.into == Dot::nth(n));
                    let takes = kind.takes();
                    let fit: Vec<usize> = (0..takes.len()).filter(|n| named(*n) && fits(takes[*n].what)).collect();
                    fit.iter().find(|n| takes[**n].many || !taken(**n)).or(fit.first()).copied()
                } else {
                    kind.gives().iter().enumerate().position(|(n, g)| named(n) && fits(&[g.what]))
                };
                // The dots of layers are named, not counted.
                let layer = dot.filter(|d| d.layer().is_some() && !held.way.goes_out() && passes.contains(&Carries::Picture));
                match found {
                    _ if layer.is_some() => layer.unwrap_or_default(),
                    Some(n) if held.way.goes_out() => kind.takes()[n].dot(n),
                    Some(n) => Dot::nth(n),
                    None if passes.contains(&Carries::Page) => {
                        return Err("The pin says which page is next: pull the dot below it to a node".into());
                    }
                    None => return Err(no_fit((kind, name), held.way.goes_out(), passes)),
                }
            }
        };
        let new = if held.way.goes_out() {
            Arrow { from: held.end, out: held.dot, to: end, into: there, guide: false }
        } else {
            Arrow { from: end, out: there, to: held.end, into: held.dot, guide: false }
        };
        // A layer that is a guide stays one, whatever picture it gets.
        let guide = links.arrows.iter().any(|a| a.guide && (a.to, a.into) == (new.to, new.into));
        let new = Arrow { guide, ..new };
        links.refuses(&new).map_or(Ok(new), |why| Err(why.into()))
    }

    /// What a wire let go at `p` would join `held` to: near a dot is as good as on it.
    fn target_at(&self, p: Pos2, held: Held) -> Option<(End, Option<Dot>)> {
        let dot = self.dot_at(p, DOT_HIT).filter(|d| d.end != held.end);
        // A dot on the other side of a node says only which node, and most dots of a canvas only which canvas.
        let named = |d: &Placed| matches!(d.end, End::Node(_)) || matches!(d.dot, Dot::Layer(_));
        dot.map(|d| (d.end, (d.way.goes_out() != held.way.goes_out() && named(&d)).then_some(d.dot)))
            .or_else(|| self.node_at(p).map(|n| (End::Node(n), None)))
            .or_else(|| self.board.board_rects.iter().rev().find(|(_, r)| self.board_hit(*r, p)).map(|(id, _)| (End::Canvas(*id), None)))
            .filter(|(end, _)| *end != held.end)
    }

    fn wire(&self, arrow: &Arrow) -> Option<Vec<Pos2>> {
        let (from, to) = self.dots_of(arrow)?;
        Some(nodekit::path_between(from.at, from.out, to.at, to.out))
    }

    /// The wire under the pointer, where no canvas covers it.
    fn wire_at(&self, p: Pos2) -> Option<Arrow> {
        let arrows = &self.joined.links.arrows;
        let near = arrows.iter().find(|a| self.wire(a).is_some_and(|w| nodekit::distance(&w, p) <= WIRE_HIT))?;
        (!self.on_paper(p)).then_some(*near)
    }

    /// The wires, under the canvases.
    pub(super) fn draw_wires(&self, painter: &egui::Painter) {
        let taken = self.joined.pull.as_ref().and_then(|p| p.was);
        let near = painter.ctx().pointer_latest_pos().filter(|_| !self.links_busy() && self.drag.is_none()).and_then(|p| self.wire_at(p));
        let strength = self.wires_strength(painter.ctx());
        for arrow in self.joined.links.arrows.iter().filter(|a| Some(**a) != taken) {
            if let Some((way, what)) = self.wire(arrow).zip(self.joined.links.carries(arrow)) {
                let hot = near == Some(*arrow);
                let colour = if hot { crate::theme::SELECTED_EDGE } else { what.colour().gamma_multiply(strength) };
                draw_wire(painter, way, what, colour, hot, arrow.guide);
            }
        }
    }

    /// What a canvas is in its booklet, beside its name: its page number, or which cover it is. "" on its own.
    pub(super) fn page_label(&self, id: u32) -> String {
        let chain = self.joined.links.chain(id);
        if chain.len() < 2 {
            return String::new();
        }
        let roles: Vec<Role> = chain.iter().map(|c| self.joined.links.role(*c)).collect();
        let at: Vec<usize> =
            pages::faces(&roles).iter().enumerate().filter(|(_, f)| f.is_some_and(|(k, _)| chain[k] == id)).map(|(n, _)| n + 1).collect();
        match (self.joined.links.role(id), at.as_slice()) {
            (Role::Cover, _) => "Cover".into(),
            (Role::BackCover, _) => "Back cover".into(),
            (_, [one]) => format!("p. {one}"),
            (_, [first, .., last]) => format!("p. {first}–{last}"),
            _ => String::new(),
        }
    }

    /// The rows of a canvas's header menu: what it is in a booklet.
    pub(super) fn page_kind_menu(&mut self, ui: &mut egui::Ui, id: u32) {
        let mut role = self.joined.links.role(id);
        let was = role;
        let chain = self.joined.links.chain(id);
        let picked = if self.board.sel.canvases.contains(&id) { self.board.sel.len() } else { 1 };
        let words = if picked > 1 { format!("Group {picked} picked") } else { "Group canvas".to_string() };
        if menu::item(ui, "group", &format!("{words}  {}", actions::keys(&actions::GROUP_NODES))).clicked() {
            self.take_canvas(id, false);
            self.board.sel.canvases.insert(id);
            self.group_picked();
            ui.close();
        }
        ui.separator();
        for (this, name) in [(Role::Page, "Page"), (Role::Cover, "Cover"), (Role::Double, "Double page"), (Role::BackCover, "Back cover")] {
            // As the menu of an arrow has it: one of each cover in a booklet.
            let free =
                this == was || !matches!(this, Role::Cover | Role::BackCover) || chain.iter().all(|c| self.joined.links.role(*c) != this);
            let row = crate::theme::enabled_group(ui, free, &cover_taken(name), |ui| menu::value(ui, &mut role, this, name));
            if row.inner.clicked() {
                ui.close();
            }
        }
        if role != was {
            self.joined.edit().set_role(id, role);
        }
    }

    /// The dots, and what is pulled from them; the canvases and nodes are drawn.
    pub(super) fn links_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx) {
        let painter = ui.painter_at(self.view.canvas_rect);
        // What was dragged this frame has its dots with it.
        self.place_dots();
        if let Some(at) = ui.input(|i| crate::ui::pointer::at_or_released(&i.pointer)).filter(|_| !self.links_busy())
            && let Some(arrow) = self.wire_at(at)
            && self.dot_at(at, DOT_HIT).is_none()
            && self.node_at(at).is_none()
        {
            let spot = ERect::from_center_size(at, egui::Vec2::splat(WIRE_HIT * 2.0)).intersect(self.view.canvas_rect);
            let resp = ui.interact(spot, egui::Id::unique("paint_board_wire"), Sense::click());
            let resp = crate::theme::kit::name(ui, resp, "Cut this wire").on_hover_text("Double-click to cut this wire");
            if resp.double_clicked() {
                self.joined.rewire(Some(arrow), None);
            }
        }
        let held = self.joined.pull.as_ref().map(|p| p.from);
        for dot in self.joined.dots.clone() {
            if !dot.inside && self.view.canvas_rect.contains(dot.at) && self.dot_shows(&dot) {
                self.dot_ui(ui, &painter, cx, &dot, held);
            }
        }
        self.pull_ui(ui, &painter);
        // It belongs to where the wire was let go, so anything done after takes it away.
        let moved_on =
            ui.input(|i| i.pointer.any_pressed() || i.smooth_scroll_delta != egui::Vec2::ZERO) || crate::theme::esc_pressed(ui.ctx());
        if moved_on || self.joined.pull.is_some() {
            self.joined.refused = None;
        }
        let (why, at) = self.joined.refused.as_ref().map_or((None, Pos2::ZERO), |(why, at)| (Some(why.as_str()), *at));
        if !crate::ui::tip::left_at(ui, "paint_refused", at, why) {
            self.joined.refused = None;
        }
        self.board_menu(ui);
        self.drop_menu(ui.ctx(), cx);
    }

    /// A right-click on the empty board opens the menu that adds a node there, as in the node graphs.
    fn board_menu(&mut self, ui: &egui::Ui) {
        let ctx = ui.ctx();
        let click = ctx.input(|i| (i.pointer.secondary_clicked() && !i.modifiers.alt).then(|| i.pointer.interact_pos()).flatten());
        let Some(at) = click.filter(|p| self.view.canvas_rect.contains(*p) && ctx.layer_id_at(*p).is_none_or(|l| l == ui.layer_id()))
        else {
            return;
        };
        let on_canvas = self.board.board_rects.iter().any(|(_, r)| self.board_hit(*r, at));
        if on_canvas || self.board_takes(at) || self.drag.is_some() || self.dialog.is_some() {
            return;
        }
        let place = Some(self.board_point(at));
        self.joined.drop = Some(DropMenu { from: None, at, place, ready: false });
    }

    fn dot_ui(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, cx: &TabCtx, dot: &Placed, held: Option<Held>) {
        let Spot { end, way, wire, .. } = dot.spot;
        let out = |a: &&Arrow| a.from == end && a.leaves() == way && a.out == dot.dot;
        let joined: Vec<Arrow> =
            if way.goes_out() { self.joined.links.arrows.iter().filter(out).copied().collect() } else { wire.into_iter().collect() };
        let spot = ERect::from_center_size(dot.at, egui::Vec2::splat(DOT_HIT * 2.0)).intersect(self.view.canvas_rect);
        let id = egui::Id::unique(("paint_board_dot", end, way, dot.dot, wire.map(|w| (w.from, w.out))));
        let resp = ui.interact(spot, id, Sense::click_and_drag());
        let does = match (end, way) {
            (End::Canvas(_), Way::Out) => "Drag to the next page, click to add one",
            (End::Canvas(_), Way::Give) => "Drag to a canvas or a node, click to add one",
            (End::Canvas(_), Way::In) if dot.adds => "Drag to the canvas whose picture you want here as a layer, click to add one",
            (End::Canvas(_), Way::In) if dot.carries == Carries::Picture => "Drag to the canvas this layer comes from, click to add one",
            (End::Canvas(_), Way::In) if dot.dot == Dot::Palette => {
                "Drag to the palette this canvas takes its colours from, click to add one"
            }
            (End::Canvas(_), Way::In) => "Drag to the page before, click to add one",
            (End::Node(_), Way::Out | Way::Give) => "Drag to a dot of the same shape, click to add a node",
            (End::Node(_), Way::In) => "Drag to what goes in, click to add it",
        };
        let name = self.dot_name(dot, cx);
        let mut tip = if name.is_empty() || dot.adds { does.to_string() } else { format!("{name}\n{does}") };
        for a in &joined {
            tip.push_str(&match way.goes_out() {
                true => format!("\nTo {}", self.end_name(a.to, cx)),
                false => format!("\nFrom {}", self.output_name(a.from, a.out, cx)),
            });
        }
        if !joined.is_empty() {
            tip.push_str(if way == Way::In { "\nDrag to take the wire off, right-click to cut it" } else { "\nRight-click to cut" });
        }
        let mut resp = crate::theme::kit::name(ui, resp, does).on_hover_cursor(egui::CursorIcon::PointingHand);
        // The reason a wire was refused is not covered by the dot's own tip.
        if self.joined.refused.is_none() {
            resp = resp.on_hover_text(tip);
        }
        let this = Held { end, way, dot: dot.dot };
        // While a wire is in hand the dots it can't go to step back.
        let fits = held.is_none_or(|h| {
            h == this || (h.way.goes_out() != way.goes_out() && self.passes(h).iter().any(|w| self.passes(this).contains(w)))
        });
        self.draw_dot(painter, dot, &name, resp.hovered() || resp.dragged(), fits);
        if resp.secondary_clicked() && !joined.is_empty() {
            joined.iter().for_each(|a| self.joined.rewire(Some(*a), None));
        } else if resp.clicked() {
            self.joined.drop = Some(DropMenu { from: Some(this), at: dot.at, place: None, ready: false });
        } else if resp.drag_started_by(egui::PointerButton::Primary) {
            self.joined.drop = None;
            // A wire that comes in is taken off, as in node graphs; one that goes out is pulled anew.
            let from = wire.map_or(this, |a| Held { end: a.from, way: a.leaves(), dot: a.out });
            self.joined.pull = Some(Pull { from, was: wire });
        }
    }

    fn pull_ui(&mut self, ui: &mut egui::Ui, painter: &egui::Painter) {
        let ctx = ui.ctx().clone();
        let Some(Pull { from, was }) = &self.joined.pull else { return };
        let (from, was) = (*from, *was);
        let (at, down) = ctx.input(|i| (crate::ui::pointer::at_or_released(&i.pointer), i.pointer.primary_down()));
        let start = self.joined.dots.iter().find(|d| d.end == from.end && d.way == from.way && d.dot == from.dot).copied();
        let (Some(at), Some(start)) = (at, start) else {
            self.joined.pull = None;
            return;
        };
        // Let go on the canvas it was a layer of, the wire is as it was.
        let back = |end: End, dot: Option<Dot>| was.filter(|w| w.to == end && w.into.is_held() && dot.is_none());
        let target = self.target_at(at, from).map(|(end, dot)| back(end, dot).map_or_else(|| self.wire_to(from, end, dot), Ok));
        if down {
            let into = match &target {
                Some(Ok(a)) => {
                    let (end, dot) = if from.way.goes_out() { (a.to, a.into) } else { (a.from, a.out) };
                    let leaves = a.leaves();
                    let side = |d: &&Placed| if from.way.goes_out() { d.way == Way::In } else { d.way == leaves };
                    // Of a dot that takes many, the row this one would get.
                    let rows: Vec<&Placed> = self.joined.dots.iter().filter(side).filter(|d| d.end == end && d.dot == dot).collect();
                    rows.iter().find(|d| d.adds).or(rows.first()).map(|d| (d.at, d.out))
                }
                _ => None,
            };
            let (end, into) = into.unwrap_or((at, -start.out));
            let line = nodekit::path_between(start.at, start.out, end, into);
            let refused = target.and_then(Result::err);
            let colour = if refused.is_some() { crate::theme::DANGER } else { start.carries.colour() };
            draw_wire(painter, line, start.carries, colour, false, false);
            if let Some(why) = &refused {
                crate::ui::tip::with_pointer(ui, egui::Id::unique("paint_pull_why"), why);
            }
            ctx.set_cursor_icon(if refused.is_some() { egui::CursorIcon::NotAllowed } else { egui::CursorIcon::Grabbing });
            ctx.request_repaint();
            return;
        }
        self.joined.pull = None;
        match target {
            Some(Ok(new)) => self.joined.rewire(was, Some(new)),
            Some(Err(why)) => self.joined.refused = Some((why, at)),
            None => match was {
                Some(was) => self.joined.rewire(Some(was), None),
                // Let go on its own dot, it was no pull.
                None if start.at.distance(at) > DOT_HIT * 2.0 => {
                    let place = Some(self.board_point(at));
                    self.joined.drop = Some(DropMenu { from: Some(from), at, place, ready: false });
                }
                None => {}
            },
        }
    }

    /// The menu of a wire let go over empty space: what to make at its end.
    fn drop_menu(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        let Some(DropMenu { from, at, place, ready }) = &mut self.joined.drop else { return };
        let (held, at, place, was_ready) = (*from, *at, *place, *ready);
        let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.latest_pos()).flatten());
        *ready = true;
        let passes = held.map_or(&[][..], |h| self.passes(h));
        let links = &self.joined.links;
        let mut picked: Option<Want> = None;
        let mut node = None;
        let mut group = false;
        let shown = menu::at_point(
            ctx,
            egui::Id::unique("paint_board_add"),
            at,
            match held.map(|h| (h.end, h.way)) {
                None => "Add a node",
                Some((End::Canvas(_), Way::Out)) => "Next page",
                Some((End::Canvas(_), Way::In)) if passes.contains(&Carries::Picture) => "Add a picture",
                Some((End::Canvas(_), Way::In)) if passes == [Carries::Colours] => "Take colours from",
                Some((End::Canvas(_), Way::In)) => "Page before",
                Some((End::Canvas(_), Way::Give)) => "Use this picture",
                Some((End::Node(_), Way::In)) => "Join to this node",
                Some((End::Node(_), _)) if passes.contains(&Carries::Picture) => "Use this picture",
                _ => "Add a node",
            },
            |ui| {
                let Some(held @ Held { end: from, way, .. }) = held else {
                    group = menu::item(ui, "group", "New group").clicked();
                    ui.separator();
                    node = super::node_menu::rows(ui, None);
                    return;
                };
                if let End::Canvas(id) = from
                    && passes.contains(&Carries::Page)
                {
                    let chain = links.chain(id);
                    let mut page = |ui: &mut egui::Ui, free: bool, icon: &str, name: &str, role: Role| {
                        let row = menu::item_if(ui, free, icon, name).on_disabled_hover_text(cover_taken(name.trim_start_matches("New ")));
                        if row.clicked() {
                            picked = Some(Want::Page { from: id, way, role, place });
                        }
                    };
                    page(ui, true, "portrait", "New page", Role::Page);
                    page(ui, true, "landscape", "New double page", Role::Double);
                    let free = |role: Role| chain.iter().all(|c| links.role(*c) != role);
                    // A cover goes to the front and a back cover to the end, wherever the arrow came from.
                    page(ui, free(Role::Cover), "book", "New cover", Role::Cover);
                    page(ui, free(Role::BackCover), "image", "New back cover", Role::BackCover);
                }
                if passes.contains(&Carries::Picture) && menu::item(ui, "plus", "New canvas, same size").clicked() {
                    picked = Some(Want::Canvas { from: held, place });
                }
                if passes.contains(&Carries::Page) || (way == Way::In && passes.contains(&Carries::Picture)) {
                    let away: Vec<(u32, String)> = cx
                        .shared
                        .textures
                        .iter()
                        .filter(|t| !self.canvases.open.contains(&t.id) && !crate::gfx::scene3d::is_starter_texture(t))
                        .map(|t| (t.id, t.name.clone()))
                        .collect();
                    if away.is_empty() {
                        menu::item_if(ui, false, "open", "Open a canvas")
                            .on_disabled_hover_text("Every canvas is open: drag the wire to one");
                    } else {
                        menu::sub(ui, "open", "Open a canvas", |ui| {
                            let names: Vec<&str> = away.iter().map(|(_, name)| name.as_str()).collect();
                            if let Some(menu::Found::Row(i)) =
                                menu::find(ui, "Find a canvas", "", &names, |ui, i| menu::item(ui, "", names[i]))
                            {
                                picked = Some(Want::Open { id: away[i].0, from: held, place });
                            }
                        });
                    }
                }
                node = super::node_menu::rows(ui, Some((passes, way)));
            },
        );
        let outside = was_ready
            && pressed.is_some_and(|p| !shown.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order < egui::Order::Foreground));
        if let Some(offer) = node {
            match (held, place) {
                (Some(held), _) => self.add_node(offer, held, place),
                (None, Some(place)) => self.add_loose_node(offer, place),
                (None, None) => {}
            }
        }
        if group && let Some(p) = place {
            self.new_empty_group([p.x as i32, p.y as i32]);
        }
        if picked.is_some() || node.is_some() || group || outside {
            self.joined.drop = None;
        }
        self.joined.wanted.extend(picked);
    }

    /// A screen point in board pixels.
    fn board_point(&self, p: Pos2) -> Pos2 {
        let r = self.cur_board_rect();
        r.center() + self.from_view(p - self.board_centre(r)) / self.view.zoom
    }

    pub(super) fn board_rect(&self, id: u32) -> Option<ERect> {
        self.board.board_rects.iter().find(|(i, _)| *i == id).map(|(_, r)| *r)
    }

    /// A node with no wire, at `place` on the board, as wide as one made from the current canvas.
    fn add_loose_node(&mut self, offer: &Offer, place: Pos2) {
        let width = (self.cur_board_rect().width() * NODE_PART).round().max(1.0);
        let links = self.joined.edit();
        let id = links.add_node(offer.kind(), [place.x as i32, place.y as i32], width as i32);
        if let Some(n) = links.node_mut(id) {
            offer.set_up(n, self.col.c1);
        }
        if offer.kind() == Kind::Note {
            self.joined.writing = Some(id);
        }
    }

    fn add_node(&mut self, offer: &Offer, held: Held, place: Option<Pos2>) {
        let from = held.end;
        let beside = match from {
            End::Canvas(id) => self.board_rect(id),
            End::Node(id) => self.joined.links.node(id).map(|n| self.node_board_rect(n)),
        };
        let Some(beside) = beside else { return };
        let width = if matches!(from, End::Canvas(_)) { (beside.width() * NODE_PART).round() } else { beside.width() }.max(1.0);
        // From a click it stands under its canvas, after the nodes that are there.
        let at = place.unwrap_or_else(|| {
            let mut r = ERect::from_min_size(pos2(beside.left(), beside.bottom() + gap(beside.width())), vec2(width, width));
            let taken: Vec<ERect> = self.joined.links.nodes.iter().map(|n| self.shown_board_rect(n)).collect();
            while let Some(t) = taken.iter().find(|t| t.intersects(r)) {
                r = r.translate(vec2(t.right() + gap(width) - r.left(), 0.0));
            }
            r.min
        });
        let links = self.joined.edit();
        let id = links.add_node(offer.kind(), [at.x as i32, at.y as i32], width as i32);
        if let Some(n) = links.node_mut(id) {
            offer.set_up(n, self.col.c1);
        }
        // The menu offers only kinds that can be joined, and those that make a picture of nothing.
        match self.wire_to(held, End::Node(id), None) {
            Ok(new) if new.into == Dot::Palette => self.joined.wanted.push(Want::Link(new)),
            Ok(new) => _ = self.joined.edit().join(new),
            Err(_) => {}
        }
        if offer.kind() == Kind::Note {
            self.joined.writing = Some(id);
        }
        // Made from a click it may be out of sight: the view slides to it and keeps its zoom (QA-0287).
        if place.is_none()
            && let Some(n) = self.joined.links.node(id)
        {
            let to = into_view(self.node_rect(n), self.view.canvas_rect);
            self.view.pan += to;
        }
    }

    /// Does what the menus of this frame asked for, which takes the project's canvases.
    pub(super) fn run_links(&mut self, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        for want in std::mem::take(&mut self.joined.wanted) {
            // What a node gives is there once it was worked out (`refresh_nodes` sees that it is wanted). A new canvas is
            // opened, which would end a stroke under way.
            let waits = want.needs().is_some_and(|id| {
                let pending = want.out().place().is_some_and(|n| self.joined.nodes.pending(id, n));
                self.joined.links.source_of(End::Node(id), want.out()).is_none() && pending
            });
            if waits || (matches!(want, Want::Copy(_) | Want::Canvas { .. }) && self.drag.is_some()) {
                self.joined.wanted.push(want);
                continue;
            }
            match want {
                Want::Page { from, way, role, place } => self.add_page(cx, from, way, role, place),
                Want::Open { id, from, place } => self.open_joined(cx, id, from, place),
                Want::Palette(colours) => {
                    self.replace_palette(doc.as_mut(), colours);
                    self.note("The node's colours are the palette");
                }
                Want::Link(arrow) => self.wire_into(cx, doc, arrow),
                Want::Unlink { canvas, dot } => self.unwire(cx, doc, canvas, dot),
                Want::Canvas { from, place } => self.add_canvas(cx, from, place),
                Want::Copy(node) => self.copy_picture(cx, node),
            }
        }
    }

    /// Makes a canvas of the picture a node gives.
    fn copy_picture(&mut self, cx: &mut TabCtx, node: u32) {
        let Some(kind) = self.joined.links.node(node).map(|n| n.kind) else { return };
        let Some(out) = kind.gives().iter().position(|g| g.what == Carries::Picture) else { return };
        let Some(p) = self.picture_out(cx, End::Node(node), Dot::nth(out)) else {
            self.status = kind.spec().wants.into();
            return;
        };
        let tags = cx.shared.texture(p.id).map(|t| t.tags);
        let name = crate::util::text::numbered_name(&format!("{} copy", p.name), " ", |n| cx.shared.textures.iter().any(|t| t.name == n));
        let id = self.add_tex(cx, &name, p.w as i32, p.h as i32, p.rgba.to_vec());
        if let Some(tags) = tags {
            cx.shared.set_texture_tags(id, tags);
        }
    }

    /// Where a canvas `size` large goes when it is joined to `beside`: at `place`, where its wire was let go, else next
    /// to it, with the pages after it moved on.
    fn place_joined(&mut self, from: u32, beside: u32, way: Way, size: egui::Vec2, place: Option<Pos2>) -> [i32; 2] {
        let right = way.goes_out() != self.joined.links.right_to_left;
        if let Some(p) = place {
            // Its pin is where the wire was let go.
            let pin = vec2(DOT_OUT, TAB * 0.5) / self.view.zoom;
            let x = if right { p.x + pin.x } else { p.x - size.x - pin.x };
            return [x as i32, (p.y + pin.y) as i32];
        }
        // The end of a booklet may be a closed canvas, which has no place on the board.
        let Some(r) = self.board_rect(beside).or_else(|| self.board_rect(from)) else { return [0, 0] };
        let space = gap(size.x);
        let x = if right { r.right() + space } else { r.left() - space - size.x };
        let new = ERect::from_min_size(pos2(x, r.top()), size);
        if self.board.board_rects.iter().any(|(_, r)| r.intersects(new)) {
            let by = (size.x + space) * if right { 1.0 } else { -1.0 };
            let chain = self.joined.links.chain(beside);
            for id in chain.into_iter().filter(|id| *id != beside) {
                let on = self.board_rect(id).is_some_and(|o| (o.center().x > r.center().x) == right);
                if let Some(p) = self.board.board_pos.get_mut(&id).filter(|_| on) {
                    p[0] += by as i32;
                }
            }
        }
        [x as i32, r.top() as i32]
    }

    /// Puts a canvas that is not on the board yet there, joined, and goes to it.
    fn join_canvas(&mut self, id: u32, size: egui::Vec2, at: [i32; 2]) {
        self.board.board_pos.insert(id, at);
        self.board.board_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), size)));
        self.select_tex(id);
    }

    fn add_page(&mut self, cx: &mut TabCtx, from: u32, way: Way, role: Role, place: Option<Pos2>) {
        let Some(t) = cx.shared.texture(from) else { return };
        let single = if self.joined.links.role(from) == Role::Double { t.w.div_ceil(2) } else { t.w };
        let (w, h, tags) = (if role == Role::Double { single * 2 } else { single }, t.h, t.tags);
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        if w > most {
            self.status = format!("A double page would be {w} px wide, and this graphics card takes {most} at most");
            return;
        }
        let base = match role {
            Role::Page => "Page",
            Role::Double => "Double page",
            Role::Cover => "Cover",
            Role::BackCover => "Back cover",
        };
        let taken = |n: &str| cx.shared.textures.iter().any(|t| t.name == n);
        let name = crate::util::text::numbered_name(base, " ", taken);
        let chain = self.joined.links.chain(from);
        let (beside, way) = match role {
            Role::Cover => (chain[0], Way::In),
            Role::BackCover => (chain[chain.len() - 1], Way::Out),
            _ => (from, way),
        };
        let size = vec2(w as f32, h as f32);
        let at = self.place_joined(from, beside, way, size, place);
        let id = cx.shared.add_texture(&name, w, h, vec![u8::MAX; w as usize * h as usize * 4]);
        cx.shared.set_texture_tags(id, tags);
        let links = self.joined.edit();
        links.insert(beside, id, way);
        links.set_role(id, role);
        self.join_canvas(id, size, at);
    }

    /// The size of a canvas made from the dot `held`, and the canvas its tags come from: the canvas of the dot, the
    /// picture a node gives or takes, else the current canvas.
    fn size_for(&self, cx: &TabCtx, held: Held) -> Option<(u32, u32, u32)> {
        let picture = match held.end {
            End::Canvas(id) => return cx.shared.texture(id).map(|t| (t.w, t.h, id)),
            End::Node(_) if held.way.goes_out() => self.picture_out(cx, held.end, held.dot),
            End::Node(_) => {
                let into = self.joined.links.arrows.iter().filter(|a| a.to == held.end);
                into.filter_map(|a| self.picture_out(cx, a.from, a.out)).next()
            }
        };
        let current = || self.canvases.cur.and_then(|id| cx.shared.texture(id)).map(|t| (t.w, t.h, t.id));
        picture.map(|p| (p.w, p.h, p.id)).or_else(current)
    }

    /// Makes a canvas for the dot `held` and wires the two together. One that takes a picture starts white, one that
    /// gives a picture starts clear, so it covers nothing where it goes.
    fn add_canvas(&mut self, cx: &mut TabCtx, held: Held, place: Option<Pos2>) {
        let Some((w, h, like)) = self.size_for(cx, held) else { return };
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        if w.max(h) > most {
            self.status = format!("A canvas would be {w} x {h} px, and this graphics card takes {most} at most");
            return;
        }
        let tags = cx.shared.texture(like).map(|t| t.tags);
        let name = crate::util::text::numbered_name("Canvas", " ", |n| cx.shared.textures.iter().any(|t| t.name == n));
        let fill = if held.way.goes_out() { u8::MAX } else { 0 };
        let id = cx.shared.add_texture(&name, w, h, vec![fill; w as usize * h as usize * 4]);
        if let Some(tags) = tags {
            cx.shared.set_texture_tags(id, tags);
        }
        let size = vec2(w as f32, h as f32);
        let at = match held.end {
            End::Canvas(beside) => self.place_joined(beside, beside, held.way, size, place),
            End::Node(n) => {
                let Some(r) = self.joined.links.node(n).map(|n| self.node_board_rect(n)) else { return };
                let out = held.way.goes_out();
                let beside = if out { r.right() + gap(size.x) } else { r.left() - gap(size.x) };
                let p = place.unwrap_or(pos2(beside, r.top()));
                [(if out { p.x } else { p.x - size.x }) as i32, p.y as i32]
            }
        };
        match self.wire_to(held, End::Canvas(id), None) {
            Ok(new) => self.joined.rewire(None, Some(new)),
            Err(why) => self.status = why,
        }
        self.join_canvas(id, size, at);
    }

    fn open_joined(&mut self, cx: &TabCtx, id: u32, held: Held, place: Option<Pos2>) {
        let Some(size) = cx.shared.texture(id).map(|t| vec2(t.w as f32, t.h as f32)) else { return };
        let at = match held.end {
            End::Canvas(beside) => self.place_joined(beside, beside, held.way, size, place),
            End::Node(n) => {
                let Some(r) = self.joined.links.node(n).map(|n| self.node_board_rect(n)) else { return };
                let p = place.unwrap_or(pos2(r.left() - gap(size.x), r.top()));
                [(p.x - size.x) as i32, p.y as i32]
            }
        };
        match self.wire_to(held, End::Canvas(id), None) {
            Ok(new) => self.joined.rewire(None, Some(new)),
            Err(why) => self.status = why,
        }
        self.join_canvas(id, size, at);
    }

    /// What node `id` has to work with; None while something it reads is not worked out for the first time.
    fn job(&self, cx: &TabCtx, id: u32) -> Option<Job> {
        let links = &self.joined.links;
        let node = links.node(id)?.clone();
        let at = End::Node(id);
        let mut inputs = vec![];
        for a in links.arrows.iter().filter(|a| a.to == at) {
            if let (End::Canvas(c), Kind::Print | Kind::Booklet) = (a.from, node.kind) {
                inputs =
                    links.chain(c).into_iter().filter_map(|c| Some((a.into, self.value_out(cx, End::Canvas(c), Dot::Main)?))).collect();
                continue;
            }
            match (self.value_out(cx, a.from, a.out), a.from) {
                (Some(value), _) => inputs.push((a.into, value)),
                (None, End::Node(n))
                    if links.source_of(a.from, a.out).is_none() && a.out.place().is_some_and(|p| self.joined.nodes.pending(n, p)) =>
                {
                    return None;
                }
                (None, _) => {}
            }
        }
        let taken = links.arrows.iter().any(|a| a.from == at) || self.joined.wanted.iter().any(|w| w.needs() == Some(id));
        // A wire on its way to a canvas counts: its picture is wanted.
        let asked = self.joined.wanted.iter().filter(|w| w.needs() == Some(id)).map(|w| w.out());
        let mut wired: Vec<usize> =
            links.arrows.iter().filter(|a| a.from == at).map(|a| a.out).chain(asked).filter_map(Dot::place).collect();
        wired.sort_unstable();
        wired.dedup();
        Some(Job { node, inputs, taken, read: None, wired, had: vec![] })
    }

    /// Keeps the nodes in step with what they read. With the board put away only those that feed a canvas are.
    pub(super) fn refresh_nodes(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        let links = &self.joined.links;
        let mut ids: Vec<u32> = links.nodes.iter().map(|n| n.id).collect();
        self.joined.nodes.keep(|id| ids.contains(&id));
        self.joined.forms.retain(|id, _| ids.contains(id));
        if !self.board.board_on {
            // Put away in the middle of a drag or a note, what was done so far is the step.
            // A palette's colour may still be dragged in the Palettes panel, which is one step too.
            (self.joined.held, self.joined.writing) = (ctx.input(|i| i.pointer.any_down()), None);
            ids = links.feeding();
        }
        for id in ids {
            if let Some(job) = self.job(cx, id) {
                self.joined.nodes.refresh(ctx, job);
            }
            self.keep_inks(id);
        }
    }
}

impl Paint {
    /// Saves with a Flat colours node which colour each of its dots stands for, which is no undo step.
    fn keep_inks(&mut self, id: u32) {
        let Some(inks) = self.joined.nodes.inks(id) else { return };
        let table = inks.table.clone();
        let Some(node) = self.joined.links.node(id) else { return };
        let out = self.joined.links.arrows.iter().filter(|a| a.from == End::Node(id));
        let dots = out.filter_map(|a| a.out.place()?.checked_sub(1)).filter(|n| *n < table.len());
        let held = dots.fold(node.held, |all, n| all | 1 << n);
        if node.kept == table && node.held == held {
            return;
        }
        self.joined.read_layers(|links| {
            if let Some(n) = links.node_mut(id) {
                n.kept.clone_from(&table);
                n.held = held;
            }
        });
    }

    /// The colour a dot of a Flat colours node stands for.
    pub(super) fn ink_of(&self, end: End, out: Dot) -> Option<[u8; 3]> {
        let End::Node(id) = end else { return None };
        let node = self.joined.links.node(id).filter(|n| n.kind == Kind::Flats)?;
        node.kept.get(out.place()?.checked_sub(1)?).copied()
    }
}

/// Why no dot of the node, of this kind and name, took the wire, and what would fit instead.
fn no_fit((kind, name): (Kind, &str), goes_out: bool, passes: &[Carries]) -> String {
    let takes: Vec<Carries> = kind.takes().iter().flat_map(|t| t.what.iter().copied()).collect();
    let gives: Vec<Carries> = kind.gives().iter().map(|g| g.what).collect();
    let fits = |of: &[Carries]| of.iter().any(|w| passes.contains(w));
    match goes_out {
        true if takes.is_empty() => format!("{name} takes no wire in: drop the wire on a node that does"),
        true if fits(&takes) => format!("That dot does not take {}: drop the wire on the node itself", in_words(passes)),
        true => format!("{name} does not take {}: drop the wire on a node that does", in_words(passes)),
        false if fits(&gives) => format!("That dot does not give {}: drop the wire on the node itself", in_words(passes)),
        false => format!("{name} does not give {}: drag from a node or canvas that does", in_words(passes)),
    }
}

fn cover_taken(name: &str) -> String {
    format!("This booklet has a {}", name.to_lowercase())
}

fn draw_wire(painter: &egui::Painter, way: Vec<Pos2>, what: Carries, colour: Color32, hot: bool, guide: bool) {
    let wide = if what == Carries::Page { PAGE_WIRE } else { WIRE };
    let line = EStroke::new(if hot { wide + WIRE } else { wide }, colour);
    if guide {
        painter.extend(egui::Shape::dashed_line(&way, line, DASH, DASH_GAP));
    } else {
        painter.add(egui::Shape::line(way, line));
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/links_ui/tests.rs"]
pub(super) mod tests;
