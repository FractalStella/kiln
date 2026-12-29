//! Joining things on the board: sockets beside every canvas and node, arrows pulled between them, and the menu that an
//! arrow let go over empty space opens. The rules are in links.rs, the nodes' look in nodes_ui.rs.
use super::board::gap;
use super::dots::Carries;
use super::links::{Arrow, End, Links, Way};
use super::nodes::{Job, Kind, Pic};
use super::*;
use crate::gfx::booklet::pages::{self, Role};
use crate::theme::Port;
use crate::ui::background::Pending;
use crate::ui::{menu, nodekit};

/// A socket's middle stands this far from the edge of its canvas or node.
const SOCKET_OUT: f32 = 11.0;
const SOCKET_R: f32 = 5.0;
/// A socket is pressed within this.
const SOCKET_HIT: f32 = 11.0;
/// Canvases shorter than this on screen have no sockets: they would cover them.
const SOCKETS_FROM: f32 = 48.0;
const WIRE: f32 = 2.0;
const HEAD: f32 = 7.0;
/// A wire is pressed within this.
const WIRE_HIT: f32 = 6.0;
/// A new node's width beside the canvas it was pulled from.
const NODE_PART: f32 = 0.5;

/// The sockets a canvas or a node may have.
const WAYS: [Way; 3] = [Way::Out, Way::In, Way::Give];

/// What the board joins, and what is being done with it.
#[derive(Default)]
pub(super) struct Joined {
    pub(super) links: Links,
    /// The links as they were before the edit of this frame or drag, which becomes one undo step (`flush_links`).
    before: Option<Links>,
    /// A node is being dragged or sized, so its step waits.
    pub(super) held: bool,
    /// Read from a file: `sync` drops what names canvases that are not there.
    pub(super) fresh: bool,
    /// The project's canvases, for an undo step that comes back when one is gone.
    known: Vec<u32>,
    pub(super) nodes: nodes::Nodes,
    pull: Option<Pull>,
    drop: Option<DropMenu>,
    /// What a menu asked for, done once the frame's canvas is at hand (`run_links`).
    pub(super) wanted: Vec<Want>,
    /// The note being written in.
    pub(super) writing: Option<u32>,
    copies: Vec<Copying>,
    /// The node the pointer was over when the board was last drawn: Delete is about it.
    pub(super) under_pointer: Option<u32>,
}

/// An arrow on its way.
struct Pull {
    from: End,
    way: Way,
    /// The arrow that was taken off its socket, which goes when it is let go over nothing.
    was: Option<Arrow>,
}

struct DropMenu {
    from: End,
    way: Way,
    at: Pos2,
    /// Where the arrow was let go, in board pixels; None when the socket was clicked.
    place: Option<Pos2>,
    /// The press that opened it is over, so the next one outside closes it.
    ready: bool,
}

pub(super) enum Want {
    Page {
        from: u32,
        way: Way,
        role: Role,
        place: Option<Pos2>,
    },
    Open {
        id: u32,
        from: End,
        way: Way,
        place: Option<Pos2>,
    },
    Palette(Vec<[u8; 3]>),
    /// The canvas in a Recolour node's colours, as a canvas of its own.
    Copy(u32),
}

/// A canvas being made from a Recolour node.
struct Copying {
    from: u32,
    size: (u32, u32),
    pixels: Option<Pending<Vec<u8>>>,
}

impl Joined {
    /// The links, to change them as one undo step.
    pub(super) fn edit(&mut self) -> &mut Links {
        if self.before.is_none() {
            self.before = Some(self.links.clone());
        }
        &mut self.links
    }
    /// Another project opens.
    pub(super) fn load(&mut self, links: Links) {
        *self = Joined { links, fresh: true, ..Default::default() };
    }
    /// The project's canvases this frame.
    pub(super) fn sync(&mut self, ids: &[u32]) {
        self.known = ids.to_vec();
        if std::mem::take(&mut self.fresh) {
            self.links.tidy(|id| ids.contains(&id));
        }
    }
    pub(super) fn forget_canvas(&mut self, id: u32) {
        self.links.remove_canvas(id);
        if let Some(before) = &mut self.before {
            before.remove_canvas(id);
        }
    }
    pub(super) fn put(&mut self, part: &links::Part) {
        let known = &self.known;
        self.links.put(part, |id| known.contains(&id));
        self.writing = None;
    }
}

impl Paint {
    /// Files the frame's change of the links as an undo step of the canvas in hand.
    pub(super) fn flush_links(&mut self, d: &mut Doc) {
        // A drag and a note being written are one step each. An edit that went to another canvas (a new page) is that
        // canvas's, where Undo is pressed next.
        if self.joined.held || self.joined.writing.is_some() || self.canvases.cur != Some(d.id) {
            return;
        }
        if let Some((before, after)) = self.joined.before.take().and_then(|b| b.change(&self.joined.links)) {
            d.stack.push_aid(aids::Aid::Links(before), aids::Aid::Links(after));
        }
    }

    /// Esc drops the arrow in hand or closes the menu, before the canvas takes the key for itself.
    pub(super) fn links_esc(&mut self, ctx: &egui::Context) {
        if (self.joined.pull.is_some() || self.joined.drop.is_some()) && crate::theme::esc(ctx) {
            self.joined.pull = None;
            self.joined.drop = None;
        }
    }

    /// An arrow or its menu has the pointer, so nothing under it does.
    pub(super) fn links_busy(&self) -> bool {
        self.joined.pull.is_some() || self.joined.drop.is_some()
    }

    /// Whether a socket, a node or a wire takes the pointer at `p`.
    pub(super) fn over_links(&self, p: Pos2) -> bool {
        self.links_busy() || self.socket_at(p).is_some() || self.node_at(p).is_some() || self.wire_at(p).is_some()
    }

    fn ends(&self) -> impl Iterator<Item = End> + '_ {
        let canvases = self.board.board_rects.iter().map(|(id, _)| End::Canvas(*id));
        canvases.chain(self.joined.links.nodes.iter().map(|n| End::Node(n.id)))
    }

    fn end_name(&self, end: End, cx: &TabCtx) -> String {
        match end {
            End::Canvas(id) => cx.shared.texture(id).map_or(String::new(), |t| t.name.clone()),
            End::Node(id) => self.joined.links.node(id).map_or(String::new(), |n| n.kind.label().to_string()),
        }
    }

    /// Which side of a canvas a socket is on, on screen: 1 for the right one. Booklets read from right to left go left.
    fn side(&self, end: End, way: Way) -> f32 {
        let forward = if way.goes_out() { 1.0 } else { -1.0 };
        match end {
            End::Node(_) => forward,
            End::Canvas(_) if self.joined.links.right_to_left != self.view.flip_view => -forward,
            End::Canvas(_) => forward,
        }
    }

    /// Where a socket is and which way its wire leaves; None when it has none, or its canvas is not on the board.
    pub(super) fn socket(&self, end: End, way: Way) -> Option<(Pos2, egui::Vec2)> {
        let side = self.side(end, way);
        match end {
            End::Canvas(id) => {
                let (_, r) = self.board.board_rects.iter().find(|(i, _)| *i == id)?;
                let half = r.size() * self.view.zoom * 0.5;
                if half.y * 2.0 < SOCKETS_FROM {
                    return None;
                }
                let (out, edge) = if way == Way::Give { (vec2(0.0, 1.0), half.y) } else { (vec2(side, 0.0), half.x) };
                let out = self.turn(out, self.view.rot);
                Some((self.board_centre(*r) + out * (edge + SOCKET_OUT), out))
            }
            End::Node(id) => {
                let node = self.joined.links.node(id)?;
                if way == Way::Give || (way == Way::Out && node.kind.gives().is_empty()) {
                    return None;
                }
                let r = self.node_rect(node);
                let y = r.top() + nodes_ui::HEAD * 0.5 * nodes_ui::unit(r);
                let x = if side > 0.0 { r.right() + SOCKET_OUT } else { r.left() - SOCKET_OUT };
                Some((pos2(x, y), vec2(side, 0.0)))
            }
        }
    }

    fn socket_at(&self, p: Pos2) -> Option<(End, Way)> {
        self.ends()
            .flat_map(|e| WAYS.map(|way| (e, way)))
            .find(|(e, way)| self.socket(*e, *way).is_some_and(|(at, _)| at.distance(p) <= SOCKET_HIT))
    }

    /// The canvas or node an arrow let go at `p` would join: near its socket is as good as on it.
    fn end_at(&self, p: Pos2) -> Option<End> {
        self.node_at(p)
            .map(End::Node)
            .or_else(|| self.socket_at(p).map(|s| s.0))
            .or_else(|| self.board.board_rects.iter().rev().find(|(_, r)| self.board_hit(*r, p)).map(|(id, _)| End::Canvas(*id)))
    }

    fn wire(&self, arrow: &Arrow) -> Option<Vec<Pos2>> {
        let ((a, out), (b, into)) = (self.socket(arrow.from, arrow.leaves())?, self.socket(arrow.to, Way::In)?);
        Some(nodekit::path_between(a, out, b, into))
    }

    /// The wire under the pointer, where no canvas covers it.
    fn wire_at(&self, p: Pos2) -> Option<Arrow> {
        let arrows = &self.joined.links.arrows;
        let near = arrows.iter().find(|a| self.wire(a).is_some_and(|w| nodekit::distance(&w, p) <= WIRE_HIT))?;
        (!self.board.board_rects.iter().any(|(_, r)| self.board_hit(*r, p))).then_some(*near)
    }

    /// The wires, under the canvases.
    pub(super) fn draw_wires(&self, painter: &egui::Painter) {
        let taken = self.joined.pull.as_ref().and_then(|p| p.was);
        let near = painter.ctx().pointer_latest_pos().filter(|_| !self.links_busy() && self.drag.is_none()).and_then(|p| self.wire_at(p));
        for arrow in self.joined.links.arrows.iter().filter(|a| Some(**a) != taken) {
            if let Some(way) = self.wire(arrow) {
                let hot = near == Some(*arrow);
                draw_wire(
                    painter,
                    way,
                    if hot { crate::theme::SELECTED_EDGE } else { ink(arrow.from) },
                    if hot { WIRE * 2.0 } else { WIRE },
                );
            }
        }
    }

    /// What a canvas is in its booklet, beside its name: its page number, or which cover it is. "" on its own.
    pub(super) fn page_label(&self, id: u32) -> String {
        let chain = self.joined.links.chain(id);
        if chain.len() < 2 {
            return String::new();
        }
        let roles: Vec<Role> = chain.iter().map(|c| self.joined.links.role(*c)).collect();
        let at: Vec<usize> =
            pages::faces(&roles).iter().enumerate().filter(|(_, f)| f.is_some_and(|(k, _)| chain[k] == id)).map(|(n, _)| n + 1).collect();
        match (self.joined.links.role(id), at.as_slice()) {
            (Role::Cover, _) => "Cover".into(),
            (Role::BackCover, _) => "Back cover".into(),
            (_, [one]) => format!("p. {one}"),
            (_, [first, .., last]) => format!("p. {first}–{last}"),
            _ => String::new(),
        }
    }

    /// The rows of a canvas's header menu: what it is in a booklet.
    pub(super) fn page_kind_menu(&mut self, ui: &mut egui::Ui, id: u32) {
        let mut role = self.joined.links.role(id);
        let was = role;
        let chain = self.joined.links.chain(id);
        for (this, name) in [(Role::Page, "Page"), (Role::Cover, "Cover"), (Role::Double, "Double page"), (Role::BackCover, "Back cover")] {
            // As the menu of an arrow has it: one of each cover in a booklet.
            let free =
                this == was || !matches!(this, Role::Cover | Role::BackCover) || chain.iter().all(|c| self.joined.links.role(*c) != this);
            let row = crate::theme::enabled_group(ui, free, &cover_taken(name), |ui| menu::value(ui, &mut role, this, name));
            if row.inner.clicked() {
                ui.close();
            }
        }
        if role != was {
            self.joined.edit().set_role(id, role);
        }
    }

    /// Sockets, and what is pulled from them; the canvases and nodes are drawn.
    pub(super) fn links_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx) {
        let painter = ui.painter_at(self.view.canvas_rect);
        if let Some(at) = ui.ctx().pointer_latest_pos().filter(|_| !self.links_busy())
            && let Some(arrow) = self.wire_at(at)
            && self.socket_at(at).is_none()
            && self.node_at(at).is_none()
        {
            let spot = ERect::from_center_size(at, egui::Vec2::splat(WIRE_HIT * 2.0)).intersect(self.view.canvas_rect);
            let resp = ui.interact(spot, egui::Id::unique("paint_board_wire"), Sense::click());
            let resp = crate::theme::kit::name(ui, resp, "Cut this arrow").on_hover_text("Double-click to cut this arrow");
            if resp.double_clicked() {
                self.joined.edit().cut(arrow);
            }
        }
        for end in self.ends().collect::<Vec<_>>() {
            for way in WAYS {
                self.socket_ui(ui, &painter, cx, end, way);
            }
        }
        self.pull_ui(ui, &painter);
        self.drop_menu(ui.ctx(), cx);
    }

    fn arrows_at(&self, end: End, way: Way) -> Vec<Arrow> {
        let at = |a: &&Arrow| if way.goes_out() { a.from == end && a.leaves() == way } else { a.to == end };
        self.joined.links.arrows.iter().filter(at).copied().collect()
    }

    fn socket_ui(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, cx: &TabCtx, end: End, way: Way) {
        let Some((at, _)) = self.socket(end, way).filter(|(at, _)| self.view.canvas_rect.contains(*at)) else { return };
        let joined = self.arrows_at(end, way);
        let spot = ERect::from_center_size(at, egui::Vec2::splat(SOCKET_HIT * 2.0)).intersect(self.view.canvas_rect);
        let resp = ui.interact(spot, egui::Id::unique(("paint_board_socket", end, way)), Sense::click_and_drag());
        let does = match (end, way) {
            (End::Canvas(_), Way::Out) => "Drag to the next page, click to add one",
            (End::Canvas(_), Way::Give) => "Drag to a node, click to add one",
            (End::Canvas(_), Way::In) => "Drag to the page before, click to add one",
            (End::Node(_), Way::Out | Way::Give) => "Drag to a node that takes colours, click to add one",
            (End::Node(_), Way::In) => "Drag to a canvas, click to add one",
        };
        let mut tip = does.to_string();
        for a in &joined {
            let other = if way.goes_out() { a.to } else { a.from };
            tip.push_str(&format!("\n{} {}", if way.goes_out() { "To" } else { "From" }, self.end_name(other, cx)));
        }
        if !joined.is_empty() {
            tip.push_str(if way == Way::In { "\nDrag to take the arrow off, right-click to cut" } else { "\nRight-click to cut" });
        }
        let resp = crate::theme::kit::name(ui, resp, does).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
        let colour =
            if way == Way::In && matches!(end, End::Node(_)) && joined.is_empty() { crate::theme::TEXT_SECONDARY } else { ink(end) };
        let r = if resp.hovered() || resp.dragged() { SOCKET_R + 1.5 } else { SOCKET_R };
        painter.circle(at, r, if joined.is_empty() { crate::theme::DOCK } else { colour }, EStroke::new(WIRE, colour));
        if resp.secondary_clicked() && !joined.is_empty() {
            let links = self.joined.edit();
            joined.iter().for_each(|a| links.cut(*a));
        } else if resp.clicked() {
            self.joined.drop = Some(DropMenu { from: end, way, at, place: None, ready: false });
        } else if resp.drag_started_by(egui::PointerButton::Primary) {
            self.joined.drop = None;
            // An arrow that comes in is taken off, as in node graphs; one that goes out is pulled anew.
            let was = joined.last().copied().filter(|_| way == Way::In);
            let (from, way) = was.map_or((end, way), |a| (a.from, a.leaves()));
            self.joined.pull = Some(Pull { from, way, was });
        }
    }

    fn pull_ui(&mut self, ui: &mut egui::Ui, painter: &egui::Painter) {
        let ctx = ui.ctx().clone();
        let Some(Pull { from, way, was }) = &self.joined.pull else { return };
        let (from, way, was) = (*from, *way, *was);
        let (at, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let (Some(at), Some((start, out))) = (at, self.socket(from, way)) else {
            self.joined.pull = None;
            return;
        };
        let target = self.end_at(at).filter(|t| *t != from);
        let ends = |t: End| if way.goes_out() { (from, t) } else { (t, from) };
        let refused = target.and_then(|t| {
            if way == Way::Give && matches!((from, t), (End::Canvas(_), End::Canvas(_))) {
                return Some("This arrow goes to a node: pages are joined from the side of a canvas");
            }
            let (a, b) = ends(t);
            self.joined.links.refuses(a, b)
        });
        if down {
            let into = target
                .and_then(|t| self.socket(t, if way.goes_out() { Way::In } else { Arrow::new(t, from).leaves() }))
                .filter(|_| refused.is_none());
            let (end, into) = into.unwrap_or((at, -out));
            let mut line = nodekit::path_between(start, out, end, into);
            if way == Way::In {
                line.reverse();
            }
            let colour = if refused.is_some() { crate::theme::DANGER } else { ink(from) };
            draw_wire(painter, line, colour, WIRE);
            if let Some(why) = refused {
                crate::ui::tip::with_pointer(ui, egui::Id::unique("paint_pull_why"), why);
            }
            ctx.set_cursor_icon(if refused.is_some() { egui::CursorIcon::NotAllowed } else { egui::CursorIcon::Grabbing });
            ctx.request_repaint();
            return;
        }
        self.joined.pull = None;
        match target {
            Some(t) if refused.is_none() => {
                let (a, b) = ends(t);
                let links = self.joined.edit();
                if let Some(was) = was.filter(|w| (w.from, w.to) != (a, b)) {
                    links.cut(was);
                }
                // `refuses` said yes above.
                let _ = links.connect(a, b);
            }
            Some(_) => self.status = refused.unwrap_or_default().into(),
            None => match was {
                Some(was) => self.joined.edit().cut(was),
                // Let go on its own socket, it was no pull.
                None if start.distance(at) > SOCKET_HIT * 2.0 => {
                    let place = Some(self.board_point(at));
                    self.joined.drop = Some(DropMenu { from, way, at, place, ready: false });
                }
                None => {}
            },
        }
    }

    /// The menu of an arrow let go over empty space: what to make at its end.
    fn drop_menu(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        let Some(DropMenu { from, way, at, place, ready }) = &mut self.joined.drop else { return };
        let (from, way, at, place, was_ready) = (*from, *way, *at, *place, *ready);
        let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.latest_pos()).flatten());
        *ready = true;
        let links = &self.joined.links;
        let mut picked: Option<Want> = None;
        let mut node = None;
        let shown = menu::at_point(
            ctx,
            egui::Id::unique("paint_board_add"),
            at,
            match (from, way) {
                (End::Canvas(_), Way::Out) => "Next page",
                (End::Canvas(_), Way::In) => "Page before",
                (End::Node(_), Way::In) => "Join to this node",
                _ => "Add a node",
            },
            |ui| {
                if let End::Canvas(id) = from
                    && way != Way::Give
                {
                    let chain = links.chain(id);
                    let mut page = |ui: &mut egui::Ui, free: bool, icon: &str, name: &str, role: Role| {
                        let row = menu::item_if(ui, free, icon, name).on_disabled_hover_text(cover_taken(name.trim_start_matches("New ")));
                        if row.clicked() {
                            picked = Some(Want::Page { from: id, way, role, place });
                        }
                    };
                    page(ui, true, "portrait", "New page", Role::Page);
                    page(ui, true, "landscape", "New double page", Role::Double);
                    let free = |role: Role| chain.iter().all(|c| links.role(*c) != role);
                    // A cover goes to the front and a back cover to the end, wherever the arrow came from.
                    page(ui, free(Role::Cover), "book", "New cover", Role::Cover);
                    page(ui, free(Role::BackCover), "image", "New back cover", Role::BackCover);
                }
                if matches!((from, way), (End::Canvas(_), Way::Out | Way::In) | (End::Node(_), Way::In)) {
                    let away: Vec<(u32, String)> = cx
                        .shared
                        .textures
                        .iter()
                        .filter(|t| !self.canvases.open.contains(&t.id) && !crate::gfx::scene3d::is_starter_texture(t))
                        .map(|t| (t.id, t.name.clone()))
                        .collect();
                    if away.is_empty() {
                        menu::item_if(ui, false, "open", "Open a canvas")
                            .on_disabled_hover_text("Every canvas is open: drag the arrow to one");
                    } else {
                        menu::sub(ui, "open", "Open a canvas", |ui| {
                            let names: Vec<&str> = away.iter().map(|(_, name)| name.as_str()).collect();
                            if let Some(menu::Found::Row(i)) =
                                menu::find(ui, "Find a canvas", "", &names, |ui, i| menu::item(ui, "", names[i]))
                            {
                                picked = Some(Want::Open { id: away[i].0, from, way, place });
                            }
                        });
                    }
                }
                let kinds: Vec<Kind> = Kind::ALL
                    .into_iter()
                    .filter(|k| match (from, way) {
                        (End::Canvas(_), Way::Give) => k.takes_a(Carries::Picture),
                        (End::Canvas(_), Way::Out | Way::In) => false,
                        (End::Node(_), Way::Out | Way::Give) => k.takes_a(Carries::Colours),
                        (End::Node(id), Way::In) => links.node(id).is_some_and(|n| k.gives().iter().any(|g| n.kind.takes_a(*g))),
                    })
                    .collect();
                for kind in kinds {
                    if menu::item(ui, kind.glyph(), kind.label()).on_hover_text(kind.tip()).clicked() {
                        node = Some(kind);
                    }
                }
            },
        );
        let outside = was_ready
            && pressed.is_some_and(|p| !shown.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order < egui::Order::Foreground));
        if let Some(kind) = node {
            self.add_node(kind, from, way, place);
        }
        if picked.is_some() || node.is_some() || outside {
            self.joined.drop = None;
        }
        self.joined.wanted.extend(picked);
    }

    /// A screen point in board pixels.
    fn board_point(&self, p: Pos2) -> Pos2 {
        let r = self.cur_board_rect();
        r.center() + self.from_view(p - self.board_centre(r)) / self.view.zoom
    }

    fn board_rect(&self, id: u32) -> Option<ERect> {
        self.board.board_rects.iter().find(|(i, _)| *i == id).map(|(_, r)| *r)
    }

    fn add_node(&mut self, kind: Kind, from: End, way: Way, place: Option<Pos2>) {
        let beside = match from {
            End::Canvas(id) => self.board_rect(id),
            End::Node(id) => self.joined.links.node(id).map(|n| self.node_board_rect(n)),
        };
        let Some(beside) = beside else { return };
        let width = if matches!(from, End::Canvas(_)) { (beside.width() * NODE_PART).round() } else { beside.width() }.max(1.0);
        // From a click it stands under its canvas, after the nodes that are there.
        let at = place.unwrap_or_else(|| {
            let mut r = ERect::from_min_size(pos2(beside.left(), beside.bottom() + gap(beside.width())), vec2(width, width));
            let taken: Vec<ERect> = self.joined.links.nodes.iter().map(|n| self.node_board_rect(n)).collect();
            while let Some(t) = taken.iter().find(|t| t.intersects(r)) {
                r = r.translate(vec2(t.right() + gap(width) - r.left(), 0.0));
            }
            r.min
        });
        let links = self.joined.edit();
        let id = links.add_node(kind, [at.x as i32, at.y as i32], width as i32);
        let (a, b) = if way.goes_out() { (from, End::Node(id)) } else { (End::Node(id), from) };
        // The menu offers only kinds that can be joined.
        let _ = links.connect(a, b);
        if kind == Kind::Note {
            self.joined.writing = Some(id);
        }
        // Made from a click it may be out of sight.
        if self.joined.links.node(id).is_some_and(|n| !self.view.canvas_rect.contains_rect(self.node_rect(n))) {
            self.view.fit_pending = true;
        }
    }

    /// Does what the menus of this frame asked for, which takes the project's canvases.
    pub(super) fn run_links(&mut self, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        for want in std::mem::take(&mut self.joined.wanted) {
            match want {
                Want::Page { from, way, role, place } => self.add_page(cx, from, way, role, place),
                Want::Open { id, from, way, place } => self.open_joined(cx, id, from, way, place),
                Want::Palette(colours) => {
                    self.replace_palette(doc.as_mut(), colours);
                    self.note("The node's colours are the palette");
                }
                Want::Copy(node) => self.copy_recoloured(cx, node),
            }
        }
        // The new canvas is opened, which would end a stroke under way.
        if self.drag.is_some() {
            return;
        }
        let (mut done, mut failed) = (vec![], false);
        self.joined.copies.retain_mut(|c| match crate::ui::background::done(&mut c.pixels) {
            None => true,
            Some(pixels) => {
                failed |= pixels.is_none();
                done.extend(pixels.map(|px| (c.from, c.size, px)));
                false
            }
        });
        if failed {
            self.status = "The recoloured canvas could not be made".into();
        }
        for (from, (w, h), pixels) in done {
            let Some((name, tags)) = cx.shared.texture(from).map(|t| (t.name.clone(), t.tags)) else { continue };
            let name =
                crate::util::text::numbered_name(&format!("{name} recoloured"), " ", |n| cx.shared.textures.iter().any(|t| t.name == n));
            let id = self.add_tex(cx, &name, w as i32, h as i32, pixels);
            cx.shared.set_texture_tags(id, tags);
        }
    }

    fn copy_recoloured(&mut self, cx: &TabCtx, node: u32) {
        let Some(job) = self.job(cx, node) else { return };
        let Some(p) = job.pictures.first().cloned().filter(|_| !job.colours.is_empty()) else { return };
        let pixels = crate::ui::background::start(move || {
            let mut img = Img { w: p.w as i32, h: p.h as i32, d: p.rgba.to_vec() };
            nodes::recolour(&mut img, &job.colours, job.node.by_light);
            img.d
        });
        self.note("Making the recoloured canvas…");
        self.joined.copies.push(Copying { from: p.id, size: (p.w, p.h), pixels: Some(pixels) });
    }

    /// Where a canvas `size` large goes when it is joined to `beside`: at `place`, where its arrow was let go, else next
    /// to it, with the pages after it moved on.
    fn place_joined(&mut self, from: u32, beside: u32, way: Way, size: egui::Vec2, place: Option<Pos2>) -> [i32; 2] {
        let right = way.goes_out() != self.joined.links.right_to_left;
        if let Some(p) = place {
            let x = if right { p.x } else { p.x - size.x };
            return [x as i32, (p.y - size.y * 0.5) as i32];
        }
        // The end of a booklet may be a closed canvas, which has no place on the board.
        let Some(r) = self.board_rect(beside).or_else(|| self.board_rect(from)) else { return [0, 0] };
        let space = gap(size.x);
        let x = if right { r.right() + space } else { r.left() - space - size.x };
        let new = ERect::from_min_size(pos2(x, r.top()), size);
        if self.board.board_rects.iter().any(|(_, r)| r.intersects(new)) {
            let by = (size.x + space) * if right { 1.0 } else { -1.0 };
            let chain = self.joined.links.chain(beside);
            for id in chain.into_iter().filter(|id| *id != beside) {
                let on = self.board_rect(id).is_some_and(|o| (o.center().x > r.center().x) == right);
                if let Some(p) = self.board.board_pos.get_mut(&id).filter(|_| on) {
                    p[0] += by as i32;
                }
            }
        }
        [x as i32, r.top() as i32]
    }

    /// Puts a canvas that is not on the board yet there, joined, and goes to it.
    fn join_canvas(&mut self, id: u32, size: egui::Vec2, at: [i32; 2]) {
        self.board.board_pos.insert(id, at);
        self.board.board_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), size)));
        self.select_tex(id);
    }

    fn add_page(&mut self, cx: &mut TabCtx, from: u32, way: Way, role: Role, place: Option<Pos2>) {
        let Some(t) = cx.shared.texture(from) else { return };
        let single = if self.joined.links.role(from) == Role::Double { t.w.div_ceil(2) } else { t.w };
        let (w, h, tags) = (if role == Role::Double { single * 2 } else { single }, t.h, t.tags);
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        if w > most {
            self.status = format!("A double page would be {w} px wide, and this graphics card takes {most} at most");
            return;
        }
        let base = match role {
            Role::Page => "Page",
            Role::Double => "Double page",
            Role::Cover => "Cover",
            Role::BackCover => "Back cover",
        };
        let taken = |n: &str| cx.shared.textures.iter().any(|t| t.name == n);
        let name = crate::util::text::numbered_name(base, " ", taken);
        let chain = self.joined.links.chain(from);
        let (beside, way) = match role {
            Role::Cover => (chain[0], Way::In),
            Role::BackCover => (chain[chain.len() - 1], Way::Out),
            _ => (from, way),
        };
        let size = vec2(w as f32, h as f32);
        let at = self.place_joined(from, beside, way, size, place);
        let id = cx.shared.add_texture(&name, w, h, vec![u8::MAX; w as usize * h as usize * 4]);
        cx.shared.set_texture_tags(id, tags);
        let links = self.joined.edit();
        links.insert(beside, id, way);
        links.set_role(id, role);
        self.join_canvas(id, size, at);
    }

    fn open_joined(&mut self, cx: &TabCtx, id: u32, from: End, way: Way, place: Option<Pos2>) {
        let Some(size) = cx.shared.texture(id).map(|t| vec2(t.w as f32, t.h as f32)) else { return };
        let at = match from {
            End::Canvas(beside) => self.place_joined(beside, beside, way, size, place),
            End::Node(n) => {
                let Some(r) = self.joined.links.node(n).map(|n| self.node_board_rect(n)) else { return };
                let p = place.unwrap_or(pos2(r.left() - gap(size.x), r.center().y));
                [(p.x - size.x) as i32, (p.y - size.y * 0.5) as i32]
            }
        };
        let links = self.joined.edit();
        let (a, b) = if way.goes_out() { (from, End::Canvas(id)) } else { (End::Canvas(id), from) };
        let joined = links.connect(a, b);
        self.join_canvas(id, size, at);
        if let Err(why) = joined {
            self.status = why.into();
        }
    }

    /// What node `id` has to work with.
    fn job(&self, cx: &TabCtx, id: u32) -> Option<Job> {
        let links = &self.joined.links;
        let node = links.node(id)?.clone();
        let (mut canvases, mut colours) = (vec![], vec![]);
        for end in links.inputs(id) {
            match end {
                End::Canvas(c) if node.kind == Kind::Print => canvases = links.chain(c),
                End::Canvas(c) => canvases.push(c),
                End::Node(n) => colours.extend(self.joined.nodes.colours(n)),
            }
        }
        let pic = |id: &u32| {
            let t = cx.shared.texture(*id)?;
            let rgba = t.rgba.clone();
            Some(Pic { id: t.id, rev: t.rev, name: t.name.clone(), w: t.w, h: t.h, dpi: t.tags.dpi, role: links.role(t.id), rgba })
        };
        Some(Job { node, pictures: canvases.iter().filter_map(pic).collect(), colours })
    }

    /// Keeps what the nodes show in step with their canvases.
    pub(super) fn refresh_nodes(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        if !self.board.board_on {
            // Put away in the middle of a drag or a note, what was done so far is the step.
            (self.joined.held, self.joined.writing) = (false, None);
            return;
        }
        let links = &self.joined.links;
        self.joined.nodes.keep(|id| links.node(id).is_some());
        for id in links.nodes.iter().map(|n| n.id).collect::<Vec<_>>() {
            if let Some(job) = self.job(cx, id) {
                self.joined.nodes.refresh(ctx, job);
            }
        }
    }
}

fn cover_taken(name: &str) -> String {
    format!("This booklet has a {}", name.to_lowercase())
}

/// A wire and its socket have the colour of what goes through.
fn ink(from: End) -> Color32 {
    match from {
        End::Canvas(_) => Port::Picture.colour(),
        End::Node(_) => Port::Colour.colour(),
    }
}

fn draw_wire(painter: &egui::Painter, way: Vec<Pos2>, colour: Color32, wide: f32) {
    if let [.., before, end] = way.as_slice() {
        let along = (*end - *before).normalized();
        let (tip, back) = (*end - along * SOCKET_R, *end - along * (SOCKET_R + HEAD));
        let across = along.rot90() * (HEAD * 0.6);
        painter.add(egui::Shape::convex_polygon(vec![tip, back + across, back - across], colour, EStroke::NONE));
    }
    painter.add(egui::Shape::line(way, EStroke::new(wide, colour)));
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/links_ui/tests.rs"]
pub(super) mod tests;
