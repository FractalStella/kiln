//! The dock tree: where every panel of a module sits, in one value that templates and saved workspaces store too.
//! Each window edge holds a node; a node is either a group of tabs or a split of nodes side by side or stacked.
//! Panels float as tab groups of their own. Moving a panel is `take` then `put`, aimed by panel name, so a drop
//! lands exactly where the preview showed, wherever the panel came from.
use crate::theme::size;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

/// A window edge a column or row of docks hangs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

    fn index(self) -> usize {
        self as usize
    }

    /// Whether docks at this edge sit in a column (left and right) rather than a row.
    pub fn upright(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }
}

/// Which way a split lays out its children: side by side or stacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    Row,
    Column,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    /// Panels shown as tabs of one dock; `active` is the tab in front, `folded` keeps only the header.
    Tabs { tabs: Vec<String>, active: usize, folded: bool },
    /// Children side by side (Row) or stacked (Column); each keeps its share of the room.
    Split { axis: Axis, kids: Vec<(f32, Node)> },
}

impl Node {
    pub fn tabs(names: &[&str]) -> Node {
        Node::Tabs { tabs: names.iter().map(|n| n.to_string()).collect(), active: 0, folded: false }
    }

    pub fn split(axis: Axis, kids: Vec<Node>) -> Node {
        let share = 1.0 / kids.len().max(1) as f32;
        Node::Split { axis, kids: kids.into_iter().map(|k| (share, k)).collect() }
    }

    /// Every panel in this node, in order.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.panels(&mut out);
        out
    }

    fn has(&self, panel: &str) -> bool {
        match self {
            Node::Tabs { tabs, .. } => tabs.iter().any(|t| t == panel),
            Node::Split { kids, .. } => kids.iter().any(|(_, k)| k.has(panel)),
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Node::Tabs { tabs, .. } => tabs.is_empty(),
            Node::Split { kids, .. } => kids.is_empty(),
        }
    }

    fn panels(&self, out: &mut Vec<String>) {
        match self {
            Node::Tabs { tabs, .. } => out.extend(tabs.iter().cloned()),
            Node::Split { kids, .. } => kids.iter().for_each(|(_, k)| k.panels(out)),
        }
    }

    /// Takes `panel` out; empty groups and splits left with one child fold away.
    fn take(&mut self, panel: &str) -> bool {
        let found = match self {
            Node::Tabs { tabs, active, .. } => match tabs.iter().position(|t| t == panel) {
                Some(i) => {
                    tabs.remove(i);
                    if *active > i || *active >= tabs.len() {
                        *active = active.saturating_sub(1);
                    }
                    true
                }
                None => false,
            },
            Node::Split { kids, .. } => {
                let hit = kids.iter_mut().any(|(_, k)| k.take(panel));
                if hit {
                    kids.retain(|(_, k)| !k.is_empty());
                    normalise(kids);
                }
                hit
            }
        };
        if let Node::Split { kids, .. } = self
            && kids.len() == 1
        {
            *self = kids.remove(0).1;
        }
        found
    }

    fn group_of(&mut self, panel: &str) -> Option<&mut Node> {
        match self {
            Node::Tabs { tabs, .. } if tabs.iter().any(|t| t == panel) => Some(self),
            Node::Tabs { .. } => None,
            Node::Split { kids, .. } => kids.iter_mut().find_map(|(_, k)| k.group_of(panel)),
        }
    }

    /// Puts `new` beside the group holding `panel`, on `side` of it. False when `panel` is not here.
    fn beside(&mut self, panel: &str, side: Side, new: Node) -> bool {
        let axis = if side.upright() { Axis::Row } else { Axis::Column };
        let after = matches!(side, Side::Right | Side::Bottom);
        match self {
            Node::Tabs { tabs, .. } if tabs.iter().any(|t| t == panel) => {
                let old = std::mem::replace(self, Node::tabs(&[]));
                *self = Node::split(axis, if after { vec![old, new] } else { vec![new, old] });
                true
            }
            Node::Tabs { .. } => false,
            Node::Split { axis: a, kids } => {
                let Some(i) = kids.iter().position(|(_, k)| k.has(panel)) else { return false };
                // Same direction as this split: a sibling in it, not a split inside the child.
                if *a == axis && matches!(kids[i].1, Node::Tabs { .. }) {
                    let share = kids[i].0 / 2.0;
                    kids[i].0 = share;
                    kids.insert(if after { i + 1 } else { i }, (share, new));
                    return true;
                }
                kids[i].1.beside(panel, side, new)
            }
        }
    }
}

fn normalise(kids: &mut [(f32, Node)]) {
    let sum: f32 = kids.iter().map(|(s, _)| s.max(0.0)).sum();
    for (s, _) in kids.iter_mut() {
        *s = if sum > 0.0 { s.max(0.0) / sum } else { 1.0 };
    }
}

/// A tab group floating over the work area, with its outer rectangle as [x, y, w, h].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Float {
    pub node: Node,
    pub rect: [f32; 4],
}

impl Float {
    /// Keeps the float inside `screen`, at least `least` big (unless the screen is smaller), so its header and its
    /// corner grip can always be reached. The stored rectangle changes too, not only the drawn one.
    pub fn fit(&mut self, screen: Rect, least: Vec2) {
        let w = self.rect[2].max(least.x).min(screen.width());
        let h = self.rect[3].max(least.y).min(screen.height());
        let x = self.rect[0].min(screen.right() - w).max(screen.left());
        let y = self.rect[1].min(screen.bottom() - h).max(screen.top());
        self.rect = [x, y, w, h];
    }
}

/// Where a dragged panel goes when it is let go.
#[derive(Clone, Debug, PartialEq)]
pub enum Drop {
    /// A new column (left, right) or row (top, bottom) at that window edge, outside any docks already there.
    Edge(Side),
    /// A tab of the group that holds this panel.
    Into(String),
    /// A new dock on one side of the group that holds this panel: a split above, below, left or right of it.
    Beside(String, Side),
    /// A floating dock at this rectangle.
    Float([f32; 4]),
}

/// Every panel's place in a module: the four edges, their sizes, the floating docks and the panels hidden.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub edges: [Option<Node>; 4],
    /// Width of a left or right edge, height of a top or bottom one, in points.
    pub sizes: [f32; 4],
    pub floats: Vec<Float>,
    pub hidden: Vec<String>,
    /// The panels in Laptop's upper group, once the user moved one between its groups (None: the module's default).
    #[serde(default)]
    pub laptop_upper: Option<Vec<String>>,
    /// The upper group's share of Laptop's column, once the user dragged its seam (None: the module's default).
    #[serde(default)]
    pub laptop_share: Option<f32>,
}

impl Tree {
    pub fn edge(&self, side: Side) -> Option<&Node> {
        self.edges[side.index()].as_ref()
    }

    pub fn set_edge(&mut self, side: Side, node: Node, size: f32) {
        self.edges[side.index()] = Some(node);
        self.sizes[side.index()] = size;
    }

    pub fn size(&self, side: Side) -> f32 {
        if self.edge(side).is_some() { self.sizes[side.index()] } else { 0.0 }
    }

    /// Drops every panel `known` does not name, wherever it is (docked, floating or hidden): a saved layout or
    /// workspace may still name a panel a later version merged away. True when any was dropped.
    pub fn forget_unknown(&mut self, known: &[&str]) -> bool {
        let mut names = self.panels();
        names.extend(self.hidden.iter().cloned());
        let mut hit = false;
        for n in names.iter().filter(|n| !known.contains(&n.as_str())) {
            hit |= self.take(n);
        }
        hit
    }

    /// Every panel that is docked or floating, edges first (left, right, top, bottom), then floats.
    pub fn panels(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.edges.iter().flatten().for_each(|n| n.panels(&mut out));
        self.floats.iter().for_each(|f| f.node.panels(&mut out));
        out
    }

    pub fn shown(&self, panel: &str) -> bool {
        self.edges.iter().flatten().any(|n| n.has(panel)) || self.floats.iter().any(|f| f.node.has(panel))
    }

    /// Takes `panel` out of wherever it is (an edge, a float or the hidden list). False when it was nowhere.
    pub fn take(&mut self, panel: &str) -> bool {
        let mut hit = false;
        for e in self.edges.iter_mut() {
            if let Some(n) = e
                && n.take(panel)
            {
                hit = true;
                if n.is_empty() {
                    *e = None;
                }
            }
        }
        for f in self.floats.iter_mut() {
            hit |= f.node.take(panel);
        }
        self.floats.retain(|f| !f.node.is_empty());
        let before = self.hidden.len();
        self.hidden.retain(|h| h != panel);
        hit || before != self.hidden.len()
    }

    /// Puts `panel` (already taken out) at `to`; a drop aimed at a panel that is gone floats it instead.
    pub fn put(&mut self, panel: &str, to: Drop, edge_size: f32) {
        let new = Node::tabs(&[panel]);
        match to {
            Drop::Edge(side) => {
                let i = side.index();
                let axis = if side.upright() { Axis::Row } else { Axis::Column };
                let outer = matches!(side, Side::Left | Side::Top);
                match self.edges[i].take() {
                    None => {
                        self.edges[i] = Some(new);
                        self.sizes[i] = edge_size;
                    }
                    Some(old) => {
                        let grow = self.sizes[i] + edge_size;
                        let mut kids =
                            if outer { vec![(edge_size, new), (self.sizes[i], old)] } else { vec![(self.sizes[i], old), (edge_size, new)] };
                        normalise(&mut kids);
                        self.edges[i] = Some(Node::Split { axis, kids });
                        self.sizes[i] = grow;
                    }
                }
            }
            Drop::Into(target) => match self.group_mut(&target) {
                Some(Node::Tabs { tabs, active, folded }) => {
                    tabs.push(panel.to_string());
                    *active = tabs.len() - 1;
                    *folded = false;
                }
                _ => self.floats.push(Float { node: new, rect: [80.0, 80.0, 260.0, 380.0] }),
            },
            Drop::Beside(target, side) => {
                let placed = self.edges.iter_mut().flatten().any(|n| n.has(&target) && n.beside(&target, side, new.clone()))
                    || self.floats.iter_mut().any(|f| f.node.has(&target) && f.node.beside(&target, side, new.clone()));
                if !placed {
                    self.floats.push(Float { node: new, rect: [80.0, 80.0, 260.0, 380.0] });
                }
            }
            Drop::Float(rect) => self.floats.push(Float { node: new, rect }),
        }
    }

    /// Moves `panel` to `to`. Dropping a panel on its own group, or beside a group where it is the only tab, does nothing.
    pub fn move_panel(&mut self, panel: &str, to: Drop, edge_size: f32) {
        let to = match to {
            Drop::Into(t) if self.group_mut(&t).is_some_and(|g| g.has(panel)) => return,
            // Groups are named by their first tab: pulling that tab out beside its own group aims at a tab that stays.
            Drop::Beside(t, side) if t == panel => {
                let other = match self.group_mut(panel) {
                    Some(Node::Tabs { tabs, .. }) => tabs.iter().find(|x| *x != panel).cloned(),
                    _ => None,
                };
                match other {
                    Some(o) => Drop::Beside(o, side),
                    None => return,
                }
            }
            to => to,
        };
        self.take(panel);
        self.put(panel, to, edge_size);
    }

    pub fn hide(&mut self, panel: &str) {
        self.take(panel);
        self.hidden.push(panel.to_string());
    }

    /// The tab group holding `panel`, docked or floating.
    pub fn group_mut(&mut self, panel: &str) -> Option<&mut Node> {
        for n in self.edges.iter_mut().flatten() {
            if let Some(g) = n.group_of(panel) {
                return Some(g);
            }
        }
        self.floats.iter_mut().find_map(|f| f.node.group_of(panel))
    }

    /// The tree as one right column of two tab groups (the Laptop layout): every docked panel in the upper list (the
    /// user's, else `upper`) in the upper group, the rest in the lower; the upper takes its share (the user's, else
    /// `upper_share`) of the height. Floats stay. Moves made in this view still go to the real tree by name.
    pub fn laptop_view(&self, upper: &[&str], upper_share: f32) -> Tree {
        let list = self.laptop_list(upper);
        let mut docked = Vec::new();
        self.edges.iter().flatten().for_each(|n| n.panels(&mut docked));
        let (up, down): (Vec<String>, Vec<String>) = docked.into_iter().partition(|p| list.contains(p));
        let group = |tabs: Vec<String>| (!tabs.is_empty()).then_some(Node::Tabs { tabs, active: 0, folded: false });
        let kids: Vec<Node> = [group(up), group(down)].into_iter().flatten().collect();
        let mut out = Tree { floats: self.floats.clone(), hidden: self.hidden.clone(), ..Default::default() };
        let width = self.sizes[Side::Right.index()].max(self.sizes[Side::Left.index()]);
        match kids.len() {
            0 => {}
            1 => out.set_edge(Side::Right, kids.into_iter().next().unwrap_or(Node::tabs(&[])), width),
            _ => {
                let share = self.laptop_share.unwrap_or(upper_share).min(1.0).max(0.0);
                let kids = kids.into_iter().zip([share, 1.0 - share]).map(|(k, s)| (s, k)).collect();
                out.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, width);
            }
        }
        out
    }

    fn laptop_list(&self, upper: &[&str]) -> Vec<String> {
        self.laptop_upper.clone().unwrap_or_else(|| upper.iter().map(|p| p.to_string()).collect())
    }

    /// Keeps a move made in the Laptop view: a panel dropped on (or above) the upper group stays in it, one dropped on
    /// (or below) the lower group stays there, instead of snapping back to the module's default grouping.
    pub fn laptop_move(&mut self, panel: &str, to: &Drop, upper: &[&str]) {
        let (target, side) = match to {
            Drop::Into(t) => (t, None),
            Drop::Beside(t, s) => (t, Some(*s)),
            _ => return,
        };
        let mut docked = Vec::new();
        self.edges.iter().flatten().for_each(|n| n.panels(&mut docked));
        if !docked.contains(target) {
            return;
        }
        let mut list = self.laptop_list(upper);
        let to_upper = match side {
            Some(Side::Top) => true,
            Some(Side::Bottom) => false,
            _ => list.contains(target),
        };
        list.retain(|p| p != panel);
        if to_upper {
            list.push(panel.to_string());
        }
        self.laptop_upper = Some(list);
    }

    /// The rectangle of every docked tab group (named by its first tab) inside `area`, and the work area left over.
    /// Left and right columns run the full height; top and bottom rows fit between them.
    pub fn layout(&self, area: Rect) -> (Vec<(String, Rect)>, Rect) {
        let mut out = Vec::new();
        let mut work = area;
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            let Some(n) = self.edge(side) else { continue };
            let s = self.size(side).min(if side.upright() { work.width() } else { work.height() });
            let r = match side {
                Side::Left => Rect::from_min_max(work.min, pos2(work.min.x + s, work.max.y)),
                Side::Right => Rect::from_min_max(pos2(work.max.x - s, work.min.y), work.max),
                Side::Top => Rect::from_min_max(work.min, pos2(work.max.x, work.min.y + s)),
                Side::Bottom => Rect::from_min_max(pos2(work.min.x, work.max.y - s), work.max),
            };
            match side {
                Side::Left => work.min.x = r.max.x,
                Side::Right => work.max.x = r.min.x,
                Side::Top => work.min.y = r.max.y,
                Side::Bottom => work.max.y = r.min.y,
            }
            place(n, r, &mut out);
        }
        (out, work)
    }
}

fn place(n: &Node, r: Rect, out: &mut Vec<(String, Rect)>) {
    match n {
        Node::Tabs { tabs, .. } => {
            if let Some(first) = tabs.first() {
                out.push((first.clone(), r));
            }
        }
        Node::Split { axis, kids } => {
            let mut at = 0.0;
            for (share, k) in kids {
                let kr = match axis {
                    Axis::Row => Rect::from_min_size(pos2(r.min.x + at * r.width(), r.min.y), vec2(share * r.width(), r.height())),
                    Axis::Column => Rect::from_min_size(pos2(r.min.x, r.min.y + at * r.height()), vec2(r.width(), share * r.height())),
                };
                at += share;
                place(k, kr, out);
            }
        }
    }
}

/// The moves that dock a whole float's `panels` together at `to`: the first lands there, the rest join it as tabs of
/// the same group (a float dragged by its header).
pub fn together(panels: &[String], to: Drop) -> Vec<(String, Drop)> {
    let Some(first) = panels.first() else { return Vec::new() };
    std::iter::once((first.clone(), to)).chain(panels[1..].iter().map(|p| (p.clone(), Drop::Into(first.clone())))).collect()
}

/// How far in from a window edge a drop makes a new edge dock, where no group is.
pub const EDGE_REACH: f32 = 28.0;
/// Over a group the edge strip is this thin, so a drop near a dock's outer side still lands in that dock.
pub const EDGE_REACH_OVER_GROUP: f32 = size::GAP_M;
/// The share of a group's width or height, from each side, where a drop splits it instead of adding a tab.
pub const SPLIT_SHARE: f32 = 0.25;

/// Where a drop at `p` would land, given the window `area` and the groups' rectangles from `layout` (and floats, which
/// come later and are drawn over the docks, so the last group under the pointer wins). Over a group: its header (tab
/// bar) adds a tab, a thin strip at the window edge makes a new edge dock, its outer quarters split it, its middle adds
/// a tab. Elsewhere: the edge strips, else a float.
pub fn drop_at(area: Rect, groups: &[(String, Rect)], p: Pos2, float_size: [f32; 2]) -> Drop {
    let edges =
        [(Side::Left, p.x - area.min.x), (Side::Right, area.max.x - p.x), (Side::Top, p.y - area.min.y), (Side::Bottom, area.max.y - p.y)];
    let edge = |reach: f32| edges.iter().filter(|(_, d)| (0.0..reach).contains(d)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|e| e.0);
    if let Some((name, r)) = groups.iter().rev().find(|(_, r)| r.contains(p)) {
        if p.y < r.min.y + size::HEADER {
            return Drop::Into(name.clone());
        }
        if let Some(side) = edge(EDGE_REACH_OVER_GROUP) {
            return Drop::Edge(side);
        }
        let (fx, fy) = ((p.x - r.min.x) / r.width().max(1.0), (p.y - r.min.y) / r.height().max(1.0));
        let near = [(Side::Left, fx), (Side::Right, 1.0 - fx), (Side::Top, fy), (Side::Bottom, 1.0 - fy)];
        let (side, d) = near.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Side::Top, 1.0));
        return if d < SPLIT_SHARE { Drop::Beside(name.clone(), side) } else { Drop::Into(name.clone()) };
    }
    if let Some(side) = edge(EDGE_REACH) {
        return Drop::Edge(side);
    }
    Drop::Float([p.x - 60.0, p.y - 14.0, float_size[0], float_size[1]])
}

/// The rectangle a drop preview fills: the strip, the half or the whole group the panel would land in.
pub fn preview(area: Rect, groups: &[(String, Rect)], to: &Drop, edge_size: f32) -> Option<Rect> {
    let group = |name: &str| groups.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
    match to {
        Drop::Edge(Side::Left) => Some(Rect::from_min_size(area.min, vec2(edge_size, area.height()))),
        Drop::Edge(Side::Right) => Some(Rect::from_min_max(pos2(area.max.x - edge_size, area.min.y), area.max)),
        Drop::Edge(Side::Top) => Some(Rect::from_min_size(area.min, vec2(area.width(), edge_size))),
        Drop::Edge(Side::Bottom) => Some(Rect::from_min_max(pos2(area.min.x, area.max.y - edge_size), area.max)),
        Drop::Into(name) => group(name),
        Drop::Beside(name, side) => group(name).map(|r| match side {
            Side::Left => Rect::from_min_max(r.min, pos2(r.center().x, r.max.y)),
            Side::Right => Rect::from_min_max(pos2(r.center().x, r.min.y), r.max),
            Side::Top => Rect::from_min_max(r.min, pos2(r.max.x, r.center().y)),
            Side::Bottom => Rect::from_min_max(pos2(r.min.x, r.center().y), r.max),
        }),
        Drop::Float(r) => Some(Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3]))),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/tree.rs"]
mod tests;
