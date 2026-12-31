//! The one node canvas. A graph implements [`Nodes`]; cards, sockets, wires, pan and zoom, selection, groups,
//! the Add card and the right-click menu are the same in every graph.

use super::{Layout, Picks, Touch, Wire, draw_frames, draw_wires, interact, link_key, pointer_in, round};
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;

pub const WIDTH: f32 = 200.0;
pub const HEAD: f32 = 28.0;
pub const ROW: f32 = 24.0;

pub struct Card {
    pub title: String,
    pub tip: &'static str,
    /// The colour of the node's kind: a small mark in its header.
    pub tint: Color32,
    pub height: f32,
    pub removable: bool,
}

pub struct Socket {
    /// Which input or output of its node.
    pub port: usize,
    /// Where it sits, from the node's top left corner.
    pub at: Vec2,
    pub colour: Color32,
    /// For an input: the node and output wired into it.
    pub source: Option<(u32, usize)>,
}

/// One line of the Add card.
pub struct Choice {
    pub group: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub colour: Color32,
}

/// A wire from an output to an input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub from: u32,
    pub out: usize,
    pub to: u32,
    pub input: usize,
    /// Plugged in, but not drawn: the graph shows it itself (a card docked under another).
    pub hidden: bool,
}

impl Link {
    /// Its name in `Layout::bends`.
    pub fn key(&self) -> String {
        link_key(self.from, self.out, self.to, self.input)
    }
}

/// How the canvas behaves where graphs differ. The defaults are those of a graph of values (Model, Texture).
pub struct Habits {
    /// The wires say what comes next instead of carrying values: an output leads to one node, an input takes many
    /// wires. A wire is bent by dragging it, cut by a double click, unplugged by a right click on a socket, may be
    /// dropped anywhere on a card, and dropped on the empty canvas opens the Add card, its node already connected.
    /// Shift+click picks one more, and the keys work wherever the pointer is.
    pub flow: bool,
    /// 1 to 9 add the first nine kinds of the Add card.
    pub number_keys: bool,
    /// The wheel zooms instead of moving over the graph.
    pub wheel_zooms: bool,
    /// Zoomed out further than this, a card shows only its name, in a size that stays readable. 0 for never.
    pub names_below: f32,
    pub zoom: RangeInclusive<f32>,
    /// A small map of the whole graph in the corner, where there is room for one. A click or a drag on it moves over the
    /// graph.
    pub map: bool,
}

impl Default for Habits {
    fn default() -> Self {
        Self { flow: false, number_keys: false, wheel_zooms: false, names_below: 0.0, zoom: 0.25..=1.5, map: false }
    }
}

pub trait Nodes {
    fn ids(&self) -> Vec<u32>;
    fn at(&self, id: u32) -> Pos2;
    fn move_by(&mut self, id: u32, by: Vec2);
    fn card(&self, id: u32) -> Option<Card>;
    fn inputs(&self, id: u32) -> Vec<Socket>;
    fn outputs(&self, id: u32) -> Vec<Socket>;
    fn connect(&mut self, from: u32, out: usize, to: u32, input: usize) -> Result<(), String>;
    fn disconnect(&mut self, to: u32, input: usize);
    fn remove(&mut self, id: u32);
    /// The rows under the header, drawn inside `card`. True when a value changed.
    fn body(&mut self, ui: &mut Ui, id: u32, card: Rect) -> bool;
    fn choices(&self) -> Vec<Choice>;
    /// Adds the node of `choices()[choice]` with its top left at `at`.
    fn add(&mut self, choice: usize, at: Pos2) -> Option<u32>;
    fn layout(&self) -> &Layout;
    fn layout_mut(&mut self) -> &mut Layout;

    fn habits(&self) -> Habits {
        Habits::default()
    }
    fn width(&self, _id: u32) -> f32 {
        WIDTH
    }
    /// The fill of a card.
    fn ground(&self, _id: u32) -> Color32 {
        crate::theme::DOCK
    }
    /// Draws the header: a mark in the kind's colour, then the title.
    fn head(&mut self, ui: &mut Ui, _id: u32, head: Rect, card: &Card) {
        ui.painter().rect_filled(Rect::from_center_size(head.left_center() + vec2(13.0, 0.0), vec2(9.0, 9.0)), 2.0, card.tint);
        ui.painter().with_clip_rect(head.shrink2(vec2(6.0, 0.0)).intersect(ui.clip_rect())).text(
            head.left_center() + vec2(24.0, 0.0),
            Align2::LEFT_CENTER,
            &card.title,
            FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT,
        );
    }
    /// Every wire. By default what the inputs name as their `source`.
    fn links(&self) -> Vec<Link> {
        let of = |to: u32| {
            self.inputs(to)
                .into_iter()
                .filter_map(move |s| s.source.map(|(from, out)| Link { from, out, to, input: s.port, hidden: false }))
        };
        self.ids().into_iter().flat_map(of).collect()
    }
    fn cut(&mut self, link: Link) {
        self.disconnect(link.to, link.input);
    }
    /// Moves several nodes at once, for a graph where more has to move along.
    fn shift(&mut self, ids: &[u32], by: Vec2) {
        for id in ids {
            self.move_by(*id, by);
        }
    }
    /// `add`, for a node asked for from the output `from`: it is connected to the first input that takes the wire.
    fn add_from(&mut self, choice: usize, at: Pos2, from: Option<(u32, usize)>) -> Option<u32> {
        let id = self.add(choice, at)?;
        if let Some((node, out)) = from {
            let ports: Vec<usize> = self.inputs(id).iter().map(|s| s.port).collect();
            let _ = ports.into_iter().any(|input| self.connect(node, out, id, input).is_ok());
        }
        Some(id)
    }
    /// The graph's own rows of the right-click menu, above Group and Delete. They act on `picked`. True when the graph
    /// changed.
    fn menu(&mut self, _ui: &mut Ui, _picked: &[u32]) -> bool {
        false
    }
    /// Why Delete is off for a card that is not removable.
    fn kept(&self) -> &'static str {
        "The result stays"
    }
    /// A double click on a card, `at` from its top left corner.
    fn opened(&mut self, _id: u32, _at: Vec2) {}
    /// The node that runs now, outlined.
    fn playing(&self) -> Option<u32> {
        None
    }
}

/// The Add card while it is open.
struct Adding {
    /// Where the card is on screen, and where its node goes in the graph.
    screen: Pos2,
    world: Pos2,
    /// The output that the new node is connected to.
    from: Option<(u32, usize)>,
}

/// The Add card, or a node, asked for from outside the canvas.
struct Asked {
    /// The kind already picked, by its place in `choices()`: it is added without the card.
    choice: Option<usize>,
    /// Without one the card opens where the node goes.
    screen: Option<Pos2>,
    /// Without one the node goes to the middle of the view.
    at: Option<Pos2>,
    from: Option<(u32, usize)>,
}

enum Go {
    FullSize(Pos2),
    Reveal(Rect),
    Centre(Pos2),
    Zoom(f32),
}

/// By wire: its two ends and the bends that take it round the cards.
type Rounds = std::collections::HashMap<String, ((Pos2, Pos2), Vec<[f32; 2]>)>;

pub struct View {
    /// The part of the graph on screen; empty until the graph is first shown.
    scene: Rect,
    /// The canvas size at the last frame, so resizing a window shows more of the graph instead of scaling it.
    size: Vec2,
    added: u32,
    fit_all: bool,
    /// The view that Fit made. While it is still that one, a canvas that changes size fits the graph again.
    fitted: Option<Rect>,
    pulling: Option<(u32, usize)>,
    adding: Option<Adding>,
    add_asked: Option<Asked>,
    group_asked: bool,
    go: Option<Go>,
    /// Where the graph is read from, for `open_at`.
    first: Option<Rect>,
    /// The wires' ways round the cards at the last frame, and where the cards were.
    rounds: Rounds,
    laid: Vec<(u32, Rect)>,
    search: String,
    pub picks: Picks,
    /// How many cards and wires were in view at the last frame.
    pub drawn: (usize, usize),
}

impl Default for View {
    fn default() -> Self {
        Self {
            scene: Rect::ZERO,
            size: Vec2::ZERO,
            added: 0,
            fit_all: false,
            fitted: None,
            pulling: None,
            adding: None,
            add_asked: None,
            group_asked: false,
            go: None,
            first: None,
            rounds: Rounds::new(),
            laid: vec![],
            search: String::new(),
            picks: Picks::default(),
            drawn: (0, 0),
        }
    }
}

impl View {
    /// Shows the whole graph at the next frame.
    pub fn fit(&mut self) {
        self.fit_all = true;
    }

    /// Opens the Add card at `screen`, for a button outside the canvas; the node goes to the middle of the view.
    pub fn open_add(&mut self, screen: Pos2) {
        self.add_asked = Some(Asked { choice: None, screen: Some(screen), at: None, from: None });
    }

    /// Opens the Add card where its node goes, at `at` in the graph, connected to the output `from`.
    pub fn open_add_at(&mut self, at: Pos2, from: Option<(u32, usize)>) {
        self.add_asked = Some(Asked { choice: None, screen: None, at: Some(at), from });
    }

    /// Adds the node of `choices()[choice]` at the next frame, connected to the output `from`: at `at`, or in the middle
    /// of the view.
    pub fn add_kind(&mut self, choice: usize, at: Option<Pos2>, from: Option<(u32, usize)>) {
        self.add_asked = Some(Asked { choice: Some(choice), screen: None, at, from });
    }

    /// Draws the graph at `scale` (1 is full size), its middle where it is.
    pub fn zoom_to(&mut self, scale: f32) {
        self.go = Some(Go::Zoom(scale));
    }

    /// Opens the graph as if for the first time, for another graph in the same view.
    pub fn reopen(&mut self) {
        self.scene = Rect::ZERO;
        self.pulling = None;
        self.adding = None;
        self.picks.let_go();
    }

    /// `reopen` at the card `first`, where the graph is read from: at full size, so its text can be read.
    pub fn open_at(&mut self, first: Option<Rect>) {
        self.reopen();
        self.fit_all = false;
        self.first = first;
    }

    /// How large the graph was drawn at the last frame; 1 is full size.
    pub fn scale(&self) -> f32 {
        if self.scene.is_positive() { (self.size / self.scene.size()).min_elem() } else { 1.0 }
    }

    /// Where a point of the graph is on screen, in a canvas at `area`.
    pub fn on_screen(&self, area: Rect, p: Pos2) -> Pos2 {
        area.center() + (p - self.scene.center()) * self.scale()
    }

    /// Shows `at` in the middle at full size.
    pub fn full_size(&mut self, at: Pos2) {
        self.go = Some(Go::FullSize(at));
    }

    /// Moves over the graph until `rect` is in view, if it is not already.
    pub fn reveal(&mut self, rect: Rect) {
        self.go = Some(Go::Reveal(rect));
    }

    /// Puts `at` in the middle of the canvas at the zoom it has: to follow a graph while it runs.
    pub fn centre(&mut self, at: Pos2) {
        self.go = Some(Go::Centre(at));
    }

    /// Groups the picked nodes at the next frame and asks for the group's name.
    pub fn group_picked(&mut self) {
        self.group_asked = true;
    }

    fn ask(&mut self, adding: Adding) {
        self.adding = Some(adding);
        self.search.clear();
    }
}

const MARGIN: f32 = 24.0;
/// A socket of a flow graph: small beside the text of its card; what catches the pointer is larger.
const SOCKET_R: f32 = 3.5;
/// How far outside its rectangle a card may draw (sockets, the mark of the playing node).
const OUTSIDE: f32 = 40.0;
/// The Add card's width, and the room it wants below it.
const ADD_WIDTH: f32 = 220.0;
const ADD_HEIGHT: f32 = 340.0;

/// How large the graph is drawn when `scene` fills a canvas of `size`.
fn zoom(size: Vec2, scene: Rect, range: &RangeInclusive<f32>) -> f32 {
    (size.x / scene.width()).min(size.y / scene.height()).max(*range.start()).min(*range.end())
}

/// A graph opens at full size, never zoomed out: node text gets too small to read. Fit may zoom out to show it all.
pub(crate) fn frame(bounds: Rect, area: Vec2, fit_all: bool) -> Rect {
    let wanted = bounds.expand(MARGIN);
    if wanted.width() <= area.x && wanted.height() <= area.y {
        Rect::from_center_size(wanted.center(), area)
    } else if fit_all {
        wanted
    } else {
        Rect::from_min_size(wanted.min, area)
    }
}

/// `frame` for a graph that is read from the card `first`: too large to show whole, it opens with that card at the left,
/// halfway down.
pub(crate) fn opening(bounds: Rect, area: Vec2, first: Rect) -> Rect {
    let whole = frame(bounds, area, false);
    if whole.contains_rect(bounds) {
        return whole;
    }
    let wanted = bounds.expand(MARGIN);
    // Not past the graph's own edges, or half the canvas would be empty.
    let into = |at: f32, low: f32, high: f32| at.min(high).max(low);
    let x = into(first.left() - MARGIN, wanted.left(), wanted.right() - area.x);
    let y = into(first.center().y - area.y * 0.5, wanted.top(), wanted.bottom() - area.y);
    Rect::from_min_size(pos2(x, y), area)
}

fn card_rect<G: Nodes + ?Sized>(g: &G, id: u32) -> Option<Rect> {
    g.card(id).map(|c| Rect::from_min_size(g.at(id), vec2(g.width(id), c.height)))
}

fn bounds<G: Nodes + ?Sized>(g: &G) -> Rect {
    let mut all = Rect::NOTHING;
    for r in g.ids().into_iter().filter_map(|id| card_rect(g, id)) {
        all = all.union(r);
    }
    if all.is_positive() { all } else { Rect::from_min_size(Pos2::ZERO, Vec2::ZERO) }
}

pub fn show<G: Nodes>(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, g: &mut G, view: &mut View) -> bool {
    // As small as its panel: a bigger one would run past the panel's edge.
    let size = ui.available_size().max(vec2(crate::theme::size::CONTROL, crate::theme::size::CONTROL));
    let area = Rect::from_min_size(ui.cursor().min, size);
    let habits = g.habits();
    let fit = view.fit_all || view.size != size && view.fitted == Some(view.scene);
    if !view.scene.is_positive() || fit {
        view.scene = match view.first.take().filter(|_| !fit) {
            Some(first) => opening(bounds(g), size, first),
            None => frame(bounds(g), size, fit),
        };
        view.fitted = fit.then_some(view.scene);
        view.fit_all = false;
    } else if view.size != size {
        view.scene = Rect::from_center_size(view.scene.center(), size / zoom(view.size, view.scene, &habits.zoom));
    }
    match view.go.take() {
        Some(Go::FullSize(at)) => view.scene = Rect::from_center_size(at, size),
        Some(Go::Reveal(r)) => {
            let seen = Rect::from_center_size(view.scene.center(), size / zoom(size, view.scene, &habits.zoom));
            if !seen.contains_rect(r) {
                view.scene = Rect::from_center_size(r.center(), seen.size());
            }
        }
        Some(Go::Centre(at)) => {
            view.scene = Rect::from_center_size(at, size / zoom(size, view.scene, &habits.zoom));
        }
        Some(Go::Zoom(scale)) => {
            let scale = scale.clamp(*habits.zoom.start(), *habits.zoom.end());
            view.scene = Rect::from_center_size(view.scene.center(), size / scale);
        }
        None => {}
    }
    view.size = size;
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(Id::unique("node_canvas_for_tests"), area));
    ui.painter().rect_filled(area, 4.0, crate::theme::BACKGROUND);
    let mut changed = false;
    let mut scene = view.scene;
    let shown = ui
        .scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::containers::Scene::new()
                .zoom_range(habits.zoom.clone())
                .max_inner_size(vec2(6000.0, 6000.0))
                .scroll_zooms(habits.wheel_zooms)
                .show(ui, &mut scene, |ui| changed = contents(ui, salt, g, view))
        })
        .inner;
    view.scene = scene;
    let back = shown.response;
    let pointer = ui.input(|i| crate::ui::pointer::at_or_released(&i.pointer));
    let over = back.contains_pointer() || ui.rect_contains_pointer(area);
    let shift_a = over && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::A));
    if back.clicked() {
        view.picks.set.clear();
    }
    let scale = zoom(area.size(), view.scene, &habits.zoom);
    // The background moves with a middle drag; over a node the node has that drag, and the graph moves all the same.
    if habits.flow && over && !back.dragged() && ui.input(|i| i.pointer.middle_down()) {
        view.scene = view.scene.translate(-ui.input(|i| i.pointer.delta()) / scale);
    }
    let middle = view.scene.center();
    let world = |p: Pos2| middle + (p - area.center()) / scale;
    if (back.secondary_clicked() || shift_a)
        && let Some(p) = pointer
    {
        view.ask(Adding { screen: p, world: world(p), from: None });
    }
    if let Some(asked) = view.add_asked.take() {
        let world = asked.at.unwrap_or_else(|| {
            // Stepped, so nodes added one after another do not hide each other.
            let step = (view.added % 5) as f32 * 14.0;
            view.added = view.added.wrapping_add(1);
            middle - vec2(WIDTH / 2.0 - step, 40.0 - step)
        });
        if let Some(choice) = asked.choice {
            changed |= put(g, view, choice, world, asked.from);
        } else {
            let screen = asked.screen.unwrap_or_else(|| {
                let p = view.on_screen(area, world);
                let last = area.max - vec2(ADD_WIDTH + MARGIN, ADD_HEIGHT);
                pos2(p.x.min(last.x).max(area.left() + 8.0), p.y.min(last.y).max(area.top() + 8.0))
            });
            view.ask(Adding { screen, world, from: asked.from });
        }
    }
    changed | add_card(ui.ctx(), Id::unique((salt, "add_node")), g, view, habits.number_keys)
}

/// Takes a digit from 1 to 9 out of what was typed, so that it does not land in the search field.
pub(super) fn typed_number(events: &mut Vec<egui::Event>) -> Option<usize> {
    let mut number = None;
    events.retain(|e| match e {
        egui::Event::Text(t) => match t.parse::<usize>() {
            Ok(n) if (1..=9).contains(&n) => {
                number = Some(n);
                false
            }
            _ => true,
        },
        _ => true,
    });
    number
}

/// Adds the node of `choices()[choice]` and picks it. False when there is no such node to add.
fn put<G: Nodes>(g: &mut G, view: &mut View, choice: usize, at: Pos2, from: Option<(u32, usize)>) -> bool {
    let Some(id) = g.add_from(choice, at, from) else { return false };
    view.picks.set = [id].into();
    // A node added beside another can land outside the view.
    if let Some(rect) = card_rect(g, id) {
        view.reveal(rect);
    }
    true
}

fn add_card<G: Nodes>(ctx: &egui::Context, id: Id, g: &mut G, view: &mut View, number_keys: bool) -> bool {
    let Some(&Adding { screen, world, from }) = view.adding.as_ref() else { return false };
    let choices = g.choices();
    let mut add = None;
    let rect = crate::ui::menu::at_point(ctx, id, screen, "Add a node", |ui| {
        ui.set_width(ADD_WIDTH);
        // Only before a search is typed: a name may hold a digit.
        let numbered = number_keys && view.search.is_empty();
        let number = if numbered { ui.input_mut(|i| typed_number(&mut i.events)) } else { None };
        ui.add(crate::theme::kit::TextEdit::search(&mut view.search, "Search").desired_width(f32::INFINITY)).request_focus();
        let q = view.search.to_lowercase();
        let found: Vec<usize> = (0..choices.len()).filter(|&k| choices[k].title.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            let mut group = "";
            for (row, &k) in found.iter().enumerate() {
                let c = &choices[k];
                if c.group != group {
                    group = c.group;
                    crate::theme::section(ui, group);
                }
                let key = (numbered && row < 9).then_some(row + 1);
                if add_item(ui, c.title, c.tip, c.colour, key).clicked() {
                    add = Some(k);
                }
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            add = found.first().copied();
        }
        if let Some(&k) = number.and_then(|n| found.get(n - 1)) {
            add = Some(k);
        }
    });
    let outside = ctx.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !rect.expand(6.0).contains(p)));
    let made = add.is_some_and(|k| put(g, view, k, world, from));
    if made || outside || crate::theme::esc_pressed(ctx) {
        view.adding = None;
    }
    made
}

fn add_item(ui: &mut Ui, title: &str, tip: &str, colour: Color32, key: Option<usize>) -> egui::Response {
    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), ROW), Sense::click(), title);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 6.0, crate::theme::DOCK);
    }
    p.circle_filled(pos2(r.left() + 9.0, r.center().y), 4.0, colour);
    p.text(
        pos2(r.left() + 20.0, r.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(crate::theme::text::BODY),
        crate::theme::TEXT,
    );
    if let Some(key) = key {
        p.text(
            pos2(r.right() - 9.0, r.center().y),
            Align2::RIGHT_CENTER,
            key,
            FontId::proportional(crate::theme::text::SMALL),
            crate::theme::TEXT_MUTED,
        );
    }
    resp
}

fn contents<G: Nodes>(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, g: &mut G, view: &mut View) -> bool {
    let mut changed = false;
    let habits = g.habits();
    let area = ui.clip_rect();
    grid(ui, area);
    let pointer = pointer_in(ui);
    let scale = ui.ctx().layer_transform_to_global(ui.layer_id()).map_or(1.0, |t| t.scaling);
    let map = if habits.map { map_place(area, scale) } else { None };
    // What lies under the map does not feel the pointer.
    let pointer = pointer.filter(|p| !map.is_some_and(|m| m.contains(*p)));
    let names = scale < habits.names_below;
    // A flow graph is worked on zoomed out too: its sockets and wires stay as easy to hit there.
    let ease = if habits.flow { 1.0 / scale.min(1.0) } else { 1.0 };
    let ids = g.ids();
    let cards: Vec<(u32, Card)> = ids.iter().filter_map(|&id| g.card(id).map(|c| (id, c))).collect();
    let rects: Vec<(u32, Rect)> = cards.iter().map(|(id, c)| (*id, Rect::from_min_size(g.at(*id), vec2(g.width(*id), c.height)))).collect();
    let place: HashMap<u32, Rect> = rects.iter().copied().collect();
    let outputs: HashMap<(u32, usize), (Pos2, Color32)> = rects.iter().flat_map(|(id, r)| ends(*id, r.min, g.outputs(*id))).collect();
    let inputs: HashMap<(u32, usize), (Pos2, Color32)> = rects.iter().flat_map(|(id, r)| ends(*id, r.min, g.inputs(*id))).collect();
    let links = g.links();
    let mut wires: Vec<Wire> = vec![];
    let mut wired: Vec<Link> = vec![];
    // The ways round the cards are looked for only when a card or a wire's end moved.
    let same = view.laid == rects;
    let mut rounds = Rounds::new();
    for l in links.iter().filter(|l| !l.hidden) {
        let (Some((a, colour)), Some((b, _))) = (outputs.get(&(l.from, l.out)), inputs.get(&(l.to, l.input))) else { continue };
        let hot = habits.flow && (view.picks.set.contains(&l.from) || view.picks.set.contains(&l.to));
        let stroke = if hot { Stroke::new(3.0, crate::theme::ACCENT) } else { Stroke::new(2.0, *colour) };
        let stroke = if names { Stroke::new(stroke.width * (habits.names_below / scale), stroke.color) } else { stroke };
        let key = l.key();
        let own = g.layout().bends.get(&key).is_some_and(|b| !b.is_empty());
        let known = same.then(|| view.rounds.get(&key)).flatten().filter(|r| r.0 == (*a, *b));
        let way = match known {
            _ if own => vec![],
            Some(r) => r.1.clone(),
            None => round(*a, *b, &rects.iter().filter(|r| r.0 != l.from && r.0 != l.to).map(|r| r.1).collect::<Vec<_>>()),
        };
        rounds.insert(key.clone(), ((*a, *b), way.clone()));
        wires.push(Wire { key, a: *a, b: *b, stroke, round: way });
        wired.push(*l);
    }
    view.rounds = rounds;
    if !same {
        view.laid.clone_from(&rects);
    }
    let rect_of = |_: &crate::ui::nodekit::NodeGroup, id: u32| place.get(&id).copied();
    draw_frames(ui.painter(), &g.layout().groups, 1.0, &rect_of);
    let wires_drawn = draw_wires(ui, g.layout(), &wires);
    if let (Some(from), Some(p)) = (view.pulling, pointer)
        && let Some((a, _)) = outputs.get(&from)
    {
        let pull = [Wire { key: String::new(), a: *a, b: p, stroke: Stroke::new(2.0, crate::theme::ACCENT), round: vec![] }];
        draw_wires(ui, &Layout::default(), &pull);
    }
    let mut gone = vec![];
    let mut group = std::mem::take(&mut view.group_asked);
    let mut start = None;
    let mut unplug = None;
    let mut cuts: Vec<Link> = vec![];
    let mut drop_on = None;
    let mut on_card = None;
    let mut on_socket = false;
    let mut drawn = 0;
    let grab = |p: Pos2| Rect::from_center_size(p, Vec2::splat(18.0 * ease));
    for ((id, card), (_, frame)) in cards.iter().zip(&rects) {
        let (id, frame) = (*id, *frame);
        let node = Id::unique((salt, "node", id));
        // Out of view, but for the one a drag has carried there.
        if !area.expand(OUTSIDE).intersects(frame) && !ui.ctx().is_being_dragged(node) {
            continue;
        }
        drawn += 1;
        let picked = view.picks.set.contains(&id);
        let ground = g.ground(id);
        ui.painter().rect_filled(frame, 8.0, ground);
        ui.painter().rect_stroke(
            frame,
            8.0,
            Stroke::new(if picked { 2.0 } else { 1.0 }, if picked { crate::theme::ACCENT } else { crate::theme::SEPARATOR }),
            StrokeKind::Outside,
        );
        let head = Rect::from_min_size(frame.min, vec2(frame.width(), HEAD));
        if names {
            // Without its header the card says its kind by colour.
            let edge = Rect::from_min_size(frame.min, vec2(KIND_EDGE / scale, frame.height())).intersect(frame);
            ui.painter().rect_filled(edge, egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, card.tint);
            let font = FontId::new(crate::theme::text::SMALL / scale, crate::theme::semibold());
            crate::theme::text_fit(
                ui.painter(),
                frame.center(),
                Align2::CENTER_CENTER,
                &card.title,
                font,
                crate::theme::TEXT,
                frame.width() - 4.0,
                false,
            );
        } else {
            g.head(ui, id, head, card);
        }
        // Before the body, so its fields take the pointer first.
        let mut hit = ui.interact(frame, node, Sense::click_and_drag());
        if !card.tip.is_empty() && pointer.is_some_and(|p| head.contains(p)) {
            hit = hit.on_hover_text(card.tip);
        }
        let adds = ui.input(|i| i.modifiers.command || (habits.flow && i.modifiers.shift));
        if habits.flow && hit.clicked() && !adds {
            view.picks.set = [id].into();
        } else if hit.clicked() || hit.drag_started() || hit.secondary_clicked() {
            view.picks.click(id, adds);
        }
        if hit.double_clicked()
            && let Some(p) = pointer
        {
            g.opened(id, p - frame.min);
        }
        if hit.dragged_by(egui::PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
            let by = hit.drag_delta();
            if by != Vec2::ZERO {
                g.shift(&view.picks.moving(id), by);
                changed = true;
            }
        }
        crate::ui::menu::right_click(&hit, |ui| {
            changed |= g.menu(ui, &view.picks.moving(id));
            if crate::ui::menu::item(ui, "group", "Group").on_hover_text("Frame the selected nodes (Ctrl+G)").clicked() {
                group = true;
                ui.close();
            }
            if crate::ui::menu::item_if(ui, card.removable, "delete", "Delete  Del").on_disabled_hover_text(g.kept()).clicked() {
                gone.extend(view.picks.moving(id));
                ui.close();
            }
        });
        if pointer.is_some_and(|p| frame.contains(p)) {
            on_card = Some(id);
        }
        for s in g.outputs(id) {
            let p = frame.min + s.at;
            on_socket |= pointer.is_some_and(|at| at.distance(p) < 12.0 * ease);
            if habits.flow {
                let plugged = links.iter().any(|l| (l.from, l.out) == (id, s.port));
                let ink = if picked { crate::theme::ACCENT } else { s.colour };
                let r = ui
                    .interact(grab(p), Id::unique((salt, "out", id, s.port)), Sense::click_and_drag())
                    .on_hover_text("Drag to connect it. Right-click to unplug");
                socket_dot(ui, p, ink, plugged, ground, r.hovered());
                if r.drag_started_by(egui::PointerButton::Primary) {
                    start = Some((id, s.port));
                }
                if r.secondary_clicked() {
                    cuts.extend(links.iter().filter(|l| (l.from, l.out) == (id, s.port)));
                }
                continue;
            }
            ui.painter().circle(p, 5.5, s.colour, Stroke::new(2.0, crate::theme::BACKGROUND));
            if ui.interact(grab(p), Id::unique((salt, "out", id, s.port)), Sense::drag()).drag_started() {
                start = Some((id, s.port));
            }
        }
        for s in g.inputs(id) {
            let p = frame.min + s.at;
            on_socket |= pointer.is_some_and(|at| at.distance(p) < 12.0 * ease);
            if pointer.is_some_and(|at| at.distance(p) < 12.0 * ease) {
                drop_on = Some((id, s.port));
            }
            if habits.flow {
                let plugged = links.iter().any(|l| (l.to, l.input) == (id, s.port));
                let r = ui.interact(grab(p), Id::unique((salt, "in", id, s.port)), Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Way in"));
                let r = r.on_hover_text("Right-click to unplug");
                socket_dot(ui, p, s.colour, plugged, ground, false);
                if r.secondary_clicked() {
                    cuts.extend(links.iter().filter(|l| (l.to, l.input) == (id, s.port)));
                }
                continue;
            }
            let fill = if s.source.is_some() { s.colour } else { crate::theme::DOCK };
            ui.painter().circle(p, 5.0, fill, Stroke::new(2.0, s.colour));
            // A click unplugs; a drag unplugs and carries the wire on.
            let socket = ui.interact(grab(p), Id::unique((salt, "in", id, s.port)), Sense::click_and_drag());
            if let Some(from) = s.source
                && (socket.clicked() || socket.drag_started())
            {
                unplug = Some((id, s.port));
                if socket.drag_started() {
                    start = Some(from);
                }
            }
        }
        if !names {
            changed |= ui.push_id((salt, "body", id), |ui| g.body(ui, id, frame)).inner;
        }
    }
    view.drawn = (drawn, wires_drawn);
    if let Some(r) = g.playing().and_then(|id| place.get(&id).copied()) {
        draw_playing(ui, r, if names { 1.0 / scale } else { 1.0 });
    }
    if let Some((to, input)) = unplug {
        g.disconnect(to, input);
        changed = true;
    }
    for link in cuts {
        g.cut(link);
        changed = true;
    }
    if start.is_some() {
        view.pulling = start;
    }
    if let Some((from, out)) = view.pulling {
        if ui.input(|i| i.pointer.any_released()) {
            // In a flow graph every card has one way in, so the whole card takes the wire.
            let whole = on_card.filter(|id| habits.flow && *id != from).and_then(|id| g.inputs(id).first().map(|s| (id, s.port)));
            if let Some((to, input)) = drop_on.or(whole) {
                match g.connect(from, out, to, input) {
                    Ok(()) => changed = true,
                    Err(why) => crate::modules::notify(crate::modules::Level::Warn, why),
                }
            } else if habits.flow
                && on_card.is_none()
                && !on_socket
                && let Some(p) = pointer.filter(|p| area.contains(*p))
                && let Some(screen) = ui.input(|i| crate::ui::pointer::at_or_released(&i.pointer))
            {
                view.ask(Adding { screen, world: p - vec2(0.0, HEAD * 0.5), from: Some((from, out)) });
            }
            view.pulling = None;
        }
        ui.ctx().request_repaint();
    }
    let mut layout = g.layout().clone();
    let touch = Touch { flow: habits.flow, on_socket: on_socket || view.pulling.is_some(), ease };
    let kit = interact(ui, salt, area, pointer, &mut layout, &mut view.picks, &wires, &rects, &touch);
    changed |= kit.changed;
    if group && let Some(k) = layout.group(&view.picks.set) {
        view.picks.rename(k, &layout.groups);
        changed = true;
    }
    // After the wires and the selection box, so a click on it is the map's.
    if let Some(place) = map
        && let Some(at) = draw_map(ui, Id::unique((salt, "map")), place, scale, area, &rects, &view.picks)
    {
        view.go = Some(Go::Centre(at));
        ui.ctx().request_repaint();
    }
    if changed {
        *g.layout_mut() = layout;
    }
    if let Some((ids, by)) = kit.moves {
        g.shift(&ids, by);
        changed = true;
    }
    if let Some(k) = kit.cut {
        g.cut(wired[k]);
        changed = true;
    }
    if kit.clicked {
        view.picks.set.clear();
    }
    if kit.secondary_clicked
        && let (Some(world), Some(screen)) = (pointer, ui.input(|i| crate::ui::pointer::at_or_released(&i.pointer)))
    {
        view.ask(Adding { screen, world, from: None });
    }
    let delete = (habits.flow || ui.rect_contains_pointer(area))
        && !ui.ctx().egui_wants_keyboard_input()
        // X deletes where graphs of values are built, as in 3D programs; in a text module it is a letter.
        && ui.input(|i| {
            [egui::Key::Delete, egui::Key::Backspace, egui::Key::X].iter().any(|k| i.key_pressed(*k) && !(habits.flow && *k == egui::Key::X))
        });
    if delete {
        gone.extend(view.picks.set.iter().copied());
    }
    for id in gone {
        if g.card(id).is_some_and(|c| c.removable) {
            g.remove(id);
            view.picks.set.remove(&id);
            changed = true;
        }
    }
    let live: BTreeSet<String> = g.links().iter().map(Link::key).collect();
    if g.layout().bends.keys().any(|k| !live.contains(k)) {
        g.layout_mut().keep_links(&live);
    }
    changed
}

/// The map's size on screen and its distance from the corner, and the room round the graph on it.
const MAP: Vec2 = vec2(176.0, 78.0);
const MAP_INSET: f32 = 12.0;
const MAP_PAD: f32 = 6.0;
/// A canvas fewer maps wide or high than this has no room for one.
const MAP_LEAST: f32 = 3.0;
/// The coloured edge of a card that shows only its name.
const KIND_EDGE: f32 = 4.0;

/// Where the map stands, in the graph's own measure: `area` is what is in view, drawn at `scale`.
pub(crate) fn map_place(area: Rect, scale: f32) -> Option<Rect> {
    let seen = area.size() * scale;
    if seen.x < MAP.x * MAP_LEAST || seen.y < MAP.y * MAP_LEAST {
        return None;
    }
    let corner = area.max - Vec2::splat(MAP_INSET / scale);
    Some(Rect::from_min_max(corner - MAP / scale, corner))
}

/// Draws the map: every card, the picked ones in orange, and the part in view. Gives back the place a click or a drag
/// on it asks for.
fn draw_map(ui: &mut Ui, id: Id, place: Rect, scale: f32, area: Rect, cards: &[(u32, Rect)], picks: &Picks) -> Option<Pos2> {
    let mut all = Rect::NOTHING;
    for (_, r) in cards {
        all = all.union(*r);
    }
    if !all.is_positive() {
        return None;
    }
    let one = 1.0 / scale;
    let inner = place.shrink(MAP_PAD * one);
    let small = (inner.width() / all.width()).min(inner.height() / all.height());
    let on_map = |p: Pos2| inner.center() + (p - all.center()) * small;
    let resp = crate::theme::kit::name(ui, ui.interact(place, id, Sense::click_and_drag()), "Map");
    let p = ui.painter().with_clip_rect(place.intersect(area));
    p.rect_filled(place, 6.0 * one, crate::theme::BAR);
    p.rect_stroke(place, 6.0 * one, Stroke::new(one, crate::theme::SEPARATOR), StrokeKind::Inside);
    for (id, r) in cards {
        let ink = if picks.set.contains(id) { crate::theme::ACCENT } else { crate::theme::TEXT_MUTED };
        p.rect_filled(Rect::from_min_max(on_map(r.min), on_map(r.max)), one, ink);
    }
    let seen = Rect::from_min_max(on_map(area.min), on_map(area.max)).intersect(place.shrink(2.0 * one));
    if seen.is_positive() {
        p.rect_stroke(seen, 2.0 * one, Stroke::new(one, crate::theme::TEXT_SECONDARY), StrokeKind::Inside);
    }
    let asked = resp.clicked() || resp.dragged_by(egui::PointerButton::Primary);
    resp.on_hover_text("Click or drag to move over the graph");
    let at = pointer_in(ui).filter(|_| asked)?;
    Some(all.center() + (at - inner.center()) / small)
}

/// Where the wires of a node with its corner at `corner` end, and their colour.
fn ends(id: u32, corner: Pos2, sockets: Vec<Socket>) -> impl Iterator<Item = ((u32, usize), (Pos2, Color32))> {
    sockets.into_iter().map(move |s| ((id, s.port), (corner + s.at, s.colour)))
}

/// A socket of a flow graph: filled when something is plugged in.
fn socket_dot(ui: &Ui, at: Pos2, ink: Color32, plugged: bool, ground: Color32, hovered: bool) {
    if hovered {
        ui.painter().circle_filled(at, 9.0, crate::theme::a(crate::theme::ACCENT, 110));
    }
    ui.painter().circle(at, SOCKET_R, if plugged { ink } else { ground }, Stroke::new(1.5, ink));
}

/// Marks the node that runs now. `grow` keeps the words readable where the graph is zoomed out.
fn draw_playing(ui: &Ui, card: Rect, grow: f32) {
    let p = ui.painter();
    p.rect_stroke(card.expand(5.0), 10.0, Stroke::new(3.0 * grow, crate::theme::ACCENT), StrokeKind::Outside);
    let tag = Rect::from_min_size(card.min - vec2(5.0, 28.0 * grow), vec2(76.0, 20.0) * grow);
    p.rect_filled(tag, 6.0 * grow, crate::theme::ACCENT);
    p.text(tag.center(), Align2::CENTER_CENTER, "Playing", FontId::proportional(crate::theme::text::BODY * grow), crate::theme::BACKGROUND);
}

fn grid(ui: &Ui, area: Rect) {
    let step = 32.0;
    let line = Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 8));
    let mut x = (area.left() / step).ceil() * step;
    while x < area.right() {
        ui.painter().line_segment([pos2(x, area.top()), pos2(x, area.bottom())], line);
        x += step;
    }
    let mut y = (area.top() / step).ceil() * step;
    while y < area.bottom() {
        ui.painter().line_segment([pos2(area.left(), y), pos2(area.right(), y)], line);
        y += step;
    }
}
