//! The one dock host: draws a module's dock tree (`tree::Tree`) at the window edges and floating over the work area,
//! and moves panels the way drawing apps do. Drag any tab: the landing spot lights up (a window edge makes a new
//! column or row, a group's middle adds a tab, its outer quarters split it, the seam between two docks puts it
//! between them, an edge's side by the work area adds a column there, anywhere else floats it), and letting go puts
//! it exactly there, at any depth of the tree. Splits and edges resize by their seams. The room alone decides what
//! shows (no window-size breakpoints): short of width the edges narrow, then close to icon strips whose icons open
//! cards; short of height the docks of a column used longest ago fold to their headers, and a click on one opens it.
//! None of that changes the saved tree. Modules give their panels and bodies, never their own docking.
use super::adaptive::{self, Fit, Need, Plan};
use super::tree::{self, Aim, Axis, Drop, Node, Side, Target, Tree};
use super::{PanelSpec, PanelTab, Parts};
use crate::theme::{self, size};
use eframe::egui::{self, Pos2, Rect, Sense, pos2, vec2};

/// What a module draws inside its docks.
pub trait Content {
    /// The body of `panel`, filling `ui`.
    fn body(&mut self, ui: &mut egui::Ui, panel: &str);
    /// Extra entries for the menu of the group whose front tab is `panel`.
    fn menu(&mut self, _ui: &mut egui::Ui, _panel: &str) {}
    /// A count after `panel`'s tab name (problems, changes); zero shows none.
    fn count(&self, _panel: &str) -> usize {
        0
    }
    /// Whether `panel`'s tab shows now: a panel only useful for some documents (Paint's Fill layer tab, for a fill
    /// layer) is left out of its group the rest of the time. The other tabs keep their order and the group keeps
    /// the hidden tab's place in the layout.
    fn shows(&self, _panel: &str) -> bool {
        true
    }
    /// The least height `panel`'s body needs to be usable (its fixed rows plus the few rows of its list). The dock
    /// layout never draws it shorter: a split gives it room from its neighbours and a seam stops there.
    fn least_body(&self, _panel: &str) -> f32 {
        LEAST_BODY
    }
    /// Whether the docks at `side` are out of sight now (Model's N hides the columns and keeps the shelf). Their
    /// layout is kept. The `hidden` of `Host::show` hides every side and the floats.
    fn hides(&self, _side: Side) -> bool {
        false
    }
    /// The share of the window's width the work area keeps before the side docks narrow and then close to icon strips.
    /// A module whose side panel is itself a place of work (Fonts' character grid) asks for less.
    fn work_share(&self) -> f32 {
        size::WORK_SHARE
    }
    /// `least_body` in a column too short for every dock at its least: a panel that can give way a little more (a
    /// picture that shrinks, a list with fewer rows) says how far, and the column folds a dock only when that is not
    /// enough.
    fn tight_body(&self, panel: &str) -> f32 {
        self.least_body(panel)
    }
}

/// Draws a panel's body under an id of its own. Without one every panel of a module shares the ids egui gives by place,
/// and a list in one dock got the scroll bar and the position of the list in another.
fn body(ui: &mut egui::Ui, content: &mut dyn Content, panel: &str) {
    ui.push_id(panel, |ui| content.body(ui, panel));
}

/// The least body height of a panel that does not say (a header's worth of room, twice).
pub const LEAST_BODY: f32 = size::HEADER * 2.0;

/// A module's docks: its panels by id with their tabs, and how wide an edge starts and may go. The right side is not
/// the module's to choose: it is `size::DOCK_SIDE` everywhere.
pub struct Host<'a> {
    pub module: &'a str,
    pub panels: &'a [(&'a str, PanelTab<'a>)],
    /// A left edge column, and a floating dock.
    pub column: size::DockSize,
    /// A top or bottom edge row.
    pub row: size::DockSize,
    /// Width of columns the module keeps at the edge (a tool column), for the adaptive plan.
    pub fixed: f32,
}

fn tree_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_tree", module))
}

/// The module's dock tree, `default` until it is first changed; kept between runs.
pub fn read(ctx: &egui::Context, module: &str, default: impl FnOnce() -> Tree) -> Tree {
    ctx.data_mut(|d| d.get_persisted::<Tree>(tree_id(module))).unwrap_or_else(default)
}

pub fn write(ctx: &egui::Context, module: &str, tree: &Tree) {
    ctx.data_mut(|d| d.insert_persisted(tree_id(module), tree.clone()));
}

fn used_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_used", module))
}

/// The panels used last, latest first; kept between runs. A column too short for every dock keeps these open.
fn used(ctx: &egui::Context, module: &str) -> Vec<String> {
    ctx.data_mut(|d| d.get_persisted(used_id(module))).unwrap_or_default()
}

fn set_used(ctx: &egui::Context, module: &str, used: &[String]) {
    ctx.data_mut(|d| d.insert_persisted(used_id(module), used.to_vec()));
}

/// Makes `panel` the one used last.
fn touch(used: &mut Vec<String>, panel: &str) {
    if used.first().is_none_or(|p| p != panel) {
        used.retain(|p| p != panel);
        used.insert(0, panel.to_string());
    }
}

fn opened_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_row_opened", module))
}

/// Notes that the user opened `panel`: a column too short for every dock keeps it open, and so does a top or bottom row
/// that would fold for want of height.
pub fn opened(ctx: &egui::Context, module: &str, tree: &Tree, panel: &str) {
    let mut last = used(ctx, module);
    touch(&mut last, panel);
    set_used(ctx, module, &last);
    if [Side::Top, Side::Bottom].iter().any(|s| tree.edge(*s).is_some_and(|n| n.names().iter().any(|p| p == panel))) {
        ctx.data_mut(|d| d.insert_temp(opened_id(module), panel.to_string()));
    }
}

/// The panel being dragged and where it was picked up from, kept across frames while the pointer is down.
#[derive(Clone, Debug, PartialEq)]
struct Dragging {
    panel: String,
    /// The group was a float of this one panel: it moves with the pointer instead of showing a preview frame.
    /// An index into `Tree::floats`, safe across frames because floats are only added or removed on release.
    live: Option<usize>,
    /// Every panel of the float when its header (not one tab) was dragged: they dock together on release.
    whole: Vec<String>,
    /// Where the `live` float was when the drag began, so Esc puts it back.
    start: Option<[f32; 4]>,
    /// Begun on the header of a pop-out's card (`lift`): that header is gone, so no group reports the release.
    lifted: bool,
}

/// Goes on with a drag begun on a pop-out's card, now that the card is the float at `live`.
pub(super) fn lift(ctx: &egui::Context, module: &str, panel: &str, live: usize, rect: [f32; 4]) {
    let state = Dragging { panel: panel.to_string(), live: Some(live), whole: Vec::new(), start: Some(rect), lifted: true };
    ctx.data_mut(|d| d.insert_temp(drag_id(module), state));
}

fn hidden_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_hidden", module))
}

/// Whether the module's docks and floats are all hidden (Tab), as of its last `Host::show`.
pub(super) fn hidden(ctx: &egui::Context, module: &str) -> bool {
    ctx.data(|d| d.get_temp(hidden_id(module))).unwrap_or(false)
}

fn drawn_id(module: &str, panel: &str) -> egui::Id {
    egui::Id::unique(("dock_drawn", module, panel))
}

fn note_drawn(ctx: &egui::Context, module: &str, panel: &str) {
    // Read before data_mut: the context is locked inside it.
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(drawn_id(module, panel), pass));
}

/// Whether the body of `panel` is on screen: not folded, behind another tab, or closed to an icon.
pub(super) fn drawn(ctx: &egui::Context, module: &str, panel: &str) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(drawn_id(module, panel))).is_some_and(|n| n + 2 >= now)
}

/// Where a panel was when it was last put away.
fn place_id(module: &str, panel: &str) -> egui::Id {
    egui::Id::unique(("dock_place_kept", module, panel))
}

fn drag_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_dragging", module))
}

/// A seam between two children of a split, or between an edge and the work area.
fn seam_id(module: &str, key: &str) -> egui::Id {
    egui::Id::unique(("dock_seam", module, key))
}

struct Frame<'c> {
    /// Every drop target in drawing order: groups, the seams between docks, the edges' sides by the work area.
    targets: Vec<Target>,
    picked_up: Option<(String, Option<usize>)>,
    /// The panels of a float whose header is being dragged (empty for a tab drag).
    whole: Vec<String>,
    dropped: bool,
    moves: Vec<(String, Drop)>,
    hides: Vec<String>,
    /// Panels to open in a window of their own.
    tears: Vec<String>,
    /// Panels whose window closed.
    closes: Vec<String>,
    content: &'c mut dyn Content,
    /// The width the adaptive plan gives the left and right edges this frame (they narrow before they fold).
    room: [Option<f32>; 2],
    /// The heights the adaptive plan gives the top and bottom rows this frame.
    rows: [f32; 2],
    /// The panels used last, latest first (`used`).
    used: Vec<String>,
    /// The panel of a shut dock the user opened this frame.
    opened: Option<String>,
}

impl Host<'_> {
    /// The module's tree, without panels this module no longer has (a saved layout may still name them).
    pub fn load(&self, ctx: &egui::Context, default: impl FnOnce() -> Tree) -> Tree {
        let mut tree = read(ctx, self.module, default);
        let known: Vec<&str> = self.panels.iter().map(|p| p.0).collect();
        if tree.forget_unknown(&known) {
            write(ctx, self.module, &tree);
        }
        tree
    }

    pub(super) fn tab(&self, panel: &str) -> PanelTab<'_> {
        self.panels.iter().find(|(id, _)| *id == panel).map_or(PanelTab { glyph: "docks", name: "Panel", colour: theme::TEXT }, |p| p.1)
    }

    fn group_id(&self, first: &str) -> String {
        format!("{}:{first}", self.module)
    }

    /// How wide (left, right) or tall (top, bottom) docks at `side` start and may go.
    fn dock(&self, side: Side) -> size::DockSize {
        match side {
            Side::Left => self.column,
            Side::Right => size::DOCK_SIDE,
            Side::Top | Side::Bottom => self.row,
        }
    }

    /// The adaptive plan for `room`, from the tree's edges, the least height of each panel's body and the share of the
    /// width the work area keeps.
    pub fn plan(&self, ctx: &egui::Context, tree: &Tree, room: egui::Vec2, hidden: bool, content: &dyn Content) -> Plan {
        let body = |p: &str| content.least_body(p);
        // Each side as wide as it is drawn, and the least it may narrow to: its columns at their least width.
        let span = |side: Side| match tree.edge(side) {
            Some(n) => {
                let (dock, across) = (self.dock(side), n.across(side));
                (Some(tree.size(side).clamp(dock.min * across, dock.max * across)), dock.min * across)
            }
            None => (None, 0.0),
        };
        let (left, left_min) = span(Side::Left);
        let (right, right_min) = span(Side::Right);
        let need = Need {
            width: room.x,
            fixed: if hidden { 0.0 } else { self.fixed },
            left,
            right,
            left_min,
            right_min,
            cramped: [Side::Left, Side::Right].map(|s| tree.edge(s).is_some_and(|n| n.tightest(&body) > room.y)),
            share: content.work_share(),
        };
        adaptive::plan(adaptive::fit(ctx), need, hidden)
    }

    /// The heights of the top and bottom rows in a module `height` tall. A row whose docks are all folded is only
    /// their headers. One the user opened stays open until there is room for it, whatever else they use meanwhile.
    fn row_heights(&self, ctx: &egui::Context, tree: &Tree, height: f32, body: &dyn Fn(&str) -> f32) -> [f32; 2] {
        let sides = [Side::Top, Side::Bottom];
        let least = sides.map(|s| tree.edge(s).map_or(0.0, |n| self.row_least(s, n, body)));
        let sizes = sides.map(|s| match tree.edge(s) {
            Some(n) if n.all_folded() => shut_row(s, n),
            Some(n) => tree.size(s).min(self.row.max * n.across(s)).max(self.row_least(s, n, body)),
            None => 0.0,
        });
        let shut = sides.map(|s| tree.edge(s).map_or(0.0, |n| shut_row(s, n)));
        let rows = |keep: [bool; 2]| adaptive::rows(height, sizes, least, keep, shut);
        let folds = rows([false; 2]);
        let Some(panel) = ctx.data(|d| d.get_temp::<String>(opened_id(self.module))) else { return folds };
        let keep = [0, 1].map(|i| folds[i] <= shut[i] && tree.edge(sides[i]).is_some_and(|n| n.has_all(std::slice::from_ref(&panel))));
        if keep == [false; 2] {
            ctx.data_mut(|d| d.remove::<String>(opened_id(self.module)));
        }
        rows(keep)
    }

    /// The least height of the row `node` at `side`: the row's own least or what its docks need, within the most it
    /// may take.
    fn row_least(&self, side: Side, node: &Node, body: &dyn Fn(&str) -> f32) -> f32 {
        let across = node.across(side);
        node.least(Axis::Column, 0.0, body).max(self.row.min * across).min(self.row.max * across)
    }

    /// Brings a shown `panel` to the front wherever it is: its tab becomes active and unfolds, and when its edge is
    /// an icon strip, its card opens.
    pub fn front(&self, ctx: &egui::Context, default: impl FnOnce() -> Tree, panel: &str) {
        let mut tree = self.load(ctx, default);
        if let Some(Node::Tabs { tabs, active, folded }) = tree.group_mut(panel) {
            *active = tabs.iter().position(|p| p == panel).unwrap_or(0);
            *folded = false;
        }
        write(ctx, self.module, &tree);
        opened(ctx, self.module, &tree, panel);
        if tree.windows.iter().any(|w| w.panel == panel) {
            ctx.send_viewport_cmd_to(self.window_id(panel), egui::ViewportCommand::Focus);
        }
        let now = ctx.cumulative_pass_nr();
        for on_left in [true, false] {
            let id = format!("{}_strip_{}", self.module, if on_left { "left" } else { "right" });
            let recent = ctx.data(|d| d.get_temp::<u64>(strip_shown_id(self.module, on_left))).is_some_and(|n| n + 2 >= now);
            if recent && let Some(i) = strip_names(&tree, on_left).iter().position(|p| p == panel) {
                super::set_card_state(ctx, &id, super::CardState { open: Some(i), pinned: false });
            }
        }
    }

    /// Takes away a panel that is only there while it has something to show, and keeps its place for `bring`.
    pub fn put_away(&self, ctx: &egui::Context, default: impl FnOnce() -> Tree, panel: &str) {
        let mut tree = self.load(ctx, default);
        let Some(place) = tree.place_of(panel) else { return };
        let was_docked = tree.docked(panel);
        tree.hide(panel);
        // The tab it was put in front of comes back to the front.
        if was_docked
            && let Drop::Into(other) = &place
            && let Some(Node::Tabs { tabs, active, .. }) = tree.group_mut(other)
        {
            *active = tabs.iter().position(|p| p == other).unwrap_or(0);
        }
        ctx.data_mut(|d| d.insert_persisted(place_id(self.module, panel), place));
        write(ctx, self.module, &tree);
    }

    /// Shows `panel` in front where `put_away` found it, or at `home` the first time and when the docks there are gone.
    pub fn bring(&self, ctx: &egui::Context, default: impl Fn() -> Tree, panel: &str, home: impl FnOnce(&Tree) -> Drop) {
        let mut tree = self.load(ctx, &default);
        if !tree.shown(panel) {
            let kept = ctx.data_mut(|d| d.get_persisted::<Drop>(place_id(self.module, panel)));
            let to = kept.filter(|to| tree.takes(to)).unwrap_or_else(|| home(&tree));
            let size = if let Drop::Edge(side) = to { self.dock(side).default } else { self.column.default };
            tree.move_panel(panel, to, size);
            write(ctx, self.module, &tree);
        }
        self.front(ctx, default, panel);
    }

    /// Whether the body of `panel` is drawn now: not hidden, folded, behind another tab or closed to an icon. A panel
    /// frees what only its picture needs while it is not.
    pub fn on_screen(&self, ctx: &egui::Context, panel: &str) -> bool {
        drawn(ctx, self.module, panel)
    }

    /// Gives `panel` its place in a saved layout that has never heard of it (a later version added it), leaving the tab
    /// it joins in front. One the user hid stays hidden.
    pub fn adopt(&self, ctx: &egui::Context, default: impl FnOnce() -> Tree, panel: &str, home: impl FnOnce(&Tree) -> Drop) {
        let mut tree = self.load(ctx, default);
        let to = home(&tree);
        let size = if let Drop::Edge(side) = to { self.dock(side).default } else { self.column.default };
        if tree.adopt(panel, to, size) {
            write(ctx, self.module, &tree);
        }
    }

    /// The key or button of one panel: puts `panel` away while its body is on screen, brings it to the front otherwise.
    /// Whether it is there now.
    pub fn flip(&self, ctx: &egui::Context, default: impl Fn() -> Tree, panel: &str, home: impl FnOnce(&Tree) -> Drop) -> bool {
        let away = drawn(ctx, self.module, panel);
        if away {
            self.put_away(ctx, default, panel);
        } else {
            self.bring(ctx, default, panel, home);
        }
        !away
    }

    /// A Show menu's row for each panel, ticked while it is shown: one that was hidden comes back in front, where it was
    /// or at `home`. `tip` says what a panel is for ("" for none).
    pub fn show_rows(
        &self,
        ui: &mut egui::Ui,
        default: impl Fn() -> Tree,
        home: impl Fn(&Tree, &str) -> Drop,
        tip: impl Fn(&str) -> &'static str,
    ) {
        let ctx = ui.ctx().clone();
        let tree = self.load(&ctx, &default);
        for (panel, tab) in self.panels {
            let shown = tree.shown(panel);
            let mut row = crate::ui::menu::tick(ui, shown, tab.name);
            if !tip(panel).is_empty() {
                row = row.on_hover_text(tip(panel));
            }
            match (row.clicked(), shown) {
                (true, true) => self.put_away(&ctx, &default, panel),
                (true, false) => self.bring(&ctx, &default, panel, |t| home(t, panel)),
                _ => {}
            }
        }
    }

    /// The last row of a Show menu.
    pub fn reset_row(&self, ui: &mut egui::Ui, default: impl FnOnce() -> Tree) {
        if crate::ui::menu::item(ui, "reset", "Reset the panels").on_hover_text("Puts every panel back where it started").clicked() {
            write(ui.ctx(), self.module, &default());
            ui.close();
        }
    }

    /// Draws `panel` as a card at `at` while its dock is out of sight (hidden with Tab, or shut to an icon in a narrow
    /// window), for a panel the user must be able to reach. Call it after `show`, with the plan that gave.
    pub fn keep_in_sight(&self, ctx: &egui::Context, plan: &Plan, panel: &str, at: Rect, body: impl FnOnce(&mut egui::Ui)) {
        let strips = [plan.left, plan.right].contains(&adaptive::Side::Strip);
        if !plan.hidden && !(strips && !drawn(ctx, self.module, panel)) {
            return;
        }
        let id = format!("{}_card_{panel}", self.module);
        // With the windows, so that one opened later is over it.
        super::movable::float_area(ctx, &id, egui::Order::Middle, at.min, at.size(), |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, body);
        });
    }

    /// Draws the docks around what is left of `ui` (the module adds its work area after). `hidden` hides every dock
    /// (Tab). Changes to the tree are kept.
    pub fn show(&self, ui: &mut egui::Ui, default: impl FnOnce() -> Tree, hidden: bool, content: &mut dyn Content) -> Plan {
        let ctx = ui.ctx().clone();
        let mut tree = self.load(&ctx, default);
        let before = tree.clone();
        ctx.data_mut(|d| d.insert_temp(hidden_id(self.module), hidden));
        let area = ui.available_rect_before_wrap();
        let used_before = used(&ctx, self.module);
        let away = Side::ALL.map(|s| if content.hides(s) { tree.edges[s as usize].take() } else { None });
        let body = |p: &str| content.least_body(p);
        let plan = self.plan(&ctx, &tree, area.size(), hidden, content);
        let rows = self.row_heights(&ctx, &tree, area.height(), &body);
        let mut frame = Frame {
            targets: Vec::new(),
            picked_up: None,
            whole: Vec::new(),
            dropped: false,
            moves: Vec::new(),
            hides: Vec::new(),
            tears: Vec::new(),
            closes: Vec::new(),
            content,
            room: [plan.left, plan.right].map(|s| match s {
                adaptive::Side::Dock { width } => Some(width),
                _ => None,
            }),
            rows,
            used: used_before.clone(),
            opened: None,
        };
        if !hidden {
            if strips_only(&plan) {
                self.strips(ui, &mut tree, &mut frame, true, true);
            } else if matches!(plan.left, adaptive::Side::Strip) {
                // The left folded first: its panels open from an icon strip, the other edges stay docks.
                self.strips(ui, &mut tree, &mut frame, true, false);
                let mut rest = tree.clone();
                rest.edges[Side::Left as usize] = None;
                self.edges(ui, &mut rest, &mut frame);
                tree.edges[1..].clone_from_slice(&rest.edges[1..]);
                tree.sizes[1..].clone_from_slice(&rest.sizes[1..]);
            } else {
                self.edges(ui, &mut tree, &mut frame);
            }
            self.floats(&ctx, &mut tree, &mut frame);
            self.windows(&ctx, &tree, &mut frame);
            self.drag(&ctx, area, &mut tree, &mut frame);
        } else {
            // Hiding the docks mid-drag ends the drag.
            ctx.data_mut(|d| d.remove::<Dragging>(drag_id(self.module)));
        }
        for (edge, kept) in tree.edges.iter_mut().zip(away) {
            if kept.is_some() {
                *edge = kept;
            }
        }
        for (p, to) in std::mem::take(&mut frame.moves) {
            let size = if let Drop::Edge(side) = to { self.dock(side).default } else { self.column.default };
            tree.move_panel(&p, to, size);
            touch(&mut frame.used, &p);
        }
        for p in std::mem::take(&mut frame.hides) {
            tree.hide(&p);
        }
        for p in std::mem::take(&mut frame.tears) {
            tree.tear(&p);
        }
        for p in std::mem::take(&mut frame.closes) {
            tree.untear(&p, |side| self.dock(side).default);
        }
        if tree != before {
            write(&ctx, self.module, &tree);
        }
        if frame.used != used_before {
            set_used(&ctx, self.module, &frame.used);
        }
        if let Some(p) = frame.opened.take() {
            opened(&ctx, self.module, &tree, &p);
        }
        plan
    }

    fn edges(&self, ui: &mut egui::Ui, tree: &mut Tree, frame: &mut Frame) {
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            let i = side as usize;
            let Some(mut node) = tree.edges[i].take() else { continue };
            let dock = self.dock(side);
            let across = node.across(side);
            let id = format!("{}_edge_{i}", self.module);
            let panel = match side {
                Side::Left => egui::Panel::left(id),
                Side::Right => egui::Panel::right(id),
                Side::Top => egui::Panel::top(id),
                Side::Bottom => egui::Panel::bottom(id),
            };
            let max = dock.max * across;
            let (least, room) = match side {
                Side::Left => (dock.min * across, frame.room[0]),
                Side::Right => (dock.min * across, frame.room[1]),
                Side::Top | Side::Bottom => {
                    let least = self.row_least(side, &node, &|p| frame.content.least_body(p));
                    // `room` only when the plan made the row shorter than it would be.
                    let given = frame.rows[usize::from(side == Side::Bottom)];
                    (least, (given < tree.sizes[i].min(max).max(least)).then_some(given))
                }
            };
            // A row shut to its headers is shorter than its least and has no size to drag.
            let shut = !side.upright() && room.is_some_and(|h| h <= shut_row(side, &node));
            let want = if shut { shut_row(side, &node) } else { room.unwrap_or(tree.sizes[i]).clamp(least, max) };
            // No fill under the whole edge: each dock fills itself and only the gaps between docks get the gap colour,
            // so a see-through dock is no darker than the rest of the chrome (two see-through layers hid the picture).
            // egui's own line would take a pixel of the dock, beside the line drawn here.
            let panel = panel.resizable(false).show_separator_line(false).exact_size(want).frame(egui::Frame::NONE);
            let res = panel.show(ui, |ui| {
                let r = ui.available_rect_before_wrap();
                // The same thin line parts an edge from the work area as parts two docks.
                let inner = off_work_area(r, side);
                for strip in gap_strips(r, inner) {
                    ui.painter().rect_filled(strip, 0.0, theme::chrome(theme::WINDOW_GAP));
                }
                self.node(ui, inner, &mut node, &format!("{i}"), frame);
                ui.advance_cursor_after_rect(r);
            });
            // The seam on the work-area side resizes the edge; a panel dropped on it adds a column (row) there.
            let r = res.response.rect;
            // A new column there is as wide as each column the edge has now (`Tree::move_panel` widens it by that).
            let size = if side.upright() { r.width() } else { r.height() } / across;
            frame.targets.push(tree::inner_side(r, side, node.names(), size));
            let seam = match side {
                Side::Left => Rect::from_center_size(pos2(r.right(), r.center().y), vec2(size::SNAP_REACH, r.height())),
                Side::Right => Rect::from_center_size(pos2(r.left(), r.center().y), vec2(size::SNAP_REACH, r.height())),
                Side::Top => Rect::from_center_size(pos2(r.center().x, r.bottom()), vec2(r.width(), size::SNAP_REACH)),
                Side::Bottom => Rect::from_center_size(pos2(r.center().x, r.top()), vec2(r.width(), size::SNAP_REACH)),
            };
            if shut {
                tree.edges[i] = Some(node);
                continue;
            }
            let resp = ui.interact(seam, seam_id(self.module, &format!("edge{i}")), Sense::drag());
            if resp.hovered() || resp.dragged() {
                let icon = if side.upright() { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical };
                ui.ctx().set_cursor_icon(icon);
            }
            let d = resp.drag_delta();
            let grow = match side {
                Side::Left => d.x,
                Side::Right => -d.x,
                Side::Top => d.y,
                Side::Bottom => -d.y,
            };
            // While the room narrows the edge (`room`), a seam drag changes the saved width, not the narrowed one, which the
            // plan would narrow again next frame.
            tree.sizes[i] = if room.is_some() && grow != 0.0 {
                (tree.sizes[i] + grow).clamp(least, max)
            } else {
                resized(tree.sizes[i], want, grow, least, max)
            };
            tree.edges[i] = Some(node);
        }
    }

    fn node(&self, ui: &mut egui::Ui, r: Rect, node: &mut Node, key: &str, frame: &mut Frame) {
        match node {
            Node::Tabs { tabs, active, folded } => self.group(ui, r, tabs, active, folded, frame),
            Node::Split { axis, kids } => {
                // What each child needs, read before drawing so the layout and the seams agree on it.
                let across = self.column.min;
                let mut slots: Vec<tree::Slot> = kids
                    .iter()
                    .map(|(share, k)| {
                        let shut = *axis == Axis::Column && matches!(k, Node::Tabs { folded: true, .. });
                        tree::Slot {
                            share: *share,
                            least: k.least_in_split(*axis, across, &|p| frame.content.least_body(p)),
                            fixed: shut.then(super::folded_height),
                        }
                    })
                    .collect();
                if *axis == Axis::Column {
                    let body = |p: &str| frame.content.tight_body(p);
                    let tight: Vec<f32> = kids.iter().map(|(_, k)| k.least_in_split(*axis, across, &body)).collect();
                    tree::squeeze(r.height(), &mut slots, &tight);
                    tree::fold_to_fit(r.height(), &mut slots, super::folded_height(), &open_order(kids, &frame.used));
                }
                let rects = split_rects(r, *axis, &slots);
                for (n, ((_, kid), kr)) in kids.iter_mut().zip(&rects).enumerate() {
                    let inner = kr.shrink2(gap(*axis));
                    for strip in gap_strips(*kr, inner) {
                        ui.painter().rect_filled(strip, 0.0, theme::chrome(theme::WINDOW_GAP));
                    }
                    self.node(ui, inner, kid, &format!("{key}.{n}"), frame);
                }
                // A panel dropped on a seam goes between the docks either side of it, at this depth of the tree.
                for n in 1..rects.len() {
                    frame.targets.push(tree::seam(rects[n - 1], rects[n], *axis, kids[n - 1].1.names(), kids[n].1.names()));
                }
                // Seams: drag one to move room between the nearest open children either side of it. A folded one has
                // no room to give, and its saved share must not change while it is shut.
                for n in 1..rects.len() {
                    let line = rects[n];
                    let open = |i: &usize| slots[*i].fixed.is_none();
                    let (Some(before), Some(after)) = ((0..n).rev().find(open), (n..rects.len()).find(open)) else { continue };
                    let (a, b) = (rects[before], rects[after]);
                    let seam = match axis {
                        Axis::Row => Rect::from_center_size(pos2(line.left(), line.center().y), vec2(size::SNAP_REACH, line.height())),
                        Axis::Column => Rect::from_center_size(pos2(line.center().x, line.top()), vec2(line.width(), size::SNAP_REACH)),
                    };
                    let resp = ui.interact(seam, seam_id(self.module, &format!("{key}#{n}")), Sense::drag());
                    let icon = if *axis == Axis::Row { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical };
                    if resp.hovered() || resp.dragged() {
                        ui.ctx().set_cursor_icon(icon);
                    }
                    if resp.dragged() {
                        let d = match axis {
                            Axis::Row => resp.drag_delta().x,
                            Axis::Column => resp.drag_delta().y,
                        };
                        let span = match axis {
                            Axis::Row => a.width() + b.width(),
                            Axis::Column => a.height() + b.height(),
                        };
                        let (least_a, least_b) = (slots[before].least, slots[after].least);
                        let first = (match axis {
                            Axis::Row => a.width(),
                            Axis::Column => a.height(),
                        } + d)
                            .min(span - least_b)
                            .max(least_a)
                            .min(span);
                        let total = kids[before].0 + kids[after].0;
                        kids[before].0 = total * first / span.max(1.0);
                        kids[after].0 = total - kids[before].0;
                    }
                }
            }
        }
    }

    fn group(&self, ui: &mut egui::Ui, r: Rect, tabs: &mut [String], active: &mut usize, folded: &mut bool, frame: &mut Frame) {
        let Some(first) = tabs.first().cloned() else { return };
        let ctx = ui.ctx().clone();
        let id = self.group_id(&first);
        *active = (*active).min(tabs.len() - 1);
        // `shown` maps the drawn tabs to `tabs`; `active` stays an index into `tabs`, so a tab that comes back is
        // front again if it was.
        let mut shown: Vec<usize> = (0..tabs.len()).filter(|i| frame.content.shows(&tabs[*i])).collect();
        if shown.is_empty() {
            shown = (0..tabs.len()).collect();
        }
        let at = shown.iter().position(|i| *i == *active).unwrap_or(0);
        let list: Vec<PanelTab> = shown.iter().map(|i| self.tab(&tabs[*i])).collect();
        // Given only a header's room, the dock is shut without the saved layout saying so: it opens again with room.
        let shut = *folded || r.height() <= super::folded_height() + 0.5;
        super::set_folded(&ctx, &id, shut);
        let spec = PanelSpec { id: &id, tabs: &list, active: at, menu: true, fold: true, control_rows: 0, footer: false };
        let front = tabs[shown[at]].clone();
        let name = list[at].name;
        let mut go = None;
        // The menu and the body both draw into the module's content, one after the other.
        let content = std::cell::RefCell::new(&mut *frame.content);
        let mut menu = |ui: &mut egui::Ui| {
            content.borrow_mut().menu(ui, &front);
            go = place_menu(ui, name, false).or(go);
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child.painter().rect_filled(r, 0.0, theme::chrome(theme::DOCK));
        let counts: Vec<usize> = shown.iter().map(|i| content.borrow().count(&tabs[*i])).collect();
        let parts = Parts { menu: Some(&mut menu), counts: &counts, ..Default::default() };
        let out = super::show(&mut child, &spec, parts, |ui| body(ui, &mut **content.borrow_mut(), &front));
        if out.inner.is_some() {
            note_drawn(&ctx, self.module, &front);
        }
        if let Some(i) = out.picked.and_then(|i| shown.get(i).copied()) {
            *active = i;
            super::set_active(&ctx, &id, i);
        }
        // The arrow or a tab of a shut dock opens it, and the docks used longest ago make room.
        if shut && (!out.folded || out.picked.is_some()) {
            *folded = false;
            frame.opened = Some(tabs[*active].clone());
        } else if !shut {
            *folded = out.folded;
            // Any press inside an open dock counts as using it, but not one on a menu or window over it.
            if ctx.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(r) {
                touch(&mut frame.used, &tabs[*active]);
            }
        }
        frame.targets.push(Target { rect: r, aim: Aim::Group(tabs.to_vec()) });
        if let Some(t) = super::movable::tab_drag(&ctx, &id)
            && t.dragged
            && let Some(p) = shown.get(t.index).and_then(|i| tabs.get(*i))
        {
            frame.picked_up = Some((p.clone(), None));
        }
        if let Some(t) = super::movable::tab_drag(&ctx, &id)
            && t.stopped
        {
            frame.dropped = true;
        }
        if let Some(go) = go {
            self.go(&ctx, front, go, r.min + vec2(-self.column.default - size::GAP_L, size::GAP_L), frame);
        }
    }

    /// Does what the user picked in the menu of `panel`; a float opens at `at`.
    fn go(&self, ctx: &egui::Context, panel: String, go: Go, at: Pos2, frame: &mut Frame) {
        match go {
            Go::Edge(side) => frame.moves.push((panel, Drop::Edge(side))),
            Go::Float => {
                let q = super::movable::clamp_float(at, ctx.content_rect());
                frame.moves.push((panel, Drop::Float([q.x, q.y, self.column.default, size::CARD_H])));
            }
            Go::Window => frame.tears.push(panel),
            Go::Hide => frame.hides.push(panel),
        }
    }

    fn window_id(&self, panel: &str) -> egui::ViewportId {
        egui::ViewportId::from_hash_of(("dock_window", self.module, panel))
    }

    /// The panels in windows of their own. Closing one, or its menu, puts the panel back.
    fn windows(&self, ctx: &egui::Context, tree: &Tree, frame: &mut Frame) {
        let at = ctx.content_rect().center();
        for torn in &tree.windows {
            let tab = self.tab(&torn.panel);
            let builder = egui::ViewportBuilder::default()
                .with_title(format!("Kiln: {}", tab.name))
                .with_inner_size([size::WINDOW_FORM_W, size::CARD_H])
                .with_min_inner_size([self.column.min, size::CARD_H / 2.0]);
            let mut go = None;
            let shut = ctx.show_viewport_immediate(self.window_id(&torn.panel), builder, |ui, _| {
                if !crate::ui::shortcuts_window::recording(ui.ctx()) {
                    crate::ui::keymap::answer_fullscreen(ui.ctx());
                }
                egui::CentralPanel::default().frame(theme::flush_dock()).show(ui, |ui| {
                    theme::chrome_scale(ui.style_mut());
                    let id = format!("{}_window_{}", self.module, torn.panel);
                    let spec = PanelSpec { id: &id, tabs: &[tab], active: 0, menu: true, fold: false, control_rows: 0, footer: false };
                    let counts = [frame.content.count(&torn.panel)];
                    let content = std::cell::RefCell::new(&mut *frame.content);
                    let mut menu = |ui: &mut egui::Ui| {
                        content.borrow_mut().menu(ui, &torn.panel);
                        go = place_menu(ui, tab.name, true).or(go);
                    };
                    let parts = Parts { menu: Some(&mut menu), counts: &counts, ..Default::default() };
                    super::show(ui, &spec, parts, |ui| body(ui, &mut **content.borrow_mut(), &torn.panel));
                });
                ui.ctx().input(|i| i.viewport().close_requested())
            });
            note_drawn(ctx, self.module, &torn.panel);
            match go {
                Some(go) => self.go(ctx, torn.panel.clone(), go, at, frame),
                None if shut => frame.closes.push(torn.panel.clone()),
                None => {}
            }
        }
    }

    fn floats(&self, ctx: &egui::Context, tree: &mut Tree, frame: &mut Frame) {
        let screen = ctx.content_rect();
        for (n, f) in tree.floats.iter_mut().enumerate() {
            // A float can hold a split too (a drop on a float's outer quarter): it is drawn like a docked one.
            let first = f.node.names().first().cloned().unwrap_or_default();
            let targets_before = frame.targets.len();
            // Stored clamped too: a float saved on a bigger screen keeps its header and grip reachable.
            let tall = f.node.least(Axis::Column, self.column.min, &|p| frame.content.least_body(p));
            f.fit(screen, vec2(self.column.min, tall));
            let pos = pos2(f.rect[0], f.rect[1]);
            // A folded float is only its header, a small tab; the saved size is kept for when it unfolds.
            let folded = matches!(f.node, Node::Tabs { folded: true, .. });
            let want = if folded { vec2(f.rect[2].min(self.column.min), super::folded_height()) } else { vec2(f.rect[2], f.rect[3]) };
            let area = egui::Area::new(egui::Id::unique(("dock_float", self.module, first.as_str())))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ctx, |ui| {
                    theme::chrome_scale(ui.style_mut());
                    let (r, _) = ui.allocate_exact_size(want, Sense::hover());
                    ui.painter().rect_filled(r.expand(1.0), size::GAP_S, theme::WINDOW_GAP);
                    ui.painter().add(theme::card_shadow().as_shape(r, size::GAP_S));
                    // Opaque under the panel's own see-through fills: it stands over other content.
                    ui.painter().rect_filled(r, size::GAP_S, theme::DOCK);
                    // The header's empty part moves the whole float, as in drawing apps. Sensed before the node is
                    // drawn, so the tabs, menu and fold buttons drawn over it still take their own clicks and drags.
                    let head = Rect::from_min_size(r.min, vec2(r.width(), size::HEADER));
                    let head = super::grab_area(head, 2);
                    let head =
                        ui.interact(head, egui::Id::unique(("dock_float_head", self.module, first.as_str())), Sense::click_and_drag());
                    if head.hovered() || head.dragged() {
                        ctx.set_cursor_icon(if head.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                    }
                    if super::moves(&head) {
                        frame.picked_up = Some((first.clone(), Some(n)));
                        frame.whole = f.node.names();
                    }
                    if head.drag_stopped() {
                        frame.dropped = true;
                    }
                    self.node(ui, r, &mut f.node, &format!("float{n}"), frame);
                    // The corner grip resizes the float.
                    if folded {
                        return None;
                    }
                    let grip = Rect::from_min_max(r.max - vec2(size::GAP_L, size::GAP_L), r.max);
                    let resp = ui.interact(grip, egui::Id::unique(("dock_float_grip", self.module, first.as_str())), Sense::drag());
                    if resp.hovered() || resp.dragged() {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                    }
                    resp.dragged().then(|| resp.drag_delta())
                });
            if let Some(d) = area.inner {
                f.rect[2] = (want.x + d.x).min(screen.width()).max(self.column.min.min(screen.width()));
                f.rect[3] = (want.y + d.y).min(screen.height()).max(tall.min(screen.height()));
            }
            let lone = matches!(&f.node, Node::Tabs { tabs, .. } if tabs.len() == 1);
            if let Some((p, live)) = frame.picked_up.as_mut()
                && live.is_none()
                && lone
                && first == *p
            {
                *live = Some(n);
            }
            // A lone group's drop target is the whole float window.
            if lone
                && frame.targets.len() == targets_before + 1
                && let Some(last) = frame.targets.last_mut()
            {
                last.rect = area.response.rect;
            }
        }
    }

    /// Follows a tab drag: moves a lone float with the pointer, lights the landing spot, and moves the panel on release.
    fn drag(&self, ctx: &egui::Context, area: Rect, tree: &mut Tree, frame: &mut Frame) {
        // Stored as a plain `Dragging`: egui keys temp data by type too, so the read and the write must name the same one.
        let mut state = ctx.data(|d| d.get_temp::<Dragging>(drag_id(self.module)));
        if let Some((panel, live)) = frame.picked_up.take() {
            // The pick-up is reported every frame of the drag: keep the rectangle from its first frame.
            let start = match &state {
                Some(s) if s.panel == panel && s.live == live => s.start,
                _ => live.and_then(|n| tree.floats.get(n)).map(|f| f.rect),
            };
            state = Some(Dragging { panel, live, whole: std::mem::take(&mut frame.whole), start, lifted: false });
        }
        let Some(st) = state.clone() else { return };
        if st.lifted {
            frame.dropped |= ctx.input(|i| i.pointer.any_released()) || theme::esc_pressed(ctx);
        }
        // A release no group saw (its group was not drawn that frame) still ends the drag.
        if !frame.dropped && !ctx.input(|i| i.pointer.any_down()) {
            ctx.data_mut(|d| d.remove::<Dragging>(drag_id(self.module)));
            return;
        }
        let Some(p) = ctx.pointer_latest_pos() else { return };
        let delta = ctx.input(|i| i.pointer.delta());
        if let Some(n) = st.live
            && let Some(f) = tree.floats.get_mut(n)
        {
            f.rect[0] += delta.x;
            f.rect[1] += delta.y;
        }
        // A float moving with the pointer, or dragged whole, is not a target for itself.
        let mut moving = st.whole.clone();
        if let Some(f) = st.live.and_then(|n| tree.floats.get(n)) {
            moving.extend(f.node.names());
        }
        let targets: Vec<Target> = frame.targets.iter().filter(|t| !t.names_any(&moving)).cloned().collect();
        let (to, preview) = tree::aim(area, &targets, p, [self.column.default, size::CARD_H], Side::ALL.map(|s| self.dock(s).default));
        // A drop that leaves the panel where it is (next to a dock that is only itself) lights nothing.
        let stays = match &to {
            Drop::Beside(set, _) => set.iter().all(|x| *x == st.panel),
            Drop::Between(a, b) => [a, b].iter().any(|s| s.iter().all(|x| *x == st.panel)),
            _ => false,
        };
        let lit = !stays && !(st.live.is_some() && matches!(to, Drop::Float(_)));
        if !frame.dropped {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("dock_drop", self.module))));
            if lit {
                let r = preview.intersect(area);
                painter.rect_filled(r, size::GAP_S, theme::a(theme::ACCENT, 40));
                painter.rect_stroke(r, size::GAP_S, egui::Stroke::new(size::TAB_UNDERLINE, theme::ACCENT), egui::StrokeKind::Inside);
            }
            // The tab itself follows the pointer, half see-through (docs/design/paint-ui/redesign/Behaviour.png).
            ghost(&painter, p, self.tab(&st.panel));
            ctx.data_mut(|d| d.insert_temp(drag_id(self.module), st));
            return;
        }
        ctx.data_mut(|d| d.remove::<Dragging>(drag_id(self.module)));
        // egui ends a drag on Esc as if the button were let go: Esc cancels, the panel stays where it was and a float
        // that moved with the pointer goes back.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if let (Some(n), Some(r)) = (st.live, st.start)
                && let Some(f) = tree.floats.get_mut(n)
            {
                f.rect = r;
            }
            return;
        }
        match to {
            Drop::Float(_) if st.live.is_some() => {}
            // The first panel lands where the preview showed; the rest join it as tabs.
            to if st.whole.len() > 1 => frame.moves.extend(tree::together(&st.whole, to)),
            to => frame.moves.push((st.panel, to)),
        }
    }

    /// Icon strips for the left edge (`left`) and every other edge (`right`): a click opens the panel as a card.
    fn strips(&self, ui: &mut egui::Ui, tree: &mut Tree, frame: &mut Frame, left: bool, right: bool) {
        let ctx = ui.ctx().clone();
        for on_left in [true, false] {
            if (on_left && !left) || (!on_left && !right) {
                continue;
            }
            let names = strip_names(tree, on_left);
            // Read before data_mut: the context is locked inside it.
            let pass = ctx.cumulative_pass_nr();
            ctx.data_mut(|d| d.insert_temp(strip_shown_id(self.module, on_left), pass));
            if names.is_empty() {
                continue;
            }
            let id = format!("{}_strip_{}", self.module, if on_left { "left" } else { "right" });
            let tabs: Vec<PanelTab> = names.iter().map(|n| self.tab(n)).collect();
            let mut state = super::card_state(&ctx, &id);
            state.open = state.open.filter(|i| *i < names.len());
            let panel = if on_left { egui::Panel::left(id.clone()) } else { egui::Panel::right(id.clone()) };
            let (clicked, slots) = panel
                .exact_size(size::STRIP)
                .resizable(false)
                .frame(theme::flush_dock())
                .show(ui, |ui| super::icon_strip(ui, &id, &tabs, state.open))
                .inner;
            if let Some(i) = clicked {
                state.toggle(i);
            }
            // Dragging an icon to the other half of the window moves its panel to that edge.
            let screen = ctx.content_rect();
            for (i, name) in names.iter().enumerate() {
                let Some(t) = super::movable::tab_drag(&ctx, &super::strip_tab_id(&id, i)) else { continue };
                let Some(p) = ctx.pointer_latest_pos() else { continue };
                let to_left = p.x < screen.center().x;
                if t.stopped && to_left != on_left {
                    frame.moves.push((name.clone(), Drop::Edge(if to_left { Side::Left } else { Side::Right })));
                }
            }
            if let Some(i) = state.open {
                let strip = slots.iter().fold(slots[i], |a, b| a.union(*b));
                let rect = super::card_rect(slots[i], on_left, screen);
                let mut pinned = state.pinned;
                let card_id = format!("{}_card_{}", self.module, names[i]);
                let content = &mut *frame.content;
                let name = names[i].clone();
                let keep = super::card(&ctx, &card_id, rect, strip, tabs[i], &mut pinned, |ui| body(ui, content, &name));
                note_drawn(&ctx, self.module, &names[i]);
                state.pinned = pinned;
                if !keep {
                    state = Default::default();
                }
            }
            super::set_card_state(&ctx, &id, state);
        }
    }
}

/// What the user picked in a panel's menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Go {
    Edge(Side),
    Float,
    Window,
    Hide,
}

/// The rows every panel's menu ends with: where the panel goes. `own_window`: it is in one now.
fn place_menu(ui: &mut egui::Ui, name: &str, own_window: bool) -> Option<Go> {
    let mut rows = vec![
        ("left", format!("Dock {name} at the left"), "Dragging its tab moves it too", Go::Edge(Side::Left)),
        ("right", format!("Dock {name} at the right"), "Dragging its tab moves it too", Go::Edge(Side::Right)),
        ("down", format!("Dock {name} at the bottom"), "Dragging its tab moves it too", Go::Edge(Side::Bottom)),
        ("open", format!("Float {name}"), "Over the work area, where you drag it", Go::Float),
    ];
    if !own_window {
        rows.push(("pop_out", format!("Open {name} in its own window"), "For another screen. Closing it puts the panel back", Go::Window));
    }
    rows.push(("eye_off", format!("Hide {name}"), "Show it again from the module's menus", Go::Hide));
    let mut out = None;
    for (icon, label, tip, go) in rows {
        if crate::ui::menu::item(ui, icon, &label).on_hover_text(tip).clicked() {
            out = Some(go);
            ui.close();
        }
    }
    out
}

/// An edge's saved size after a frame: unchanged unless its seam moved (`grow`), so a narrower layout that draws the
/// edge clamped (`shown`) never overwrites the size the user chose for a wider one.
pub(super) fn resized(saved: f32, shown: f32, grow: f32, least: f32, most: f32) -> f32 {
    if grow == 0.0 { saved } else { (shown + grow).clamp(least, most) }
}

/// Whether the docks show as icon strips only, never full columns: when the user picked Icon strips, or once the
/// room squeezed both sides (or the right side, which the left folds before) to strips.
pub(super) fn strips_only(plan: &Plan) -> bool {
    plan.fit == Fit::Strips || matches!(plan.right, adaptive::Side::Strip)
}

/// The panels an icon strip shows: the left edge's, or every other edge's.
fn strip_names(tree: &Tree, on_left: bool) -> Vec<String> {
    let mut names = Vec::new();
    for side in Side::ALL {
        if (side == Side::Left) == on_left
            && let Some(n) = tree.edge(side)
        {
            collect(n, &mut names);
        }
    }
    names
}

/// The pass in which an icon strip was last drawn, so `front` opens a card only where strips are showing.
fn strip_shown_id(module: &str, on_left: bool) -> egui::Id {
    egui::Id::unique(("dock_strip_shown", module, on_left))
}

fn collect(n: &Node, out: &mut Vec<String>) {
    match n {
        Node::Tabs { tabs, .. } => out.extend(tabs.iter().cloned()),
        Node::Split { kids, .. } => kids.iter().for_each(|(_, k)| collect(k, out)),
    }
}

/// The strips of `outer` left around `inner` (a split child shrunk by its gap): where the dark gap shows.
fn gap_strips(outer: Rect, inner: Rect) -> Vec<Rect> {
    let strips = [
        Rect::from_min_max(outer.min, pos2(outer.max.x, inner.min.y)),
        Rect::from_min_max(pos2(outer.min.x, inner.max.y), outer.max),
        Rect::from_min_max(pos2(outer.min.x, inner.min.y), pos2(inner.min.x, inner.max.y)),
        Rect::from_min_max(pos2(inner.max.x, inner.min.y), pos2(outer.max.x, inner.max.y)),
    ];
    strips.into_iter().filter(|s| s.width() > 0.0 && s.height() > 0.0).collect()
}

/// The dark gap between two docks: half on each side of every child.
fn gap(axis: Axis) -> egui::Vec2 {
    let half = size::SPLIT / 2.0;
    match axis {
        Axis::Row => vec2(half, 0.0),
        Axis::Column => vec2(0.0, half),
    }
}

/// The height of a top or bottom row with every dock folded: a header for each dock stacked in it.
fn shut_row(side: Side, node: &Node) -> f32 {
    super::folded_height() * node.across(side)
}

/// `r` without the thin line between an edge at `side` and the work area.
fn off_work_area(r: Rect, side: Side) -> Rect {
    let mut out = r;
    match side {
        Side::Left => out.max.x -= size::SPLIT,
        Side::Right => out.min.x += size::SPLIT,
        Side::Top => out.max.y -= size::SPLIT,
        Side::Bottom => out.min.y += size::SPLIT,
    }
    out
}

/// The groups of a column that may fold for want of height, the ones to keep open first: used last, then the one
/// with the largest share.
fn open_order(kids: &[(f32, Node)], used: &[String]) -> Vec<usize> {
    let rank = |k: &Node| used.iter().position(|p| k.has_all(std::slice::from_ref(p))).unwrap_or(usize::MAX);
    let mut order: Vec<usize> = (0..kids.len()).filter(|i| matches!(kids[*i].1, Node::Tabs { folded: false, .. })).collect();
    order.sort_by(|a, b| rank(&kids[*a].1).cmp(&rank(&kids[*b].1)).then(kids[*b].0.total_cmp(&kids[*a].0)));
    order
}

/// The children's rectangles, in the order of `slots` (`tree::share_out`).
fn split_rects(r: Rect, axis: Axis, slots: &[tree::Slot]) -> Vec<Rect> {
    let len = match axis {
        Axis::Row => r.width(),
        Axis::Column => r.height(),
    };
    let lens = tree::share_out(len, slots);
    let mut at = 0.0;
    lens.into_iter()
        .map(|l| {
            let out = match axis {
                Axis::Row => Rect::from_min_size(pos2(r.min.x + at, r.min.y), vec2(l, r.height())),
                Axis::Column => Rect::from_min_size(pos2(r.min.x, r.min.y + at), vec2(r.width(), l)),
            };
            at += l;
            out
        })
        .collect()
}

/// The dragged tab as a see-through chip under the pointer.
fn ghost(p: &egui::Painter, at: Pos2, tab: PanelTab) {
    let font = egui::FontId::proportional(theme::text::BODY);
    let galley = p.layout_no_wrap(tab.name.to_string(), font, theme::TEXT);
    let w = super::tab_width(galley.size().x) + size::GAP_S;
    let r = Rect::from_min_size(at + vec2(size::GAP_M, size::GAP_M), vec2(w, size::HEADER));
    p.rect_filled(r, size::GAP_S, theme::a(theme::chrome(theme::PANEL_HEADER), 200));
    theme::glyph(p, tab.glyph, pos2(r.left() + size::GAP_S * 2.0 + size::ICON / 2.0, r.center().y), tab.colour);
    p.galley(pos2(r.left() + size::GAP_S * 3.0 + size::ICON, r.center().y - galley.size().y / 2.0), galley, theme::TEXT);
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/host.rs"]
mod tests;
