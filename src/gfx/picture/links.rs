//! What is joined on the board: arrows from canvas to canvas give a booklet's pages in reading order, or bring one canvas
//! into another as a layer; arrows from a canvas to a node feed the node its picture, and arrows between nodes pass on
//! what they made. Only the rules; the dots are in dots.rs, drawing and dragging in links_ui.rs, and what a node works
//! out is in nodes.rs.
use super::dots::{Carries, Dot};
use super::nodes::{Kind, Node};
use crate::gfx::booklet::pages::Role;
use crate::ui::nodekit::{self, NodeGroup};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Marks a canvas among a group's members: node and canvas numbers would clash without it.
pub const CANVAS: u32 = 1 << 31;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Canvas(u32),
    Node(u32),
}

impl End {
    /// What it is called among the members of a group.
    pub fn member(self) -> u32 {
        match self {
            End::Canvas(id) => id | CANVAS,
            End::Node(id) => id,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Arrow {
    pub from: End,
    pub to: End,
    /// The dot it leaves from.
    #[serde(default, skip_serializing_if = "Dot::is_main")]
    pub out: Dot,
    /// The dot it goes into: for a picture that goes into a canvas, the layer it is there.
    #[serde(default, skip_serializing_if = "Dot::is_main")]
    pub into: Dot,
    /// The picture is only shown in the canvas it goes into, and never passed on or exported.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guide: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Links {
    pub arrows: Vec<Arrow>,
    /// Canvases that are something else than a page.
    pub roles: BTreeMap<u32, Role>,
    pub nodes: Vec<Node>,
    /// The number of the next node. Never one that was used: an undo step may still bring that node back.
    next_node: u32,
    /// The booklets read from right to left, as manga does.
    pub right_to_left: bool,
    /// Titled frames round nodes, as the node graphs have them, and round canvases (marked `CANVAS`).
    pub groups: Vec<NodeGroup>,
}

/// Which side of a canvas or node a dot is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Way {
    /// Out of it: from a canvas to its next page, from a node to another one.
    Out,
    /// Into it: from the page before, or what feeds a node.
    In,
    /// Out of a canvas to a node, from the dots below the pin that says which page is next.
    Give,
}

impl Way {
    /// The arrow points away from where it is pulled.
    pub fn goes_out(self) -> bool {
        self != Way::In
    }
}

impl Arrow {
    /// Between the first dots of both.
    pub fn new(from: End, to: End) -> Arrow {
        Arrow { from, to, out: Dot::Main, into: Dot::Main, guide: false }
    }
    /// It says which page comes next, or which booklet a node takes, and carries no picture.
    pub fn is_page(&self) -> bool {
        self.into == Dot::Page || (matches!((self.from, self.to), (End::Canvas(_), End::Canvas(_))) && self.into == Dot::Main)
    }
    /// The side it leaves from.
    pub fn leaves(&self) -> Way {
        if matches!(self.from, End::Canvas(_)) && !self.is_page() { Way::Give } else { Way::Out }
    }
}

impl Links {
    /// Each page and the one after it.
    fn pages(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.arrows.iter().filter(|a| a.is_page()).filter_map(|a| match (a.from, a.to) {
            (End::Canvas(from), End::Canvas(to)) => Some((from, to)),
            _ => None,
        })
    }
    pub fn next(&self, canvas: u32) -> Option<u32> {
        self.pages().find_map(|(from, to)| (from == canvas).then_some(to))
    }
    pub fn previous(&self, canvas: u32) -> Option<u32> {
        self.pages().find_map(|(from, to)| (to == canvas).then_some(from))
    }
    /// The canvases joined with `canvas`, itself among them, in reading order.
    pub fn chain(&self, canvas: u32) -> Vec<u32> {
        let first = std::iter::successors(Some(canvas), |c| self.previous(*c)).last().unwrap_or(canvas);
        std::iter::successors(Some(first), |c| self.next(*c)).collect()
    }
    pub fn role(&self, canvas: u32) -> Role {
        self.roles.get(&canvas).copied().unwrap_or_default()
    }
    /// A booklet has one front cover and one back cover, so the canvas that had the role becomes a page.
    pub fn set_role(&mut self, canvas: u32, role: Role) {
        if matches!(role, Role::Cover | Role::BackCover) {
            for other in self.chain(canvas) {
                if self.role(other) == role {
                    self.roles.remove(&other);
                }
            }
        }
        if role == Role::Page {
            self.roles.remove(&canvas);
        } else {
            self.roles.insert(canvas, role);
        }
    }
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
    /// Whether pictures go out of `canvas` and none come in: what is on the board begins there.
    pub fn starts(&self, canvas: u32) -> bool {
        let at = End::Canvas(canvas);
        let mut pictures = self.arrows.iter().filter(|a| !a.is_page() && a.into != Dot::Palette);
        pictures.clone().any(|a| a.from == at) && !pictures.any(|a| a.to == at)
    }
    /// What feeds a node, the first joined first.
    pub fn inputs(&self, node: u32) -> impl Iterator<Item = End> + '_ {
        self.arrows.iter().filter(move |a| a.to == End::Node(node)).map(|a| a.from)
    }
    /// What `a` carries; None when its canvas or node has no such dot.
    pub fn carries(&self, a: &Arrow) -> Option<Carries> {
        match a.from {
            End::Canvas(_) if a.is_page() => Some(Carries::Page),
            End::Canvas(_) => Some(Carries::Picture),
            End::Node(id) if self.node(id)?.kind == Kind::Layers => a.out.layer().map(|_| Carries::Picture),
            End::Node(id) => self.node(id)?.kind.gives().get(a.out.place()?).map(|g| g.what),
        }
    }
    /// The canvas a picture comes from, and the layer when it is only that one. None for a picture a node makes.
    pub fn source_of(&self, end: End, out: Dot) -> Option<(u32, Option<u32>)> {
        match end {
            End::Canvas(id) => Some((id, out.layer())),
            End::Node(id) => {
                self.node(id).filter(|n| n.kind == Kind::Layers)?;
                self.listed(id).zip(out.layer()).map(|(canvas, uid)| (canvas, Some(uid)))
            }
        }
    }
    /// The nodes whose work goes on into a canvas.
    pub fn feeding(&self) -> Vec<u32> {
        let mut found = vec![];
        let mut open: Vec<End> = self.arrows.iter().filter(|a| matches!(a.to, End::Canvas(_))).map(|a| a.from).collect();
        while let Some(end) = open.pop() {
            if let End::Node(id) = end
                && !found.contains(&id)
            {
                found.push(id);
                open.extend(self.inputs(id));
            }
        }
        found
    }
    /// The canvas whose layers the Layers node `node` lists.
    pub fn listed(&self, node: u32) -> Option<u32> {
        self.inputs(node).find_map(|end| if let End::Canvas(id) = end { Some(id) } else { None })
    }
    /// `a` at the first dot that takes what it carries, when the one it names does not: boards saved before dots had
    /// names say only which node it goes to.
    fn at_its_dot(&self, a: Arrow) -> Arrow {
        let (End::Node(id), Some(what)) = (a.to, self.carries(&a)) else { return a };
        if self.node(id).is_some_and(|n| n.kind == Kind::Booklet) && matches!((a.from, a.out), (End::Canvas(_), Dot::Main)) {
            return Arrow { into: Dot::Page, ..a };
        }
        let Some(kind) = self.node(id).map(|n| n.kind) else { return a };
        if kind.takes_at(a.into).0.contains(&what) {
            return a;
        }
        Arrow { into: kind.ways_in().find(|(_, takes, _)| takes.contains(&what)).map_or(a.into, |d| d.0), ..a }
    }
    /// Whether `to` follows from `from` through arrows that are pages, or through the others. A guide is passed on to
    /// nothing, so nothing follows from it.
    fn leads(&self, from: End, to: End, pages: bool) -> bool {
        let (mut seen, mut open) = (vec![], vec![from]);
        while let Some(at) = open.pop() {
            if at == to {
                return true;
            }
            // What a palette holds on to no longer changes with the picture it was taken from.
            if !seen.contains(&at) && !self.holds(at) {
                seen.push(at);
                open.extend(self.arrows.iter().filter(|a| a.from == at && a.is_page() == pages && !a.guide).map(|a| a.to));
            }
        }
        false
    }
    /// Whether it is a Palette that keeps its colours, whatever its pictures become.
    pub fn holds(&self, end: End) -> bool {
        matches!(end, End::Node(id) if self.node(id).is_some_and(Node::holds))
    }
    /// Whether a canvas takes its colours from node `id`.
    pub fn colours_a_canvas(&self, id: u32) -> bool {
        self.arrows.iter().any(|a| a.from == End::Node(id) && a.into == Dot::Palette)
    }
    /// Why `a` can't be on the board; None when it can.
    pub fn refuses(&self, a: &Arrow) -> Option<&'static str> {
        if a.from == a.to {
            return Some("An arrow joins two different things");
        }
        let what = self.carries(a);
        match a.to {
            End::Canvas(_) if a.is_page() => {}
            End::Canvas(_) if a.into == Dot::Palette => {
                if what != Some(Carries::Colours) {
                    return Some("Only a palette goes to this dot: drop the wire on Add a picture");
                }
                // It holds its colours as soon as a canvas takes them.
                if matches!(a.from, End::Node(id) if self.node(id).is_some_and(|n| n.kind == Kind::Palette)) {
                    return None;
                }
            }
            End::Canvas(_) if !matches!(a.into, Dot::Layer(_)) => {
                return Some("A node can't change a canvas: drop the wire on Add a picture");
            }
            End::Canvas(_) if !what.is_some_and(Carries::makes_layer) => {
                return Some("A canvas takes only pictures, corrections and palettes: join this to a node instead");
            }
            End::Canvas(_) => {}
            End::Node(id) if self.node(id).is_some_and(|n| n.kind == Kind::Layers) => {
                if !matches!((a.from, a.out), (End::Canvas(_), Dot::Main)) {
                    return Some("Only a whole canvas has layers to list: drag from the dot of a canvas");
                }
            }
            End::Node(id) => {
                let takes = self.node(id).map_or(&[][..], |n| n.kind.takes_at(a.into).0);
                if !what.is_some_and(|what| takes.contains(&what)) {
                    return Some(match a.from {
                        End::Canvas(_) => "This node takes no picture: drop the wire on a canvas or another node",
                        End::Node(_) => "These two dots do not fit: try another dot",
                    });
                }
            }
        }
        if a.guide || !self.leads(a.to, a.from, a.is_page()) {
            return None;
        }
        Some(if a.is_page() {
            "The pages would loop: double-click a wire of the loop to cut it"
        } else {
            "The pictures would loop: double-click a wire of the loop to cut it"
        })
    }
    /// Joins two things at the first dots that fit.
    pub fn connect(&mut self, from: End, to: End) -> Result<(), &'static str> {
        self.join(Arrow::new(from, to))
    }
    /// Puts `arrow` on the board. One that can't stay beside it goes: a page has one page before it and one after, and
    /// some dots hold one wire.
    pub fn join(&mut self, arrow: Arrow) -> Result<(), &'static str> {
        let arrow = self.at_its_dot(arrow);
        if let Some(why) = self.refuses(&arrow) {
            return Err(why);
        }
        if self.arrows.contains(&arrow) {
            return Ok(());
        }
        if arrow.is_page() {
            // The last page may go to a node too.
            let next = |a: &Arrow| a.into == Dot::Main && arrow.into == Dot::Main && a.from == arrow.from;
            self.arrows.retain(|a| !a.is_page() || (!next(a) && a.to != arrow.to));
        } else {
            let many = match arrow.to {
                End::Node(id) => self.node(id).is_some_and(|n| n.kind.takes_at(arrow.into).1),
                End::Canvas(_) => false,
            };
            // The same wire twice into a dot that holds many would count its canvas twice.
            let same = |a: &Arrow| a.from == arrow.from && a.out == arrow.out;
            self.arrows.retain(|a| a.to != arrow.to || a.into != arrow.into || (many && !same(a)));
        }
        self.arrows.push(arrow);
        Ok(())
    }
    pub fn cut(&mut self, arrow: Arrow) {
        self.arrows.retain(|a| *a != arrow);
    }
    /// Puts the unjoined canvas `new` beside `canvas`, between it and the page that was there.
    pub fn insert(&mut self, canvas: u32, new: u32, way: Way) {
        let (before, after) = match way {
            Way::Out | Way::Give => (Some(canvas), self.next(canvas)),
            Way::In => (self.previous(canvas), Some(canvas)),
        };
        // `new` has no arrows and the neighbours were joined already, so neither can be refused.
        let ends = [before.map(|b| (b, new)), after.map(|a| (new, a))];
        for (from, to) in ends.into_iter().flatten() {
            let _ = self.connect(End::Canvas(from), End::Canvas(to));
        }
    }
    pub fn add_node(&mut self, kind: Kind, at: [i32; 2], width: i32) -> u32 {
        let id = self.nodes.iter().map(|n| n.id + 1).max().unwrap_or(1).max(self.next_node);
        self.next_node = id + 1;
        self.nodes.push(Node::new(id, kind, at, width));
        id
    }
    /// A group with nothing in it, standing at `home`; its place in the list.
    pub fn add_empty_group(&mut self, home: [i32; 4]) -> usize {
        // Numbered as nodes are, which are never used twice.
        let number = self.next_node.max(1);
        self.next_node = number + 1;
        nodekit::add_empty(&mut self.groups, number, home)
    }
    /// Keeps the group at `k` where it is, `home`, when the last of its nodes goes.
    pub fn keep_group(&mut self, k: usize, home: [i32; 4]) {
        let number = self.next_node.max(1);
        self.next_node = number + 1;
        nodekit::make_lasting(&mut self.groups, k, number, home);
    }
    pub fn remove_node(&mut self, id: u32) {
        self.nodes.retain(|n| n.id != id);
        self.arrows.retain(|a| a.from != End::Node(id) && a.to != End::Node(id));
        nodekit::forget_member(&mut self.groups, id);
    }
    /// Copies of the nodes, a little aside, with the wires between them and those that come into them. Wires that go
    /// out to the rest stay with the originals, as a dot takes one.
    pub fn duplicate_nodes(&mut self, ids: &[u32]) -> Vec<u32> {
        let mut copies = std::collections::BTreeMap::new();
        for id in ids {
            let Some(node) = self.node(*id).cloned() else { continue };
            let aside = node.width / 8;
            let new = self.add_node(node.kind, [node.at[0] + aside, node.at[1] + aside], node.width);
            if let Some(n) = self.node_mut(new) {
                *n = Node { id: new, at: n.at, ..node };
            }
            copies.insert(*id, new);
        }
        let copy = |end: End| match end {
            End::Node(id) => copies.get(&id).map(|n| End::Node(*n)),
            End::Canvas(_) => None,
        };
        let wires: Vec<Arrow> = self
            .arrows
            .iter()
            .filter_map(|a| match (copy(a.from), copy(a.to)) {
                (Some(from), Some(to)) => Some(Arrow { from, to, ..*a }),
                // A page has one wire out of its pin, which the original keeps.
                (None, Some(to)) if a.into != Dot::Page => Some(Arrow { to, ..*a }),
                _ => None,
            })
            .collect();
        self.arrows.extend(wires);
        copies.into_values().collect()
    }
    /// The canvas is gone from the project: the pages beside it are joined.
    pub fn remove_canvas(&mut self, id: u32) {
        let (before, after) = (self.previous(id), self.next(id));
        let booklets: Vec<End> = self.arrows.iter().filter(|a| a.from == End::Canvas(id) && a.into == Dot::Page).map(|a| a.to).collect();
        self.arrows.retain(|a| a.from != End::Canvas(id) && a.to != End::Canvas(id));
        self.roles.remove(&id);
        nodekit::forget_member(&mut self.groups, id | CANVAS);
        if let Some((from, to)) = before.zip(after) {
            let _ = self.connect(End::Canvas(from), End::Canvas(to));
        }
        // A booklet stays joined to its node by another page.
        for (page, node) in before.or(after).into_iter().flat_map(|p| booklets.iter().map(move |n| (p, *n))) {
            let _ = self.connect(End::Canvas(page), node);
        }
    }
    /// Drops what a saved file names that is not there, and arrows that break the rules.
    pub fn tidy(&mut self, there: impl Fn(u32) -> bool) {
        self.roles.retain(|id, _| there(*id));
        for g in &mut self.groups {
            g.members.retain(|m| {
                if m & nodekit::SLOT != 0 {
                    true
                } else if m & CANVAS != 0 {
                    there(m & !CANVAS)
                } else {
                    self.nodes.iter().any(|n| n.id == *m)
                }
            });
            g.shown.retain(|s| g.members.contains(&s.node));
        }
        self.groups.retain(NodeGroup::stays);
        let mut arrows = std::mem::take(&mut self.arrows);
        // Shades once held a canvas and a palette, and used the palette. Its dot holds one wire now, the last to come.
        // The others keep their order, which a Switch counts by.
        let shades = |a: &Arrow| matches!(a.to, End::Node(id) if self.node(id).is_some_and(|n| n.kind == Kind::Shades));
        arrows.sort_by_key(|a| shades(a) && matches!(a.from, End::Node(_)));
        for a in arrows {
            let known = |e: End| match e {
                End::Canvas(id) => there(id),
                End::Node(id) => self.node(id).is_some(),
            };
            if known(a.from) && known(a.to) {
                let _ = self.join(a);
            }
        }
    }
    /// How `self` differs from `now`, as an undo step's two sides; None when they are the same.
    pub fn change(&self, now: &Links) -> Option<(Part, Part)> {
        let (mut before, mut after) = (Part::default(), Part::default());
        for a in self.arrows.iter().filter(|a| !now.arrows.contains(a)) {
            before.arrows.push((*a, true));
            after.arrows.push((*a, false));
        }
        for a in now.arrows.iter().filter(|a| !self.arrows.contains(a)) {
            before.arrows.push((*a, false));
            after.arrows.push((*a, true));
        }
        for (part, links) in [(&mut before, self), (&mut after, now)] {
            for (a, _) in part.arrows.clone() {
                let into: Vec<Arrow> = links.arrows.iter().filter(|b| (b.to, b.into) == (a.to, a.into)).copied().collect();
                if into.len() > 1 && !part.order.contains(&into) {
                    part.order.push(into);
                }
            }
        }
        let ids: std::collections::BTreeSet<u32> = self.nodes.iter().chain(&now.nodes).map(|n| n.id).collect();
        for id in ids {
            if self.node(id) != now.node(id) {
                before.nodes.push((id, self.node(id).cloned()));
                after.nodes.push((id, now.node(id).cloned()));
            }
        }
        let ids: std::collections::BTreeSet<u32> = self.roles.keys().chain(now.roles.keys()).copied().collect();
        for id in ids {
            if self.role(id) != now.role(id) {
                before.roles.push((id, self.role(id)));
                after.roles.push((id, now.role(id)));
            }
        }
        if self.right_to_left != now.right_to_left {
            before.right_to_left = Some(self.right_to_left);
            after.right_to_left = Some(now.right_to_left);
        }
        for g in self.groups.iter().filter(|g| !now.groups.contains(g)) {
            before.groups.push((g.clone(), true));
            after.groups.push((g.clone(), false));
        }
        for g in now.groups.iter().filter(|g| !self.groups.contains(g)) {
            before.groups.push((g.clone(), false));
            after.groups.push((g.clone(), true));
        }
        (before != after).then_some((before, after))
    }
    /// Puts back one side of a step. What changed since on other canvases stays, unless the two can't both be.
    pub fn put(&mut self, part: &Part, there: impl Fn(u32) -> bool) {
        for (id, node) in &part.nodes {
            match (node, self.nodes.iter().position(|n| n.id == *id)) {
                (Some(node), Some(at)) => self.nodes[at] = node.clone(),
                (Some(node), None) => self.nodes.push(node.clone()),
                (None, Some(_)) => self.remove_node(*id),
                (None, None) => {}
            }
        }
        for (arrow, _) in part.arrows.iter().filter(|(_, on)| !on) {
            self.cut(*arrow);
        }
        for (arrow, _) in part.arrows.iter().filter(|(_, on)| *on) {
            // A canvas deleted since takes no arrow back.
            let _ = self.join(*arrow);
        }
        for order in &part.order {
            let places: Vec<usize> = (0..self.arrows.len()).filter(|n| order.contains(&self.arrows[*n])).collect();
            let there: Vec<Arrow> = order.iter().filter(|a| self.arrows.contains(a)).copied().collect();
            places.into_iter().zip(there).for_each(|(n, a)| self.arrows[n] = a);
        }
        for (id, role) in &part.roles {
            self.set_role(*id, *role);
        }
        if let Some(rtl) = part.right_to_left {
            self.right_to_left = rtl;
        }
        // Canvases are moved without undo, so which group they are in stays as it is now too.
        let same = |a: &NodeGroup, b: &NodeGroup| a.name == b.name && a.colour == b.colour;
        let now = self.groups.clone();
        for (g, _) in part.groups.iter().filter(|(_, on)| !on) {
            self.groups.retain(|x| !same(x, g));
        }
        for (g, _) in part.groups.iter().filter(|(_, on)| *on) {
            // Groups are apart or one inside the other: one made since that only overlaps gives way.
            self.groups.retain(|x| {
                let shared = x.members.iter().filter(|m| g.members.contains(m)).count();
                shared == 0 || shared == x.members.len() || shared == g.members.len()
            });
            let mut g = g.clone();
            if let Some(n) = now.iter().find(|n| same(n, &g)) {
                g.members.retain(|m| m & CANVAS == 0);
                g.members.extend(n.members.iter().filter(|m| *m & CANVAS != 0));
            }
            self.groups.push(g);
        }
        self.tidy(there);
    }
}

/// One side of an undo step: only what the step changed, so undoing it on one canvas leaves the rest of the board alone.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Part {
    /// Each arrow, and whether it is there.
    arrows: Vec<(Arrow, bool)>,
    /// The wires into each dot whose wires changed, in their order.
    order: Vec<Vec<Arrow>>,
    nodes: Vec<(u32, Option<Node>)>,
    roles: Vec<(u32, Role)>,
    right_to_left: Option<bool>,
    /// Each group that changed, and whether it is there.
    groups: Vec<(NodeGroup, bool)>,
}

impl Part {
    /// The History panel's words for the step that made `after` from `self`.
    pub fn label(&self, after: &Part) -> &'static str {
        let count = |p: &Part| p.nodes.iter().filter(|n| n.1.is_some()).count();
        if count(self) != count(after) {
            return if count(self) < count(after) { "Add node" } else { "Delete node" };
        }
        if !after.arrows.is_empty() {
            return if after.arrows.iter().any(|(_, on)| *on) { "Join canvases" } else { "Cut arrow" };
        }
        if !after.nodes.is_empty() {
            "Change node"
        } else if !after.groups.is_empty() {
            "Change groups"
        } else if !after.roles.is_empty() {
            "Page kind"
        } else {
            "Reading direction"
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/links/tests.rs"]
mod tests;
