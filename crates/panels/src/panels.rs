//! The panels of a module: draws them where the layout has them and changes the layout as the user moves them.
use crate::aim::aim;
use crate::arrange::{Arranged, DockAt, Resize, Root, Rules, Strip, arrange};
use crate::frame::{Did, Frame, Go, Grab, Kind};
use crate::layout::{Axis, Layout, Place, Side};
use crate::panel::{Content, Panel};
use crate::room::{Fit, Room, Rooms};
use crate::tab_key;
use crate::workspace::{self, STANDARD, Workspace, Workspaces};
use egui::{
    Align2, Area, Color32, Context, CursorIcon, Id, Key, LayerId, Modifiers, Order, Painter, Popup, Pos2, Rect, Response, Role, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2,
};
use kiln_controls::menu::Item;
use kiln_controls::{by_hand, keyboard, tabs, text, tip};
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, HEADER, ICON, ROUND, TAB_LINE, gap};
use kiln_look::{State, card_shadow, see_through, states};
use std::collections::HashMap;

/// How far either side of a line it can be dragged.
const SEAM_REACH: f32 = gap::XS;
/// The corner that resizes a floating window.
const CORNER: f32 = gap::L;

/// The least width a window of a panel opens with.
const OWN_WINDOW: f32 = 560.0;

/// The panels of a module. The module keeps this from frame to frame.
pub struct Panels {
    list: Vec<Panel>,
    /// What the module starts with, then its other workspaces.
    own: Vec<Workspace>,
    rooms: Rooms,
    work_share: f32,
    keeps_tab: bool,
    away: Vec<Side>,
    layout: Layout,
    spaces: Workspaces,
    /// The layout and workspaces the module knows of.
    told: (Layout, Workspaces),
    /// The name being typed for a new workspace.
    draft: String,
    drag: Option<Drag>,
    card: Option<Card>,
    /// Panels that show although the others are out of sight, and where.
    kept: Vec<(String, Align2)>,
    /// One that was asked for: its card opens when it is an icon, its window comes to the front.
    wanted: Option<String>,
    /// The pass each panel was last drawn in.
    drawn: HashMap<String, u64>,
    pass: u64,
    /// The pass all of it was last drawn in.
    shown: u64,
    /// A line or a corner is being dragged.
    resizing: bool,
    /// Whether a panel was in sight when its button was pressed.
    at_press: bool,
    arranged: Option<Arranged>,
}

/// Panels that are being dragged.
struct Drag {
    /// They land together as one dock, `front` in front.
    panels: Vec<String>,
    front: String,
    /// The layout to go back to with Esc.
    before: Layout,
    /// They are a whole floating window, which moves along: from its corner to the pointer.
    held_at: Option<Vec2>,
    /// Where they would land, and the picture of it.
    preview: Option<Rect>,
}

/// A panel opened from a button or from its icon in a strip, until a press somewhere else.
struct Card {
    panel: String,
    /// The button or icon.
    from: Rect,
    opens: Opens,
}

/// Where a card is from what opened it.
#[derive(Clone, Copy, PartialEq)]
enum Opens {
    /// The pass its button was last drawn in: the card goes with the button.
    Under(u64),
    LeftOf,
    RightOf,
}

/// What a frame changes in the layout once everything is drawn.
enum Act {
    Front(String),
    Fold(String, bool),
    Use(String),
    Go(String, Go, Pos2),
    Grab(Vec<String>, String),
    Raise(usize),
    /// A window of a panel was closed.
    PutBack(String),
    Resize(Resize, Vec2),
    /// A new size of a floating window.
    Stretch(usize, Rect, Vec2),
    ToggleCard(String, Rect, Opens),
    /// The card becomes a panel; `true` when it is already being dragged.
    Pin(Rect, bool),
    CloseCard,
}

impl Panels {
    /// The panels of a module and where they start. Every panel of the list has a place in `start`; one that starts
    /// hidden is there with [`Layout::hide_at`].
    pub fn new(list: impl IntoIterator<Item = Panel>, start: Layout) -> Self {
        let list: Vec<Panel> = list.into_iter().collect();
        let mut panels = Panels {
            rooms: Rooms { left: Room::MEDIUM, row: Room::ROW },
            work_share: 0.6,
            keeps_tab: false,
            away: vec![],
            layout: Layout::default(),
            spaces: Workspaces::default(),
            told: Default::default(),
            draft: String::new(),
            drag: None,
            card: None,
            kept: vec![],
            wanted: None,
            drawn: HashMap::new(),
            pass: 0,
            shown: 0,
            resizing: false,
            at_press: false,
            arranged: None,
            own: vec![Workspace { name: STANDARD.into(), layout: complete(&list, start) }],
            list,
        };
        panels.open(None, None);
        panels
    }

    /// How wide the docks at the left start and may go. Those at the right are the same in every module.
    pub fn left(mut self, room: Room) -> Self {
        self.rooms.left = room;
        self
    }

    /// How high the docks at the top and bottom start and may go.
    pub fn row(mut self, room: Room) -> Self {
        self.rooms.row = room;
        self
    }

    /// The part of the module the work keeps before panels become icons, 0.6 when not said. Less for a module whose
    /// panels are a place of work too.
    pub fn work_share(mut self, share: f32) -> Self {
        self.work_share = share;
        self
    }

    /// For a module that does something else with the Tab key: it does not hide the panels there.
    pub fn keeps_tab(mut self) -> Self {
        self.keeps_tab = true;
        self
    }

    /// Workspaces the module comes with, after the one it starts with, which gets the name `standard`.
    pub fn workspaces<'a>(mut self, standard: &str, more: impl IntoIterator<Item = (&'a str, Layout)>) -> Self {
        self.own[0].name = standard.into();
        for (name, layout) in more {
            self.own.push(Workspace { name: name.into(), layout: complete(&self.list, layout) });
        }
        self
    }

    /// Uses what was saved: the layout and the workspaces. `None` for what was never saved. Panels that a saved layout
    /// does not know get their first place.
    pub fn open(&mut self, layout: Option<Layout>, spaces: Option<Workspaces>) {
        self.spaces = spaces.unwrap_or_default();
        let start = self.own[0].layout.clone();
        self.layout = layout.unwrap_or_else(|| start.clone());
        self.layout.settle(&start);
        self.told = (self.layout.clone(), self.spaces.clone());
        (self.drag, self.card) = (None, None);
    }

    /// The layout now.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The layout when the user changed it since the last time this was asked: save it. Not while a panel or
    /// a line is dragged.
    pub fn changed(&mut self) -> Option<&Layout> {
        if self.drag.is_some() || self.resizing || self.told.0 == self.layout {
            return None;
        }
        self.told.0 = self.layout.clone();
        Some(&self.layout)
    }

    /// The workspaces when the user changed them since the last time this was asked: save them.
    pub fn workspaces_changed(&mut self) -> Option<&Workspaces> {
        if self.told.1 == self.spaces {
            return None;
        }
        self.told.1 = self.spaces.clone();
        Some(&self.spaces)
    }

    /// Shows a panel in front of the others, wherever it is.
    pub fn bring(&mut self, panel: &str) {
        if !self.layout.is_open(panel) {
            self.layout.put_back(panel, &self.own[0].layout.places_of(panel));
        }
        self.layout.bring_to_front(panel);
        self.wanted = Some(panel.into());
    }

    /// Hides a panel. [`Panels::bring`] shows it where it was.
    pub fn put_away(&mut self, panel: &str) {
        if self.layout.is_open(panel) {
            self.layout.hide(panel);
        }
        self.card.take_if(|card| card.panel == panel);
    }

    /// What the key of a panel does: hides it while it is in sight, brings it otherwise.
    pub fn flip(&mut self, panel: &str) {
        if self.in_sight(panel) { self.put_away(panel) } else { self.bring(panel) }
    }

    /// Whether what is in a panel is drawn now: it is not hidden, folded, behind another tab or only an icon.
    pub fn in_sight(&self, panel: &str) -> bool {
        self.drawn.get(panel).is_some_and(|pass| pass + 1 >= self.pass)
    }

    /// Puts the docks at a side out of sight, or shows them again. The layout stays.
    pub fn show_side(&mut self, side: Side, shown: bool) {
        self.away.retain(|other| *other != side);
        if !shown {
            self.away.push(side);
        }
    }

    /// Gives the docks at a side another size for as long as something lasts, and with `None` their own back.
    pub fn lend(&mut self, side: Side, size: Option<f32>) {
        self.layout.lend(side, size);
    }

    /// Where a panel is on the screen: its dock, its icon, or where it would land while it is dragged.
    pub fn place(&self, panel: &str) -> Option<Rect> {
        let dragged = self.drag.as_ref().filter(|drag| drag.panels.iter().any(|other| other == panel)).and_then(|drag| drag.preview);
        dragged.or_else(|| self.arranged.as_ref()?.place_of(panel))
    }

    /// The panel that is being dragged, for work that must not light up under it.
    pub fn dragged(&self) -> Option<&str> {
        self.drag.as_ref().map(|drag| drag.front.as_str())
    }

    /// Makes `button` open a panel as a card under it; a second click closes it. Where the panel already is a dock, the
    /// button brings it to the front; one that starts hidden is hidden again. Call it where the button is drawn, before
    /// [`Panels::show`].
    pub fn opened_by(&mut self, button: &Response, panel: &str) {
        let ctx = &button.ctx;
        self.pass = ctx.cumulative_pass_nr();
        // By the time of the click, the press may have closed the card.
        if button.is_pointer_button_down_on() && ctx.input(|i| i.pointer.any_pressed()) {
            self.at_press = self.in_sight(panel);
        }
        let under = Opens::Under(self.pass);
        let open = self.card.as_mut().filter(|card| card.panel == panel && matches!(card.opens, Opens::Under(_)));
        let is_open = open.is_some();
        if let Some(card) = open {
            (card.from, card.opens) = (button.rect, under);
        }
        if !button.clicked() {
            return;
        }
        let starts_hidden = !self.own[0].layout.is_open(panel);
        if is_open {
            self.card = None;
        } else if !self.layout.is_open(panel) || tab_key::are_hidden(ctx) {
            self.card = Some(Card { panel: panel.into(), from: button.rect, opens: under });
        } else if self.at_press && starts_hidden {
            self.put_away(panel);
        } else {
            self.bring(panel);
        }
    }

    /// Whether a panel is open under its button or in sight: what lights the button.
    pub fn is_lit(&self, panel: &str) -> bool {
        self.card.as_ref().is_some_and(|card| card.panel == panel) || self.in_sight(panel)
    }

    /// Shows a panel in a corner of the work while its dock is out of sight (the Tab key, a strip of icons), for one the
    /// user must reach now. Say it in every frame it is needed, before [`Panels::show`].
    pub fn keep_in_sight(&mut self, panel: &str, corner: Align2) {
        self.kept.push((panel.into(), corner));
    }

    /// The menu of panels: each with a tick while it is open, then the workspaces. Draw it in a menu that stays open.
    pub fn menu(&mut self, ui: &mut Ui) {
        for panel in self.list.clone() {
            let mut open = self.layout.is_open(panel.id);
            if Item::tick(&mut open, panel.name).tip(panel.tip).show(ui).changed() {
                if open { self.bring(panel.id) } else { self.put_away(panel.id) }
            }
        }
        ui.separator();
        if let Some(mut layout) = workspace::rows(ui, &mut self.spaces, &self.own, &mut self.draft, &self.layout) {
            layout.settle(&self.own[0].layout);
            self.layout = layout;
            (self.drag, self.card) = (None, None);
        }
    }

    /// Draws the panels at the edges of `ui` and the work between them.
    pub fn show(&mut self, ui: &mut Ui, content: &mut dyn Content) {
        let ctx = ui.ctx().clone();
        self.pass = ctx.cumulative_pass_nr();
        let hidden = tab_key::drawn(&ctx, self.keeps_tab);
        // A drag that went on while another module was shown is over.
        let was_away = self.shown + 1 < self.pass;
        self.shown = self.pass;
        if hidden || was_away {
            self.stop_drag();
        }
        let area = ui.available_rect_before_wrap();
        let id = ui.scope_id().with("panels");
        let mut acts = Vec::new();
        let now = self.arrange(&self.layout, area, Fit::of(&ctx), hidden);
        self.open_wanted(&ctx, id, &now);
        let mut work = ui.new_child(UiBuilder::new().id_salt("work").max_rect(now.work));
        work.set_clip_rect(now.work.intersect(ui.clip_rect()));
        content.work(&mut work);
        for at in now.docks.iter().filter(|at| at.floating.is_none()) {
            self.dock(ui, id, at, content, &mut acts);
        }
        for strip in &now.strips {
            self.strip(ui, id, strip, &mut acts);
        }
        self.seams(ui, id, &now, None, &mut acts);
        if !hidden {
            self.floating(&ctx, id, &now, content, &mut acts);
            self.windows(&ctx, id, content, &mut acts);
        }
        self.keep(&ctx, id, &now, hidden, content);
        self.show_card(&ctx, id, &now, hidden, content, &mut acts);
        ui.advance_cursor_after_rect(area);
        if !now.opened_needed {
            self.layout.opened = None;
        }
        let resizes = acts.iter().any(|act| matches!(act, Act::Resize(..) | Act::Stretch(..)));
        self.resizing = (self.resizing || resizes) && ctx.input(|i| i.pointer.any_down());
        for act in acts {
            self.act(&ctx, &now, act);
        }
        self.dragging(&ctx, id, &now);
        self.arranged = Some(now);
    }

    /// Where everything is with this layout.
    fn arrange(&self, layout: &Layout, area: Rect, fit: Fit, hidden: bool) -> Arranged {
        let least = |panel: &str| {
            let panel = self.panel(panel);
            [panel.least, panel.tight.unwrap_or(panel.least).min(panel.least)]
        };
        let rules = Rules { fit, rooms: self.rooms, work_share: self.work_share, least: &least };
        arrange(layout, area, &rules, hidden, &self.away)
    }

    /// What the module says about a panel. A layout has only panels of the list ([`Layout::settle`]).
    fn panel(&self, id: &str) -> Panel {
        self.list.iter().find(|panel| panel.id == id).copied().unwrap_or(self.list[0])
    }

    /// Opens the panel that was asked for when it is only an icon now, or in its own window.
    fn open_wanted(&mut self, ctx: &Context, id: Id, now: &Arranged) {
        let Some(panel) = self.wanted.take() else { return };
        if self.layout.in_window(&panel) {
            ctx.send_viewport_cmd_to(window_id(id, &panel), ViewportCommand::Focus);
        }
        for strip in &now.strips {
            if let Some((_, icon)) = strip.icons.iter().find(|(other, _)| *other == panel) {
                self.card = Some(Card { panel: panel.clone(), from: *icon, opens: beside(strip) });
            }
        }
    }

    /// Draws one dock.
    fn dock(&mut self, ui: &mut Ui, id: Id, at: &DockAt, content: &mut dyn Content, acts: &mut Vec<Act>) {
        let mut shown: Vec<&String> = at.dock.tabs.iter().filter(|tab| content.shows(tab)).collect();
        if shown.is_empty() {
            shown = at.dock.tabs.iter().collect();
        }
        let front = shown.iter().position(|tab| Some(tab.as_str()) == at.dock.front()).unwrap_or(0);
        let tabs: Vec<Panel> = shown.iter().map(|tab| self.panel(tab)).collect();
        let kind = if at.floating.is_some() { Kind::Floating } else { Kind::Docked };
        let frame = Frame { id: id.with(("dock", &at.dock.tabs[0])), rect: at.rect, kind, tabs: &tabs, front, shut: at.shut };
        let name = tabs[front].id.to_string();
        if !at.shut {
            self.drawn.insert(name.clone(), self.pass);
        }
        let did = frame.show(ui, content);
        if !at.shut && ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(at.rect) {
            acts.push(Act::Use(name.clone()));
        }
        let floated = at.rect.min + vec2(-self.rooms.left.start - gap::L, gap::L);
        self.did(did, &tabs, at, name, floated, acts);
    }

    /// Turns what the user did in the frame of a dock into changes of the layout.
    fn did(&self, did: Did, tabs: &[Panel], at: &DockAt, front: String, floated: Pos2, acts: &mut Vec<Act>) {
        if let Some(i) = did.picked {
            acts.push(Act::Front(tabs[i].id.into()));
        }
        if did.fold {
            // One that is shut for want of room opens, and others fold.
            acts.push(if at.shut { Act::Front(front.clone()) } else { Act::Fold(front.clone(), true) });
        }
        match did.grabbed {
            Some(Grab::Tab(i)) => acts.push(Act::Grab(vec![tabs[i].id.into()], tabs[i].id.into())),
            Some(Grab::Header) => {
                let all = at.floating.and_then(|i| self.layout.floating.get(i)).map(|float| float.node.panels());
                acts.push(Act::Grab(all.unwrap_or_default(), front.clone()));
            }
            None => {}
        }
        if let Some(go) = did.go {
            acts.push(Act::Go(front, go, floated));
        }
    }

    /// Draws a strip of icons.
    fn strip(&self, ui: &mut Ui, id: Id, strip: &Strip, acts: &mut Vec<Act>) {
        ui.painter().rect_filled(strip.rect, 0.0, see_through::fill(ui.ctx(), DOCK));
        for (name, rect) in &strip.icons {
            let panel = self.panel(name);
            let open = self.card.as_ref().is_some_and(|card| card.panel == *name);
            let resp = by_hand::at_chosen(ui, *rect, id.with(("icon", name)), Role::Button, panel.name, open);
            let p = ui.painter();
            states::choice(p, *rect, State::of(&resp, open));
            panel.icon.draw(p, rect.center(), panel.colour);
            states::focus_ring(ui, &resp);
            if resp.clicked() {
                acts.push(Act::ToggleCard(name.clone(), *rect, beside(strip)));
            }
            if resp.dragged() && resp.drag_delta() != Vec2::ZERO {
                acts.push(Act::Grab(vec![name.clone()], name.clone()));
            }
            tip::titled(resp, panel.name, panel.tip);
        }
    }

    /// The id of a line that can be dragged, and what it does. A window that comes to the front, or a side that becomes a
    /// strip, changes the order of the lines but not their ids: a drag goes on.
    fn line(&self, id: Id, now: &Arranged, resize: &Resize) -> (Id, String) {
        match resize {
            Resize::Edge { side, .. } => {
                let name = match side {
                    Side::Left => "Resize the panels at the left",
                    Side::Right => "Resize the panels at the right",
                    Side::Top => "Resize the panels at the top",
                    Side::Bottom => "Resize the panels at the bottom",
                };
                (id.with(("edge", side)), name.into())
            }
            Resize::Parts { root, path, parts, line, .. } => {
                let (key, node) = match root {
                    Root::Edge(side) => (id.with(("line", side)), self.layout.edges.get(side).map(|edge| &edge.node)),
                    Root::Floating(i) => {
                        let first = now.docks.iter().find(|at| at.floating == Some(*i)).map(|at| &at.dock.tabs[0]);
                        (id.with(("line", first)), self.layout.floating.get(*i).map(|float| &float.node))
                    }
                };
                let part = node.and_then(|node| node.part(path, parts[0]));
                let name = part.and_then(|part| part.docks()[0].front().map(|panel| self.panel(panel).name)).unwrap_or_default();
                (key.with((path, line)), format!("Resize {name}"))
            }
        }
    }

    /// Draws the lines between docks, those of one floating window or those of the edges.
    fn seams(&self, ui: &mut Ui, id: Id, now: &Arranged, floating: Option<usize>, acts: &mut Vec<Act>) {
        for seam in now.seams.iter().filter(|seam| seam.floating == floating) {
            ui.painter().rect_filled(seam.rect, 0.0, see_through::fill(ui.ctx(), WINDOW_GAP));
            let Some(resize) = &seam.resize else { continue };
            let (key, name) = self.line(id, now, resize);
            let upright = seam.rect.width() < seam.rect.height();
            let reach = if upright { vec2(SEAM_REACH, 0.0) } else { vec2(0.0, SEAM_REACH) };
            let resp = by_hand::at(ui, seam.rect.expand2(reach), key, Sense::drag(), &name);
            if resp.dragged() && resp.drag_delta() != Vec2::ZERO {
                acts.push(Act::Resize(resize.clone(), resp.drag_delta()));
            }
            resp.on_hover_and_drag_cursor(if upright { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
        }
    }

    /// Draws the floating windows.
    fn floating(&mut self, ctx: &Context, id: Id, now: &Arranged, content: &mut dyn Content, acts: &mut Vec<Act>) {
        for (i, rect) in now.floating.iter().enumerate() {
            let docks: Vec<&DockAt> = now.docks.iter().filter(|at| at.floating == Some(i)).collect();
            let key = id.with(("floating", &docks[0].dock.tabs[0]));
            Area::new(key).order(Order::Foreground).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
                ui.allocate_rect(*rect, Sense::hover());
                behind(ui.painter(), *rect);
                for at in &docks {
                    self.dock(ui, id, at, content, acts);
                }
                self.seams(ui, id, now, Some(i), acts);
                if ui.input(|input| input.pointer.any_pressed()) && ui.rect_contains_pointer(*rect) {
                    acts.push(Act::Raise(i));
                }
                if docks.iter().all(|at| at.shut) {
                    return;
                }
                let name = docks[0].dock.front().map(|panel| self.panel(panel).name).unwrap_or_default();
                let corner = Rect::from_min_max(rect.max - Vec2::splat(CORNER), rect.max);
                let resp = by_hand::at(ui, corner, key.with("corner"), Sense::drag(), &format!("Resize the window of {name}"));
                if resp.dragged() && resp.drag_delta() != Vec2::ZERO {
                    acts.push(Act::Stretch(i, *rect, resp.drag_delta()));
                }
                resp.on_hover_and_drag_cursor(CursorIcon::ResizeNwSe);
            });
        }
    }

    /// Draws the panels that have a window of their own.
    fn windows(&mut self, ctx: &Context, id: Id, content: &mut dyn Content, acts: &mut Vec<Act>) {
        let middle = ctx.content_rect().center();
        for away in self.layout.windows.clone() {
            let panel = self.panel(&away.panel);
            let builder = ViewportBuilder::default()
                .with_title(format!("Kiln: {}", panel.name))
                .with_inner_size(panel.card.max(vec2(OWN_WINDOW, 0.0)))
                .with_min_inner_size([self.rooms.left.least, panel.card.y / 2.0]);
            let (did, closed) = ctx.show_viewport_immediate(window_id(id, panel.id), builder, |ui, _| {
                let rect = ui.available_rect_before_wrap();
                // The wallpaper is only in the window of the module.
                ui.painter().rect_filled(rect, 0.0, DOCK);
                let frame = Frame { id: id.with(("window", panel.id)), rect, kind: Kind::Window, tabs: &[panel], front: 0, shut: false };
                let did = frame.show(ui, content);
                ui.advance_cursor_after_rect(rect);
                (did, ui.input(|i| i.viewport().close_requested()))
            });
            self.drawn.insert(away.panel.clone(), self.pass);
            if let Some(go) = did.go {
                acts.push(Act::Go(away.panel, go, middle));
            } else if closed {
                acts.push(Act::PutBack(away.panel));
            }
        }
    }

    /// Draws the panels that must stay in sight although their dock is not.
    fn keep(&mut self, ctx: &Context, id: Id, now: &Arranged, hidden: bool, content: &mut dyn Content) {
        for (name, corner) in std::mem::take(&mut self.kept) {
            let is_icon = now.strips.iter().any(|strip| strip.icons.iter().any(|(icon, _)| *icon == name));
            let has_card = self.card.as_ref().is_some_and(|card| card.panel == name);
            if (hidden || is_icon) && !has_card {
                let panel = self.panel(&name);
                let room = now.work.shrink(gap::L);
                let rect = corner.align_size_within_rect(panel.card.min(room.size()), room);
                card(ctx, id.with(("kept", &name)), panel, rect, Kind::Kept, Order::Middle, content);
                self.drawn.insert(name, self.pass);
            }
        }
    }

    /// Draws the open card, and closes it when it should.
    fn show_card(&mut self, ctx: &Context, id: Id, now: &Arranged, hidden: bool, content: &mut dyn Content, acts: &mut Vec<Act>) {
        let strips = || now.strips.iter().flat_map(|strip| strip.icons.iter());
        self.card.take_if(|card| match card.opens {
            // Its button is gone, or the panel became a dock.
            Opens::Under(pass) => pass + 1 < ctx.cumulative_pass_nr() || (self.layout.is_open(&card.panel) && !hidden),
            _ => !strips().any(|(name, _)| *name == card.panel),
        });
        let Some(open) = &mut self.card else { return };
        if let Some((_, icon)) = strips().find(|(name, _)| *name == open.panel && !matches!(open.opens, Opens::Under(_))) {
            open.from = *icon;
        }
        let (name, from, opens) = (open.panel.clone(), open.from, open.opens);
        let panel = self.panel(&name);
        // One from a strip stays off the bars above and below the panels.
        let room = if matches!(opens, Opens::Under(_)) { ctx.content_rect() } else { now.area };
        let rect = card_rect(panel.card, from, opens, room);
        // Pinned while the panels are hidden it would go with them.
        let kind = if hidden { Kind::Kept } else { Kind::Card };
        let did = card(ctx, id.with(("card", &name)), panel, rect, kind, Order::Foreground, content);
        self.drawn.insert(name, self.pass);
        // A press on what opened it is for that.
        let keep = now.strips.iter().find(|strip| strip.rect.contains_rect(from)).map_or(from, |strip| strip.rect);
        if did.pinned || did.grabbed.is_some() {
            acts.push(Act::Pin(rect, did.grabbed.is_some()));
        } else if dismissed(ctx, rect, keep) {
            acts.push(Act::CloseCard);
        }
    }

    /// Changes the layout as the user asked.
    fn act(&mut self, ctx: &Context, now: &Arranged, act: Act) {
        match act {
            Act::Front(panel) => self.layout.bring_to_front(&panel),
            Act::Fold(panel, folded) => {
                if let Some(dock) = self.layout.dock_of(&panel) {
                    dock.folded = folded;
                }
            }
            Act::Use(panel) => self.layout.use_now(&panel),
            Act::Go(panel, go, at) => self.go(&panel, go, at),
            Act::Grab(panels, front) => self.grab(ctx, now, panels, front),
            Act::Raise(i) => {
                if i + 1 < self.layout.floating.len() {
                    let float = self.layout.floating.remove(i);
                    self.layout.floating.push(float);
                }
            }
            Act::PutBack(panel) => self.layout.put_back(&panel, &self.own[0].layout.places_of(&panel)),
            Act::Resize(resize, by) => self.resize(resize, by),
            Act::Stretch(i, rect, by) => {
                if let Some(float) = self.layout.floating.get_mut(i) {
                    float.rect = [rect.left(), rect.top(), rect.width() + by.x, rect.height() + by.y];
                }
            }
            Act::ToggleCard(panel, from, opens) => {
                let was = self.card.take().is_some_and(|card| card.panel == panel);
                self.card = (!was).then_some(Card { panel, from, opens });
            }
            Act::Pin(rect, dragged) => {
                let Some(card) = self.card.take() else { return };
                let before = self.layout.clone();
                self.layout.move_to(&card.panel, floating(rect));
                if let Some(at) = ctx.input(|i| i.pointer.press_origin()).filter(|_| dragged) {
                    let panels = vec![card.panel.clone()];
                    self.drag = Some(Drag { panels, front: card.panel, before, held_at: Some(at - rect.min), preview: None });
                }
            }
            Act::CloseCard => self.card = None,
        }
        ctx.request_repaint();
    }

    /// Sends a panel where its menu says.
    fn go(&mut self, panel: &str, go: Go, at: Pos2) {
        match go {
            Go::Edge(side) => self.layout.move_to(panel, Place::Edge(side, self.rooms.at(side).start)),
            Go::Float => self.layout.move_to(panel, floating(Rect::from_min_size(at, self.panel(panel).card))),
            Go::Window => self.layout.open_window(panel),
            Go::Hide => self.put_away(panel),
        }
    }

    /// Moves a line by `by`.
    fn resize(&mut self, resize: Resize, by: Vec2) {
        match resize {
            Resize::Edge { side, shown, least, most } => {
                let Some(edge) = self.layout.edges.get_mut(&side) else { return };
                let grows = match side {
                    Side::Left => by.x,
                    Side::Right => -by.x,
                    Side::Top => by.y,
                    Side::Bottom => -by.y,
                };
                // An edge that is narrower only for want of room keeps the size the user gave it.
                let own = edge.size.clamp(least, most);
                let from = if (own - shown).abs() < 0.5 { shown } else { own };
                edge.size = (from + grows).clamp(least, most);
            }
            Resize::Parts { root, path, parts: [a, b], lengths, least, .. } => {
                let node = match root {
                    Root::Edge(side) => self.layout.edges.get_mut(&side).map(|edge| &mut edge.node),
                    Root::Floating(i) => self.layout.floating.get_mut(i).map(|float| &mut float.node),
                };
                let Some((axis, parts)) = node.and_then(|node| node.split_at(&path)) else { return };
                let by = if axis == Axis::Row { by.x } else { by.y };
                let whole = lengths[0] + lengths[1];
                let first = (lengths[0] + by).min(whole - least[1]).max(least[0]).min(whole);
                let share = parts[a].share + parts[b].share;
                parts[a].share = share * first / whole.max(1.0);
                parts[b].share = share - parts[a].share;
            }
        }
    }

    /// Takes hold of panels. A whole floating window moves along with the pointer.
    fn grab(&mut self, ctx: &Context, now: &Arranged, panels: Vec<String>, front: String) {
        let Some(from) = ctx.input(|i| i.pointer.press_origin()).filter(|_| self.drag.is_none() && !panels.is_empty()) else { return };
        let before = self.layout.clone();
        let window = self.layout.floating.iter().position(|float| float.node.panels() == panels);
        let held_at = window.and_then(|i| now.floating.get(i)).map(|rect| from - rect.min);
        self.card.take_if(|card| panels.contains(&card.panel));
        self.drag = Some(Drag { panels, front, before, held_at, preview: None });
    }

    /// Puts dragged panels back where they were.
    fn stop_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            self.layout = drag.before;
        }
    }

    /// Follows a drag: shows where the panels would land, and puts them there when they are let go. Esc puts them back.
    fn dragging(&mut self, ctx: &Context, id: Id, now: &Arranged) {
        let Some(drag) = &mut self.drag else { return };
        drag.preview = None;
        let at = ctx.pointer_latest_pos();
        let Some(at) = at.filter(|_| !ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))) else {
            self.stop_drag();
            ctx.request_repaint();
            return;
        };
        let mut moving: &[String] = &[];
        if let Some(held_at) = drag.held_at {
            moving = &drag.panels;
            if let Some(float) = self.layout.floating.iter_mut().find(|float| float.node.panels() == drag.panels) {
                let corner = at - held_at;
                [float.rect[0], float.rect[1]] = corner.into();
            }
        }
        let to = aim(now, at, moving, self.rooms);
        let to = match to {
            // The window is already there.
            Place::Floating(_) if drag.held_at.is_some() => None,
            Place::Floating([x, y, ..]) => {
                let size = self.list.iter().find(|panel| panel.id == drag.front).map_or(Vec2::splat(0.0), |panel| panel.card);
                Some(Place::Floating([x, y, size.x, size.y]))
            }
            to => Some(to),
        };
        let mut after = self.layout.clone();
        if let Some(to) = to {
            after.move_together(&drag.panels, to);
        }
        let moved = after != self.layout;
        after.bring_to_front(&drag.front);
        if !ctx.input(|i| i.pointer.any_down()) {
            self.layout = after;
            self.drag = None;
            ctx.request_repaint();
            return;
        }
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        let front = drag.front.clone();
        let lands = moved.then(|| self.arrange(&after, now.area, Fit::of(ctx), false).place_of(&front)).flatten();
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, id.with("landing")));
        if let Some(rect) = lands {
            painter.rect_filled(rect, ROUND, faded(ACCENT, 40));
            painter.rect_stroke(rect, ROUND, Stroke::new(TAB_LINE, ACCENT), StrokeKind::Inside);
        }
        if let Some(drag) = self.drag.as_mut() {
            drag.preview = lands;
        }
        ghost(&painter, at, self.panel(&front));
    }
}

/// A starting layout with every panel of the list: one that was left out starts hidden, and comes back at the right.
fn complete(list: &[Panel], mut start: Layout) -> Layout {
    let there = start.panels();
    for panel in list.iter().filter(|panel| !there.iter().any(|other| other == panel.id)) {
        start = start.hide_at(panel.id, Place::Edge(Side::Right, Room::RIGHT.start));
    }
    start
}

/// The window of a panel.
fn window_id(id: Id, panel: &str) -> ViewportId {
    ViewportId(id.with(("own window", panel)))
}

/// The place of a floating window.
fn floating(rect: Rect) -> Place {
    Place::Floating([rect.left(), rect.top(), rect.width(), rect.height()])
}

/// Where the cards of a strip open: toward the work.
fn beside(strip: &Strip) -> Opens {
    if strip.side == Side::Left { Opens::RightOf } else { Opens::LeftOf }
}

/// Where a card of this size goes, whole inside `room`.
fn card_rect(size: Vec2, from: Rect, opens: Opens, room: Rect) -> Rect {
    let size = size.min(room.size());
    let corner = match opens {
        Opens::Under(_) => from.left_bottom() + vec2(0.0, gap::S),
        Opens::RightOf => from.right_top() + vec2(gap::S, 0.0),
        Opens::LeftOf => from.left_top() - vec2(gap::S + size.x, 0.0),
    };
    Rect::from_min_size(corner.min(room.max - size).max(room.min), size)
}

/// What is behind a floating window or a card: its shadow, its edge, and a fill that nothing shows through.
fn behind(p: &Painter, rect: Rect) {
    p.add(card_shadow().as_shape(rect, ROUND));
    p.rect_filled(rect, 0.0, DOCK);
    p.rect_stroke(rect, 0.0, Stroke::new(BORDER, SEPARATOR), StrokeKind::Outside);
}

/// Draws a panel as a card.
fn card(ctx: &Context, id: Id, panel: Panel, rect: Rect, kind: Kind, order: Order, content: &mut dyn Content) -> Did {
    let area = Area::new(id).order(order).fixed_pos(rect.min).constrain(false);
    area.show(ctx, |ui| {
        ui.allocate_rect(rect, Sense::hover());
        behind(ui.painter(), rect);
        Frame { id: id.with("frame"), rect, kind, tabs: &[panel], front: 0, shut: false }.show(ui, content)
    })
    .inner
}

/// Whether Esc, or a press outside `card` and `keep`, closes a card. A press or a key that is for a menu, a field or a
/// dialog is not for the card.
fn dismissed(ctx: &Context, card: Rect, keep: Rect) -> bool {
    if ctx.memory(|memory| memory.top_modal_layer()).is_some() {
        return false;
    }
    let pressed = ctx.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.any_pressed()));
    let outside = pressed.is_some_and(|at| !card.contains(at) && !keep.contains(at)) && !Popup::is_any_open(ctx);
    outside || keyboard::pressed(ctx, Key::Escape)
}

/// The dragged panel at the pointer, see-through.
fn ghost(p: &Painter, at: Pos2, panel: Panel) {
    let words = text::one_line(p, panel.name, tabs::font(true), Color32::PLACEHOLDER, f32::INFINITY);
    let rect = Rect::from_min_size(at + vec2(gap::M, gap::M), vec2(gap::M * 2.0 + ICON + gap::S + words.size().x, HEADER));
    p.rect_filled(rect, ROUND, faded(PANEL_HEADER, 200));
    panel.icon.draw(p, pos2(rect.left() + gap::M + ICON / 2.0, rect.center().y), panel.colour);
    p.galley(pos2(rect.left() + gap::M + ICON + gap::S, rect.center().y - words.size().y / 2.0), words, TEXT);
}
