//! Where everything on the boards is on screen in this frame. It is worked out once, before anything is drawn or asks for the
//! pointer, so that all parts of a frame agree.
use super::moving::Moving;
use super::stands::{Key, Stands};
use super::{Desk, Thing, WIDTH};
use crate::canvas::View;
use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use kiln_look::colours::{DANGER, TEXT_MUTED};
use kiln_look::sizes::{CONTROL, ROW, gap};
use kiln_nodes::board::{Board, Item, Node, Place};
use kiln_nodes::follow::State;
use kiln_nodes::id::Id;
use kiln_nodes::kind::{Called, Kind, Setting};
use kiln_nodes::logic::REROUTE;
use kiln_nodes::wires::{Dot, Took, Wire};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The title of a node, in its units.
pub(super) const HEAD: f32 = 28.0;
/// The name above a canvas, and the title of a group, on screen: as large at any zoom.
pub(super) const NAME: f32 = 22.0;
pub(super) const TITLE: f32 = 26.0;
/// The room round what is in a group, on screen.
const AROUND: f32 = 14.0;
/// The same for the frame of a document with several canvases.
const AROUND_DOCUMENT: f32 = 8.0;
/// A setting of a node with the gap under it.
pub(super) const SETTING: f32 = CONTROL + gap::S;
/// The small pictures in a closed group.
pub(super) const PICTURES: usize = 3;
const PICTURE: f32 = 56.0;
/// How wide a reroute is, in the units of a node.
pub(super) const REROUTE_SIDE: f32 = 24.0;
/// How far apart the dots of a canvas are on screen at most.
const DOTS_APART: f32 = 22.0;
/// A group that holds neither nodes nor canvases is this wide when it is closed.
const BOX: f32 = 240.0;

/// A dot of a canvas, a node or a closed group.
#[derive(Clone, Debug)]
pub(super) struct LaidDot {
    pub place: Place,
    pub dot: Dot,
    /// It is on the right, and something goes out of it.
    pub out: bool,
    pub at: Pos2,
    pub name: String,
    /// A wire is joined to it.
    pub wired: bool,
    /// It is there all the time. The others show when they are of use, to keep the board calm.
    pub steady: bool,
    /// The closed group that it is drawn on.
    pub on: Option<(Id, Id)>,
}

/// A line of a node with a dot at one end or both.
#[derive(Clone, Debug, Default)]
pub(super) struct Row {
    pub left: Option<Called>,
    pub right: Option<Called>,
}

/// How a node is laid out, in its own units.
#[derive(Clone, Debug)]
pub(super) struct Card {
    pub kind: Option<&'static Kind>,
    pub rows: Vec<Row>,
    /// The height of its picture.
    pub picture: f32,
    /// What it can be turned into, with itself. Empty when it stays what it is.
    pub family: Vec<&'static Kind>,
    /// The height of the form that its module draws.
    pub form: f32,
    /// The settings with a line each.
    pub settings: Vec<&'static Setting>,
    /// What it has to say: what it waits for, or what went wrong.
    pub says: Option<(String, Color32)>,
}

impl Card {
    /// Where its picture begins.
    pub fn picture_top(&self) -> f32 {
        HEAD + gap::S + self.rows.len() as f32 * ROW
    }
    pub fn says_top(&self) -> f32 {
        self.picture_top() + if self.picture > 0.0 { self.picture + gap::S } else { 0.0 }
    }
    pub fn family_top(&self) -> f32 {
        self.says_top() + if self.says.is_some() { ROW } else { 0.0 }
    }
    pub fn form_top(&self) -> f32 {
        self.family_top() + if self.family.is_empty() { 0.0 } else { SETTING }
    }
    pub fn settings_top(&self) -> f32 {
        self.form_top() + if self.form > 0.0 { self.form + gap::S } else { 0.0 }
    }
    fn height(&self) -> f32 {
        self.settings_top() + self.settings.len() as f32 * SETTING + gap::S
    }
}

pub(super) struct LaidNode {
    pub place: Place,
    pub at: Rect,
    /// Points on screen for one of its units.
    pub scale: f32,
    pub card: Card,
}

impl LaidNode {
    pub fn is_reroute(&self) -> bool {
        self.card.kind.is_some_and(|kind| kind.key == REROUTE)
    }
}

/// A canvas or a comment.
pub(super) struct LaidItem {
    pub place: Place,
    pub at: Rect,
}

pub(super) struct LaidGroup {
    pub document: Id,
    pub id: Id,
    /// The whole frame, or the box when it is closed.
    pub at: Rect,
    /// Points on screen for one unit of the box.
    pub scale: f32,
    pub is_closed: bool,
    /// How many groups are round it, with itself.
    pub depth: usize,
    /// What a closed one holds: the canvases first.
    pub holds: Vec<Place>,
    /// How many lines with dots a closed one has.
    pub lines: usize,
    /// The settings that a closed one shows.
    pub settings: Vec<(Place, &'static Setting)>,
    /// It is being dragged.
    pub is_moving: bool,
}

impl LaidGroup {
    pub fn key(&self) -> (Id, Id) {
        (self.document, self.id)
    }
    fn has_pictures(&self) -> bool {
        self.holds.iter().any(|place| matches!(place.item, Item::Canvas(_)))
    }
    /// The parts of a closed one, in its units.
    pub fn picture_top(&self) -> f32 {
        HEAD + gap::S + self.lines as f32 * ROW
    }
    pub fn settings_top(&self) -> f32 {
        self.picture_top() + if self.has_pictures() { PICTURE + gap::S } else { 0.0 }
    }
    /// The line that says how much is in it.
    pub fn words_top(&self) -> f32 {
        self.settings_top() + self.settings.len() as f32 * SETTING
    }
    /// Where the small picture `n` of a closed one goes, in its units.
    pub fn picture(n: usize, top: f32) -> Rect {
        let wide = (WIDTH - gap::M * (PICTURES as f32 + 1.0)) / PICTURES as f32;
        Rect::from_min_size(pos2(gap::M + n as f32 * (wide + gap::M), top), vec2(wide, PICTURE))
    }
}

/// Everything in this frame.
#[derive(Default)]
pub(super) struct Laid {
    pub canvases: Vec<LaidItem>,
    pub nodes: Vec<LaidNode>,
    pub comments: Vec<LaidItem>,
    /// The frames of documents with several canvases, with the room for their names. One with a single canvas needs none.
    pub documents: Vec<LaidItem>,
    /// The outer ones first. Those inside a closed one are not in it.
    pub groups: Vec<LaidGroup>,
    pub dots: Vec<LaidDot>,
    pub wires: Vec<Wire>,
    by_dot: HashMap<(Place, Dot, bool), usize>,
    /// The wires by where they go.
    by_end: HashMap<(Place, Dot), usize>,
    /// Where each item is, on screen. One in a closed group is where the group is.
    pub shown: HashMap<Place, Rect>,
    /// Where each item is on the board, also one that is put away. What is being dragged is where it was.
    pub places: HashMap<Place, Rect>,
    /// The dots by what they are drawn on.
    of: HashMap<Owner, Vec<usize>>,
    /// Where the documents stand.
    pub stands: Stands,
}

/// What a dot is drawn on.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Owner {
    Item(Place),
    /// A closed group, by its document and id.
    Box((Id, Id)),
}

/// What the layout depends on besides the boards.
pub(super) struct Setup<'a> {
    pub view: View,
    pub closed: &'a BTreeSet<(Id, Id)>,
    pub moving: Option<&'a Moving>,
    pub states: &'a BTreeMap<Place, State>,
}

impl Setup<'_> {
    /// How far an item is dragged, on the board.
    fn aside(&self, place: Place) -> Vec2 {
        self.moving.filter(|moving| moving.carries(place)).map_or(Vec2::ZERO, |moving| moving.by)
    }
    fn on_screen(&self, at: Rect, aside: Vec2) -> Rect {
        self.view.part_to_screen(at.translate(aside))
    }
}

impl Laid {
    pub fn new(desk: &mut Desk, setup: &Setup) -> Laid {
        let mut laid = Laid { wires: desk.whole().wires(), ..Laid::default() };
        laid.by_end = laid.wires.iter().enumerate().map(|(n, wire)| ((wire.to.place, wire.to.dot.clone()), n)).collect();
        let taken: BTreeSet<(Place, Dot)> = laid.wires.iter().map(|wire| (wire.from.place, wire.from.dot.clone())).collect();
        laid.stands = Stands::new(desk.boards);
        let mut cards: BTreeMap<Place, Card> = BTreeMap::new();
        for document in desk.boards.keys() {
            laid.place_items(desk, *document, setup, &taken, &mut cards);
        }
        laid.add_all(desk, setup, &taken, cards);
        laid.by_dot = laid.dots.iter().enumerate().map(|(n, dot)| ((dot.place, dot.dot.clone(), dot.out), n)).collect();
        for (n, dot) in laid.dots.iter().enumerate() {
            laid.of.entry(dot.on.map_or(Owner::Item(dot.place), Owner::Box)).or_default().push(n);
        }
        laid.groups.sort_by_key(|group| group.depth);
        laid
    }

    /// The dots of an item or a closed group.
    pub fn dots_of(&self, owner: Owner) -> impl Iterator<Item = &LaidDot> {
        self.of.get(&owner).into_iter().flatten().map(|n| &self.dots[*n])
    }
    /// The wire that goes in there.
    pub fn wire_into(&self, place: Place, dot: &Dot) -> Option<&Wire> {
        self.by_end.get(&(place, dot.clone())).map(|n| &self.wires[*n])
    }
    /// What is there on screen, the topmost first. Of a group only its box counts.
    pub fn thing_at(&self, at: Pos2) -> Option<Thing> {
        let boxed = self.groups.iter().rev().filter(|group| group.is_closed && group.at.contains(at));
        let nodes = self.nodes.iter().rev().filter(|node| node.at.contains(at)).map(|node| node.place);
        let others = self.comments.iter().rev().chain(self.canvases.iter().rev()).filter(|item| item.at.contains(at));
        let items = nodes.chain(others.map(|item| item.place)).map(Thing::Item);
        boxed.map(|group| Thing::Group(group.document, group.id)).chain(items).next()
    }
    /// The innermost group there on screen, open or closed, for which `counts` says yes.
    pub fn group_at(&self, at: Pos2, counts: impl Fn(&LaidGroup) -> bool) -> Option<&LaidGroup> {
        self.groups.iter().rev().find(|group| group.at.contains(at) && counts(group))
    }

    /// Finds out where everything of one document is on the big canvas, without what is being dragged.
    fn place_items(&mut self, desk: &Desk, document: Id, setup: &Setup, taken: &BTreeSet<(Place, Dot)>, cards: &mut BTreeMap<Place, Card>) {
        let board = &desk.boards[&document];
        let corner = self.stands.corner(document);
        let mut add = |item: Item, at: [i32; 2], size: Vec2| {
            let at = pos2(at[0] as f32, at[1] as f32) + corner;
            self.places.insert(Place { document, item }, Rect::from_min_size(at, size));
        };
        for (id, canvas) in &board.canvases {
            add(Item::Canvas(*id), canvas.at, desk.face.size(Place::canvas(document, *id)).max(Vec2::splat(1.0)));
        }
        for (id, node) in &board.nodes {
            let place = Place::node(document, *id);
            let card = card(desk, place, node, setup.states.get(&place), taken);
            let size = if node.kind == REROUTE { Vec2::splat(REROUTE_SIDE) } else { vec2(WIDTH, card.height()) };
            add(Item::Node(*id), node.at, size * scale_of(node));
            cards.insert(place, card);
        }
        for (id, comment) in &board.comments {
            let size = vec2(comment.size[0] as f32, comment.size[1] as f32).max(Vec2::splat(1.0));
            add(Item::Comment(*id), comment.at, size);
        }
    }

    /// Puts everything on the screen: items first, and then the groups round them.
    fn add_all(&mut self, desk: &Desk, setup: &Setup, taken: &BTreeSet<(Place, Dot)>, mut cards: BTreeMap<Place, Card>) {
        let boards = &*desk.boards;
        let stands = std::mem::take(&mut self.stands);
        // What is in each group, with the documents that stand in it. An empty group is never closed: nobody could find it.
        let places: BTreeMap<Place, Rect> = self.places.iter().map(|(place, at)| (*place, *at)).collect();
        let rounds: BTreeMap<Place, Vec<Key>> = places.keys().map(|place| (*place, stands.round_item(boards, *place))).collect();
        let mut all_in: BTreeMap<Key, Vec<Place>> = BTreeMap::new();
        for (place, round) in &rounds {
            round.iter().for_each(|key| all_in.entry(*key).or_default().push(*place));
        }
        let is_closed = |key: &Key| setup.closed.contains(key) && all_in.contains_key(key);
        let groups: Vec<(Key, Vec<Key>)> = boards
            .values()
            .flat_map(|board| board.groups.keys().map(|id| ((board.id, *id), stands.round(boards, board.id, Some(*id)))))
            .collect();

        let mut boxes: BTreeMap<Key, LaidGroup> = BTreeMap::new();
        for (key, round) in &groups {
            if is_closed(key) && !round.iter().skip(1).any(is_closed) {
                boxes.insert(*key, self.close(desk, *key, round.len(), &all_in[key], setup));
            }
        }
        for (place, rect) in &places {
            if let Some(boxed) = rounds[place].iter().rev().find(|key| is_closed(key)).and_then(|key| boxes.get(key)) {
                self.show_at(&stands, *place, boxed.at);
                continue;
            }
            let (place, at) = (*place, setup.on_screen(*rect, setup.aside(*place)));
            self.show_at(&stands, place, at);
            match place.item {
                Item::Canvas(_) => {
                    self.canvas_dots(desk, place, at, taken);
                    self.canvases.push(LaidItem { place, at });
                }
                Item::Node(id) => {
                    let Some(card) = cards.remove(&place) else { continue };
                    let node = &boards[&place.document].nodes[&id];
                    let scale = scale_of(node) * setup.view.zoom;
                    self.node_dots(place, node, &card, at, scale, taken);
                    self.nodes.push(LaidNode { place, at, scale, card });
                }
                Item::Comment(_) => self.comments.push(LaidItem { place, at }),
                // What is in it is shown, not the document.
                Item::Document(_) => {}
            }
        }

        // The innermost first, as a frame goes round the frames in it.
        let mut open: Vec<&(Key, Vec<Key>)> = groups.iter().filter(|(_, round)| !round.iter().any(is_closed)).collect();
        open.sort_by_key(|(_, round)| std::cmp::Reverse(round.len()));
        let mut frames: BTreeMap<Key, Option<Rect>> = BTreeMap::new();
        // The documents with a frame of their own, of which nothing is in a closed group, and the groups that they are in.
        let framed: Vec<(Place, Vec<Key>)> = boards
            .values()
            .filter(|board| is_framed(board))
            .filter_map(|board| stands.place(board.id))
            .map(|place| (place, stands.round_item(boards, place)))
            .filter(|(_, round)| !round.iter().any(is_closed))
            .collect();
        let groups_in = |frames: &BTreeMap<Key, Option<Rect>>, id: Id| {
            frames.iter().filter(|((document, _), _)| *document == id).filter_map(|(_, at)| *at).reduce(Rect::union)
        };
        let mut members: BTreeMap<Key, Vec<Place>> = BTreeMap::new();
        for (place, round) in &rounds {
            if let Some(key) = round.first() {
                members.entry(*key).or_default().push(*place);
            }
        }
        let mut inner: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        for (key, round) in &groups {
            if let Some(outer) = round.get(1) {
                inner.entry(*outer).or_default().push(*key);
            }
        }
        for (key, round) in open {
            let is_moving = setup.moving.is_some_and(|moving| moving.carries_group(*key));
            let aside = setup.moving.filter(|_| is_moving).map_or(Vec2::ZERO, |moving| moving.by);
            let own = members.get(key).into_iter().flatten().map(|place| {
                let at = setup.on_screen(places[place], aside);
                match place.item {
                    Item::Canvas(_) => at.with_min_y(at.top() - NAME),
                    _ => at,
                }
            });
            let inside = inner.get(key).into_iter().flatten().filter_map(|inner| {
                let still = boxes.get(inner).filter(|boxed| !boxed.is_moving || is_moving).map(|boxed| boxed.at);
                still.or_else(|| frames.get(inner).copied().flatten())
            });
            let documents = framed.iter().filter(|(_, round)| round.first() == Some(key)).filter_map(|(place, _)| {
                let id = place.item.id();
                let own = places.iter().filter(|(place, _)| place.document == id).map(|(_, at)| setup.on_screen(*at, aside));
                own.chain(groups_in(&frames, id)).reduce(Rect::union).map(around_document)
            });
            let all = own.chain(inside).chain(documents).reduce(Rect::union).map(|all| all.expand(AROUND));
            let group = &boards[&key.0].groups[&key.1];
            let home = group.home.map(|[left, top, width, height]| {
                let corner = pos2(left as f32, top as f32) + stands.corner(key.0);
                setup.on_screen(Rect::from_min_size(corner, vec2(width as f32, height as f32)), aside)
            });
            // The group of a module keeps its room, so that it does not jump about while one works in it.
            let frame = if group.module.is_some() { all.into_iter().chain(home).reduce(Rect::union) } else { all.or(home) };
            let frame = frame.map(|all| all.with_min_y(all.top() - TITLE));
            frames.insert(*key, frame);
            if let Some(at) = frame {
                self.groups.push(LaidGroup {
                    document: key.0,
                    id: key.1,
                    at,
                    scale: 1.0,
                    is_closed: false,
                    depth: round.len(),
                    holds: vec![],
                    lines: 0,
                    settings: vec![],
                    is_moving,
                });
            }
        }
        for (place, _) in &framed {
            let Some(at) = self.shown.get(place) else { continue };
            // The groups in it have frames of their own.
            let at = groups_in(&frames, place.item.id()).map_or(*at, |inside| inside.union(*at));
            self.documents.push(LaidItem { place: *place, at: around_document(at) });
        }
        for (_, boxed) in boxes {
            self.box_dots(desk, &boxed, &cards, taken);
            self.groups.push(boxed);
        }
        self.stands = stands;
    }

    /// Remembers where an item is on screen. A document is where everything in it is.
    fn show_at(&mut self, stands: &Stands, place: Place, at: Rect) {
        self.shown.insert(place, at);
        if let Some(document) = stands.place(place.document) {
            let on_board = self.places[&place];
            self.shown.entry(document).and_modify(|all| *all = all.union(at)).or_insert(at);
            self.places.entry(document).and_modify(|all| *all = all.union(on_board)).or_insert(on_board);
        }
    }

    /// The box of a closed group: where the first thing in it is, as wide as the widest.
    fn close(&self, desk: &Desk, key: Key, depth: usize, items: &[Place], setup: &Setup) -> LaidGroup {
        let (document, id) = key;
        let board = &desk.boards[&document];
        let on_board = &self.places;
        let mut holds = items.to_vec();
        // Canvases come first, as their pictures say most, and then as people read.
        let order = |place: &Place| {
            let at = on_board[place];
            (!matches!(place.item, Item::Canvas(_)), at.top() as i32, at.left() as i32, *place)
        };
        holds.sort_by_key(order);
        let rects = || holds.iter().map(|place| on_board[place]);
        let corner = rects().map(|rect| rect.min).reduce(|a, b| a.min(b)).unwrap_or_default();
        let widths = holds.iter().filter(|place| !matches!(place.item, Item::Comment(_))).map(|place| match place.item {
            Item::Node(id) => scale_of(&desk.boards[&place.document].nodes[&id]) * WIDTH,
            _ => on_board[place].width(),
        });
        let wide = widths.reduce(f32::max).unwrap_or(BOX);
        let inside: BTreeSet<Place> = holds.iter().copied().collect();
        let settings = board.groups[&id].shown.iter().filter_map(|shown| {
            let node = board.nodes.get(&shown.node)?;
            let setting =
                board.kinds.get(&node.kind)?.settings_of(node).find(|setting| setting.field.key == shown.setting && setting.is_plain())?;
            Some((Place::node(document, shown.node), setting))
        });
        let settings: Vec<(Place, &'static Setting)> = settings.collect();
        let has_line = |place: Place, dot: &Dot| !settings.iter().any(|(node, setting)| *node == place && setting.field.key == dot.key);
        let crossing = |left: bool| {
            let ends = self.wires.iter().map(|wire| match left {
                true => (wire.to.place, &wire.to.dot, wire.from.place),
                false => (wire.from.place, &wire.from.dot, wire.to.place),
            });
            let out = ends.filter(|(own, dot, other)| inside.contains(own) && !inside.contains(other) && (!left || has_line(*own, dot)));
            // Several wires can go out of one dot.
            out.map(|(own, dot, _)| (own, dot)).collect::<BTreeSet<_>>().len()
        };
        let lines = crossing(true).max(crossing(false));
        let is_moving = setup.moving.is_some_and(|moving| moving.carries_group(key));
        let scale = wide / WIDTH;
        let mut laid = LaidGroup {
            document,
            id,
            at: Rect::NOTHING,
            scale: scale * setup.view.zoom,
            is_closed: true,
            depth,
            settings,
            holds,
            lines,
            is_moving,
        };
        let size = vec2(WIDTH, laid.words_top() + ROW) * scale;
        let aside = setup.moving.filter(|_| is_moving).map_or(Vec2::ZERO, |moving| moving.by);
        laid.at = setup.on_screen(Rect::from_min_size(corner, size), aside);
        laid
    }

    /// The dots of a closed group: one for each wire that leaves it, and for each setting that it shows.
    fn box_dots(&mut self, desk: &Desk, group: &LaidGroup, cards: &BTreeMap<Place, Card>, taken: &BTreeSet<(Place, Dot)>) {
        let inside: BTreeSet<Place> = group.holds.iter().copied().collect();
        let y = |down: f32| group.at.top() + down * group.scale;
        let mut seen: BTreeSet<(Place, Dot, bool)> = BTreeSet::new();
        let mut counts = [0, 0];
        let mut dots = vec![];
        for (n, (node, setting)) in group.settings.iter().enumerate().filter(|(_, (_, setting))| setting.takes().is_some()) {
            let dot = Dot::new(setting.field.key);
            let at = pos2(group.at.left(), y(group.settings_top() + (n as f32 + 0.5) * SETTING - gap::S * 0.5));
            let wired = self.wire_into(*node, &dot).is_some();
            seen.insert((*node, dot.clone(), false));
            dots.push(LaidDot {
                place: *node,
                dot,
                out: false,
                at,
                name: setting.name.into(),
                wired,
                steady: wired,
                on: Some(group.key()),
            });
        }
        for wire in &self.wires {
            let ends = [(wire.to.place, &wire.to.dot, false, wire.from.place), (wire.from.place, &wire.from.dot, true, wire.to.place)];
            for (place, dot, out, other) in ends {
                if !inside.contains(&place) || inside.contains(&other) || !seen.insert((place, dot.clone(), out)) {
                    continue;
                }
                let count = &mut counts[usize::from(out)];
                let at = pos2(if out { group.at.right() } else { group.at.left() }, y(HEAD + gap::S + (*count as f32 + 0.5) * ROW));
                *count += 1;
                let name = dot_name(desk, place, dot, out, cards);
                dots.push(LaidDot { place, dot: dot.clone(), out, at, name, wired: true, steady: true, on: Some(group.key()) });
            }
        }
        // What the group makes as a whole can be used without opening it.
        let is_used: BTreeSet<Place> = taken.iter().map(|(place, _)| *place).collect();
        if counts[1] == 0
            && let Some(place) = group.holds.iter().rev().find(|place| !is_used.contains(place))
            && let Some((dot, name)) = first_out(desk, *place)
        {
            let wired = taken.contains(&(*place, dot.clone()));
            let at = pos2(group.at.right(), y(HEAD * 0.5));
            dots.push(LaidDot { place: *place, dot, out: true, at, name, wired, steady: true, on: Some(group.key()) });
        }
        self.dots.extend(dots);
    }

    /// The dots of a canvas, along its sides.
    fn canvas_dots(&mut self, desk: &Desk, place: Place, at: Rect, taken: &BTreeSet<(Place, Dot)>) {
        let Some(content) = desk.face.get(place) else { return };
        let source = |from: Place| desk.boards.get(&from.document).map_or(String::new(), |board| board.name(from.item));
        let brought = content.receives().into_iter().map(|(dot, from)| (dot, format!("From {}", source(from.place)), true));
        let left: Vec<_> = brought.chain(content.takes().into_iter().map(|free| (free.dot, free.name, false))).collect();
        let right = content.gives().into_iter().map(|given| {
            let wired = taken.contains(&(place, given.dot.clone()));
            (given.dot, given.name, wired)
        });
        for (out, dots) in [(false, left), (true, right.collect())] {
            let apart = DOTS_APART.min(at.height() / dots.len().max(1) as f32);
            let top = at.center().y - apart * (dots.len() as f32 - 1.0) * 0.5;
            let x = if out { at.right() } else { at.left() };
            for (n, (dot, name, wired)) in dots.into_iter().enumerate() {
                let at = pos2(x, top + n as f32 * apart);
                self.dots.push(LaidDot { place, dot, out, at, name, wired, steady: wired, on: None });
            }
        }
    }

    /// The dots of a node, each beside its line.
    fn node_dots(&mut self, place: Place, node: &Node, card: &Card, at: Rect, scale: f32, taken: &BTreeSet<(Place, Dot)>) {
        let Some(kind) = card.kind else { return };
        let is_reroute = kind.key == REROUTE;
        let line = |n: usize| if is_reroute { at.center().y } else { at.top() + (HEAD + gap::S + (n as f32 + 0.5) * ROW) * scale };
        let mut add = |dot: Dot, name: &str, out: bool, y: f32, wired: bool, steady: bool| {
            let x = if out { at.right() } else { at.left() };
            self.dots.push(LaidDot { place, dot, out, at: pos2(x, y), name: name.into(), wired, steady, on: None });
        };
        for (n, (dot, name, wired)) in left_dots(kind, node).into_iter().enumerate() {
            add(dot, name, false, line(n), wired, !is_reroute || wired);
        }
        let is_taken = |key: &str| taken.contains(&(place, Dot::new(key)));
        for (n, gives) in kind.gives_of(node, is_taken).iter().enumerate() {
            let dot = Dot::new(gives.key);
            let wired = taken.contains(&(place, dot.clone()));
            let called = kind.called(node, gives.key).unwrap_or_default();
            let name = if called.is_gone { format!("{} (gone)", called.name) } else { called.name };
            add(dot, &name, true, line(n), wired, !is_reroute || wired);
        }
        for (n, setting) in card.settings.iter().enumerate().filter(|(_, setting)| setting.takes().is_some()) {
            let wired = node.takes.contains_key(setting.field.key);
            let y = at.top() + (card.settings_top() + (n as f32 + 0.5) * SETTING - gap::S * 0.5) * scale;
            add(Dot::new(setting.field.key), setting.name, false, y, wired, wired);
        }
    }

    /// Where a dot is. One that is not drawn, as it is put away or of a newer Kiln, is at the side of its item.
    pub fn dot(&self, place: Place, dot: &Dot, out: bool) -> Option<Pos2> {
        if let Some(n) = self.by_dot.get(&(place, dot.clone(), out)) {
            return Some(self.dots[*n].at);
        }
        let at = self.shown.get(&place)?;
        Some(if out { at.right_center() } else { at.left_center() })
    }

    /// Both ends of a wire. None when one is gone, or when both are put away in the same closed group.
    pub fn ends(&self, wire: &Wire) -> Option<(Pos2, Pos2)> {
        let is_drawn = |place: Place, dot: &Dot, out: bool| self.by_dot.contains_key(&(place, dot.clone(), out));
        let (from, to) = (self.shown.get(&wire.from.place)?, self.shown.get(&wire.to.place)?);
        let same_box = from == to
            && wire.from.place != wire.to.place
            && !is_drawn(wire.from.place, &wire.from.dot, true)
            && !is_drawn(wire.to.place, &wire.to.dot, false);
        if same_box {
            return None;
        }
        Some((self.dot(wire.from.place, &wire.from.dot, true)?, self.dot(wire.to.place, &wire.to.dot, false)?))
    }

    /// The room that everything takes on screen.
    pub fn bounds(&self) -> Option<Rect> {
        self.shown.values().copied().chain(self.groups.iter().map(|group| group.at)).reduce(Rect::union)
    }
}

/// How much larger than usual a node is.
pub(super) fn scale_of(node: &Node) -> f32 {
    node.width.map_or(1.0, |width| width as f32 / WIDTH)
}

/// The dots on the left of a node, but for those of its settings. One that holds many wires has a dot for each, and a free
/// one below them.
fn left_dots(kind: &'static Kind, node: &Node) -> Vec<(Dot, &'static str, bool)> {
    let mut dots = vec![];
    for takes in kind.takes {
        match node.takes.get(takes.key) {
            Some(Took::Many(wires)) => {
                dots.extend(wires.iter().map(|(id, _)| (Dot::of(takes.key, *id), takes.name, true)));
                dots.push((Dot::new(takes.key), takes.name, false));
            }
            took => dots.push((Dot::new(takes.key), takes.name, took.is_some())),
        }
    }
    dots
}

/// Works out what a node shows.
fn card(desk: &Desk, place: Place, node: &Node, state: Option<&State>, taken: &BTreeSet<(Place, Dot)>) -> Card {
    let kind = desk.boards[&place.document].kinds.get(&node.kind);
    let left = kind.map_or(vec![], |kind| left_dots(kind, node));
    let right = kind.map_or(&[][..], |kind| kind.gives_of(node, |key| taken.contains(&(place, Dot::new(key)))));
    let row = |n: usize| Row {
        left: left.get(n).map(|(_, name, _)| Called::new(*name)),
        right: right.get(n).and_then(|gives| kind?.called(node, gives.key)),
    };
    let says = match (kind, state) {
        (None, _) => Some(("Made with a newer Kiln".into(), TEXT_MUTED)),
        (Some(kind), Some(State::Waits)) => Some((kind.wants.into(), TEXT_MUTED)),
        (_, Some(State::Failed(why))) => Some((why.clone(), DANGER)),
        _ => None,
    };
    Card {
        kind,
        rows: (0..left.len().max(right.len())).map(row).collect(),
        picture: if node.folded { 0.0 } else { desk.face.height(place, node) },
        family: kind.map_or(vec![], |kind| desk.boards[&place.document].kinds.family(kind)),
        form: desk.face.form_height(place, node),
        settings: kind.map_or(vec![], |kind| kind.settings_of(node).filter(|setting| setting.is_plain()).collect()),
        says,
    }
}

/// What a dot is called on a closed group, where it stands without its node.
fn dot_name(desk: &Desk, place: Place, dot: &Dot, out: bool, cards: &BTreeMap<Place, Card>) -> String {
    let board = desk.boards.get(&place.document);
    let item = board.map_or(String::new(), |board| board.name(place.item));
    let kind = cards.get(&place).and_then(|card| card.kind);
    let of_node = kind.and_then(|kind| {
        if out {
            return kind.called(board?.nodes.get(&place.item.id())?, &dot.key).map(|called| called.name);
        }
        kind.takes(&dot.key).map(|takes| takes.name).or(kind.setting(&dot.key).map(|setting| setting.name)).map(String::from)
    });
    of_node.map_or(item.clone(), |name| format!("{name} of {item}"))
}

/// The first dot on the right of an item, with its name.
fn first_out(desk: &Desk, place: Place) -> Option<(Dot, String)> {
    match place.item {
        Item::Canvas(_) => desk.face.get(place)?.gives().into_iter().next().map(|given| (given.dot, given.name)),
        Item::Node(id) => {
            let board = &desk.boards[&place.document];
            let node = board.nodes.get(&id)?;
            let kind = board.kinds.get(&node.kind)?;
            let gives = kind.gives.first()?;
            Some((Dot::new(gives.key), kind.called(node, gives.key)?.name))
        }
        Item::Comment(_) | Item::Document(_) => None,
    }
}

/// Whether a document has a frame with its name: one with a single canvas has the name of that.
fn is_framed(board: &Board) -> bool {
    !board.name.is_empty() && board.canvases.len() > 1
}

/// The frame of a document round all that is in it, with its name on top.
fn around_document(at: Rect) -> Rect {
    let at = at.with_min_y(at.top() - NAME).expand(AROUND_DOCUMENT);
    at.with_min_y(at.top() - NAME)
}
