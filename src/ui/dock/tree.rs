//! The dock tree: where every panel of a module sits, in one value that templates and saved workspaces store too.
//! Each window edge holds a node; a node is either a group of tabs or a split of nodes side by side or stacked.
//! Panels float as tab groups of their own, or open in a window of their own for another screen. Moving a panel is `take` then `put`, aimed by panel names (a node is the
//! smallest one holding a set of panels), so a drop lands exactly where the preview showed, wherever the panel came
//! from, at any depth: a tab of a group, beside a group, a column or a whole edge, or in the seam between two docks.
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

    /// The split a new dock on this side of another makes: side by side for left and right, stacked for top and bottom.
    fn axis(self) -> Axis {
        if self.upright() { Axis::Row } else { Axis::Column }
    }

    /// Whether a new dock on this side comes after the other one (right of it or below it).
    fn after(self) -> bool {
        matches!(self, Side::Right | Side::Bottom)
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

    /// The least length this node needs along `axis`: a folded group in a column only its header, any other group
    /// its header plus the tallest `body` least of its panels (`width` across), a split the sum of its children
    /// along its own axis and the largest across it.
    pub fn least(&self, axis: Axis, width: f32, body: &dyn Fn(&str) -> f32) -> f32 {
        match self {
            Node::Tabs { tabs, folded, .. } => match axis {
                Axis::Row => width,
                Axis::Column if *folded => super::folded_height(),
                Axis::Column => super::open_height(tabs.iter().map(|t| body(t)).fold(0.0, f32::max)),
            },
            Node::Split { axis: own, kids } => {
                let each = kids.iter().map(|(_, k)| k.least(axis, width, body));
                if *own == axis { each.sum() } else { each.fold(0.0, f32::max) }
            }
        }
    }

    /// The least height this node can work in: in each column one dock is open at its least and the others are folded
    /// to their headers, whichever dock that is.
    pub fn tightest(&self, body: &dyn Fn(&str) -> f32) -> f32 {
        match self {
            Node::Tabs { .. } => self.least(Axis::Column, 0.0, body),
            Node::Split { axis: Axis::Row, kids } => kids.iter().map(|(_, k)| k.tightest(body)).fold(0.0, f32::max),
            Node::Split { axis: Axis::Column, kids } => {
                let shut = |k: &Node| if matches!(k, Node::Tabs { .. }) { super::folded_height() } else { k.tightest(body) };
                let open = kids.iter().map(|(_, k)| k.tightest(body) - shut(k)).fold(0.0, f32::max);
                kids.iter().map(|(_, k)| shut(k)).sum::<f32>() + open
            }
        }
    }

    /// `least` as a child of a split along `axis`: a split in a column folds docks of its own when it is short.
    pub fn least_in_split(&self, axis: Axis, width: f32, body: &dyn Fn(&str) -> f32) -> f32 {
        match self {
            Node::Split { .. } if axis == Axis::Column => self.tightest(body),
            _ => self.least(axis, width, body),
        }
    }

    /// Whether every group here is folded to its header.
    pub fn all_folded(&self) -> bool {
        match self {
            Node::Tabs { folded, .. } => *folded,
            Node::Split { kids, .. } => kids.iter().all(|(_, k)| k.all_folded()),
        }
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

    /// The open tab of every group here.
    fn fronts(&self, out: &mut Vec<String>) {
        match self {
            Node::Tabs { tabs, active, .. } => out.extend(tabs.get(*active).or(tabs.last()).cloned()),
            Node::Split { kids, .. } => kids.iter().for_each(|(_, k)| k.fronts(out)),
        }
    }

    /// The drops that would put `panel` back here, the closest first: into its group with any of its tabs, then beside
    /// the docks around it. None when it is the only panel here.
    fn places_of(&self, panel: &str) -> Vec<Drop> {
        match self {
            Node::Tabs { tabs, .. } => tabs.iter().filter(|t| *t != panel).map(|t| Drop::Into(t.clone())).collect(),
            Node::Split { axis, kids } => {
                let Some(i) = kids.iter().position(|(_, k)| k.has(panel)) else { return Vec::new() };
                let mut out = kids[i].1.places_of(panel);
                let (before, after) = if *axis == Axis::Row { (Side::Left, Side::Right) } else { (Side::Top, Side::Bottom) };
                if let Some(n) = i.checked_sub(1) {
                    out.push(Drop::Beside(kids[n].1.names(), after));
                }
                if let Some((_, next)) = kids.get(i + 1) {
                    out.push(Drop::Beside(next.names(), before));
                }
                out
            }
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
            Node::Split { axis, kids } => {
                let hit = kids.iter_mut().any(|(_, k)| k.take(panel));
                if hit {
                    kids.retain(|(_, k)| !k.is_empty());
                    // A child left as a split going this way (its other children folded away) joins this one, so a
                    // row of columns stays one row and `across` counts every column.
                    let mut flat = Vec::new();
                    for (share, k) in kids.drain(..) {
                        match k {
                            Node::Split { axis: a, kids: inner } if a == *axis => {
                                flat.extend(inner.into_iter().map(|(s, n)| (s * share, n)));
                            }
                            k => flat.push((share, k)),
                        }
                    }
                    *kids = flat;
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

    /// Puts `new` on `side` of the smallest node holding every panel of `set` (a group, a column of groups, a whole
    /// edge). Beside a child of a split going the same way, it becomes a sibling taking half that child's room; at the
    /// end of a split going the same way, a new last or first child; otherwise the node splits. False when `set` is
    /// not all here.
    fn beside(&mut self, set: &[String], side: Side, new: Node) -> bool {
        if !self.has_all(set) {
            return false;
        }
        let axis = side.axis();
        if let Node::Split { axis: a, kids } = self
            && let Some(i) = kids.iter().position(|(_, k)| k.has_all(set))
        {
            if *a == axis && kids[i].1.is_smallest(set) {
                let share = kids[i].0 / 2.0;
                kids[i].0 = share;
                kids.insert(if side.after() { i + 1 } else { i }, (share, new));
                return true;
            }
            return kids[i].1.beside(set, side, new);
        }
        match self {
            Node::Split { axis: a, kids } if *a == axis => {
                let share = 1.0 / kids.len().max(1) as f32;
                if side.after() {
                    kids.push((share, new));
                } else {
                    kids.insert(0, (share, new));
                }
                normalise(kids);
            }
            _ => {
                let old = std::mem::replace(self, Node::tabs(&[]));
                *self = Node::split(axis, if side.after() { vec![old, new] } else { vec![new, old] });
            }
        }
        true
    }

    /// Puts `new` in the seam between the neighbours holding `a` and `b` in the split that parts them; each gives up a
    /// third of its room, so the new dock sits between them and neither is replaced. False when no split parts them.
    fn between(&mut self, a: &[String], b: &[String], new: Node) -> bool {
        let Node::Split { kids, .. } = self else { return false };
        let ia = kids.iter().position(|(_, k)| k.has_all(a));
        let ib = kids.iter().position(|(_, k)| k.has_all(b));
        match (ia, ib) {
            (Some(i), Some(j)) if i == j => kids[i].1.between(a, b, new),
            (Some(i), Some(j)) => {
                let (lo, hi) = (i.min(j), i.max(j));
                let give = (kids[lo].0 + kids[hi].0) / 3.0;
                kids[lo].0 *= 2.0 / 3.0;
                kids[hi].0 *= 2.0 / 3.0;
                kids.insert(lo + 1, (give, new));
                true
            }
            _ => false,
        }
    }

    /// Whether this node holds every panel of `set` (and `set` names one).
    pub fn has_all(&self, set: &[String]) -> bool {
        !set.is_empty() && set.iter().all(|p| self.has(p))
    }

    /// Whether this is the smallest node holding all of `set`: no child holds them all.
    fn is_smallest(&self, set: &[String]) -> bool {
        self.has_all(set)
            && match self {
                Node::Tabs { .. } => true,
                Node::Split { kids, .. } => !kids.iter().any(|(_, k)| k.has_all(set)),
            }
    }

    /// How many columns (at a left or right edge) or rows (at the top or bottom) side by side this node is.
    pub fn across(&self, side: Side) -> f32 {
        match self {
            Node::Split { axis, kids } if (*axis == Axis::Row) == side.upright() => kids.len().max(1) as f32,
            _ => 1.0,
        }
    }
}

fn normalise(kids: &mut [(f32, Node)]) {
    let sum: f32 = kids.iter().map(|(s, _)| s.max(0.0)).sum();
    for (s, _) in kids.iter_mut() {
        *s = if sum > 0.0 { s.max(0.0) / sum } else { 1.0 };
    }
}

/// One child of a split, for `share_out`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// The part of the free room it asks for.
    pub share: f32,
    /// The least length it keeps while it is shown.
    pub least: f32,
    /// A length it keeps whatever the shares say (a folded group: its header).
    pub fixed: Option<f32>,
}

/// Lets the open children shrink to `tight` when they do not all fit `room` at their least, so that a dock folds only
/// when shrinking is not enough.
pub fn squeeze(room: f32, slots: &mut [Slot], tight: &[f32]) {
    if slots.iter().map(|s| s.fixed.unwrap_or(s.least)).sum::<f32>() <= room {
        return;
    }
    for (slot, tight) in slots.iter_mut().zip(tight).filter(|(s, _)| s.fixed.is_none()) {
        slot.least = slot.least.min(*tight);
    }
}

/// Folds children to `header` until the rest fit `room` at their least, so a dock is whole or shut, never cut.
/// `order` names the children that may fold, the ones to keep open first; the first of them always stays open, and a
/// later one that still fits stays open too.
pub fn fold_to_fit(room: f32, slots: &mut [Slot], header: f32, order: &[usize]) {
    let shut = |i: usize, s: &Slot| s.fixed.unwrap_or(if order.contains(&i) { header } else { s.least });
    let mut used: f32 = slots.iter().enumerate().map(|(i, s)| shut(i, s)).sum();
    for (n, i) in order.iter().enumerate() {
        let more = slots[*i].least - header;
        if n == 0 || used + more <= room {
            used += more;
        } else {
            slots[*i].fixed = Some(header);
        }
    }
}

/// Divides `room` between the children of a split: a fixed one keeps its length, the rest share what is left by
/// their shares but never below their least. A child pushed to its least takes room from the others, so a small
/// window or a dragged seam cannot squash a list. When even the leasts do not fit, the free children shrink together.
pub fn share_out(room: f32, slots: &[Slot]) -> Vec<f32> {
    let mut len: Vec<f32> = slots.iter().map(|s| s.fixed.unwrap_or(0.0)).collect();
    let mut pinned: Vec<bool> = slots.iter().map(|s| s.fixed.is_some()).collect();
    loop {
        let left = (room - (0..slots.len()).filter(|i| pinned[*i]).map(|i| len[i]).sum::<f32>()).max(0.0);
        let shares: f32 = (0..slots.len()).filter(|i| !pinned[*i]).map(|i| slots[i].share).sum::<f32>().max(1e-3);
        let short: Vec<usize> = (0..slots.len()).filter(|i| !pinned[*i] && left * slots[*i].share / shares < slots[*i].least).collect();
        if short.is_empty() {
            for i in (0..slots.len()).filter(|i| !pinned[*i]) {
                len[i] = left * slots[i].share / shares;
            }
            break;
        }
        for i in short {
            len[i] = slots[i].least;
            pinned[i] = true;
        }
    }
    let kept: f32 = slots.iter().zip(&len).filter(|(s, _)| s.fixed.is_some()).map(|(_, l)| *l).sum();
    let free: f32 = slots.iter().zip(&len).filter(|(s, _)| s.fixed.is_none()).map(|(_, l)| *l).sum();
    if kept + free > room && free > 0.0 {
        let k = ((room - kept).max(0.0)) / free;
        for (s, l) in slots.iter().zip(len.iter_mut()) {
            if s.fixed.is_none() {
                *l *= k;
            }
        }
    }
    len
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

/// A panel in a window of its own, for another screen, and where it goes back to when that window closes: the first of
/// these places that is still there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Torn {
    pub panel: String,
    pub back: Vec<Drop>,
}

/// Where a dragged panel goes when it is let go, or a closed one when it comes back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Drop {
    /// A new column (left, right) or row (top, bottom) at that window edge, outside any docks already there.
    Edge(Side),
    /// A tab of the group that holds this panel.
    Into(String),
    /// A new dock on one side of the smallest node holding all these panels: one group (its tabs), a column of
    /// groups or a whole edge.
    Beside(Vec<String>, Side),
    /// A new dock in the seam between two neighbouring docks: the one holding all of the first panels and the one
    /// holding all of the second. Both stay and give it room.
    Between(Vec<String>, Vec<String>),
    /// A floating dock at this rectangle.
    Float([f32; 4]),
}

impl Drop {
    /// A new dock on `side` of the group holding `panel`.
    pub fn beside(panel: &str, side: Side) -> Drop {
        Drop::Beside(vec![panel.to_string()], side)
    }
}

/// Every panel's place in a module: the four edges, their sizes, the floating docks and the panels hidden.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub edges: [Option<Node>; 4],
    /// Width of a left or right edge, height of a top or bottom one, in points.
    pub sizes: [f32; 4],
    pub floats: Vec<Float>,
    pub hidden: Vec<String>,
    /// Panels in windows of their own. Layouts saved before these existed have none.
    #[serde(default)]
    pub windows: Vec<Torn>,
    /// The size each edge gets back when a mode that resized it ends (`lend`). Saved with the layout, so closing Kiln
    /// in that mode loses nothing.
    #[serde(default)]
    pub lent: [Option<f32>; 4],
}

impl Tree {
    pub fn edge(&self, side: Side) -> Option<&Node> {
        self.edges[side.index()].as_ref()
    }

    pub fn set_edge(&mut self, side: Side, node: Node, size: f32) {
        self.edges[side.index()] = Some(node);
        self.sizes[side.index()] = size;
    }

    /// Gives an edge another `size` for as long as a mode lasts; None gives it its own size back. True when that
    /// changed the layout.
    pub fn lend(&mut self, side: Side, size: Option<f32>) -> bool {
        let (own, lent) = (&mut self.sizes[side.index()], &mut self.lent[side.index()]);
        match (size, *lent) {
            (Some(size), None) => *lent = Some(std::mem::replace(own, size)),
            (None, Some(was)) => {
                *own = was;
                *lent = None;
            }
            _ => return false,
        }
        true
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

    /// Every panel that shows: edges first (left, right, top, bottom), then floats, then windows.
    pub fn panels(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.edges.iter().flatten().for_each(|n| n.panels(&mut out));
        self.floats.iter().for_each(|f| f.node.panels(&mut out));
        out.extend(self.windows.iter().map(|w| w.panel.clone()));
        out
    }

    /// Whether `panel` is docked or floating here, so another panel can go beside it. One in a window of its own is shown
    /// but has nothing beside it.
    pub fn docked(&self, panel: &str) -> bool {
        self.nodes().any(|n| n.has(panel))
    }

    /// Whether `panel` is open anywhere: docked, floating or in a window of its own.
    pub fn shown(&self, panel: &str) -> bool {
        self.docked(panel) || self.windows.iter().any(|w| w.panel == panel)
    }

    /// Whether the layout says anything about `panel`: where it is, or that the user hid it. False for a panel that a
    /// later version added.
    pub fn knows(&self, panel: &str) -> bool {
        self.shown(panel) || self.hidden.iter().any(|h| h == panel)
    }

    /// Gives `panel` its place `to` when the layout does not know it, leaving the tab it joins in front. True when it
    /// did.
    pub fn adopt(&mut self, panel: &str, to: Drop, size: f32) -> bool {
        if self.knows(panel) {
            return false;
        }
        let front = match &to {
            Drop::Into(target) => match self.group_mut(target) {
                Some(Node::Tabs { tabs, active, .. }) => tabs.get(*active).cloned(),
                _ => None,
            },
            _ => None,
        };
        self.move_panel(panel, to, size);
        if let Some(front) = front
            && let Some(Node::Tabs { tabs, active, .. }) = self.group_mut(&front)
        {
            *active = tabs.iter().position(|p| *p == front).unwrap_or(0);
        }
        true
    }

    /// The panels in front: each group's open tab, folded or not, and every panel in a window of its own.
    pub fn fronts(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.nodes().for_each(|n| n.fronts(&mut out));
        out.extend(self.windows.iter().map(|w| w.panel.clone()));
        out
    }

    /// Shows a hidden `panel` where it belongs: a tab beside the first shown panel of its `family`, or at the `home`
    /// edge (below or after the docks already there). A panel that shows already stays where it is.
    pub fn bring_back(&mut self, panel: &str, family: &[&str], home: Side, edge_size: f32) {
        if self.shown(panel) {
            return;
        }
        let to = match family.iter().find(|p| **p != panel && self.nodes().any(|n| n.has(p))) {
            Some(p) => Drop::Into(p.to_string()),
            None => match self.edge(home) {
                Some(n) => Drop::Beside(n.names(), if home.upright() { Side::Bottom } else { Side::Right }),
                None => Drop::Edge(home),
            },
        };
        self.move_panel(panel, to, edge_size);
    }

    /// Moves `panel` to a window of its own, which knows the place it came from.
    pub fn tear(&mut self, panel: &str) {
        let back = self.places_of(panel);
        if back.is_empty() {
            return;
        }
        self.take(panel);
        self.windows.push(Torn { panel: panel.to_string(), back });
    }

    /// Puts a `panel` whose window closed back where it came from, or as near as what is left allows.
    pub fn untear(&mut self, panel: &str, edge_size: impl Fn(Side) -> f32) {
        let Some(torn) = self.windows.iter().find(|w| w.panel == panel).cloned() else { return };
        self.take(panel);
        let to = torn.back.into_iter().find(|to| self.takes(to));
        match to {
            // An edge it left empty still has the width the user gave it.
            Some(Drop::Edge(side)) if self.edge(side).is_none() => self.put(panel, Drop::Edge(side), self.sizes[side.index()]),
            Some(Drop::Edge(side)) => self.bring_back(panel, &[], side, edge_size(side)),
            // `put`, not `move_panel`: the edge kept its width when the panel left, so it must not grow now.
            Some(to) => self.put(panel, to, 0.0),
            None => self.hidden.push(panel.to_string()),
        }
    }

    /// Takes `panel` out of wherever it is (an edge, a float, its own window or the hidden list). False when it was
    /// nowhere.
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
        let before = self.hidden.len() + self.windows.len();
        self.hidden.retain(|h| h != panel);
        self.windows.retain(|w| w.panel != panel);
        hit || before != self.hidden.len() + self.windows.len()
    }

    /// Puts `panel` (already taken out) at `to`; a drop aimed at a panel that is gone floats it instead.
    pub fn put(&mut self, panel: &str, to: Drop, edge_size: f32) {
        let new = Node::tabs(&[panel]);
        let lost = Float { node: new.clone(), rect: [80.0, 80.0, 260.0, 380.0] };
        match to {
            Drop::Edge(side) => {
                let i = side.index();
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
                        self.edges[i] = Some(Node::Split { axis: side.axis(), kids });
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
                _ => self.floats.push(lost),
            },
            Drop::Beside(set, side) => {
                if !self.nodes_mut().any(|n| n.has_all(&set) && n.beside(&set, side, new.clone())) {
                    self.floats.push(lost);
                }
            }
            Drop::Between(a, b) => {
                if !self.nodes_mut().any(|n| n.has_all(&a) && n.has_all(&b) && n.between(&a, &b, new.clone())) {
                    self.floats.push(lost);
                }
            }
            Drop::Float(rect) => self.floats.push(Float { node: new, rect }),
        }
    }

    /// Every edge's and float's root node.
    fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.edges.iter().flatten().chain(self.floats.iter().map(|f| &f.node))
    }

    fn nodes_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.edges.iter_mut().flatten().chain(self.floats.iter_mut().map(|f| &mut f.node))
    }

    /// How many columns or rows side by side each edge holds now.
    fn across(&self) -> [f32; 4] {
        let mut out = [0.0; 4];
        for side in Side::ALL {
            out[side.index()] = self.edge(side).map_or(0.0, |n| n.across(side));
        }
        out
    }

    /// Keeps each column (row) of an edge as wide as it was when the edge gains one beside it.
    fn rescale(&mut self, before: [f32; 4]) {
        let now = self.across();
        for i in 0..4 {
            if before[i] > 0.0 && now[i] > 0.0 && now[i] != before[i] {
                self.sizes[i] *= now[i] / before[i];
            }
        }
    }

    /// Moves `panel` to `to`. A drop that would put it back where it is (on its own group, beside or next to a dock
    /// that is only itself) does nothing; the panel itself is left out of the names a drop aims at.
    pub fn move_panel(&mut self, panel: &str, to: Drop, edge_size: f32) {
        let keep = |set: Vec<String>| -> Vec<String> { set.into_iter().filter(|p| p != panel).collect() };
        let to = match to {
            Drop::Into(t) if self.group_mut(&t).is_some_and(|g| g.has(panel)) => return,
            Drop::Beside(set, side) => {
                let set = keep(set);
                if set.is_empty() {
                    return;
                }
                Drop::Beside(set, side)
            }
            Drop::Between(a, b) => {
                let (a, b) = (keep(a), keep(b));
                if a.is_empty() || b.is_empty() {
                    return;
                }
                Drop::Between(a, b)
            }
            to => to,
        };
        self.take(panel);
        // Only a drop beside a whole edge (its side by the work area) widens the edge, by one column as wide as its
        // others, as its preview shows; every other drop splits room the edge already has.
        let whole = match &to {
            Drop::Beside(set, _) => self.edges.iter().flatten().any(|n| n.names() == *set),
            _ => false,
        };
        let before = self.across();
        self.put(panel, to, edge_size);
        if whole {
            self.rescale(before);
        }
    }

    pub fn hide(&mut self, panel: &str) {
        self.take(panel);
        self.hidden.push(panel.to_string());
    }

    /// The drops that would put a docked or floating `panel` back where it is now, the closest first. None at all when it
    /// is neither.
    fn places_of(&self, panel: &str) -> Vec<Drop> {
        let has = |n: &Node| n.has(panel);
        let (node, last) = if let Some(side) = Side::ALL.into_iter().find(|s| self.edge(*s).is_some_and(has)) {
            (self.edge(side), Drop::Edge(side))
        } else if let Some(float) = self.floats.iter().find(|f| has(&f.node)) {
            (Some(&float.node), Drop::Float(float.rect))
        } else {
            return Vec::new();
        };
        let mut places = node.map(|n| n.places_of(panel)).unwrap_or_default();
        places.push(last);
        places
    }

    /// The drop that puts `panel` back where it is now once it was taken out, or where it came from when it is in a
    /// window of its own; None when it is not shown.
    pub fn place_of(&self, panel: &str) -> Option<Drop> {
        match self.windows.iter().find(|w| w.panel == panel) {
            Some(torn) => torn.back.iter().find(|to| self.takes(to)).cloned(),
            None => self.places_of(panel).into_iter().next(),
        }
    }

    /// Whether `to` still names docks that are here: the ones a kept place aimed at may have gone.
    pub fn takes(&self, to: &Drop) -> bool {
        let here = |set: &[String]| self.nodes().any(|n| n.has_all(set));
        match to {
            Drop::Edge(_) | Drop::Float(_) => true,
            Drop::Into(p) => here(std::slice::from_ref(p)),
            Drop::Beside(set, _) => here(set),
            Drop::Between(a, b) => here(&[a.clone(), b.clone()].concat()),
        }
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

    /// Where every drop target sits inside `area` (each tab group, the seams between docks and each edge's side by
    /// the work area), and the work area left over. Left and right columns run the full height; top and bottom rows
    /// fit between them. The dock host draws with gaps and folded groups, so its rectangles differ a little; it builds
    /// its targets with the same `seam` and `inner_side`.
    pub fn layout(&self, area: Rect, edge_size: f32) -> (Vec<Target>, Rect) {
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
            out.push(inner_side(r, side, n.names(), edge_size));
        }
        (out, work)
    }
}

fn place(n: &Node, r: Rect, out: &mut Vec<Target>) {
    match n {
        Node::Tabs { tabs, .. } => {
            if !tabs.is_empty() {
                out.push(Target { rect: r, aim: Aim::Group(tabs.clone()) });
            }
        }
        Node::Split { axis, kids } => {
            let mut at = 0.0;
            let mut rects = Vec::new();
            for (share, k) in kids {
                let kr = match axis {
                    Axis::Row => Rect::from_min_size(pos2(r.min.x + at * r.width(), r.min.y), vec2(share * r.width(), r.height())),
                    Axis::Column => Rect::from_min_size(pos2(r.min.x, r.min.y + at * r.height()), vec2(r.width(), share * r.height())),
                };
                at += share;
                place(k, kr, out);
                rects.push(kr);
            }
            for n in 1..rects.len() {
                out.push(seam(rects[n - 1], rects[n], *axis, kids[n - 1].1.names(), kids[n].1.names()));
            }
        }
    }
}

/// What a spot of the window does with a dropped panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    /// A tab group, by its panels: its tab bar and middle add a tab, its outer quarters split it.
    Group(Vec<String>),
    /// One drop, with the rectangle its preview fills: the seam between two docks, or an edge's side by the work area.
    Zone(Drop, Rect),
}

/// A drop target: where it is and what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub rect: Rect,
    pub aim: Aim,
}

impl Target {
    /// Whether this target names any of `panels` (a group of them, or a seam or side beside them).
    pub fn names_any(&self, panels: &[String]) -> bool {
        let any = |set: &[String]| set.iter().any(|p| panels.contains(p));
        match &self.aim {
            Aim::Group(tabs) => any(tabs),
            // A seam beside docks that are only these panels.
            Aim::Zone(Drop::Between(a, b), _) => [a, b].iter().any(|s| s.iter().all(|p| panels.contains(p))),
            Aim::Zone(_, _) => false,
        }
    }
}

/// How far either side of the line between two docks a drop lands in the seam between them.
pub const SEAM_REACH: f32 = size::GAP_L;

/// The target in the seam between two neighbouring children of a split (`a` before `b`, their full rectangles): a drop
/// there puts the panel between them, shown as the band it will fill (a third of each).
pub fn seam(a: Rect, b: Rect, axis: Axis, a_panels: Vec<String>, b_panels: Vec<String>) -> Target {
    let (rect, preview) = match axis {
        Axis::Row => (
            Rect::from_min_max(pos2(b.left() - SEAM_REACH, a.top().min(b.top())), pos2(b.left() + SEAM_REACH, a.bottom().max(b.bottom()))),
            Rect::from_min_max(pos2(a.left() + a.width() * 2.0 / 3.0, b.top()), pos2(b.left() + b.width() / 3.0, b.bottom())),
        ),
        Axis::Column => (
            // Only a little into the lower dock: its tab bar starts there and a drop on it adds a tab.
            Rect::from_min_max(pos2(a.left().min(b.left()), b.top() - SEAM_REACH), pos2(a.right().max(b.right()), b.top() + size::GAP_S)),
            Rect::from_min_max(pos2(b.left(), a.top() + a.height() * 2.0 / 3.0), pos2(b.right(), b.top() + b.height() / 3.0)),
        ),
    };
    Target { rect, aim: Aim::Zone(Drop::Between(a_panels, b_panels), preview) }
}

/// The target along an edge's side by the work area (`r` is the edge's rectangle): a drop there adds a column (row)
/// to that edge next to the work area, `edge_size` wide.
pub fn inner_side(r: Rect, side: Side, panels: Vec<String>, edge_size: f32) -> Target {
    let (line, toward, preview) = match side {
        Side::Left => (r.right(), Side::Right, Rect::from_min_size(pos2(r.right(), r.top()), vec2(edge_size, r.height()))),
        Side::Right => (r.left(), Side::Left, Rect::from_min_max(pos2(r.left() - edge_size, r.top()), pos2(r.left(), r.bottom()))),
        Side::Top => (r.bottom(), Side::Bottom, Rect::from_min_size(pos2(r.left(), r.bottom()), vec2(r.width(), edge_size))),
        Side::Bottom => (r.top(), Side::Top, Rect::from_min_max(pos2(r.left(), r.top() - edge_size), pos2(r.right(), r.top()))),
    };
    let rect = if side.upright() {
        Rect::from_min_max(pos2(line - SEAM_REACH, r.top()), pos2(line + SEAM_REACH, r.bottom()))
    } else {
        Rect::from_min_max(pos2(r.left(), line - SEAM_REACH), pos2(r.right(), line + SEAM_REACH))
    };
    Target { rect, aim: Aim::Zone(Drop::Beside(panels, toward), preview) }
}

/// The moves that dock a whole float's `panels` together at `to`: the first lands there, the rest join it as tabs of
/// the same group (a float dragged by its header).
pub fn together(panels: &[String], to: Drop) -> Vec<(String, Drop)> {
    let Some(first) = panels.first() else { return Vec::new() };
    std::iter::once((first.clone(), to)).chain(panels[1..].iter().map(|p| (p.clone(), Drop::Into(first.clone())))).collect()
}

/// How far in from a window edge a drop makes a new edge dock, where no dock is.
pub const EDGE_REACH: f32 = 28.0;
/// Over a dock the edge strip is this thin, so a drop near a dock's outer side still lands in that dock.
pub const EDGE_REACH_OVER_GROUP: f32 = size::GAP_M;
/// The share of a group's width or height, from each side, where a drop splits it instead of adding a tab.
pub const SPLIT_SHARE: f32 = 0.25;

/// Where a drop at `p` would land and the rectangle its preview fills, given the window `area` and the targets in the
/// order they are drawn (floats last, over the docks, so the last target under the pointer wins). Over a group: its
/// tab bar adds a tab, a thin strip at the window edge makes a new edge dock, its outer quarters split it, its middle
/// adds a tab. Over a seam or an edge's inner side: that drop. Elsewhere: the edge strips, else a float. A new edge
/// column or row is as wide or high as `edge` says for its side (by `Side`'s order).
pub fn aim(area: Rect, targets: &[Target], p: Pos2, float_size: [f32; 2], edge: [f32; 4]) -> (Drop, Rect) {
    let edge_size = |side: Side| edge[side.index()];
    let edges =
        [(Side::Left, p.x - area.min.x), (Side::Right, area.max.x - p.x), (Side::Top, p.y - area.min.y), (Side::Bottom, area.max.y - p.y)];
    let near = |reach: f32| edges.iter().filter(|(_, d)| (0.0..reach).contains(d)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|e| e.0);
    let strip = |side: Side| match side {
        Side::Left => Rect::from_min_size(area.min, vec2(edge_size(side), area.height())),
        Side::Right => Rect::from_min_max(pos2(area.max.x - edge_size(side), area.min.y), area.max),
        Side::Top => Rect::from_min_size(area.min, vec2(area.width(), edge_size(side))),
        Side::Bottom => Rect::from_min_max(pos2(area.min.x, area.max.y - edge_size(side)), area.max),
    };
    if let Some(t) = targets.iter().rev().find(|t| t.rect.contains(p)) {
        let r = t.rect;
        match &t.aim {
            Aim::Group(tabs) => {
                let into = Drop::Into(tabs[0].clone());
                if p.y < r.min.y + size::HEADER {
                    return (into, r);
                }
                if let Some(side) = near(EDGE_REACH_OVER_GROUP) {
                    return (Drop::Edge(side), strip(side));
                }
                let (fx, fy) = ((p.x - r.min.x) / r.width().max(1.0), (p.y - r.min.y) / r.height().max(1.0));
                let sides = [(Side::Left, fx), (Side::Right, 1.0 - fx), (Side::Top, fy), (Side::Bottom, 1.0 - fy)];
                let (side, d) = sides.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Side::Top, 1.0));
                if d >= SPLIT_SHARE {
                    return (into, r);
                }
                let half = match side {
                    Side::Left => Rect::from_min_max(r.min, pos2(r.center().x, r.max.y)),
                    Side::Right => Rect::from_min_max(pos2(r.center().x, r.min.y), r.max),
                    Side::Top => Rect::from_min_max(r.min, pos2(r.max.x, r.center().y)),
                    Side::Bottom => Rect::from_min_max(pos2(r.min.x, r.center().y), r.max),
                };
                return (Drop::Beside(tabs.clone(), side), half);
            }
            Aim::Zone(to, preview) => {
                if let Some(side) = near(EDGE_REACH_OVER_GROUP) {
                    return (Drop::Edge(side), strip(side));
                }
                return (to.clone(), *preview);
            }
        }
    }
    if let Some(side) = near(EDGE_REACH) {
        return (Drop::Edge(side), strip(side));
    }
    let r = [p.x - 60.0, p.y - 14.0, float_size[0], float_size[1]];
    (Drop::Float(r), Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3])))
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/tree.rs"]
mod tests;
