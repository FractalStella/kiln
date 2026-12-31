//! What goes on under the mouse in the view: clicks and boxes that select, the handles, and everything that is held until
//! a click or Enter keeps it and a right-click or Esc gives it up.
use super::{
    Modelling, Settings, Tool,
    aim::Area,
    axis_ink,
    held::{Follow, Moves, Pull},
    keys,
    select::{choose, run_along, run_to},
    snap::{Target, Targets},
    view_text,
};
use crate::{
    gfx::gfx3d::{
        GizmoMode,
        gizmo::{self, GView, Handle},
        grab::{Axes, Catch, Grab, Lock, WORLD},
        lines::{HOT, HelperGeo, line},
        mesh::{
            Mesh,
            choice::{Element, Join},
            edit::MOST_CUTS,
        },
        transform::{Orient, PropShape},
    },
    modules::model::{
        act::{
            Action,
            mesh::MeshTool,
            transform::{Pivot, axes, centre, out},
        },
        doc::{
            Id,
            detail::DETAILED,
            work::{Mode, State},
        },
    },
    theme,
    ui::{menu, touchpad::Scroll},
    util::text::pl,
};
use eframe::egui::{self, Event, Key, PointerButton, Rect, Sense, Stroke, StrokeKind, pos2};
use glam::{Vec2, Vec3};
use std::collections::{BTreeSet, HashMap};

/// The steps that things snap to: metres, radians, and shares of a size.
const STEP: f32 = 0.1;
const TURN_STEP: f32 = 5.0 * std::f32::consts::PI / 180.0;
/// What one step of the wheel makes of the size of the soft falloff or of the brush.
const WHEEL_GROWTH: f32 = 1.15;
/// How much scrolling is one step of the wheel.
const WHEEL_STEP: f32 = 40.0;
/// How far the selecting brush can reach, in points of the view.
const BRUSHES: [f32; 2] = [3.0, 500.0];
/// The sides of the ring that shows the falloff.
const RING_SIDES: usize = 64;
/// The 3D cursor in the view: how large its ring is, and where its four lines begin and end.
const CURSOR_RING: f32 = 7.0;
const CURSOR_LINES: [f32; 2] = [4.0, 12.0];
/// The corners of the line of a cut.
const DOT: f32 = 3.0;
pub(super) const TOOL_LINE: f32 = 1.5;
/// How solid the inside of a selection box is, of 255.
const BOX_FILL: u8 = 24;
/// From the top of one line of words in the view to that of the next, in rows.
const WORDS_STEP: f32 = 0.7;

/// Where the handles stand and along which axes, and what that was worked out from: it walks all that is chosen.
pub type Stand = (StandKey, Option<Vec3>, Axes);
type StandKey = (u64, u64, Pivot, Vec3, Orient);

pub enum Held {
    /// Over the UV map (`flat`).
    Flat(super::flat::HeldFlat),
    /// `shown` is what the scene shows now.
    Move {
        grab: Box<Grab>,
        moves: Moves,
        shown: Option<Action>,
        targets: Targets,
    },
    Pull {
        pull: Box<Pull>,
        shown: Option<MeshTool>,
    },
    /// Looks for the edge to cut through.
    LoopAim {
        edge: Option<u32>,
        cuts: u32,
    },
    Knife(Vec<Vec2>),
    /// From the corner where the drag began.
    Box(Option<Vec2>),
    /// A round brush that selects until it is given up. `from`: where it was last, in a stroke. `taken`: what the stroke
    /// has gone over, objects or pieces of the edited mesh.
    Brush {
        from: Option<Vec2>,
        taken: BTreeSet<Id>,
    },
}

pub struct Holding {
    pub what: Held,
    /// It ends when the button is let go, not with a click.
    pub by_drag: bool,
    /// It began in this frame: the key that began it is not one of its own.
    pub fresh: bool,
    /// Scrolling that is no whole step yet.
    wheel: f32,
}

impl Modelling {
    pub(super) fn hold(&mut self, what: Held, by_drag: bool) {
        self.finish_field();
        self.held = Some(Holding { what, by_drag, fresh: true, wheel: 0.0 });
    }
    /// Ends what is held, as if it had never begun.
    pub(super) fn give_up(&mut self) {
        if self.held.take().is_some() {
            self.work.cancel();
        }
        self.end_stroke();
        self.end_shaping();
        self.end_refill();
        self.end_decal();
        self.finish_field();
    }

    /// Lets what is selected follow the mouse, by a `handle` when one is dragged.
    pub(super) fn grab(&mut self, mode: GizmoMode, handle: Option<Handle>) {
        let state = self.work.state();
        let Some(pivot) = centre(state, self.set.pivot, self.set.cursor) else {
            self.refused = Some("Select something first");
            return;
        };
        let first = axes(state, self.set.orient, &self.view.cam);
        // A second press of an axis key goes along the thing's own axis, or along the world's when that was the first.
        let second = if self.set.orient == Orient::Global { axes(state, Orient::Local, &self.view.cam) } else { WORLD };
        let grab = Grab::new(mode, pivot, [first, second], self.mouse);
        let grab = if let Some(handle) = handle { grab.by_handle(handle) } else { grab };
        let falloff = (self.set.soft && self.mode() == Mode::Edit).then_some(self.set.falloff);
        let moves = Moves::Selected { pivot: self.set.pivot, falloff };
        let targets = self.snap_targets();
        self.hold(Held::Move { grab: Box::new(grab), moves, shown: None, targets }, handle.is_some());
    }
    /// Makes something that then follows the mouse: a copy, or what an extrusion pulls out.
    pub(super) fn make(&mut self, action: Action) {
        self.finish_field();
        let state = self.work.state();
        let pivot = centre(state, Pivot::Middle, self.set.cursor).unwrap_or_default();
        let first = axes(state, self.set.orient, &self.view.cam);
        let faces = state.selection.element() == Element::Face;
        let outward = matches!(action, Action::Mesh(MeshTool::Extrude { .. })).then(|| out(state)).flatten().filter(|_| faces);
        let mut grab = Grab::new(GizmoMode::Translate, pivot, [first, outward.unwrap_or(WORLD)], self.mouse);
        if outward.is_some() {
            grab = grab.start_along(1);
        }
        let targets = self.snap_targets();
        if let Err(why) = self.work.try_out(&action) {
            self.refused = Some(why);
            return;
        }
        self.hold(Held::Move { grab: Box::new(grab), moves: Moves::Made(action), shown: None, targets }, false);
    }
    /// Lets the size of a tool follow the mouse.
    pub(super) fn pull(&mut self, tool: MeshTool) {
        self.finish_field();
        let state = self.work.state();
        let Some(place) = centre(state, Pivot::Middle, self.set.cursor) else {
            self.refused = Some("Select something first");
            return;
        };
        let middle = self.view.eye().place_of(place).unwrap_or(self.view.size() / 2.0);
        let scale = self.view.point_size(place);
        let follow = match tool {
            MeshTool::Slide { .. } => match self.slide_way() {
                Some(way) => Follow::Way(way),
                None => {
                    self.refused = Some("Select edges with faces beside them");
                    return;
                }
            },
            // Towards the middle is further in.
            MeshTool::Inset { .. } => Follow::Middle { middle, scale: -scale },
            _ => Follow::Middle { middle, scale },
        };
        let pull = Pull::new(tool, follow, self.mouse);
        self.hold(Held::Pull { pull: Box::new(pull), shown: None }, false);
    }
    /// Where the chosen edge nearest to the mouse slides to, over the view.
    fn slide_way(&self) -> Option<Vec2> {
        let state = self.work.state();
        let (object, id) = state.edited()?;
        let (mesh, world, eye) = (&state.doc.body(id)?.mesh, state.doc.world(object), self.view.eye());
        let place = |p: Vec3| eye.place_of(world.transform_point3(p));
        let slides = mesh.slides(&state.choice(id)?.edges(mesh));
        let ways = slides.iter().filter_map(|s| {
            let (at, left, right) = (mesh.point(s.point), s.left, s.right);
            let way = if right.distance(at) > left.distance(at) { place(right)? - place(at)? } else { place(at)? - place(left)? };
            Some((place(at)?.distance(self.mouse), way))
        });
        ways.filter(|(_, way)| way.length() > 1.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, way)| way)
    }
    /// What a move can snap to: the scene as it is seen, without what moves along.
    fn snap_targets(&self) -> Targets {
        let state = self.work.state();
        let doc = &state.doc;
        let edited = state.edited();
        let moving: Vec<_> = state.selection.objects().iter().flat_map(|id| doc.branch(*id)).collect();
        let chosen = edited.and_then(|(_, mesh)| Some(state.choice(mesh)?.points(&doc.body(mesh)?.mesh))).unwrap_or_default();
        let shown = doc.objects().iter().filter(|o| state.is_shown(o.id) && (edited.is_some() || !moving.contains(&o.id)));
        let targets = shown.filter_map(|o| {
            let own = edited.filter(|(object, _)| *object == o.id).and_then(|(_, mesh)| doc.body(mesh));
            let body = own.or_else(|| self.view.results.body_of(doc, o.id))?;
            Some(Target { mesh: &body.mesh, world: doc.world(o.id), moving: own.map(|_| &chosen) })
        });
        Targets::new(self.set.snap_to, &targets.collect::<Vec<_>>(), self.view.sees_through())
    }
    fn catch(&self, grab: &Grab, targets: &Targets, other_way: bool) -> Catch {
        if self.set.snap == other_way {
            return Catch::Nothing;
        }
        match (grab.mode(), targets) {
            (GizmoMode::Rotate, _) => Catch::Steps(TURN_STEP),
            (GizmoMode::Scale, _) | (_, Targets::Nothing) => Catch::Steps(STEP),
            (GizmoMode::Translate, _) => {
                targets.under(self.view.eye(), self.mouse).map_or(Catch::Nothing, |p| Catch::Place(p - grab.pivot()))
            }
        }
    }

    /// The view with everything in it. What stands around it has been drawn already.
    pub(super) fn view_ui(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        self.view.rect = rect;
        self.view.mark(self.work.state());
        // A file opened just now has other objects under the same numbers.
        self.view.finish(self.work.state());
        if std::mem::take(&mut self.to_frame) {
            let bounds = self.bounds(false);
            self.view.frame(bounds);
        }
        let resp = ui.interact(rect, ui.scope_id().with("modelling_view"), Sense::click_and_drag());
        let resp = theme::kit::name(ui, resp, "3D view");
        if let Some(at) = ctx.input(|i| i.pointer.latest_pos()) {
            self.mouse = self.view.place(at);
        }
        let over = resp.contains_pointer();
        if self.is_texturing() {
            return self.painted_view(ui, &resp);
        }
        if self.is_sculpting() {
            return self.sculpted_view(ui, &resp);
        }
        let was_held = self.held.is_some();
        // The wheel is the size of what is held then, and the lines drawn over the view belong to where it was.
        let turning = !was_held && self.view.steer(&ctx, &resp);
        if self.held.as_ref().is_some_and(|h| matches!(h.what, Held::Flat(_))) {
            // The UV map has the mouse.
        } else if was_held {
            self.held_input(&ctx, &resp);
        } else if !self.spent_press && !turning {
            self.pointer(&resp);
        }
        if !ctx.input(|i| i.pointer.any_down()) && !resp.clicked() && !resp.secondary_clicked() {
            self.spent_press = false;
        }
        let aims = over && !turning && self.held.is_none() && self.mode() == Mode::Edit;
        let kind = self.work.selection().element();
        self.view.hover_at(self.work.state(), aims.then_some(self.mouse), kind);

        let tool = self.tool_lines();
        self.view.draw(ui, rect, self.work.state(), &tool, false);
        self.over_view(ui, &resp);
        if self.held.is_none() {
            self.view.cube(ui);
            if !was_held && !self.spent_press {
                menu::right_click(&resp, |ui| {
                    let menus = keys::menus(self.mode());
                    // Object mode has its Object menu, Edit mode that of the pieces chosen now.
                    let title = match (self.mode(), kind) {
                        (Mode::Object, _) => "Object",
                        (_, Element::Point) => "Vertex",
                        (_, Element::Edge) => "Edge",
                        (_, Element::Face) => "Face",
                    };
                    if let Some((_, lines)) = menus.iter().find(|(name, _)| *name == title) {
                        self.lines(ui, lines);
                    }
                });
            }
        }
        if self.held.is_some() {
            ctx.request_repaint();
        }
    }

    /// The 3D view of the Texture area: the mouse paints, and nothing lies over the paint.
    fn painted_view(&mut self, ui: &mut egui::Ui, resp: &egui::Response) {
        let is_turning = !self.is_stroking() && self.view.steer(ui.ctx(), resp);
        if !is_turning {
            self.paint_input(ui, resp, self.view.rect, false);
        }
        self.view.hover = Default::default();
        self.view.draw(ui, resp.rect, self.work.state(), &HelperGeo::default(), true);
        if !self.is_stroking() {
            self.view.cube(ui);
        }
        self.view_words(&ui.painter_at(resp.rect), resp.rect);
        self.copies_mark(ui, resp.rect, false);
        if !self.show_handles(ui, resp, resp.rect, false) {
            self.brush_ring(ui, resp);
        }
    }
    /// Clicks and drags with nothing held.
    fn pointer(&mut self, resp: &egui::Response) {
        let (mods, pressed_at) = resp.ctx.input(|i| (i.modifiers, i.pointer.press_origin()));
        if resp.clicked() || resp.drag_started() {
            // A number that was being typed in a panel is a step of its own.
            self.finish_field();
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let from = pressed_at.map_or(self.mouse, |p| self.view.place(p));
            if let Some((mode, handle)) = self.handle_at(from) {
                let now = std::mem::replace(&mut self.mouse, from);
                self.grab(mode, Some(handle));
                self.mouse = now;
            } else if self.tool != Tool::Cursor {
                self.hold(Held::Box(Some(from)), true);
            }
        }
        if self.tool == Tool::Cursor && (resp.clicked() || resp.dragged_by(PointerButton::Primary)) {
            self.set.cursor = self.view.place_in_scene(self.work.state(), self.mouse);
        } else if resp.clicked() {
            self.click(mods);
        }
    }
    fn click(&mut self, mods: egui::Modifiers) {
        let state = self.work.state();
        if self.mode() == Mode::Object {
            let hit = self.view.object_at(state, self.mouse).map(|h| h.id);
            return self.work.change("Select", |state| match hit {
                Some(id) => state.selection.click(id, mods.shift),
                None if !mods.shift => state.selection.set([]),
                None => {}
            });
        }
        let kind = state.selection.element();
        // A loop runs along an edge, whatever is chosen.
        let piece = self.view.piece_at(state, self.mouse, if mods.alt { Element::Edge } else { kind });
        self.work.change("Select", |state| {
            choose(state, |choice, mesh| match piece {
                Some(edge) if mods.alt => {
                    run_along(choice, mesh, edge, mods.command, if mods.shift { Join::Add } else { Join::Replace });
                }
                Some(piece) if mods.command => run_to(choice, mesh, piece),
                Some(piece) => choice.click(piece, mods.shift),
                None if !mods.shift => choice.clear(),
                None => {}
            });
        });
    }
    fn gizmo_view(&self) -> Option<(GizmoMode, GView<'_>)> {
        let mode = self.handles().filter(|_| self.held.is_none())?;
        let state = self.work.state();
        let Settings { pivot, cursor, orient, .. } = self.set;
        let key = (state.revision(), self.view.marked(), pivot, cursor, orient);
        let (_, origin, basis) = self.stand.get().filter(|s| s.0 == key).unwrap_or_else(|| {
            let new = (key, centre(state, pivot, cursor), axes(state, orient, &self.view.cam));
            self.stand.set(Some(new));
            new
        });
        // Those of the view turn with it, and cost nothing.
        let basis = if orient == Orient::View { axes(state, orient, &self.view.cam) } else { basis };
        Some((mode, GView { cam: &self.view.cam, size: self.view.size(), origin: origin?, basis }))
    }
    fn handle_at(&self, at: Vec2) -> Option<(GizmoMode, Handle)> {
        let (mode, view) = self.gizmo_view()?;
        gizmo::hit_test(mode, &view, at).map(|handle| (mode, handle))
    }

    /// The mouse, the wheel and the keys while something is held.
    fn held_input(&mut self, ctx: &egui::Context, resp: &egui::Response) {
        let Some(mut holding) = self.held.take() else { return };
        let (mods, events) = ctx.input(|i| (i.modifiers, i.events.clone()));
        let over = resp.contains_pointer();
        let fresh = std::mem::take(&mut holding.fresh);
        let pressed = |button| over && ctx.input(|i| i.pointer.button_pressed(button));
        let mut keep = holding.by_drag && !ctx.input(|i| i.pointer.primary_down());
        let mut drop = !fresh && (theme::esc(ctx) || pressed(PointerButton::Secondary));
        for event in events.iter().filter(|_| !fresh && !theme::keys_taken(ctx)) {
            match event {
                Event::Key { key: Key::Enter, pressed: true, .. } => keep = true,
                Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.alt => {
                    self.held_key(&mut holding.what, *key, modifiers.shift);
                }
                Event::Text(text) => match &mut holding.what {
                    Held::Move { grab, .. } => grab.text(text),
                    Held::Pull { pull, .. } => pull.text(text),
                    _ => {}
                },
                _ => {}
            }
        }
        holding.wheel += if over { Scroll::of(ctx).wheel } else { 0.0 };
        let steps = (holding.wheel / WHEEL_STEP) as i32;
        holding.wheel -= steps as f32 * WHEEL_STEP;
        let press = !fresh && !holding.by_drag && pressed(PointerButton::Primary);
        self.spent_press |= press || drop;
        let mouse = self.mouse;
        let mut tried = Ok(());
        match &mut holding.what {
            Held::Flat(_) => {}
            Held::Move { grab, moves, shown, targets } => {
                if let Moves::Selected { falloff: Some(falloff), .. } = moves {
                    falloff.radius = (falloff.radius * WHEEL_GROWTH.powi(steps)).clamp(0.001, 10_000.0);
                    self.set.falloff = *falloff;
                }
                grab.mouse_to(mouse, self.view.eye(), mods.shift);
                let catch = self.catch(grab, targets, mods.command);
                let action = moves.action(grab, self.view.eye(), catch);
                if shown.as_ref() != Some(&action) {
                    tried = self.work.try_out(&action);
                    *shown = Some(action);
                }
                keep |= press;
            }
            Held::Pull { pull, shown } => {
                pull.wheel(steps);
                pull.mouse_to(mouse, mods.shift, mods.command);
                if shown.as_ref() != Some(&pull.tool) {
                    tried = self.work.try_out(&Action::Mesh(pull.tool.clone()));
                    *shown = Some(pull.tool.clone());
                }
                keep |= press;
            }
            Held::LoopAim { edge, cuts } => {
                *cuts = cuts.saturating_add_signed(steps).clamp(1, MOST_CUTS);
                *edge = self.view.piece_at(self.work.state(), mouse, Element::Edge).filter(|_| over);
                keep = false;
                if let Some(edge) = edge.filter(|_| press) {
                    let (tool, way) = (MeshTool::LoopCut { edge, cuts: *cuts, slide: 0.0 }, self.half_edge(edge));
                    self.hold(Held::Pull { pull: Box::new(Pull::new(tool, Follow::Way(way), mouse)), shown: None }, false);
                    return;
                }
            }
            Held::Knife(line) => {
                if press && line.last().is_none_or(|last| last.distance(mouse) > 1.0) {
                    line.push(mouse);
                }
            }
            Held::Box(start) => match start {
                None if press => {
                    *start = Some(mouse);
                    holding.by_drag = true;
                    keep = false;
                }
                None => keep = false,
                Some(_) => {}
            },
            Held::Brush { from, taken } => {
                self.set.brush = (self.set.brush * WHEEL_GROWTH.powi(steps)).clamp(BRUSHES[0], BRUSHES[1]);
                if press {
                    *from = Some(mouse);
                }
                if let Some(last) = *from {
                    let before = taken.len();
                    taken.extend(self.under_brush(last, mouse));
                    if taken.len() > before {
                        select_in(self.work.begin(), taken, if mods.command { Join::Remove } else { Join::Add });
                    }
                    *from = Some(mouse);
                    if !ctx.input(|i| i.pointer.primary_down()) {
                        self.work.finish("Select");
                        *from = None;
                        taken.clear();
                    }
                }
            }
        }
        if let Err(why) = tried {
            self.refused = Some(why);
            drop = true;
        }
        self.held = Some(holding);
        if drop {
            let why = self.refused;
            self.give_up();
            self.refused = why;
        } else if keep {
            self.keep(mods);
        }
    }
    fn held_key(&mut self, held: &mut Held, key: Key, shift: bool) {
        let axis = [Key::X, Key::Y, Key::Z].iter().position(|k| *k == key);
        match held {
            Held::Move { grab, moves, shown, .. } => match (key, axis) {
                (_, Some(axis)) => grab.press_axis(if shift { Lock::Across(axis) } else { Lock::Along(axis) }),
                (Key::G | Key::R | Key::S, _) if matches!(moves, Moves::Selected { .. }) => {
                    let mode = match key {
                        Key::G => GizmoMode::Translate,
                        Key::R => GizmoMode::Rotate,
                        _ => GizmoMode::Scale,
                    };
                    if grab.mode() == mode && mode == GizmoMode::Translate && self.work.selection().mode() == Mode::Edit {
                        // G twice slides along the edges.
                        self.work.cancel();
                        if let Some(way) = self.slide_way() {
                            let pull = Pull::new(MeshTool::Slide { share: 0.0 }, Follow::Way(way), self.mouse);
                            *held = Held::Pull { pull: Box::new(pull), shown: None };
                        } else {
                            *shown = None;
                        }
                    } else {
                        grab.become_mode(mode);
                    }
                }
                _ => {
                    grab.press(key);
                }
            },
            Held::Pull { pull, .. } => {
                pull.press(key);
            }
            Held::Knife(line) if key == Key::Backspace => {
                line.pop();
            }
            _ => {}
        }
    }
    /// Half of an edge over the view: how far a loop cut slides from the middle.
    fn half_edge(&self, edge: u32) -> Vec2 {
        let way = || {
            let state = self.work.state();
            let (object, id) = state.edited()?;
            let (mesh, world) = (&state.doc.body(id)?.mesh, state.doc.world(object));
            let (_, from) = mesh.loop_cut_edges(edge).into_iter().find(|(e, _)| *e == edge)?;
            let (a, b) = mesh.edges()[edge as usize];
            let to = if from == a { b } else { a };
            let place = |p: u32| self.view.eye().place_of(world.transform_point3(mesh.point(p)));
            Some((place(to)? - place(from)?) / 2.0)
        };
        way().filter(|w| w.length() > 1.0).unwrap_or(Vec2::new(100.0, 0.0))
    }
    /// Keeps what is held as a step of undo.
    fn keep(&mut self, mods: egui::Modifiers) {
        let Some(holding) = self.held.take() else { return };
        match holding.what {
            Held::Move { shown: Some(action), .. } => {
                if matches!(&action, Action::Transform(t) if t.change.is_nothing()) {
                    self.work.cancel();
                } else {
                    self.work.keep(&action);
                    self.note(Ok(()), action);
                }
            }
            Held::Pull { shown: Some(tool), .. } => {
                let action = Action::Mesh(tool);
                self.work.keep(&action);
                self.note(Ok(()), action);
            }
            Held::Knife(line) => {
                let made = self.view.knife(self.work.state(), &line);
                let Some(made) = made else {
                    self.refused = Some("The line cuts nothing");
                    return;
                };
                let Some((_, id)) = self.work.state().edited() else { return };
                if self.work.doc().body(id).is_some_and(|b| b.is_detailed()) {
                    self.refused = Some(DETAILED);
                    return;
                }
                self.work.change("Knife", |state| {
                    if let Some(body) = state.doc.body_mut(id) {
                        body.mesh = made.done.mesh;
                    }
                    state.set_choice(id, made.choice);
                });
            }
            Held::Box(Some(start)) => {
                let how = Join::of(mods);
                let area = Area::frame(start, self.mouse);
                let found = self.found_in(area);
                self.work.change("Select", |state| select_in(state, &found, how));
            }
            // Each stroke of a brush is kept as it ends.
            Held::Brush { .. } => self.work.finish("Select"),
            _ => self.work.cancel(),
        }
    }
    /// The objects, or in Edit mode the pieces, in an area of the view.
    fn found_in(&self, area: Area) -> BTreeSet<Id> {
        let state = self.work.state();
        match self.mode() {
            Mode::Edit => self.view.pieces_in(state, area),
            Mode::Object => self.view.objects_in(state, area).into_iter().collect(),
        }
    }
    /// What the brush goes over between two places: also a face or an object with its middle and edges out of reach.
    fn under_brush(&mut self, from: Vec2, to: Vec2) -> BTreeSet<Id> {
        let mut found = self.found_in(Area::Stroke { from, to, reach: self.set.brush });
        let state = self.work.state();
        found.extend(match (self.mode(), state.selection.element()) {
            (Mode::Object, _) => self.view.object_at(state, to).map(|hit| hit.id),
            (Mode::Edit, Element::Face) => self.view.piece_at(state, to, Element::Face),
            _ => None,
        });
        found
    }

    /// The lines that a tool adds to the picture.
    fn tool_lines(&self) -> HelperGeo {
        let mut geo = HelperGeo::default();
        let Some(Holding { what: Held::LoopAim { edge: Some(edge), cuts }, .. }) = &self.held else { return geo };
        let state = self.work.state();
        let Some((object, id)) = state.edited() else { return geo };
        let Some(body) = state.doc.body(id) else { return geo };
        let world = state.doc.world(object);
        for (a, b) in cut_lines(&body.mesh, *edge, *cuts) {
            line(&mut geo.lines_top, world.transform_point3(a), world.transform_point3(b), HOT);
        }
        geo
    }
    /// What is drawn over the picture: handles, the 3D cursor, the frame of a box, the line of a cut.
    fn over_view(&self, ui: &egui::Ui, resp: &egui::Response) {
        let rect = self.view.rect;
        let p = ui.painter_at(rect);
        let place = |at: Vec2| rect.min + egui::vec2(at.x, at.y);
        let eye = self.view.eye();
        // An empty scene has a button there.
        let has_things = !self.work.doc().objects().is_empty();
        if let Some(at) = eye.place_of(self.set.cursor).filter(|_| has_things).map(place) {
            let ring = |r: f32, ink| p.circle_stroke(at, r, Stroke::new(1.0, ink));
            ring(CURSOR_RING, theme::TEXT);
            ring(CURSOR_RING + 1.0, theme::DANGER);
            let [from, to] = CURSOR_LINES;
            for way in [egui::vec2(1.0, 0.0), egui::vec2(0.0, 1.0)] {
                p.line_segment([at - way * to, at - way * from], Stroke::new(1.0, theme::TEXT));
                p.line_segment([at + way * from, at + way * to], Stroke::new(1.0, theme::TEXT));
            }
        }
        if let Some((mode, view)) = self.gizmo_view() {
            let hover = if resp.hovered() { gizmo::hit_test(mode, &view, self.mouse) } else { None };
            gizmo::draw(&p, rect, mode, &view, hover, None);
        }
        let hot = Stroke::new(TOOL_LINE, theme::ACCENT);
        match self.held.as_ref().map(|h| &h.what) {
            Some(Held::Move { grab, moves, .. }) => {
                if let Lock::Along(axis) = grab.lock() {
                    let way = grab.axes()[axis] * self.view.point_size(grab.pivot()) * self.view.size().max_element();
                    if let (Some(a), Some(b)) = (eye.place_of(grab.pivot() - way), eye.place_of(grab.pivot() + way)) {
                        p.line_segment([place(a), place(b)], Stroke::new(1.0, axis_ink(axis)));
                    }
                }
                if let (Moves::Selected { falloff: Some(falloff), .. }, Some(at)) = (moves, eye.place_of(grab.pivot())) {
                    let r = falloff.radius / self.view.point_size(grab.pivot());
                    let corner = |k: usize| place(at + Vec2::from_angle(k as f32 / RING_SIDES as f32 * std::f32::consts::TAU) * r);
                    p.add(egui::Shape::closed_line((0..RING_SIDES).map(corner).collect(), Stroke::new(1.0, theme::TEXT_SECONDARY)));
                }
            }
            Some(Held::Knife(line)) => {
                let all: Vec<_> = line.iter().copied().chain([self.mouse]).map(place).collect();
                all.iter().for_each(|at| {
                    p.circle_filled(*at, DOT, theme::ACCENT);
                });
                p.add(egui::Shape::line(all, hot));
            }
            Some(Held::Box(Some(start))) => {
                let area = Rect::from_two_pos(place(*start), place(self.mouse));
                p.rect_filled(area, 0.0, theme::a(theme::ACCENT, BOX_FILL));
                p.rect_stroke(area, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
            }
            Some(Held::Brush { .. }) => {
                p.circle_stroke(place(self.mouse), self.set.brush, Stroke::new(1.0, theme::ACCENT));
            }
            Some(Held::Box(None)) => {
                let at = place(self.mouse);
                p.hline(rect.x_range(), at.y, Stroke::new(1.0, theme::TEXT_MUTED));
                p.vline(at.x, rect.y_range(), Stroke::new(1.0, theme::TEXT_MUTED));
            }
            _ => {}
        }
        self.view_words(&p, rect);
    }
    /// How the scene is seen, and the active object, in the corner of the view.
    pub(super) fn view_words(&self, p: &egui::Painter, rect: egui::Rect) {
        let left = pos2(rect.left() + theme::size::INSET, rect.top() + theme::size::GAP_M);
        let isolated = if self.work.selection().is_isolated() { "   Isolated" } else { "" };
        view_text(p, left, &format!("{}{isolated}", self.view.mode_words()), theme::TEXT);
        let name = self.work.selection().active().and_then(|id| self.work.doc().object(id)).map_or("", |o| o.name.as_str());
        view_text(p, left + egui::vec2(0.0, theme::size::ROW * WORDS_STEP), name, theme::TEXT_SECONDARY);
    }

    /// What is going on now, for the bottom line; None when nothing is.
    pub(super) fn held_words(&self) -> Option<String> {
        Some(match &self.held.as_ref()?.what {
            Held::Flat(held) => Modelling::flat_words(held),
            Held::Move { grab, moves, shown, .. } => {
                let change = match shown {
                    Some(Action::Transform(t)) => t.change,
                    _ => grab.change(self.view.eye(), Catch::Nothing),
                };
                let what = match moves {
                    Moves::Made(action) => format!("{}: ", action.label()),
                    Moves::Selected { .. } => String::new(),
                };
                format!("{what}{}   X Y Z axis   Click keeps   Esc gives up", grab.words(&change))
            }
            Held::Pull { pull, .. } => format!("{}   Click keeps   Esc gives up", pull.words()),
            Held::LoopAim { cuts, .. } => pl(format!("Loop cut: {cuts} cut(s)   Scroll for more   Click an edge")),
            Held::Knife(line) if line.is_empty() => "Knife: click where the cut begins".into(),
            Held::Knife(_) => "Knife: click along the cut   Enter cuts   Backspace takes a point back".into(),
            Held::Box(None) => "Box select: drag a box   Shift adds   Ctrl takes out".into(),
            Held::Box(_) => "Shift adds   Ctrl takes out".into(),
            Held::Brush { .. } => "Brush select: drag to add   Ctrl takes out   Scroll for the size   Esc ends".into(),
        })
    }
    /// The rows of the menu for the soft falloff.
    pub(super) fn falloff_rows(&mut self, ui: &mut egui::Ui) {
        menu::check(ui, &mut self.set.soft, &keys::BOTH.row("Soft falloff", "soft"));
        menu::check(ui, &mut self.set.falloff.connected, "Connected only");
        ui.separator();
        for (shape, label) in PropShape::ALL {
            menu::value(ui, &mut self.set.falloff.shape, shape, label);
        }
    }
}

/// Adds objects, or in Edit mode pieces, to what is selected, or takes them out.
fn select_in(state: &mut State, found: &BTreeSet<Id>, how: Join) {
    if state.selection.mode() == Mode::Edit {
        return choose(state, |choice, _| choice.join(found.iter().copied(), how));
    }
    let now = state.selection.objects().clone();
    match how {
        Join::Replace => state.selection.set(found.iter().copied()),
        Join::Add => state.selection.set(now.into_iter().chain(found.iter().copied())),
        Join::Remove => state.selection.set(now.into_iter().filter(|id| !found.contains(id))),
    }
}
/// Where a loop cut through an edge would run.
fn cut_lines(mesh: &Mesh, edge: u32, cuts: u32) -> Vec<(Vec3, Vec3)> {
    let from: HashMap<u32, u32> = mesh.loop_cut_edges(edge).into_iter().collect();
    let at = |e: u32, share: f32| {
        let (a, b) = mesh.edges()[e as usize];
        let (a, b) = if from[&e] == a { (a, b) } else { (b, a) };
        mesh.point(a).lerp(mesh.point(b), share)
    };
    let mut lines = vec![];
    for e in from.keys().copied() {
        for f in mesh.edge_faces(e).filter(|f| mesh.face(*f).len() == 4) {
            let edges = mesh.face_edges(f);
            let across = edges.iter().position(|o| *o == e).map(|k| edges[(k + 2) % 4]);
            if let Some(across) = across.filter(|a| *a > e && from.contains_key(a)) {
                lines.extend((1..=cuts).map(|k| k as f32 / (cuts + 1) as f32).map(|share| (at(e, share), at(across, share))));
            }
        }
    }
    lines
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/hold/tests.rs"]
mod tests;
