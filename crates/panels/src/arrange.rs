//! Where everything is drawn, worked out from the layout and the room before anything is drawn. While a panel is dragged,
//! the same function works out a copy of the layout with the panel already moved: that is the preview, so a panel lands
//! exactly where it showed.
use crate::layout::{Axis, Dock, Edge, Layout, Node, Part, Place, Side};
use crate::room::{self, Fit, Room, RowWish, Shown, Slot, Wish};
use egui::{Rect, Vec2, pos2, vec2};
use kiln_look::sizes::{HEADER, SEAM, TOOL, TOOL_HEIGHT, gap};

/// What decides the arrangement besides the layout.
pub(crate) struct Rules<'a> {
    pub fit: Fit,
    pub left: Room,
    pub row: Room,
    /// The part of the module that the work keeps.
    pub work_share: f32,
    /// The least height of a panel's content, and a little less for a column that is too short.
    pub least: &'a dyn Fn(&str) -> [f32; 2],
}

impl Rules<'_> {
    /// The sizes docks at `side` may have.
    pub fn room(&self, side: Side) -> Room {
        match side {
            Side::Left => self.left,
            Side::Right => Room::RIGHT,
            Side::Top | Side::Bottom => self.row,
        }
    }
}

/// A dock and where it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DockAt {
    pub dock: Dock,
    pub rect: Rect,
    /// Only its header shows: it is folded, or there is no room for it now.
    pub shut: bool,
    /// Which floating window it is in.
    pub floating: Option<usize>,
}

/// What a split hangs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Root {
    Edge(Side),
    Floating(usize),
}

impl Root {
    /// Which floating window it is.
    fn floating(self) -> Option<usize> {
        if let Root::Floating(i) = self { Some(i) } else { None }
    }
}

/// What dragging a seam changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Resize {
    /// The size of an edge, now drawn `shown` wide.
    Edge { side: Side, shown: f32, least: f32, most: f32 },
    /// The room of two parts of the split at `path`: their numbers, lengths and least lengths.
    Parts { root: Root, path: Vec<usize>, parts: [usize; 2], lengths: [f32; 2], least: [f32; 2] },
}

/// The line between two docks, or between docks and the work.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seam {
    pub rect: Rect,
    /// Which floating window it is in.
    pub floating: Option<usize>,
    /// What dragging it does; nothing between two folded docks.
    pub resize: Option<Resize>,
}

/// A strip of icons in place of docks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strip {
    /// Left or right of the work.
    pub side: Side,
    pub rect: Rect,
    /// Each panel and its icon.
    pub icons: Vec<(String, Rect)>,
}

/// What letting go of a panel somewhere does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// Over a dock with these panels.
    Dock(Vec<String>),
    /// Over a line or a strip: always this place.
    At(Place),
}

/// Where everything is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Arranged {
    pub area: Rect,
    pub docks: Vec<DockAt>,
    pub seams: Vec<Seam>,
    pub strips: Vec<Strip>,
    pub floating: Vec<Rect>,
    /// Where a dragged panel can go, later ones over earlier ones.
    pub targets: Vec<(Rect, Target)>,
    /// What is left for the work.
    pub work: Rect,
    /// The sides whose docks are out of sight, where nothing can be dropped.
    pub away: Vec<Side>,
    /// The row the user opened still has no room.
    pub opened_needed: bool,
}

/// How far either side of a line a dragged panel is taken to be on it.
const SEAM_REACH: f32 = gap::L;

/// The height of a dock whose content is this high.
fn open_height(content: f32) -> f32 {
    HEADER + gap::S + content + gap::M
}

/// Where the content of an open dock is.
pub(crate) fn content_rect(dock: Rect) -> Rect {
    let min = dock.min + vec2(gap::M, HEADER + gap::S);
    Rect::from_min_max(min, (dock.max - Vec2::splat(gap::M)).max(min))
}

/// Works out where everything is in `area`. With `hidden` the work has it all; the docks at the sides in `away` are left
/// out.
pub(crate) fn arrange(layout: &Layout, area: Rect, rules: &Rules, hidden: bool, away: &[Side]) -> Arranged {
    let mut arranged = Arranged {
        area,
        docks: vec![],
        seams: vec![],
        strips: vec![],
        floating: vec![],
        targets: vec![],
        work: area,
        away: away.to_vec(),
        opened_needed: false,
    };
    if hidden {
        return arranged;
    }
    let edge = |side: Side| layout.edges.get(&side).filter(|_| !away.contains(&side));
    let work = Work { layout, rules };
    let icons = |sides: &[Side]| sides.iter().filter_map(|side| edge(*side)).flat_map(|edge| edge.node.panels()).collect::<Vec<_>>();
    let rest = [Side::Right, Side::Top, Side::Bottom];
    let wish = |side: Side, icons: usize| {
        edge(side).map(|edge| {
            let [least, most] = work.widths(side, edge);
            Wish {
                width: edge.size.max(least).min(most),
                least,
                too_short: work.shortest(&edge.node) > area.height(),
                strip: room::strip_width(icons, area.height()),
            }
        })
    };
    let wishes = [wish(Side::Left, icons(&[Side::Left]).len()), wish(Side::Right, icons(&rest).len())];
    let [left, right] = room::sides(rules.fit, area.width(), rules.work_share, wishes);
    // Rows go with the right side: once that is a strip there is no room for them either.
    let only_strips = rules.fit == Fit::Strips || matches!(right, Shown::Strip(_));
    if only_strips || matches!(left, Shown::Strip(_)) {
        arranged.strip(Side::Left, icons(&[Side::Left]), icons(&[Side::Left]));
    } else if let (Some(edge), Shown::Docks(width)) = (edge(Side::Left), left) {
        work.edge(&mut arranged, Side::Left, edge, width);
    }
    if only_strips {
        let first = rest.into_iter().find(|side| edge(*side).is_some());
        arranged.strip(Side::Right, icons(&rest), icons(first.as_slice()));
    } else {
        if let (Some(edge), Shown::Docks(width)) = (edge(Side::Right), right) {
            work.edge(&mut arranged, Side::Right, edge, width);
        }
        work.rows(&mut arranged, [edge(Side::Top), edge(Side::Bottom)]);
    }
    work.floating(&mut arranged);
    arranged
}

impl Arranged {
    /// Where `panel` is: its dock, or its icon in a strip.
    pub fn place_of(&self, panel: &str) -> Option<Rect> {
        let dock = self.docks.iter().rev().find(|at| at.dock.tabs.iter().any(|tab| tab == panel)).map(|at| at.rect);
        dock.or_else(|| self.strips.iter().flat_map(|strip| &strip.icons).find(|(name, _)| name == panel).map(|(_, rect)| *rect))
    }

    /// Puts a strip of these icons at the left or right of the work. A panel dropped on it goes under `edge`, the docks of
    /// one edge.
    fn strip(&mut self, side: Side, panels: Vec<String>, edge: Vec<String>) {
        if panels.is_empty() {
            return;
        }
        let rect = self.cut(side, room::strip_width(panels.len(), self.work.height()));
        let down = room::icons_down(rect.height());
        let start = rect.min + vec2(if side == Side::Right { SEAM } else { 0.0 } + gap::S, gap::S);
        let step = vec2(TOOL + gap::S, TOOL_HEIGHT + gap::S);
        let icon = |i: usize| Rect::from_min_size(start + vec2((i / down) as f32, (i % down) as f32) * step, vec2(TOOL, TOOL_HEIGHT));
        let icons = panels.into_iter().enumerate().map(|(i, panel)| (panel, icon(i))).collect();
        self.seams.push(Seam { rect: line(rect, side), floating: None, resize: None });
        self.strips.push(Strip { side, rect, icons });
        self.targets.push((rect, Target::At(Place::Beside(edge, Side::Bottom))));
    }

    /// Takes `size` from a side of the work.
    fn cut(&mut self, side: Side, size: f32) -> Rect {
        let (rect, work) = match side {
            Side::Left => self.work.split_left_right_at_x((self.work.left() + size).min(self.work.right())),
            Side::Right => swap(self.work.split_left_right_at_x((self.work.right() - size).max(self.work.left()))),
            Side::Top => self.work.split_top_bottom_at_y((self.work.top() + size).min(self.work.bottom())),
            Side::Bottom => swap(self.work.split_top_bottom_at_y((self.work.bottom() - size).max(self.work.top()))),
        };
        self.work = work;
        rect
    }
}

fn swap((a, b): (Rect, Rect)) -> (Rect, Rect) {
    (b, a)
}

/// The line between docks at `side`, in `rect`, and the work.
fn line(rect: Rect, side: Side) -> Rect {
    match side {
        Side::Left => rect.with_min_x(rect.right() - SEAM),
        Side::Right => rect.with_max_x(rect.left() + SEAM),
        Side::Top => rect.with_min_y(rect.bottom() - SEAM),
        Side::Bottom => rect.with_max_y(rect.top() + SEAM),
    }
}

/// `rect` without that line.
fn without_line(rect: Rect, side: Side) -> Rect {
    match side {
        Side::Left => rect.with_max_x(rect.right() - SEAM),
        Side::Right => rect.with_min_x(rect.left() + SEAM),
        Side::Top => rect.with_max_y(rect.bottom() - SEAM),
        Side::Bottom => rect.with_min_y(rect.top() + SEAM),
    }
}

/// How long a rectangle is along `axis`.
fn along(size: Vec2, axis: Axis) -> f32 {
    if axis == Axis::Row { size.x } else { size.y }
}

/// Works out the parts of one arrangement.
struct Work<'a> {
    layout: &'a Layout,
    rules: &'a Rules<'a>,
}

impl Work<'_> {
    /// The height a dock needs, with all its room (`tight` false) or in a short column.
    fn dock_height(&self, dock: &Dock, tight: bool) -> f32 {
        if dock.folded {
            return HEADER;
        }
        open_height(dock.tabs.iter().map(|tab| (self.rules.least)(tab)[usize::from(tight)]).fold(0.0, f32::max))
    }

    /// The height a node needs with every dock open that is not folded.
    fn height(&self, node: &Node) -> f32 {
        match node {
            Node::Dock(dock) => self.dock_height(dock, false),
            Node::Split { axis, parts } => {
                let heights = parts.iter().map(|part| self.height(&part.node));
                if *axis == Axis::Column { heights.sum::<f32>() + lines(parts) } else { heights.fold(0.0, f32::max) }
            }
        }
    }

    /// The least height a node works in: in each column one dock is open, whichever it is, and the others show only
    /// their headers.
    fn shortest(&self, node: &Node) -> f32 {
        match node {
            Node::Dock(dock) => self.dock_height(dock, true),
            Node::Split { axis: Axis::Row, parts } => parts.iter().map(|part| self.shortest(&part.node)).fold(0.0, f32::max),
            Node::Split { axis: Axis::Column, parts } => {
                let shut = |node: &Node| if matches!(node, Node::Dock(_)) { HEADER } else { self.shortest(node) };
                let open = parts.iter().map(|part| self.shortest(&part.node) - shut(&part.node)).fold(0.0, f32::max);
                parts.iter().map(|part| shut(&part.node)).sum::<f32>() + open + lines(parts)
            }
        }
    }

    /// The least size of a node along `axis`, as a part of a split.
    fn least(&self, node: &Node, axis: Axis) -> [f32; 2] {
        match (axis, node) {
            (Axis::Row, _) => [least_width(node, self.rules.left.least); 2],
            (Axis::Column, Node::Dock(dock)) => [self.dock_height(dock, false), self.dock_height(dock, true)],
            // A split inside a column folds docks of its own.
            (Axis::Column, _) => [self.shortest(node); 2],
        }
    }

    /// Docks at an edge, `size` wide or high.
    fn edge(&self, arranged: &mut Arranged, side: Side, edge: &Edge, size: f32) {
        let rect = arranged.cut(side, size);
        let inner = without_line(rect, side);
        self.node(arranged, &edge.node, inner, Root::Edge(side), vec![]);
        let [least, most] = if side.is_upright() { self.widths(side, edge) } else { self.heights(side, edge) };
        let folded = !side.is_upright() && size <= folded_row(side, edge) + 0.5;
        let resize = Resize::Edge { side, shown: size, least, most };
        let line = line(rect, side);
        arranged.seams.push(Seam { rect: line, floating: None, resize: (!folded).then_some(resize) });
        let (inward, reach) = match side {
            Side::Left => (Side::Right, vec2(SEAM_REACH, 0.0)),
            Side::Right => (Side::Left, vec2(SEAM_REACH, 0.0)),
            Side::Top => (Side::Bottom, vec2(0.0, SEAM_REACH)),
            Side::Bottom => (Side::Top, vec2(0.0, SEAM_REACH)),
        };
        arranged.targets.push((line.expand2(reach), Target::At(Place::Beside(edge.node.panels(), inward))));
    }

    /// The least and the most width of docks at the left or right. Docks beside each other inside a column need more
    /// than one column does.
    fn widths(&self, side: Side, edge: &Edge) -> [f32; 2] {
        let (room, columns) = (self.rules.room(side), edge.node.across(side) as f32);
        let most = room.most * columns;
        [(room.least * columns).max(least_width(&edge.node, self.rules.left.least) + SEAM).min(most), most]
    }

    /// The least and the most height of docks at the top or bottom that are not folded.
    fn heights(&self, side: Side, edge: &Edge) -> [f32; 2] {
        let (room, rows) = (self.rules.row, edge.node.across(side) as f32);
        let most = room.most * rows;
        [(room.least * rows).max(self.height(&edge.node) + SEAM).min(most), most]
    }

    /// The docks at the top and bottom, between those at the sides.
    fn rows(&self, arranged: &mut Arranged, edges: [Option<&Edge>; 2]) {
        let sides = [Side::Top, Side::Bottom];
        let opened = self.layout.opened.as_deref();
        let wish = |i: usize| {
            edges[i].map_or(RowWish::default(), |edge| {
                let ([least, most], folded) = (self.heights(sides[i], edge), folded_row(sides[i], edge));
                let height = if edge.node.is_folded() { folded } else { edge.size.max(least).min(most) };
                RowWish { height, least: least.min(height), folded, opened: opened.is_some_and(|panel| edge.node.has(panel)) }
            })
        };
        let wishes = [wish(0), wish(1)];
        let share = self.rules.work_share;
        let unopened = room::rows(arranged.work.height(), share, wishes.map(|wish| RowWish { opened: false, ..wish }));
        arranged.opened_needed =
            (0..2).any(|i| wishes[i].opened && unopened[i] <= wishes[i].folded && !edges[i].is_some_and(|e| e.node.is_folded()));
        let heights = room::rows(arranged.work.height(), share, wishes);
        for (i, edge) in edges.into_iter().enumerate() {
            if let Some(edge) = edge {
                self.edge(arranged, sides[i], edge, heights[i]);
            }
        }
    }

    /// The floating docks, whole inside the module however small it became.
    fn floating(&self, arranged: &mut Arranged) {
        for (i, float) in self.layout.floating.iter().enumerate() {
            let [x, y, width, height] = float.rect.map(|n| if n.is_finite() { n } else { 0.0 });
            let folded = matches!(&float.node, Node::Dock(dock) if dock.folded);
            let least = vec2(least_width(&float.node, self.rules.left.least), self.height(&float.node));
            let want = if folded { vec2(width.min(self.rules.left.least), HEADER) } else { vec2(width, height).max(least) };
            let size = want.min(arranged.area.size());
            let min = pos2(x, y).min(arranged.area.max - size).max(arranged.area.min);
            let rect = Rect::from_min_size(min, size);
            arranged.floating.push(rect);
            self.node(arranged, &float.node, rect, Root::Floating(i), vec![]);
        }
    }

    /// A node in its rectangle, with everything in it.
    fn node(&self, arranged: &mut Arranged, node: &Node, rect: Rect, root: Root, path: Vec<usize>) {
        let (axis, parts) = match node {
            Node::Dock(dock) => {
                arranged.docks.push(DockAt {
                    dock: dock.clone(),
                    rect,
                    shut: dock.folded || rect.height() <= HEADER + 0.5,
                    floating: root.floating(),
                });
                arranged.targets.push((rect, Target::Dock(dock.tabs.clone())));
                return;
            }
            Node::Split { axis, parts } => (*axis, parts),
        };
        let mut slots: Vec<Slot> = parts.iter().map(|part| self.slot(part, axis)).collect();
        let room = along(rect.size(), axis) - lines(parts);
        if axis == Axis::Column {
            room::fold_to_fit(room, &mut slots, HEADER);
        }
        let lengths = room::share_out(room, &slots);
        let mut at = rect.min;
        let mut rects = Vec::new();
        for (i, (part, length)) in parts.iter().zip(&lengths).enumerate() {
            let (size, step) = match axis {
                Axis::Row => (vec2(*length, rect.height()), vec2(length + SEAM, 0.0)),
                Axis::Column => (vec2(rect.width(), *length), vec2(0.0, length + SEAM)),
            };
            rects.push(Rect::from_min_size(at, size));
            self.node(arranged, &part.node, rects[i], root, [path.as_slice(), &[i]].concat());
            at += step;
        }
        for i in 1..parts.len() {
            let between = match axis {
                Axis::Row => Rect::from_min_max(rects[i - 1].right_top(), rects[i].left_bottom()),
                Axis::Column => Rect::from_min_max(rects[i - 1].left_bottom(), rects[i].right_top()),
            };
            // A folded dock has no room to give: the nearest open ones on each side do.
            let open = |i: &usize| slots[*i].fixed.is_none();
            let resize = (0..i).rev().find(open).zip((i..parts.len()).find(open)).map(|(a, b)| Resize::Parts {
                root,
                path: path.clone(),
                parts: [a, b],
                lengths: [lengths[a], lengths[b]],
                least: [slots[a].least, slots[b].least],
            });
            arranged.seams.push(Seam { rect: between, floating: root.floating(), resize });
            // Under the line is the header of the next dock, where a panel becomes a tab.
            let reach = match axis {
                Axis::Row => between.expand2(vec2(SEAM_REACH, 0.0)),
                Axis::Column => between.with_min_y(between.top() - SEAM_REACH).with_max_y(between.bottom() + gap::XS),
            };
            arranged.targets.push((reach, Target::At(Place::Between(parts[i - 1].node.panels(), parts[i].node.panels()))));
        }
    }

    /// What a part of a split asks for along `axis`.
    fn slot(&self, part: &Part, axis: Axis) -> Slot {
        let [least, tight] = self.least(&part.node, axis);
        let dock = if let Node::Dock(dock) = &part.node { Some(dock) } else { None };
        let column = axis == Axis::Column;
        let used = |dock: &Dock| {
            let last = self.layout.used.iter().position(|panel| dock.tabs.contains(panel));
            last.unwrap_or(self.layout.used.len())
        };
        Slot {
            share: part.share,
            least,
            tight,
            fixed: (column && dock.is_some_and(|dock| dock.folded)).then_some(HEADER),
            folds: dock.filter(|dock| column && !dock.folded).map(used),
        }
    }
}

/// The room the lines between the parts of a split take.
fn lines(parts: &[Part]) -> f32 {
    SEAM * parts.len().saturating_sub(1) as f32
}

/// The least width of a node: every column in it keeps `column`.
fn least_width(node: &Node, column: f32) -> f32 {
    match node {
        Node::Dock(_) => column,
        Node::Split { axis, parts } => {
            let widths = parts.iter().map(|part| least_width(&part.node, column));
            if *axis == Axis::Row { widths.sum::<f32>() + lines(parts) } else { widths.fold(0.0, f32::max) }
        }
    }
}

/// The height of docks at the top or bottom that show only their headers.
fn folded_row(side: Side, edge: &Edge) -> f32 {
    let rows = edge.node.across(side) as f32;
    rows * (HEADER + SEAM)
}
