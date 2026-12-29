//! What is joined on the board: arrows from canvas to canvas give a booklet's pages in reading order, arrows from a canvas
//! to a node feed the node its picture, and arrows between nodes pass on colours. Only the rules; drawing and dragging are
//! in links_ui.rs, and what a node works out is in nodes.rs.
use super::nodes::{Kind, Node};
use crate::gfx::booklet::pages::Role;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Canvas(u32),
    Node(u32),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Arrow {
    pub from: End,
    pub to: End,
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
}

/// Which socket an arrow is pulled from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Way {
    /// Out of it: from a canvas to its next page, from a node to another one.
    Out,
    /// Into it: from the page before, or what feeds a node.
    In,
    /// Out of a canvas to a node, from a socket of its own so these wires keep clear of the pages.
    Give,
}

impl Way {
    /// The arrow points away from where it is pulled.
    pub fn goes_out(self) -> bool {
        self != Way::In
    }
}

impl Arrow {
    /// The socket it leaves from.
    pub fn leaves(&self) -> Way {
        if matches!((self.from, self.to), (End::Canvas(_), End::Node(_))) { Way::Give } else { Way::Out }
    }
}

impl Links {
    pub fn next(&self, canvas: u32) -> Option<u32> {
        self.arrows.iter().find_map(|a| match (a.from, a.to) {
            (End::Canvas(from), End::Canvas(to)) if from == canvas => Some(to),
            _ => None,
        })
    }
    pub fn previous(&self, canvas: u32) -> Option<u32> {
        self.arrows.iter().find_map(|a| match (a.from, a.to) {
            (End::Canvas(from), End::Canvas(to)) if to == canvas => Some(from),
            _ => None,
        })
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
    /// What feeds a node, the first joined first.
    pub fn inputs(&self, node: u32) -> impl Iterator<Item = End> + '_ {
        self.arrows.iter().filter(move |a| a.to == End::Node(node)).map(|a| a.from)
    }
    fn gives_colours(&self, end: End) -> bool {
        matches!(end, End::Node(id) if self.node(id).is_some_and(|n| n.kind.gives_colours()))
    }
    /// Whether `to` follows from `from` through any arrows.
    fn leads(&self, from: End, to: End) -> bool {
        let (mut seen, mut open) = (vec![], vec![from]);
        while let Some(at) = open.pop() {
            if at == to {
                return true;
            }
            if !seen.contains(&at) {
                seen.push(at);
                open.extend(self.arrows.iter().filter(|a| a.from == at).map(|a| a.to));
            }
        }
        false
    }
    /// Why an arrow can't go from `from` to `to`; None when it can.
    pub fn refuses(&self, from: End, to: End) -> Option<&'static str> {
        if from == to {
            return Some("An arrow joins two different things");
        }
        match (from, to) {
            (End::Node(_), End::Canvas(_)) => return Some("A node does not change a canvas"),
            (End::Canvas(_), End::Canvas(_)) => {}
            (End::Canvas(_), End::Node(id)) if self.node(id).is_none_or(|n| !n.kind.takes_pictures()) => {
                return Some("This node takes no picture");
            }
            (End::Node(_), End::Node(id)) => {
                if !self.gives_colours(from) || self.node(id).is_none_or(|n| !n.kind.takes_colours()) {
                    return Some("These nodes have nothing to pass on");
                }
            }
            (End::Canvas(_), End::Node(_)) => {}
        }
        self.leads(to, from).then_some("The pages would go round in a circle")
    }
    /// Joins two things. An arrow that can't stay beside the new one goes: a page has one page before it and one after,
    /// and some nodes take one picture.
    pub fn connect(&mut self, from: End, to: End) -> Result<(), &'static str> {
        if let Some(why) = self.refuses(from, to) {
            return Err(why);
        }
        let arrow = Arrow { from, to };
        if self.arrows.contains(&arrow) {
            return Ok(());
        }
        let page = |a: &Arrow| matches!((a.from, a.to), (End::Canvas(_), End::Canvas(_)));
        if page(&arrow) {
            self.arrows.retain(|a| !page(a) || (a.from != from && a.to != to));
        } else if let End::Node(id) = to {
            let one = self.node(id).is_some_and(|n| !n.kind.takes_many());
            let colours = matches!(from, End::Node(_));
            self.arrows.retain(|a| a.to != to || !one || matches!(a.from, End::Node(_)) != colours);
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
    pub fn remove_node(&mut self, id: u32) {
        self.nodes.retain(|n| n.id != id);
        self.arrows.retain(|a| a.from != End::Node(id) && a.to != End::Node(id));
    }
    /// The canvas is gone from the project: the pages beside it are joined.
    pub fn remove_canvas(&mut self, id: u32) {
        let beside = self.previous(id).zip(self.next(id));
        self.arrows.retain(|a| a.from != End::Canvas(id) && a.to != End::Canvas(id));
        self.roles.remove(&id);
        if let Some((from, to)) = beside {
            let _ = self.connect(End::Canvas(from), End::Canvas(to));
        }
    }
    /// Drops what a saved file names that is not there, and arrows that break the rules.
    pub fn tidy(&mut self, there: impl Fn(u32) -> bool) {
        self.roles.retain(|id, _| there(*id));
        for a in std::mem::take(&mut self.arrows) {
            let known = |e: End| match e {
                End::Canvas(id) => there(id),
                End::Node(id) => self.node(id).is_some(),
            };
            if known(a.from) && known(a.to) {
                let _ = self.connect(a.from, a.to);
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
            let _ = self.connect(arrow.from, arrow.to);
        }
        for (id, role) in &part.roles {
            self.set_role(*id, *role);
        }
        if let Some(rtl) = part.right_to_left {
            self.right_to_left = rtl;
        }
        self.tidy(there);
    }
}

/// One side of an undo step: only what the step changed, so undoing it on one canvas leaves the rest of the board alone.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Part {
    /// Each arrow, and whether it is there.
    arrows: Vec<(Arrow, bool)>,
    nodes: Vec<(u32, Option<Node>)>,
    roles: Vec<(u32, Role)>,
    right_to_left: Option<bool>,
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
        } else if !after.roles.is_empty() {
            "Page kind"
        } else {
            "Reading direction"
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/links/tests.rs"]
mod tests;
