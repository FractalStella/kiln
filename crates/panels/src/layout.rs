//! Where every panel of a module is, as one value: what a module starts with, what is saved, and what a workspace keeps.
//! Docks stand at the four edges and float over the work; a panel can also be in a window of its own, or hidden.
//!
//! Moving a panel is taking it out and putting it at a [`Place`]. A place names panels, not positions, so it still means
//! the same once the panel is taken out, however deep the docks are in each other.
mod node;

pub use node::{Axis, Dock, Node, Part};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A side: of the window, or of a dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

    /// Whether docks at this edge stand in a column (left, right) and not in a row.
    pub(crate) fn is_upright(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }

    /// The way two docks follow each other when one is put on this side of the other.
    fn axis(self) -> Axis {
        if self.is_upright() { Axis::Row } else { Axis::Column }
    }

    /// Whether what is on this side comes after: right of it, or under it.
    fn is_after(self) -> bool {
        matches!(self, Side::Right | Side::Bottom)
    }
}

/// Where a panel goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A new column (left, right) or row (top, bottom) this wide at an edge of the window, outside the docks there.
    Edge(Side, f32),
    /// A tab of the dock that has this panel.
    With(String),
    /// A new dock on one side of the smallest part of the layout that has all these panels: a dock, a column of docks
    /// or a whole edge.
    Beside(Vec<String>, Side),
    /// A new dock between two neighbours: what has all of the first panels, and what has all of the second.
    Between(Vec<String>, Vec<String>),
    /// A floating dock: left, top, width, height.
    Floating([f32; 4]),
}

/// The docks at one edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    /// The width at the left and right, the height at the top and bottom.
    pub size: f32,
    pub node: Node,
}

/// Docks that float over the work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    /// Left, top, width, height.
    pub rect: [f32; 4],
    pub node: Node,
}

/// A panel that is not among the docks, and where it goes back to: the first of these places that is still there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Away {
    pub panel: String,
    pub back: Vec<Place>,
}

/// Where every panel is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub edges: BTreeMap<Side, Edge>,
    /// The last one is on top.
    pub floating: Vec<Floating>,
    /// Panels in a window of their own.
    pub windows: Vec<Away>,
    pub hidden: Vec<Away>,
    /// The panels in the order they were used, the last one first: in a short window the others fold before these.
    pub used: Vec<String>,
    /// The panel of a row that the user opened although there is no room for it; it stays open until there is.
    pub opened: Option<String>,
    /// The size an edge gets back when what resized it for a while is over ([`Layout::lend`]).
    pub lent: BTreeMap<Side, f32>,
}

impl Layout {
    /// No panels. Say where they start with [`Layout::edge`] and [`Layout::hide_at`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts docks at an edge, `size` wide or high.
    pub fn edge(mut self, side: Side, size: f32, node: Node) -> Self {
        self.edges.insert(side, Edge { size, node });
        self
    }

    /// Hides a panel that comes back at `place`.
    pub fn hide_at(mut self, panel: &str, place: Place) -> Self {
        self.hidden.push(Away { panel: panel.into(), back: vec![place] });
        self
    }

    /// The panels at an edge.
    pub fn at(&self, side: Side) -> Vec<String> {
        self.edges.get(&side).map(|edge| edge.node.panels()).unwrap_or_default()
    }

    /// Every panel among the docks, floating ones last.
    pub(crate) fn docked(&self) -> Vec<String> {
        self.nodes().flat_map(Node::panels).collect()
    }

    /// Every panel, wherever it is.
    pub fn panels(&self) -> Vec<String> {
        let away = self.windows.iter().chain(&self.hidden).map(|away| away.panel.clone());
        self.docked().into_iter().chain(away).collect()
    }

    /// Whether `panel` is open: among the docks or in a window of its own.
    pub fn is_open(&self, panel: &str) -> bool {
        self.is_docked(panel) || self.in_window(panel)
    }

    /// Whether `panel` is among the docks, floating ones too.
    pub fn is_docked(&self, panel: &str) -> bool {
        self.nodes().any(|node| node.has(panel))
    }

    /// Whether `panel` is in a window of its own.
    pub fn in_window(&self, panel: &str) -> bool {
        self.windows.iter().any(|away| away.panel == panel)
    }

    /// The dock that has `panel`.
    pub fn dock_of(&mut self, panel: &str) -> Option<&mut Dock> {
        self.nodes_mut().find_map(|node| node.dock_of(panel))
    }

    /// Moves `panel` to `to`. Where it already is, nothing happens.
    pub fn move_to(&mut self, panel: &str, to: Place) {
        let others = |set: Vec<String>| set.into_iter().filter(|other| other != panel).collect::<Vec<_>>();
        let to = match to {
            Place::With(other) if self.dock_of(&other).is_some_and(|dock| dock.tabs.iter().any(|tab| tab == panel)) => return,
            Place::Beside(set, side) => Place::Beside(others(set), side),
            Place::Between(a, b) => Place::Between(others(a), others(b)),
            to => to,
        };
        // Beside a dock that is only itself.
        let nowhere = match &to {
            Place::Beside(set, _) => set.is_empty(),
            Place::Between(a, b) => a.is_empty() || b.is_empty(),
            _ => false,
        };
        if nowhere {
            return;
        }
        let columns = |layout: &Self| layout.edges.iter().map(|(side, edge)| (*side, edge.node.across(*side))).collect::<BTreeMap<_, _>>();
        let before = columns(self);
        self.take(panel);
        let whole = match &to {
            Place::Beside(set, _) => self.edges.iter().find(|(_, edge)| edge.node.panels() == *set).map(|(side, _)| *side),
            _ => None,
        };
        self.put(panel, to);
        // A new column beside a whole edge makes the edge wider, so the columns there keep their width. Any other place
        // is made from the room of the docks around it.
        if let Some((side, edge)) = whole.and_then(|side| Some((side, self.edges.get_mut(&side)?))) {
            let (was, now) = (before[&side] as f32, edge.node.across(side) as f32);
            edge.size *= (now / was).max(1.0);
        }
    }

    /// Moves several panels to `to` as the tabs of one dock.
    pub(crate) fn move_together(&mut self, panels: &[String], to: Place) {
        let Some((first, rest)) = panels.split_first() else { return };
        self.move_to(first, to);
        for panel in rest {
            self.move_to(panel, Place::With(first.clone()));
        }
    }

    /// Hides `panel`; [`Layout::put_back`] shows it where it was.
    pub fn hide(&mut self, panel: &str) {
        if let Some(away) = self.leave(panel) {
            self.hidden.push(away);
        }
    }

    /// Moves `panel` to a window of its own. When that closes, [`Layout::put_back`] puts it where it was.
    pub fn open_window(&mut self, panel: &str) {
        if let Some(away) = self.leave(panel) {
            self.windows.push(away);
        }
    }

    /// Takes an open or hidden `panel` out, with the places it can go back to.
    fn leave(&mut self, panel: &str) -> Option<Away> {
        let back = self.places_of(panel);
        self.take(panel).then(|| Away { panel: panel.into(), back })
    }

    /// Puts a hidden `panel`, or one whose window closed, where it was, or as near to it as what is left allows; `home`
    /// is where it goes when nothing of that is there. One that is docked stays where it is.
    pub fn put_back(&mut self, panel: &str, home: &[Place]) {
        if self.is_docked(panel) {
            return;
        }
        let back = self.places_of(panel);
        self.take(panel);
        let to = back.iter().chain(home).find(|to| self.has_place(to)).cloned();
        let to = match to.unwrap_or(Place::Edge(Side::Right, HOMELESS)) {
            // The edge has other docks now: it goes with them and does not make the edge wider.
            Place::Edge(side, _) if self.edges.contains_key(&side) => {
                Place::Beside(self.at(side), if side.is_upright() { Side::Bottom } else { Side::Right })
            }
            to => to,
        };
        self.put(panel, to);
    }

    /// The places that would put `panel` back where it is once it is taken out, the closest first. For one that is
    /// hidden or in a window, where it came from.
    pub(crate) fn places_of(&self, panel: &str) -> Vec<Place> {
        if let Some(away) = self.windows.iter().chain(&self.hidden).find(|away| away.panel == panel) {
            return away.back.clone();
        }
        let edge = self.edges.iter().find(|(_, edge)| edge.node.has(panel)).map(|(side, edge)| (&edge.node, Place::Edge(*side, edge.size)));
        let float = || self.floating.iter().find(|float| float.node.has(panel)).map(|float| (&float.node, Place::Floating(float.rect)));
        let Some((node, last)) = edge.or_else(float) else { return Vec::new() };
        let mut places = node.places_of(panel);
        places.push(last);
        places
    }

    /// Whether the docks that `to` names are still there.
    pub(crate) fn has_place(&self, to: &Place) -> bool {
        let here = |set: &[String]| self.nodes().any(|node| node.has_all(set));
        match to {
            Place::Edge(..) | Place::Floating(_) => true,
            Place::With(panel) => here(std::slice::from_ref(panel)),
            Place::Beside(set, _) => here(set),
            Place::Between(a, b) => here(a) && here(b) && here(&[a.clone(), b.clone()].concat()),
        }
    }

    /// Puts `panel` in front of the other tabs of its dock and unfolds it.
    pub fn bring_to_front(&mut self, panel: &str) {
        if let Some(dock) = self.dock_of(panel) {
            dock.front = dock.tabs.iter().position(|tab| tab == panel).unwrap_or(0);
            dock.folded = false;
        }
        if [Side::Top, Side::Bottom].iter().any(|side| self.at(*side).iter().any(|other| other == panel)) {
            self.opened = Some(panel.into());
        }
        self.use_now(panel);
    }

    /// Notes that `panel` is the one used last.
    pub(crate) fn use_now(&mut self, panel: &str) {
        if self.used.first().is_none_or(|last| last != panel) {
            self.used.retain(|other| other != panel);
            self.used.insert(0, panel.into());
        }
    }

    /// Gives an edge another size for as long as something lasts (a timeline that takes the room while animating), and
    /// with `None` its own size back.
    pub fn lend(&mut self, side: Side, size: Option<f32>) {
        let Some(edge) = self.edges.get_mut(&side) else { return };
        match size {
            Some(size) => {
                let own = std::mem::replace(&mut edge.size, size);
                self.lent.entry(side).or_insert(own);
            }
            None => edge.size = self.lent.remove(&side).unwrap_or(edge.size),
        }
    }

    /// Makes a saved layout fit the panels a module has now, given the one it starts with: a panel that is gone is
    /// forgotten, one that is new, missing or there twice gets its first place behind the tab that is in front there.
    pub fn settle(&mut self, start: &Layout) {
        let known = start.panels();
        let mut seen: Vec<String> = Vec::new();
        for panel in self.panels() {
            if seen.contains(&panel) || !known.contains(&panel) {
                self.take(&panel);
            }
            seen.push(panel);
        }
        // A dock without tabs, from a file changed by hand.
        self.take("");
        for panel in &known {
            if self.is_docked(panel) || self.windows.iter().chain(&self.hidden).any(|away| away.panel == *panel) {
                continue;
            }
            let back = start.places_of(panel);
            if start.is_open(panel) {
                let front = back.iter().find(|to| self.has_place(to)).and_then(|to| match to {
                    Place::With(other) => self.dock_of(other).and_then(|dock| dock.front().map(str::to_string)),
                    _ => None,
                });
                self.put_back(panel, &back);
                if let Some(dock) = front.as_ref().and_then(|front| self.dock_of(front)) {
                    dock.front = dock.tabs.iter().position(|tab| Some(tab) == front.as_ref()).unwrap_or(0);
                }
            } else {
                self.hidden.push(Away { panel: panel.clone(), back });
            }
        }
        self.used.retain(|panel| known.contains(panel));
        self.opened.take_if(|panel| !known.contains(panel));
        for edge in self.edges.values_mut().filter(|edge| !edge.size.is_finite()) {
            edge.size = HOMELESS;
        }
    }

    /// Takes `panel` out of wherever it is. False when it was nowhere.
    fn take(&mut self, panel: &str) -> bool {
        let was = self.panels().iter().any(|other| other == panel);
        for (side, edge) in std::mem::take(&mut self.edges) {
            if let Some(node) = edge.node.without(panel) {
                self.edges.insert(side, Edge { node, ..edge });
            }
        }
        for float in std::mem::take(&mut self.floating) {
            if let Some(node) = float.node.without(panel) {
                self.floating.push(Floating { node, ..float });
            }
        }
        self.windows.retain(|away| away.panel != panel);
        self.hidden.retain(|away| away.panel != panel);
        was
    }

    /// Puts `panel`, which was taken out, at `to`. When what it names is gone, it floats: a panel is never lost.
    fn put(&mut self, panel: &str, to: Place) {
        let new = Node::dock([panel]);
        let done = match to {
            Place::Edge(side, size) => {
                let node = match self.edges.remove(&side) {
                    None => Edge { size, node: new },
                    Some(old) => {
                        let whole = old.size + size;
                        let mut parts = vec![Part { share: old.size / whole, node: old.node }, Part { share: size / whole, node: new }];
                        if !side.is_after() {
                            parts.reverse();
                        }
                        Edge { size: whole, node: Node::joined(side.axis(), parts) }
                    }
                };
                self.edges.insert(side, node);
                true
            }
            Place::With(other) => self.dock_of(&other).is_some_and(|dock| {
                dock.tabs.push(panel.into());
                dock.front = dock.tabs.len() - 1;
                dock.folded = false;
                true
            }),
            Place::Beside(set, side) => self.nodes_mut().any(|node| node.put_beside(&set, side, new.clone())),
            Place::Between(a, b) => self.nodes_mut().any(|node| node.put_between(&a, &b, new.clone())),
            Place::Floating(rect) => {
                self.floating.push(Floating { rect, node: new });
                true
            }
        };
        if !done {
            self.floating.push(Floating { rect: LOST, node: Node::dock([panel]) });
        }
    }

    /// What stands at each edge and in each floating window.
    fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.edges.values().map(|edge| &edge.node).chain(self.floating.iter().map(|float| &float.node))
    }

    /// The same, to change it.
    fn nodes_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.edges.values_mut().map(|edge| &mut edge.node).chain(self.floating.iter_mut().map(|float| &mut float.node))
    }
}

/// The width of an edge for a panel that has no place of its own.
const HOMELESS: f32 = 260.0;
/// Where a panel floats when the docks it should go to are gone.
const LOST: [f32; 4] = [80.0, 80.0, 260.0, 380.0];
