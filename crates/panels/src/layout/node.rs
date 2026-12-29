//! What stands at one edge, or in one floating window: a dock with its tabs, or several beside or under each other.
use super::{Place, Side};
use serde::{Deserialize, Serialize};

/// Which way the parts of a split follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// Beside each other.
    Row,
    /// Under each other.
    Column,
}

/// A dock: panels that share one place, as tabs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dock {
    pub tabs: Vec<String>,
    /// Which tab is in front.
    #[serde(default)]
    pub front: usize,
    /// Only its header shows.
    #[serde(default)]
    pub folded: bool,
}

impl Dock {
    /// The panel in front.
    pub fn front(&self) -> Option<&str> {
        self.tabs.get(self.front).or(self.tabs.last()).map(String::as_str)
    }
}

/// One part of a split and its share of the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub share: f32,
    pub node: Node,
}

/// Docks at an edge or in a floating window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Node {
    Dock(Dock),
    Split { axis: Axis, parts: Vec<Part> },
}

impl Node {
    /// One dock with these panels as its tabs, the first in front.
    pub fn dock<'a>(tabs: impl IntoIterator<Item = &'a str>) -> Node {
        Node::Dock(Dock { tabs: tabs.into_iter().map(str::to_string).collect(), front: 0, folded: false })
    }

    /// Nodes beside each other, all as wide.
    pub fn row(nodes: impl IntoIterator<Item = Node>) -> Node {
        Node::split(Axis::Row, nodes)
    }

    /// Nodes under each other, all as high.
    pub fn column(nodes: impl IntoIterator<Item = Node>) -> Node {
        Node::split(Axis::Column, nodes)
    }

    /// Nodes along `axis` with the same share each.
    pub(super) fn split(axis: Axis, nodes: impl IntoIterator<Item = Node>) -> Node {
        Node::joined(axis, nodes.into_iter().map(|node| Part { share: 1.0, node }).collect())
    }

    /// Parts along `axis`. One that is itself a split going that way gives its own parts, so a row of columns is always
    /// one row; one part alone is no split.
    pub(super) fn joined(axis: Axis, parts: Vec<Part>) -> Node {
        let mut flat = Vec::new();
        for Part { share, node } in parts {
            match node {
                Node::Split { axis: same, parts: inner } if same == axis => {
                    flat.extend(inner.into_iter().map(|part| Part { share: part.share * share, ..part }));
                }
                node => flat.push(Part { share, node }),
            }
        }
        even_out(&mut flat);
        if flat.len() == 1 { flat.remove(0).node } else { Node::Split { axis, parts: flat } }
    }

    /// Every dock here, in order.
    pub fn docks(&self) -> Vec<&Dock> {
        match self {
            Node::Dock(dock) => vec![dock],
            Node::Split { parts, .. } => parts.iter().flat_map(|part| part.node.docks()).collect(),
        }
    }

    /// Every panel here, in order.
    pub fn panels(&self) -> Vec<String> {
        self.docks().into_iter().flat_map(|dock| dock.tabs.iter().cloned()).collect()
    }

    /// The part `i` of the split at `path`.
    pub(crate) fn part(&self, path: &[usize], i: usize) -> Option<&Node> {
        let Node::Split { parts, .. } = self else { return None };
        match path {
            [] => parts.get(i).map(|part| &part.node),
            [first, rest @ ..] => parts.get(*first)?.node.part(rest, i),
        }
    }

    /// Whether `panel` is here.
    pub fn has(&self, panel: &str) -> bool {
        self.docks().iter().any(|dock| dock.tabs.iter().any(|tab| tab == panel))
    }

    /// Whether every panel of `set` is here, and `set` names one.
    pub(crate) fn has_all(&self, set: &[String]) -> bool {
        !set.is_empty() && set.iter().all(|panel| self.has(panel))
    }

    /// Whether every dock here is folded.
    pub(crate) fn is_folded(&self) -> bool {
        self.docks().iter().all(|dock| dock.folded)
    }

    /// How many columns (at the left or right edge) or rows (at the top or bottom) this is.
    pub(crate) fn across(&self, side: Side) -> usize {
        match self {
            Node::Split { axis, parts } if (*axis == Axis::Row) == side.is_upright() => parts.len().max(1),
            _ => 1,
        }
    }

    /// The dock that has `panel`.
    pub fn dock_of(&mut self, panel: &str) -> Option<&mut Dock> {
        match self {
            Node::Dock(dock) => dock.tabs.iter().any(|tab| tab == panel).then_some(dock),
            Node::Split { parts, .. } => parts.iter_mut().find_map(|part| part.node.dock_of(panel)),
        }
    }

    /// The split that `path` leads to, for a line that is dragged.
    pub(crate) fn split_at(&mut self, path: &[usize]) -> Option<(Axis, &mut Vec<Part>)> {
        let Node::Split { axis, parts } = self else { return None };
        match path.split_first() {
            None => Some((*axis, parts)),
            Some((first, rest)) => parts.get_mut(*first)?.node.split_at(rest),
        }
    }

    /// The places that would put `panel` back here, the closest first: with one of its tabs, then beside the docks
    /// around it. None when it is the only panel here.
    pub(super) fn places_of(&self, panel: &str) -> Vec<Place> {
        match self {
            Node::Dock(dock) => dock.tabs.iter().filter(|tab| *tab != panel).map(|tab| Place::With(tab.clone())).collect(),
            Node::Split { axis, parts } => {
                let Some(i) = parts.iter().position(|part| part.node.has(panel)) else { return Vec::new() };
                let mut places = parts[i].node.places_of(panel);
                let (before, after) = if *axis == Axis::Row { (Side::Left, Side::Right) } else { (Side::Top, Side::Bottom) };
                if let Some(earlier) = i.checked_sub(1) {
                    places.push(Place::Beside(parts[earlier].node.panels(), after));
                }
                if let Some(next) = parts.get(i + 1) {
                    places.push(Place::Beside(next.node.panels(), before));
                }
                places
            }
        }
    }

    /// Takes `panel` out. `None` when nothing is left.
    pub(super) fn without(self, panel: &str) -> Option<Node> {
        match self {
            Node::Dock(mut dock) => {
                if let Some(at) = dock.tabs.iter().position(|tab| tab == panel) {
                    dock.tabs.remove(at);
                    if dock.front > at || dock.front >= dock.tabs.len() {
                        dock.front = dock.front.saturating_sub(1);
                    }
                }
                (!dock.tabs.is_empty()).then_some(Node::Dock(dock))
            }
            Node::Split { axis, parts } => {
                let keep = |part: Part| part.node.without(panel).map(|node| Part { share: part.share, node });
                let left: Vec<Part> = parts.into_iter().filter_map(keep).collect();
                (!left.is_empty()).then(|| Node::joined(axis, left))
            }
        }
    }

    /// Puts `new` on `side` of the smallest node that has every panel of `set`: a dock, a column of docks or a whole
    /// edge. Beside a part of a split that goes the same way it takes half the room of that part; otherwise the node is
    /// split. False when `set` is not all here.
    pub(super) fn put_beside(&mut self, set: &[String], side: Side, new: Node) -> bool {
        if !self.has_all(set) {
            return false;
        }
        let along = side.axis();
        if let Node::Split { axis, parts } = self {
            if let Some(i) = parts.iter().position(|part| part.node.has_all(set)) {
                if *axis != along || !parts[i].node.is_smallest(set) {
                    return parts[i].node.put_beside(set, side, new);
                }
                parts[i].share /= 2.0;
                let part = Part { share: parts[i].share, node: new };
                parts.insert(if side.is_after() { i + 1 } else { i }, part);
                return true;
            }
            if *axis == along {
                let part = Part { share: 1.0 / parts.len().max(1) as f32, node: new };
                parts.insert(if side.is_after() { parts.len() } else { 0 }, part);
                even_out(parts);
                return true;
            }
        }
        let old = std::mem::replace(self, Node::dock([]));
        *self = Node::split(along, if side.is_after() { [old, new] } else { [new, old] });
        true
    }

    /// Puts `new` between the neighbours that have `a` and `b`; each gives a third of its room. False when they are not
    /// neighbours here.
    pub(super) fn put_between(&mut self, a: &[String], b: &[String], new: Node) -> bool {
        let Node::Split { parts, .. } = self else { return false };
        let at = |set: &[String]| parts.iter().position(|part| part.node.has_all(set));
        let (Some(i), Some(j)) = (at(a), at(b)) else { return false };
        if i == j {
            return parts[i].node.put_between(a, b, new);
        }
        let (first, last) = (i.min(j), i.max(j));
        let share = (parts[first].share + parts[last].share) / 3.0;
        parts[first].share *= 2.0 / 3.0;
        parts[last].share *= 2.0 / 3.0;
        parts.insert(first + 1, Part { share, node: new });
        true
    }

    /// Whether no part of this has all of `set` by itself.
    fn is_smallest(&self, set: &[String]) -> bool {
        match self {
            Node::Dock(_) => true,
            Node::Split { parts, .. } => !parts.iter().any(|part| part.node.has_all(set)),
        }
    }
}

/// Makes the shares add up to one. A share that is not a real length (a file changed by hand) counts as nothing.
fn even_out(parts: &mut [Part]) {
    for part in parts.iter_mut().filter(|part| !(part.share.is_finite() && part.share > 0.0)) {
        part.share = 0.0;
    }
    let all: f32 = parts.iter().map(|part| part.share).sum();
    let each = 1.0 / parts.len().max(1) as f32;
    for part in parts {
        part.share = if all > 0.0 { part.share / all } else { each };
    }
}
