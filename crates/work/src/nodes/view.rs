//! One canvas of nodes: what is in view, what is selected, and what the pointer does on the empty canvas.
use super::add::{Adding, Asked};
use super::frames::{self, HeldWire};
use super::wire::{self, Wire};
use super::{Graph, Habits, Layout, Link, WIDTH, card_rect, cards, map};
use crate::Canvas;
use crate::canvas::{Dragged, SelectBox, View, draw_box, grid};
use crate::hand::{drag_start, rests};
use egui::emath::TSTransform;
use egui::{Id, Key, LayerId, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use kiln_controls::{by_hand, keyboard};
use kiln_look::colours::{ACCENT, BACKGROUND, TEXT, faded};
use kiln_look::sizes::{BORDER, CONTROL, ROUND, gap};
use std::collections::{BTreeSet, HashMap};

/// The squares behind the nodes.
const SQUARE: f32 = 32.0;
/// Zoomed out further than this, a card shows only its name, in a size that can be read.
const NAMES_BELOW: f32 = 0.6;
const WIRE: f32 = 2.0;

/// What happened in a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    /// The graph is not what it was.
    pub changed: bool,
    /// A change is over (the drag was let go, the typing has ended): the name of its step of undo.
    pub finished: Option<&'static str>,
    /// Why a wire could not be plugged in, to tell the user.
    pub refused: Option<String>,
}

/// The ways round the cards that wires were given, by wire, for these two ends.
type Rounds = HashMap<String, ((Pos2, Pos2), Vec<[f32; 2]>)>;

/// The state of one canvas of nodes. The module keeps it.
pub struct NodeCanvas {
    /// How far it is zoomed and moved, for the zoom buttons in the bar.
    pub canvas: Canvas,
    /// The selected nodes.
    pub picked: BTreeSet<u32>,
    /// It was not shown yet. A large graph then opens at this card.
    opens_at: Option<Option<Rect>>,
    pub(super) pulling: Option<(u32, usize)>,
    pub(super) adding: Option<Adding>,
    pub(super) asked: Option<Asked>,
    pub(super) group_asked: bool,
    select: SelectBox,
    pub(super) held_wire: Option<HeldWire>,
    /// The group whose name is typed, and the name so far.
    pub(super) renaming: Option<(usize, String)>,
    /// How many nodes were added in the middle, so they do not hide each other.
    added: u32,
    rounds: Rounds,
    /// Where the cards were when `rounds` was made.
    laid: Vec<(u32, Rect)>,
    /// The name of a change that is not over.
    doing: Option<&'static str>,
    drawn: (usize, usize),
}

impl Default for NodeCanvas {
    fn default() -> Self {
        Self::new()
    }
}

/// What all parts of a frame need to know.
pub(super) struct Frame {
    pub id: Id,
    pub view: View,
    /// The part of the graph in view.
    pub seen: Rect,
    /// Graph units for a point on screen when it is zoomed out, so sockets and wires stay as easy to hit; 1 otherwise.
    pub ease: f32,
    /// Only names are shown, not whole cards.
    pub names: bool,
    /// The pointer in the graph; `None` when it is on something above it.
    pub pointer: Option<Pos2>,
    pub habits: Habits,
}

impl Frame {
    /// Points on screen in the measure of the graph.
    pub fn points(&self, points: f32) -> f32 {
        points / self.view.zoom
    }
}

/// What a frame did, gathered on the way.
#[derive(Default)]
pub(super) struct Did {
    pub what: Option<&'static str>,
    pub refused: Option<String>,
}

impl NodeCanvas {
    /// It opens at full size, so text can be read; a small graph stands in the middle.
    pub fn new() -> Self {
        NodeCanvas {
            canvas: Canvas::new().zooms(0.2..=2.0).fits_up_to(1.0),
            picked: BTreeSet::new(),
            opens_at: Some(None),
            pulling: None,
            adding: None,
            asked: None,
            group_asked: false,
            select: SelectBox::default(),
            held_wire: None,
            renaming: None,
            added: 0,
            rounds: Rounds::new(),
            laid: vec![],
            doing: None,
            drawn: (0, 0),
        }
    }
    /// Another graph in the same place: nothing is selected or held any more. One too large to show whole opens at the
    /// card `first`, where it is read from.
    pub fn reopen(&mut self, first: Option<Rect>) {
        *self = NodeCanvas { opens_at: Some(first), ..Self::new() };
    }
    /// Opens the Add card at `screen`, for a button outside the canvas. The node goes to the middle of the view.
    pub fn open_add(&mut self, screen: Pos2) {
        self.asked = Some(Asked { choice: None, screen: Some(screen), at: None, from: None });
    }
    /// Opens the Add card for a node at `at` in the graph, connected to the output `from`.
    pub fn open_add_at(&mut self, at: Pos2, from: Option<(u32, usize)>) {
        self.asked = Some(Asked { choice: None, screen: None, at: Some(at), from });
    }
    /// Adds the node of `choices()[choice]`, connected to the output `from`: at `at`, or in the middle of the view.
    pub fn add_kind(&mut self, choice: usize, at: Option<Pos2>, from: Option<(u32, usize)>) {
        self.asked = Some(Asked { choice: Some(choice), screen: None, at, from });
    }
    /// Groups the selected nodes and asks for the name.
    pub fn group_picked(&mut self) {
        self.group_asked = true;
    }
    /// How many cards and wires were in view last time.
    pub fn drawn(&self) -> (usize, usize) {
        self.drawn
    }
    /// The nodes that a drag or a menu on `id` is about: all selected ones when it is one of them.
    pub(super) fn with_picked(&self, id: u32) -> Vec<u32> {
        if self.picked.contains(&id) { self.picked.iter().copied().collect() } else { vec![id] }
    }
    /// Selects one node, or with `adds` puts it in or takes it out.
    pub(super) fn pick(&mut self, id: u32, adds: bool) {
        if !adds {
            self.picked = [id].into();
        } else if !self.picked.remove(&id) {
            self.picked.insert(id);
        }
    }

    /// Fills the room left in `ui` with the graph. `name` is what screen readers call it.
    pub fn show(&mut self, ui: &mut Ui, name: &str, g: &mut impl Graph) -> Done {
        // As small as its panel: a larger one would run past the edge.
        let size = ui.available_size().max(vec2(CONTROL, CONTROL));
        let rect = ui.allocate_exact_size(size, Sense::hover()).0;
        kiln_look::see_through::cover(ui, rect);
        let id = ui.scope_id().with(("nodes", name));
        let layer = LayerId::new(ui.layer_id().order, id);
        ui.ctx().set_sublayer(ui.layer_id(), layer);
        let all = bounds(g);
        if let Some(first) = self.opens_at.take() {
            self.open(size, all, first);
        }
        let back = id.with("back");
        self.drag_view(ui, back);
        let on_top = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.intersect(ui.clip_rect()).contains(*p));
        let over = on_top.is_some_and(|p| ui.ctx().layer_id_at(p).is_some_and(|l| l == layer || l == ui.layer_id()));
        let (view, moves_view) = self.canvas.step(ui, id, rect, all, over);

        let under = ui.painter_at(rect);
        under.rect_filled(rect, ROUND, BACKGROUND);
        let squares = Rect::from_min_max(floor(view.seen().min), view.seen().max);
        grid(&under, &view, squares, Vec2::splat(SQUARE), faded(TEXT, 8));

        // The cards are drawn in the measure of the graph; egui makes them as large as the zoom.
        let to_screen = TSTransform::new(rect.center().to_vec2() - view.middle.to_vec2() * view.zoom, view.zoom);
        ui.ctx().set_transform_layer(layer, to_screen);
        let mut inside = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(view.seen()).id_salt(id));
        inside.set_clip_rect(to_screen.inverse() * rect.intersect(ui.clip_rect()));
        let back = by_hand::at(&inside, view.seen(), back, Sense::click_and_drag(), name);

        let mut frame = Frame {
            id,
            view,
            seen: inside.clip_rect(),
            ease: 1.0 / view.zoom.min(1.0),
            names: view.zoom < NAMES_BELOW,
            pointer: on_top.filter(|_| over && !moves_view).map(|p| view.to_picture(p)),
            habits: g.habits(),
        };
        let mut did = Did::default();
        let ui = &mut inside;
        self.contents(ui, g, &mut frame, &back, &mut did);
        if moves_view {
            // What moves the view presses nothing on the cards.
            by_hand::at(ui, view.seen(), id.with("cover"), Sense::click_and_drag(), name);
        }
        self.answer_asked(g, &view, &mut did);
        self.show_adding(ui.ctx(), g, id.with("add"), &mut did);
        self.done(ui, did)
    }

    /// Names a change once it is over.
    fn done(&mut self, ui: &Ui, did: Did) -> Done {
        let changed = did.what.is_some();
        self.doing = did.what.or(self.doing);
        let finished = if rests(ui.ctx()) { self.doing.take() } else { None };
        if self.doing.is_some() {
            ui.ctx().request_repaint();
        }
        Done { changed, finished, refused: did.refused }
    }

    /// Where a graph is seen first: whole when that fits at full size, else at full size from `first` or its corner.
    fn open(&mut self, size: Vec2, all: Rect, first: Option<Rect>) {
        let wanted = all.expand(gap::XXL);
        let fits = wanted.size().x <= size.x && wanted.size().y <= size.y;
        let corner = match first {
            _ if fits => wanted.center() - size / 2.0,
            // That card at the left, halfway down; not past the graph's own edges, or half the canvas would be empty.
            Some(card) => {
                let within = |at: f32, low: f32, high: f32| at.min(high).max(low);
                pos2(
                    within(card.left() - gap::XXL, wanted.left(), wanted.right() - size.x),
                    within(card.center().y - size.y / 2.0, wanted.top(), wanted.bottom() - size.y),
                )
            }
            None => wanted.min,
        };
        self.canvas.stand(corner + size / 2.0, 1.0);
    }

    /// A drag on the empty canvas moves the view. With Shift it draws a box instead.
    fn drag_view(&mut self, ui: &Ui, back: Id) {
        let Some(resp) = ui.ctx().read_response(back) else { return };
        let dragged = resp.dragged_by(PointerButton::Primary) || resp.dragged_by(PointerButton::Secondary);
        if !dragged || self.select.is_open() {
            return;
        }
        if resp.drag_started_by(PointerButton::Primary) && ui.input(|i| i.modifiers.shift) {
            if let Some(from) = drag_start(&resp) {
                self.select.start(from, true);
            }
        } else {
            self.canvas.slide(-resp.drag_delta());
        }
    }

    /// Draws the graph and does what the pointer and the keys ask for.
    fn contents(&mut self, ui: &mut Ui, g: &mut impl Graph, frame: &mut Frame, back: &Response, did: &mut Did) {
        let cards = cards::Placed::all(g);
        let place = map::place(frame).filter(|_| !cards.is_empty());
        // What lies under the map does not feel the pointer.
        frame.pointer = frame.pointer.filter(|p| !place.is_some_and(|m| m.contains(*p)));
        let links = g.links();
        let wires = self.wires(g.layout(), &links, &cards, frame);
        frames::draw(ui, g.layout(), &cards);
        let wires_drawn = wire::draw(ui, g.layout(), &wires);
        let mut end = cards::Ends::default();
        if let Some((from, out)) = self.pulling
            && let (Some((a, _)), Some(b)) = (cards.iter().find(|c| c.id == from).and_then(|c| c.output(out)), frame.pointer)
        {
            wire::draw_loose(ui, a, b, Stroke::new(WIRE, ACCENT));
        }
        let cards_drawn = self.show_cards(ui, g, frame, &cards, &links, &mut end, did);
        self.drawn = (cards_drawn, wires_drawn);
        self.pull(ui, g, frame, &end, did);

        let mut layout = g.layout().clone();
        self.show_frames(ui, g, frame, &mut layout, &cards, did);
        self.show_wires(ui, g, frame, &mut layout, &cards, &wires, back, end.on_socket || self.pulling.is_some(), did);
        let groups = end.group || std::mem::take(&mut self.group_asked) || self.asks(ui, frame, Modifiers::COMMAND, Key::G);
        if groups && let Some(k) = layout.group(&self.picked) {
            self.renaming = Some((k, layout.groups[k].name.clone()));
            did.what = Some("Group nodes");
        }
        if self.asks(ui, frame, Modifiers::COMMAND, Key::A) {
            self.picked = cards.iter().map(|c| c.id).collect();
        }
        if layout != *g.layout() {
            *g.layout_mut() = layout;
        }
        self.empty_canvas(ui, frame, back, &cards);
        if let Some(place) = place
            && let Some(at) = map::show(ui, frame, place, &cards, &self.picked)
        {
            self.canvas.go_to(at);
            ui.ctx().request_repaint();
        }
        self.delete(ui, g, frame, end.gone, did);
    }

    /// Whether a shortcut is meant for this graph. A graph of what comes next fills its module, so it hears keys
    /// wherever the pointer is.
    fn asks(&self, ui: &Ui, frame: &Frame, modifiers: Modifiers, key: Key) -> bool {
        let hears = (frame.habits.flow || frame.pointer.is_some()) && !keyboard::is_taken(ui.ctx());
        hears && ui.input_mut(|i| i.consume_key(modifiers, key))
    }

    /// Every wire that is drawn, with its way round the cards. That way is looked for only when a card or an end moved.
    fn wires(&mut self, layout: &Layout, links: &[Link], cards: &[cards::Placed], frame: &Frame) -> Vec<Wire> {
        let laid: Vec<(u32, Rect)> = cards.iter().map(|c| (c.id, c.rect)).collect();
        let by_id: HashMap<u32, &cards::Placed> = cards.iter().map(|c| (c.id, c)).collect();
        let same = self.laid == laid;
        let known = std::mem::take(&mut self.rounds);
        let mut wires = vec![];
        for link in links.iter().filter(|l| !l.hidden) {
            let from = by_id.get(&link.from).and_then(|c| c.output(link.out));
            let to = by_id.get(&link.to).and_then(|c| c.input(link.input));
            let (Some((a, colour)), Some(b)) = (from, to) else { continue };
            let lit = frame.habits.flow && (self.picked.contains(&link.from) || self.picked.contains(&link.to));
            let (width, colour) = if lit { (WIRE + 1.0, ACCENT) } else { (WIRE, colour) };
            // As wide on screen when only names are left.
            let width = if frame.names { width * NAMES_BELOW / frame.view.zoom } else { width };
            let key = link.key();
            let round = if layout.bends.get(&key).is_some_and(|b| !b.is_empty()) {
                // Bent by the user, who knows the way.
                vec![]
            } else {
                let round = match known.get(&key).filter(|k| same && k.0 == (a, b)) {
                    Some((_, round)) => round.clone(),
                    None => {
                        let others = cards.iter().filter(|c| c.id != link.from && c.id != link.to);
                        wire::round(a, b, &others.map(|c| c.rect).collect::<Vec<_>>())
                    }
                };
                self.rounds.insert(key.clone(), ((a, b), round.clone()));
                round
            };
            wires.push(Wire { link: *link, key, a, b, stroke: Stroke::new(width, colour), round });
        }
        self.laid = laid;
        wires
    }

    /// What a wire that is being pulled does when it is let go.
    fn pull(&mut self, ui: &Ui, g: &mut impl Graph, frame: &Frame, end: &cards::Ends, did: &mut Did) {
        let Some((from, out)) = self.pulling else { return };
        ui.ctx().request_repaint();
        // Its node can be deleted on the way.
        if keyboard::pressed(ui.ctx(), Key::Escape) || g.card(from).is_none() {
            self.pulling = None;
            return;
        }
        if ui.input(|i| i.pointer.primary_down()) {
            return;
        }
        self.pulling = None;
        // Where a card has one way in, the whole card takes the wire.
        let whole = end.on_card.filter(|id| frame.habits.flow && *id != from);
        let whole = whole.and_then(|id| g.inputs(id).first().map(|s| (id, s.port)));
        if let Some((to, input)) = end.on_input.or(whole) {
            match g.connect(from, out, to, input) {
                Ok(()) => did.what = Some("Connect nodes"),
                Err(why) => did.refused = Some(why),
            }
        } else if frame.habits.flow
            && end.on_card.is_none()
            && !end.on_socket
            && let Some(at) = frame.pointer
        {
            let world = at - vec2(0.0, super::HEAD / 2.0);
            self.adding = Some(Adding { screen: frame.view.to_screen(at), world, from: Some((from, out)) });
        }
    }

    /// Clicks and the selection box on the empty canvas.
    fn empty_canvas(&mut self, ui: &Ui, frame: &Frame, back: &Response, cards: &[cards::Placed]) {
        let shift = ui.input(|i| i.modifiers.shift);
        if back.clicked() && !shift {
            self.picked.clear();
        }
        let asked = self.asks(ui, frame, Modifiers::SHIFT, Key::A);
        // The key also works while the pointer is elsewhere, and then adds in the middle.
        if let Some(at) = frame.pointer.or(asked.then_some(frame.view.middle))
            && (asked || back.secondary_clicked())
        {
            self.adding = Some(Adding { screen: frame.view.to_screen(at), world: at, from: None });
        }
        let Some(to) = ui.input(|i| i.pointer.latest_pos()).map(|p| frame.view.to_picture(p)) else { return };
        match self.select.step(ui, to) {
            Some(Dragged::Open(covered)) => draw_box(ui.painter(), covered, frame.points(BORDER)),
            Some(Dragged::Done(covered, _)) => {
                if !shift {
                    self.picked.clear();
                }
                self.picked.extend(cards.iter().filter(|c| covered.intersects(c.rect)).map(|c| c.id));
            }
            None => {}
        }
    }

    /// Deletes what the menu or the Delete key asked for, but for the cards that have to stay.
    fn delete(&mut self, ui: &Ui, g: &mut impl Graph, frame: &Frame, mut gone: Vec<u32>, did: &mut Did) {
        // X deletes where values are wired up, as in 3D programs; beside a text it is a letter.
        let keys = [Key::Delete, Key::Backspace, Key::X];
        let keys = if frame.habits.flow { &keys[..2] } else { &keys[..] };
        if keys.iter().any(|k| self.asks(ui, frame, Modifiers::NONE, *k)) {
            gone.extend(self.picked.iter().copied());
        }
        gone.retain(|id| g.card(*id).is_some_and(|c| c.removable));
        let name = if gone.len() == 1 { "Delete node" } else { "Delete nodes" };
        for id in gone {
            if g.card(id).is_some_and(|c| c.removable) {
                g.remove(id);
                g.layout_mut().forget(id);
                self.picked.remove(&id);
                did.what = Some(name);
            }
        }
        if did.what.is_some() {
            let links = g.links();
            g.layout_mut().keep_links(&links);
        }
    }

    /// Adds a node, or opens the Add card, for what was asked from outside the canvas.
    fn answer_asked(&mut self, g: &mut impl Graph, view: &View, did: &mut Did) {
        let Some(asked) = self.asked.take() else { return };
        let world = asked.at.unwrap_or_else(|| {
            // Stepped, so nodes added one after another do not hide each other.
            let step = (self.added % 5) as f32 * gap::L;
            self.added = self.added.wrapping_add(1);
            view.middle - vec2(WIDTH / 2.0 - step, 40.0 - step)
        });
        match asked.choice {
            Some(choice) => self.put(g, choice, world, asked.from, did),
            None => {
                let screen = asked.screen.unwrap_or_else(|| view.to_screen(world));
                self.adding = Some(Adding { screen, world, from: asked.from });
            }
        }
    }

    /// Adds a node and selects it.
    pub(super) fn put(&mut self, g: &mut impl Graph, choice: usize, at: Pos2, from: Option<(u32, usize)>, did: &mut Did) {
        let Some(id) = g.add_from(choice, at, from) else { return };
        self.picked = [id].into();
        did.what = Some("Add node");
        // A node added beside another can be outside the view.
        if let Some(rect) = card_rect(g, id) {
            self.canvas.reveal(rect);
        }
    }
}

/// The room that all cards take together.
fn bounds(g: &impl Graph) -> Rect {
    let all = g.ids().into_iter().filter_map(|id| card_rect(g, id)).fold(Rect::NOTHING, Rect::union);
    if all.is_positive() { all } else { Rect::from_min_size(Pos2::ZERO, Vec2::ZERO) }
}

/// The corner of the square that `at` is in.
fn floor(at: Pos2) -> Pos2 {
    (at / SQUARE).floor() * SQUARE
}
