use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod canvas;
pub use canvas::{Card, Choice, HEAD, Habits, Link, Nodes, ROW, Socket, View, WIDTH, show};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NodeGroup {
    pub name: String,
    pub members: Vec<u32>,
    /// Shown as one box in place of its nodes. A graph that offers it draws the box itself; the frame is not drawn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub collapsed: bool,
    /// Its place in `theme::GROUPS`, kept so a group keeps its colour when others come and go. None in groups saved
    /// before there were colours: their place in the list picks one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<u8>,
    /// Where a group made empty stands while nothing is in it: left, top, width and height in the graph's units. Such a
    /// group is kept until it is deleted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home: Option<[i32; 4]>,
    /// The settings of its nodes that its box shows too, in their order there. Those of a node that left it are passed over.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<Shown>,
}

/// A setting of a node that the collapsed group round it shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub node: u32,
    pub set: Setting,
}

/// Which setting of a node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Setting {
    /// By its place among the node's settings.
    Nth(u8),
    /// By its key in the form of the node's filter or correction, which stays when its words change.
    Key(String),
}

impl NodeGroup {
    /// Whether it stays in the list: one made empty holds its slot, so it has a member too.
    pub fn stays(&self) -> bool {
        !self.members.is_empty()
    }

    /// Its members without the slots: what there is in it.
    pub fn things(&self) -> impl Iterator<Item = u32> + '_ {
        self.members.iter().copied().filter(|m| m & SLOT == 0)
    }

    /// Whether there is nothing in it, though there may be empty groups.
    pub fn is_empty(&self) -> bool {
        self.things().next().is_none()
    }

    /// Whether dragging `held` moves the group itself rather than taking things out of it: all of it is held, and it was
    /// taken by its title or holds several.
    pub fn moves_whole(&self, held: &BTreeSet<u32>, by_title: bool) -> bool {
        if self.is_empty() {
            return by_title && self.members.iter().all(|m| held.contains(m));
        }
        self.things().all(|m| held.contains(&m)) && (by_title || self.things().count() > 1)
    }
}

/// Marks the member a group made empty holds for good. It stands for the room at the group's `home`, so that such a
/// group nests and is dragged as any other does.
pub const SLOT: u32 = 1 << 30;

/// The group `slot` was made for: the smallest made-empty one that has it.
pub fn owner(groups: &[NodeGroup], slot: u32) -> Option<usize> {
    let has = |k: &usize| groups[*k].home.is_some() && groups[*k].members.contains(&slot);
    (0..groups.len()).rev().filter(has).min_by_key(|k| groups[*k].members.len())
}

/// Whether dragging `held` takes `g` along: it, or a group round it, moves whole.
pub fn carried(groups: &[NodeGroup], g: &NodeGroup, held: &BTreeSet<u32>, by_title: bool) -> bool {
    groups.iter().any(|w| w.moves_whole(held, by_title) && g.members.iter().all(|m| w.members.contains(m)))
}

/// Takes the group at `k` apart. What is in it stays where it is; a slot of its own goes with it.
pub fn ungroup(groups: &mut Vec<NodeGroup>, k: usize) {
    let own: Vec<u32> = groups[k].members.iter().copied().filter(|m| m & SLOT != 0 && owner(groups, *m) == Some(k)).collect();
    groups.remove(k);
    for g in groups.iter_mut() {
        g.members.retain(|m| !own.contains(m));
    }
    groups.retain(NodeGroup::stays);
}

fn next_group(groups: &[NodeGroup], members: Vec<u32>, home: Option<[i32; 4]>) -> NodeGroup {
    let colours = crate::theme::GROUPS.len() as u8;
    let used = |c: u8| groups.iter().enumerate().any(|(i, g)| g.colour.unwrap_or(i as u8 % colours) == c);
    let colour = Some((0..colours).find(|c| !used(*c)).unwrap_or(groups.len() as u8 % colours));
    let taken = |name: &str| groups.iter().any(|g| g.name == name);
    let name = crate::util::text::free_name(groups.len() + 1, |n| format!("Group {n}"), taken);
    NodeGroup { name, members, collapsed: false, colour, home, shown: vec![] }
}

/// A group with nothing in it yet, standing at `home`; its place in the list. `number` is one no group has had, so that
/// undoing a deletion never gives two groups one slot.
pub fn add_empty(groups: &mut Vec<NodeGroup>, number: u32, home: [i32; 4]) -> usize {
    groups.push(next_group(groups, vec![SLOT | number], Some(home)));
    groups.len() - 1
}

/// Makes the group at `k` one that stays at `home` when it loses the last thing in it, as one made empty does. `number`
/// is as for `add_empty`.
pub fn make_lasting(groups: &mut [NodeGroup], k: usize, number: u32, home: [i32; 4]) {
    let round: Vec<usize> = (0..groups.len()).filter(|&o| o == k || inside(groups, k, o)).collect();
    for o in round {
        groups[o].members.push(SLOT | number);
    }
    groups[k].home = Some(home);
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub groups: Vec<NodeGroup>,
    pub bends: BTreeMap<String, Vec<[f32; 2]>>,
}

pub fn link_key(from: u32, out: usize, to: u32, input: usize) -> String {
    format!("{from}.{out}>{to}.{input}")
}

impl Layout {
    pub fn forget(&mut self, id: u32) {
        forget_member(&mut self.groups, id);
        let a = format!("{id}.");
        let b = format!(">{id}.");
        self.bends.retain(|k, _| !k.starts_with(&a) && !k.contains(&b));
    }
    pub fn keep_links(&mut self, live: &BTreeSet<String>) {
        self.bends.retain(|k, v| live.contains(k) && !v.is_empty());
    }
    pub fn group(&mut self, members: &BTreeSet<u32>) -> Option<usize> {
        group(&mut self.groups, members)
    }
}

/// Groups nest: a group's members include those of the groups inside it, and two groups are either apart or one inside
/// the other. Of two with the same members the later one is inside. Whether `inner` is inside `outer`.
pub fn inside(groups: &[NodeGroup], inner: usize, outer: usize) -> bool {
    let (a, b) = (&groups[inner].members, &groups[outer].members);
    inner != outer && a.iter().all(|m| b.contains(m)) && (a.len() < b.len() || inner > outer)
}

/// How many levels of groups lie in the group at `k`.
fn height(groups: &[NodeGroup], k: usize) -> usize {
    (0..groups.len()).filter(|&c| inside(groups, c, k)).map(|c| 1 + height(groups, c)).max().unwrap_or(0)
}

/// Whether the group at `k` is put away in a collapsed group round it.
pub fn hidden(groups: &[NodeGroup], k: usize) -> bool {
    (0..groups.len()).any(|o| groups[o].collapsed && inside(groups, k, o))
}

/// Puts `members` in a new group and gives its place in the list. Groups wholly among them go inside it, and it goes
/// inside a group that holds them all; a group that has only some of them lets those go. Members that are a group
/// already give that one.
pub fn group(groups: &mut Vec<NodeGroup>, members: &BTreeSet<u32>) -> Option<usize> {
    if members.is_empty() {
        return None;
    }
    let same = |g: &NodeGroup| !g.is_empty() && g.things().count() == members.len() && g.things().all(|m| members.contains(&m));
    if let Some(k) = groups.iter().position(same) {
        return Some(k);
    }
    // The slots of what goes inside come along, or the two would only overlap.
    let mut all = members.clone();
    for g in groups.iter() {
        if !g.is_empty() && g.things().all(|m| members.contains(&m)) {
            all.extend(g.members.iter().copied());
        }
    }
    for g in groups.iter_mut() {
        let within = g.members.iter().all(|m| all.contains(m));
        let holds = all.iter().all(|m| g.members.contains(m));
        if !within && !holds {
            g.members.retain(|m| !all.contains(m));
        }
    }
    groups.retain(NodeGroup::stays);
    groups.push(next_group(groups, all.into_iter().collect(), None));
    Some(groups.len() - 1)
}

/// Takes a node that is gone out of its groups.
pub fn forget_member(groups: &mut Vec<NodeGroup>, id: u32) {
    for g in groups.iter_mut() {
        g.members.retain(|m| *m != id);
        g.shown.retain(|s| s.node != id);
    }
    groups.retain(NodeGroup::stays);
}

/// Puts `moved` in the group at `target` and those round it, and takes it out of the others, as dragging it there does;
/// true when something changed. A group that moved whole (`NodeGroup::moves_whole`) keeps its members.
pub fn drop_into(groups: &mut Vec<NodeGroup>, moved: &BTreeSet<u32>, target: Option<usize>, by_title: bool) -> bool {
    let before = groups.clone();
    // A group that moves whole brings its slots along.
    let mut all = moved.clone();
    for g in before.iter().filter(|g| g.moves_whole(moved, by_title)) {
        all.extend(g.members.iter().copied());
    }
    for (k, g) in groups.iter_mut().enumerate() {
        if carried(&before, &before[k], moved, by_title) {
            continue;
        }
        if target.is_some_and(|t| t == k || inside(&before, t, k)) {
            g.members.extend(all.iter().filter(|m| !before[k].members.contains(m)));
        } else {
            g.members.retain(|m| !all.contains(m));
        }
    }
    groups.retain(NodeGroup::stays);
    *groups != before
}

#[derive(Default, Clone)]
enum Hold {
    #[default]
    None,
    Marquee(Pos2),
    /// A wire of a flow graph pressed on: once dragged it gets the bend `at` of `key`, which then follows the pointer.
    Wire {
        key: String,
        at: usize,
        placed: bool,
    },
}

#[derive(Default)]
pub struct Picks {
    pub set: BTreeSet<u32>,
    hold: Hold,
    renaming: Option<(Vec<u32>, String, Option<u8>)>,
}

impl Picks {
    pub fn click(&mut self, id: u32, add: bool) {
        if add {
            if !self.set.remove(&id) {
                self.set.insert(id);
            }
        } else if !self.set.contains(&id) {
            self.set = BTreeSet::from([id]);
        }
    }
    pub fn moving(&self, id: u32) -> Vec<u32> {
        if self.set.contains(&id) && self.set.len() > 1 { self.set.iter().copied().collect() } else { vec![id] }
    }
    fn boxing(&self) -> bool {
        matches!(self.hold, Hold::Marquee(_))
    }
    /// Drops what was being dragged or renamed, for another graph in the same view.
    pub fn let_go(&mut self) {
        self.hold = Hold::None;
        self.renaming = None;
    }
    /// Opens the name of a group for writing.
    pub fn rename(&mut self, group: usize, groups: &[NodeGroup]) {
        let g = &groups[group];
        self.renaming = Some((g.members.clone(), g.name.clone(), g.colour));
    }
    /// A group's name is being written, so Esc is its own.
    pub fn renaming(&self) -> bool {
        self.renaming.is_some()
    }
}

pub struct Wire {
    pub key: String,
    pub a: Pos2,
    pub b: Pos2,
    pub stroke: Stroke,
    /// The bends that take it round the cards in its way (`round`). Bends of the user's own come first.
    pub round: Vec<[f32; 2]>,
}

fn bends_of<'a>(layout: &'a Layout, w: &'a Wire) -> &'a [[f32; 2]] {
    layout.bends.get(&w.key).filter(|b| !b.is_empty()).unwrap_or(&w.round)
}

/// The room between a card and a wire that goes round it.
const ROUND_ROOM: f32 = 18.0;
/// A wire is looked at this often along its way, which is less than the height of the smallest card.
const ROUND_STEP: f32 = 12.0;
/// How many more cards in a row a wire may meet on its way round before it goes straight after all.
const ROUND_TRIES: usize = 6;

/// The cards a wire passes behind, as one block.
fn behind(a: Pos2, bends: &[[f32; 2]], b: Pos2, cards: &[Rect]) -> Option<Rect> {
    let way = reach(a, bends, b);
    let near: Vec<Rect> = cards.iter().copied().filter(|c| c.intersects(way)).collect();
    if near.is_empty() {
        return None;
    }
    let mut block: Option<Rect> = None;
    for pair in path(a, bends, b).windows(2) {
        let steps = (pair[0].distance(pair[1]) / ROUND_STEP).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let p = pair[0].lerp(pair[1], k as f32 / steps as f32);
            for c in near.iter().filter(|c| c.contains(p)) {
                block = Some(block.map_or(*c, |b| b.union(*c)));
            }
        }
    }
    block
}

/// The bends that take a wire over or under the `cards` between its ends, whichever is nearer, so that it never runs
/// behind one. None when its way is free, or when there is no way round.
fn round(a: Pos2, b: Pos2, cards: &[Rect]) -> Vec<[f32; 2]> {
    let Some(first) = behind(a, &[], b, cards) else { return vec![] };
    let middle = (a.y + b.y) * 0.5;
    let way = |over: bool| {
        let mut block = first;
        for _ in 0..ROUND_TRIES {
            let y = if over { block.top() - ROUND_ROOM } else { block.bottom() + ROUND_ROOM };
            let mut bends = vec![[block.left(), y], [block.right(), y]];
            if b.x < a.x {
                bends.reverse();
            }
            let Some(more) = behind(a, &bends, b, cards) else { return Some(((y - middle).abs(), bends)) };
            let all = block.union(more);
            if all == block {
                return None;
            }
            block = all;
        }
        None
    };
    [way(true), way(false)].into_iter().flatten().min_by(|x, y| x.0.total_cmp(&y.0)).map(|w| w.1).unwrap_or_default()
}

/// How far a wire runs straight out of a socket at least.
const REACH: f32 = 40.0;

fn cubic(a: Pos2, b: Pos2) -> [Pos2; 4] {
    cubic_between(a, vec2(1.0, 0.0), b, vec2(-1.0, 0.0), REACH)
}

/// A wire that leaves `a` towards `out` and reaches `b` from the side `into` points to.
fn cubic_between(a: Pos2, out: Vec2, b: Pos2, into: Vec2, least: f32) -> [Pos2; 4] {
    let reach = ((b - a).dot(out).abs() * 0.5).max(least);
    [a, a + out * reach, b + into * reach, b]
}

/// The way of a wire between sockets that face any way (`path` is for ones that face right and left): `out` and `into`
/// point away from what the wire joins.
pub fn path_between(a: Pos2, out: Vec2, b: Pos2, into: Vec2) -> Vec<Pos2> {
    let mut points = vec![];
    // Close sockets keep a short wire from looping.
    sample(cubic_between(a, out, b, into, REACH.min(a.distance(b) * 0.5)), &mut points);
    points
}

/// How far `p` is from a wire's way.
pub fn distance(way: &[Pos2], p: Pos2) -> f32 {
    way.windows(2).map(|s| crate::ui::egui_util::seg_dist(p, s[0], s[1])).fold(f32::MAX, f32::min)
}

fn sample(c: [Pos2; 4], out: &mut Vec<Pos2>) {
    for k in 0..=16 {
        let t = k as f32 / 16.0;
        let u = 1.0 - t;
        let p = c[0].to_vec2() * (u * u * u)
            + c[1].to_vec2() * (3.0 * u * u * t)
            + c[2].to_vec2() * (3.0 * u * t * t)
            + c[3].to_vec2() * (t * t * t);
        out.push(p.to_pos2());
    }
}

pub fn path(a: Pos2, bends: &[[f32; 2]], b: Pos2) -> Vec<Pos2> {
    let mut stops = vec![a];
    stops.extend(bends.iter().map(|p| pos2(p[0], p[1])));
    stops.push(b);
    let mut out = vec![];
    for w in stops.windows(2) {
        sample(cubic(w[0], w[1]), &mut out);
    }
    out
}

/// Where a wire can be on the canvas, its curves included.
fn reach(a: Pos2, bends: &[[f32; 2]], b: Pos2) -> Rect {
    let mut all = Rect::from_two_pos(a, b);
    for p in bends {
        all.extend_with(pos2(p[0], p[1]));
    }
    // `cubic` leaves and enters sideways, at most this far.
    all.expand2(vec2((all.width() * 0.5).max(40.0), 8.0))
}

/// Draws the wires that are in view, and says how many those are.
fn draw_wires(ui: &Ui, layout: &Layout, wires: &[Wire]) -> usize {
    let painter = ui.painter();
    let area = ui.clip_rect();
    let mut drawn = 0;
    for w in wires {
        let bends = bends_of(layout, w);
        if !area.intersects(reach(w.a, bends, w.b)) {
            continue;
        }
        drawn += 1;
        painter.add(Shape::line(path(w.a, bends, w.b), w.stroke));
        for p in layout.bends.get(&w.key).into_iter().flatten() {
            painter.circle(pos2(p[0], p[1]), 4.5, crate::theme::BAR, Stroke::new(2.0, w.stroke.color));
        }
    }
    drawn
}

/// The user's bends of a wire, to add one to. A wire that went round a card by itself keeps that way.
fn own_bends<'a>(layout: &'a mut Layout, key: &str, wires: &[Wire]) -> &'a mut Vec<[f32; 2]> {
    let list = layout.bends.entry(key.to_string()).or_default();
    if list.is_empty()
        && let Some(w) = wires.iter().find(|w| w.key == key)
    {
        list.clone_from(&w.round);
    }
    list
}

/// The wire closest to `p`: its distance, its place in `wires`, and which stretch between two bends.
fn nearest(layout: &Layout, wires: &[Wire], p: Pos2) -> Option<(f32, usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    for (wi, w) in wires.iter().enumerate() {
        let bends = bends_of(layout, w);
        let mut stops = vec![w.a];
        stops.extend(bends.iter().map(|b| pos2(b[0], b[1])));
        stops.push(w.b);
        for (si, pair) in stops.windows(2).enumerate() {
            let mut pts = vec![];
            sample(cubic(pair[0], pair[1]), &mut pts);
            let d = distance(&pts, p);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, wi, si));
            }
        }
    }
    best
}

/// The frame of the group at `k`, roomier the more levels lie in it. `scale` sizes its room and title, for a board that
/// zooms without a layer of its own.
pub fn frame_rect(groups: &[NodeGroup], k: usize, scale: f32, rect_of: &dyn Fn(&NodeGroup, u32) -> Option<Rect>) -> Option<Rect> {
    let g = &groups[k];
    if g.collapsed || hidden(groups, k) {
        return None;
    }
    let mut r = Rect::NOTHING;
    for m in &g.members {
        if let Some(x) = rect_of(g, *m) {
            r = r.union(x);
        }
    }
    let levels = height(groups, k) as f32;
    let side = 16.0 + 14.0 * levels;
    r.is_positive().then(|| Rect::from_min_max(r.min - vec2(side, 40.0 + 34.0 * levels) * scale, r.max + vec2(side, side) * scale))
}

/// How tall a group's title is, how big its dot is, and how far in the dot and the name stand, at scale 1.
const TITLE_H: f32 = 28.0;
pub const TITLE_DOT: f32 = 5.0;
const TITLE_DOT_AT: f32 = 14.0;
pub const TITLE_NAME_AT: f32 = 26.0;

fn title_of(r: Rect, scale: f32) -> Rect {
    Rect::from_min_size(r.min, vec2(r.width(), TITLE_H * scale))
}

/// The part of a group's frame that moves and renames it, where `rect_of` says its nodes are.
pub fn frame_title(groups: &[NodeGroup], k: usize, scale: f32, rect_of: &dyn Fn(&NodeGroup, u32) -> Option<Rect>) -> Option<Rect> {
    frame_rect(groups, k, scale, rect_of).map(|r| title_of(r, scale))
}

/// The corners of a group's frame, and of what outlines it.
pub const ROUND: f32 = 14.0;

pub fn colour_of(groups: &[NodeGroup], k: usize) -> Color32 {
    let at = groups[k].colour.map_or(k, usize::from);
    crate::theme::GROUPS[at % crate::theme::GROUPS.len()]
}

/// What a frame is filled with, for what has to cover something in a frame without showing on it.
pub fn title_ground(groups: &[NodeGroup], k: usize) -> Color32 {
    crate::theme::DOCK.lerp_to_gamma(colour_of(groups, k), FILL as f32 / 255.0)
}

const FILL: u8 = 24;

/// A group's dot and name in its title, over what may lie on the frame.
pub fn draw_title(painter: &egui::Painter, groups: &[NodeGroup], k: usize, scale: f32, rect_of: &dyn Fn(&NodeGroup, u32) -> Option<Rect>) {
    let Some(t) = frame_title(groups, k, scale, rect_of) else { return };
    let painter = painter.with_clip_rect(t.intersect(painter.clip_rect()));
    painter.circle_filled(t.left_center() + vec2(TITLE_DOT_AT, 0.0) * scale, TITLE_DOT * scale, colour_of(groups, k));
    painter.text(
        t.left_center() + vec2(TITLE_NAME_AT * scale, 0.0),
        Align2::LEFT_CENTER,
        &groups[k].name,
        FontId::proportional(crate::theme::text::BODY * scale),
        crate::theme::TEXT,
    );
}

/// The frames of the groups, those round others first; drawn before what stands in them.
pub fn draw_frames(painter: &egui::Painter, groups: &[NodeGroup], scale: f32, rect_of: &dyn Fn(&NodeGroup, u32) -> Option<Rect>) {
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(height(groups, k)));
    for k in order {
        let Some(r) = frame_rect(groups, k, scale, rect_of) else { continue };
        let tint = colour_of(groups, k);
        let [red, green, blue, _] = tint.to_array();
        painter.rect_filled(r, ROUND * scale, Color32::from_rgba_unmultiplied(red, green, blue, FILL));
        painter.rect_stroke(
            r,
            ROUND * scale,
            Stroke::new(1.5, Color32::from_rgba_unmultiplied(red, green, blue, 165)),
            egui::StrokeKind::Inside,
        );
        draw_title(painter, groups, k, scale, rect_of);
    }
}

#[derive(Default)]
struct Outcome {
    /// A group dragged by its title: its nodes, and how far.
    moves: Option<(Vec<u32>, Vec2)>,
    changed: bool,
    over: bool,
    /// The wire a double click cut (flow graphs).
    cut: Option<usize>,
    /// A click on a wire, which has to do what a click on the empty canvas does.
    clicked: bool,
    secondary_clicked: bool,
}

/// How the wires of this graph answer the pointer.
struct Touch {
    /// See `Habits::flow`.
    flow: bool,
    /// The pointer is on a socket, which goes before the wire under it.
    on_socket: bool,
    /// Graph units per point on screen, so a zoomed-out wire stays easy to hit.
    ease: f32,
}

/// What happened to the group frames.
#[derive(Default)]
pub struct Frames {
    /// A group dragged by its title: its nodes, and how far since the last frame.
    pub moves: Option<(Vec<u32>, Vec2)>,
    /// A group was renamed or taken apart.
    pub changed: bool,
    pub over: bool,
    /// The group `moves` is of, which an empty one can't be told by.
    pub moved: Option<usize>,
}

/// The titles of the groups: drag to move, double-click to rename, right-click for more. `rows` adds rows of the graph's
/// own to that menu.
pub fn group_frames(
    ui: &mut Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    area: Rect,
    groups: &mut Vec<NodeGroup>,
    picks: &mut Picks,
    rect_of: &dyn Fn(&NodeGroup, u32) -> Option<Rect>,
    scale: f32,
    collapses: &dyn Fn(&NodeGroup) -> bool,
    rows: &mut dyn FnMut(&mut Ui, &NodeGroup),
) -> Frames {
    let mut out = Frames::default();
    let mut drop_group = None;
    // A name whose field is no longer shown (scrolled away, group changed) is let go.
    let shown = |k: usize| frame_title(groups, k, scale, rect_of).is_some_and(|t| t.intersects(area));
    if picks.renaming.as_ref().is_some_and(|r| !(0..groups.len()).any(|k| groups[k].members == r.0 && groups[k].colour == r.2 && shown(k)))
    {
        picks.renaming = None;
    }
    // Those round others first, so the title of one inside takes the pointer.
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(height(groups, k)));
    // Of two groups with the same members, one name is written at a time.
    let writes = picks.renaming.as_ref().and_then(|r| groups.iter().position(|g| g.members == r.0 && g.colour == r.2));
    for k in order {
        let Some(t) = frame_title(groups, k, scale, rect_of) else { continue };
        let s = t.intersect(area);
        if !s.is_positive() {
            continue;
        }
        if let Some((_, name, _)) = picks.renaming.as_mut().filter(|_| writes == Some(k)) {
            let edit =
                ui.put(s.shrink2(vec2(6.0, 3.0)), crate::theme::kit::TextEdit::singleline(name).id(Id::unique((salt, "group_name", k))));
            // Asked before the focus is: a field given it back never says that it lost it.
            let done = edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !done {
                edit.request_focus();
            } else {
                let name = name.trim().to_string();
                if !crate::theme::esc_pressed(ui.ctx()) && !name.is_empty() && groups[k].name != name {
                    groups[k].name = name;
                    out.changed = true;
                }
                picks.renaming = None;
            }
            continue;
        }
        let r = ui
            .interact(s, Id::unique((salt, "group", k)), Sense::click_and_drag())
            .on_hover_text("Drag to move the group. Double-click to rename. Right-click for more");
        out.over |= r.hovered();
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if r.dragged() {
            out.moves = Some((groups[k].members.clone(), r.drag_delta()));
            out.moved = Some(k);
        }
        if r.double_clicked() {
            picks.rename(k, groups);
        }
        if r.clicked() {
            picks.set = groups[k].members.iter().copied().collect();
        }
        crate::ui::menu::right_click(&r, |ui| {
            if crate::ui::menu::item(ui, "rename", "Rename").clicked() {
                picks.rename(k, groups);
                ui.close();
            }
            let filled = !groups[k].is_empty();
            let select = crate::ui::menu::item_if(ui, filled, "select_all", "Select all in it");
            if select.on_disabled_hover_text("The group is empty").clicked() {
                picks.set = groups[k].members.iter().copied().collect();
                ui.close();
            }
            if collapses(&groups[k])
                && crate::ui::menu::item(ui, "collapse", "Collapse").on_hover_text("One box in place of what is in it").clicked()
            {
                groups[k].collapsed = true;
                out.changed = true;
                ui.close();
            }
            rows(ui, &groups[k]);
            let (icon, words, tip) = match groups[k].is_empty() {
                true => ("delete", "Delete group", "The empty group goes"),
                false => ("ungroup", "Ungroup", "What is in it stays; only the group goes"),
            };
            if crate::ui::menu::item(ui, icon, words).on_hover_text(tip).clicked() {
                drop_group = Some(k);
                ui.close();
            }
        });
    }
    if let Some(k) = drop_group {
        ungroup(groups, k);
        out.changed = true;
    }
    out
}

fn interact(
    ui: &mut Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    area: Rect,
    pointer: Option<Pos2>,
    layout: &mut Layout,
    picks: &mut Picks,
    wires: &[Wire],
    rects: &[(u32, Rect)],
    touch: &Touch,
) -> Outcome {
    let mut out = Outcome::default();
    let rect_of = |_: &NodeGroup, id: u32| rects.iter().find(|r| r.0 == id).map(|r| r.1);
    let over_node = pointer.is_some_and(|p| rects.iter().any(|(_, r)| r.contains(p)));
    let on_title = pointer
        .is_some_and(|p| (0..layout.groups.len()).any(|k| frame_title(&layout.groups, k, 1.0, &rect_of).is_some_and(|t| t.contains(p))));
    let frames = group_frames(ui, salt, area, &mut layout.groups, picks, &rect_of, 1.0, &|_| false, &mut |_, _| {});
    out.over |= frames.over;
    out.changed |= frames.changed;
    out.moves = frames.moves;
    let mut remove_bend = None;
    for w in wires {
        let Some(list) = layout.bends.get(&w.key).cloned() else { continue };
        for (i, p) in list.iter().enumerate() {
            let s = pos2(p[0], p[1]);
            let r = ui.interact(
                Rect::from_center_size(s, vec2(14.0, 14.0)).intersect(area),
                Id::unique((salt, "bend", &w.key, i)),
                Sense::click_and_drag(),
            );
            out.over |= r.hovered();
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
            if r.dragged()
                && let Some(wp) = r.interact_pointer_pos()
            {
                if let Some(b) = layout.bends.get_mut(&w.key).and_then(|v| v.get_mut(i)) {
                    *b = [wp.x.round(), wp.y.round()];
                    out.changed = true;
                }
            }
            if r.double_clicked() || r.secondary_clicked() {
                remove_bend = Some((w.key.clone(), i));
            }
        }
    }
    if let Some((k, i)) = remove_bend
        && let Some(v) = layout.bends.get_mut(&k)
    {
        v.remove(i);
        if v.is_empty() {
            layout.bends.remove(&k);
        }
        out.changed = true;
    }
    if !over_node
        && !out.over
        && ui.rect_contains_pointer(area)
        && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary))
        && let Some(wp) = pointer.filter(|p| area.contains(*p))
    {
        if let Some((_, wi, si)) = nearest(layout, wires, wp).filter(|b| b.0 <= 10.0) {
            if touch.flow {
                out.cut = Some(wi);
            } else {
                own_bends(layout, &wires[wi].key, wires).insert(si, [wp.x.round(), wp.y.round()]);
                out.changed = true;
            }
        }
    }
    let shift = ui.input(|i| i.modifiers.shift);
    if touch.flow {
        let free = !shift && !over_node && !on_title && !touch.on_socket && !picks.boxing();
        drag_wire(ui, salt, area, pointer.filter(|p| free && area.contains(*p)), layout, picks, wires, touch, &mut out);
    }
    // In a flow graph Shift+click picks one more node, so the box leaves the nodes alone.
    if (shift && !(touch.flow && over_node)) || picks.boxing() {
        let r = ui.interact(area, Id::unique((salt, "marquee")), Sense::drag());
        if r.drag_started()
            && !over_node
            && let Some(p) = crate::ui::pointer::drag_start(&r)
        {
            picks.hold = Hold::Marquee(p);
        }
        if let (Hold::Marquee(from), Some(p)) = (picks.hold.clone(), pointer) {
            let s = Rect::from_two_pos(from, p);
            ui.painter().rect(
                s,
                2.0,
                crate::theme::a(crate::theme::ACCENT, 24),
                Stroke::new(1.0, crate::theme::ACCENT),
                egui::StrokeKind::Inside,
            );
            if r.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                let w = Rect::from_two_pos(from, p);
                if !shift {
                    picks.set.clear();
                }
                picks.set.extend(rects.iter().filter(|(_, r)| w.intersects(*r)).map(|(id, _)| *id));
                picks.hold = Hold::None;
            }
            ui.ctx().request_repaint();
        }
    }
    // A flow graph fills its module, so its keys work wherever the pointer is.
    let hears = !ui.ctx().egui_wants_keyboard_input() && (touch.flow || ui.rect_contains_pointer(area));
    if hears && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::G)) {
        if let Some(k) = layout.group(&picks.set) {
            picks.rename(k, &layout.groups);
            out.changed = true;
        }
    }
    if hears && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
        picks.set = rects.iter().map(|r| r.0).collect();
    }
    out
}

/// Where the pointer is, in the graph.
fn pointer_in(ui: &Ui) -> Option<Pos2> {
    // egui forgets a transform that changes nothing.
    let to_graph = ui.ctx().layer_transform_from_global(ui.layer_id()).unwrap_or(egui::emath::TSTransform::IDENTITY);
    ui.input(|i| crate::ui::pointer::at_or_released(&i.pointer)).map(|p| to_graph * p)
}

/// A flow graph's wire takes a bend where it is dragged. `pointer` is there only where a wire may be taken.
#[allow(clippy::too_many_arguments)]
fn drag_wire(
    ui: &mut Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    area: Rect,
    pointer: Option<Pos2>,
    layout: &mut Layout,
    picks: &mut Picks,
    wires: &[Wire],
    touch: &Touch,
    out: &mut Outcome,
) {
    let held = matches!(picks.hold, Hold::Wire { .. });
    let on_bend =
        |p: Pos2| wires.iter().filter_map(|w| layout.bends.get(&w.key)).flatten().any(|b| pos2(b[0], b[1]).distance(p) < 9.0 * touch.ease);
    let near = pointer.filter(|p| !held && !on_bend(*p)).and_then(|p| nearest(layout, wires, p)).filter(|n| n.0 <= 7.0 * touch.ease);
    // A held wire follows the pointer over nodes and off the canvas too.
    let anywhere = pointer_in(ui).filter(|_| held);
    let Some(at) = anywhere.or(pointer.filter(|_| near.is_some())) else { return };
    // It follows the pointer, so the wire keeps the drag wherever it goes.
    let spot = Rect::from_center_size(at, Vec2::splat(14.0 * touch.ease));
    let spot = if held { spot } else { spot.intersect(area) };
    let r = ui.interact(spot, Id::unique((salt, "wire")), Sense::click_and_drag());
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
    }
    out.clicked |= r.clicked();
    out.secondary_clicked |= r.secondary_clicked();
    let (down, dragging) = ui.input(|i| (i.pointer.primary_down(), i.pointer.is_decidedly_dragging()));
    if let Some((_, wi, si)) = near
        && down
        && r.is_pointer_button_down_on()
    {
        picks.hold = Hold::Wire { key: wires[wi].key.clone(), at: si, placed: false };
    }
    let mut done = false;
    if let Hold::Wire { key, at: bend, placed } = &mut picks.hold {
        let spot = [at.x.round(), at.y.round()];
        if dragging && !*placed {
            let list = own_bends(layout, key, wires);
            *bend = (*bend).min(list.len());
            list.insert(*bend, spot);
            *placed = true;
            out.changed = true;
        } else if *placed && let Some(b) = layout.bends.get_mut(key).and_then(|l| l.get_mut(*bend)).filter(|b| **b != spot) {
            *b = spot;
            out.changed = true;
        }
        done = !down;
    }
    if done {
        picks.hold = Hold::None;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/nodekit/tests.rs"]
mod tests;
