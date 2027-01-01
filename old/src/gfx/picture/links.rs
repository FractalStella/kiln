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
    /// Whether pictures go out of `canvas` and none come in: what is on the board begins there.
    pub fn starts(&self, canvas: u32) -> bool {
        let at = End::Canvas(canvas);
        let mut pictures = self.arrows.iter().filter(|a| !a.is_page() && a.into != Dot::Palette);
        pictures.clone().any(|a| a.from == at) && !pictures.any(|a| a.to == at)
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
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/links/tests.rs"]
mod tests;
