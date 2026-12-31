//! The UV area: the map of the edited mesh laid flat beside the 3D view, what is selected on it, and what moves there.
use super::{Area, Modelling, Tool, hold::Held, keys, select::choose, view_text};
use crate::{
    gfx::gfx3d::{
        GizmoMode,
        mesh::{
            Mesh,
            choice::{Element, Join},
            layers::PINNED,
            uv::{bounds, pack::Pack},
        },
    },
    modules::model::{
        act::{Action, Refusal, uv::UvTool},
        doc::{
            Id,
            work::{Mode, State},
        },
    },
    theme::{self, kit, size},
    ui::{
        canvas2d::{Anchor, View2D, marquee, unit_grid},
        menu,
    },
};
use eframe::egui::{self, Color32, Event, Key, PointerButton, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use glam::Vec2;
use std::{collections::BTreeSet, sync::Arc};

mod panel;
mod sheet;
mod slip;

use sheet::{By, Found, Sheet};
use slip::{Slip, Steps};

/// The sheet is one large.
const WHOLE: egui::Vec2 = vec2(1.0, 1.0);
/// How many points the sheet can be wide.
const ZOOMS: [f32; 2] = [50.0, 100_000.0];
/// The air around what is framed, in points.
const AIR: f32 = 24.0;
/// How near a click still takes a vertex or an edge, in points.
const REACH: f32 = 10.0;
/// The squares along each side of the sheet, as the checker on the mesh has them.
const SQUARES: u32 = 8;
const STEPS: Steps = Steps { place: 1.0 / 64.0, turn: 5.0 * std::f32::consts::PI / 180.0, size: 0.1 };
/// How far the line between the two views can go, as shares of the room.
const SHARES: [f32; 2] = [0.2, 0.8];
/// The width that takes a drag, and that of the line itself.
const GRIP: f32 = 6.0;
const SEAM: f32 = 2.0;
/// Half the side of a vertex and half the width of a line, in points.
const DOT: f32 = 2.5;
pub(super) const LINE: f32 = 0.5;
/// How far the mark of a pinned vertex reaches, in points.
const PIN: f32 = 6.0;
/// How solid faces are drawn, of 255.
const FILL: u8 = 22;
const CHOSEN_FILL: u8 = 70;
const STRETCH_FILL: u8 = 150;
const NOTHING_TO_RIP: Refusal = "Nothing is joined to it here: select faces beside others";

/// What the sheet and the mesh show of the map.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Back {
    #[default]
    Squares,
    Stretch,
    Off,
}
impl Back {
    pub(super) const ALL: [(Back, &'static str, &'static str, &'static str); 3] = [
        (Back::Squares, "grid", "Squares", "Squares on the mesh: they are even where the map is"),
        (Back::Stretch, "smooth", "Stretch", "Green where a face keeps its shape, red where it is pulled out of it"),
        (Back::Off, "none", "Off", "Only the lines of the map"),
    ];
}

pub(super) struct Flat {
    /// The mouse was last over the map, not over the 3D view: keys that both know go to it.
    is_over: bool,
    pub(super) by_island: bool,
    pub(super) back: Back,
    /// What Unwrap, Auto and Pack were last done with.
    pub(super) pack: Pack,
    same_size: bool,
    pub(super) view: View2D,
    rect: Rect,
    /// How much of the room the map has.
    share: f32,
    sheet: Option<Kept>,
    chosen: Option<((u64, u64), BTreeSet<u32>)>,
    /// What is drawn over the sheet, with all that it depends on.
    drawn: Option<(DrawnKey, Arc<egui::Mesh>)>,
    /// What is under the mouse, with the map and the place that it was looked up for.
    hovered: Option<(HoverKey, Option<Found>)>,
    /// The name of a map while it is typed.
    naming: Option<(Id, String)>,
}
/// The mesh and the selection, the element, the look, where the map is in the window, and what of the window.
type DrawnKey = ((u64, u64), Element, Back, Rect, Rect);
type HoverKey = ((u64, u64), By, Vec2, f32);
struct Kept {
    mesh: u64,
    map: String,
    sheet: Sheet,
    /// Only the places are those of now: the rest is worked out when the drag has ended.
    is_rough: bool,
}
impl Default for Flat {
    fn default() -> Flat {
        let mut view = View2D::new(Anchor::Center, 1.0, ZOOMS[0], ZOOMS[1]);
        view.request_fit();
        Flat {
            is_over: false,
            by_island: false,
            back: Back::default(),
            pack: Pack::default(),
            same_size: true,
            view,
            rect: Rect::NOTHING,
            share: 0.5,
            sheet: None,
            chosen: None,
            drawn: None,
            hovered: None,
            naming: None,
        }
    }
}
impl Flat {
    pub(super) fn has_keys(&self) -> bool {
        self.is_over
    }
    /// Another scene is open.
    pub(super) fn forget(&mut self) {
        (self.sheet, self.chosen, self.drawn, self.hovered, self.naming) = (None, None, None, None, None);
        self.view.request_fit();
    }
    pub(super) fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref().map(|kept| &kept.sheet)
    }
    fn on_screen(&self, uv: Vec2) -> egui::Pos2 {
        self.view.to_screen(self.rect, WHOLE, vec2(uv.x, 1.0 - uv.y))
    }
    fn place(&self, at: egui::Pos2) -> Vec2 {
        let p = self.view.to_image(self.rect, WHOLE, at);
        Vec2::new(p.x, 1.0 - p.y)
    }
    fn by(&self, element: Element) -> By {
        if self.by_island { By::Island } else { By::Piece(element) }
    }
    /// What a tool begins with, by its name in `keys`.
    pub(super) fn tool(&self, id: &str) -> Option<UvTool> {
        keys::uv_tool(id, self.pack, self.same_size)
    }
    /// The next tool goes on with the settings of this one.
    pub(super) fn remember(&mut self, tool: &UvTool) {
        match tool {
            UvTool::Unwrap { how, .. } | UvTool::Auto { how, .. } => self.pack = *how,
            UvTool::Pack { how, same_size } => (self.pack, self.same_size) = (*how, *same_size),
            _ => {}
        }
    }
    /// Brings the sheet and what is chosen on it up to date. `marked` changes with the selection.
    fn update(&mut self, state: &State, marked: u64, is_going_on: bool) {
        let Some((id, body)) = state.edited().and_then(|(_, id)| Some((id, state.doc.body(id)?))) else {
            (self.sheet, self.chosen, self.is_over) = (None, None, false);
            return;
        };
        let map = state.uv_map(id);
        let now = self.sheet.take().filter(|k| k.map == map);
        self.sheet = Some(match now {
            Some(kept) if kept.mesh == body.key() && (is_going_on || !kept.is_rough) => kept,
            Some(mut kept) if is_going_on && kept.sheet.places.len() == body.mesh.corner_count() => {
                kept.sheet.places = body.mesh.uv_places(&map);
                Kept { mesh: body.key(), is_rough: true, ..kept }
            }
            _ => Kept { mesh: body.key(), sheet: Sheet::new(&body.mesh, &map), map, is_rough: false },
        });
        let key = (marked, body.key());
        if self.chosen.as_ref().is_none_or(|(was, _)| *was != key) {
            self.chosen = Some((key, state.uv_corners(id)));
        }
    }
    /// The faces, lines, vertices and pins of the map.
    fn shapes(&self, sheet: &Sheet, mesh: &Mesh, element: Element) -> egui::Mesh {
        let rect = self.rect;
        let mut chosen = vec![false; sheet.places.len()];
        self.chosen().into_iter().flatten().for_each(|c| chosen[*c as usize] = true);
        let at: Vec<egui::Pos2> = sheet.places.iter().map(|uv| self.on_screen(*uv)).collect();
        let whole: Vec<bool> = (0..mesh.face_count() as u32).map(|f| mesh.corners(f).all(|c| chosen[c])).collect();
        let mut shapes = egui::Mesh::default();
        for (corners, face) in &sheet.triangles {
            let ink = match self.back {
                _ if whole[*face as usize] => theme::a(theme::ACCENT, CHOSEN_FILL),
                Back::Stretch => theme::a(stretch_ink(sheet.stretch[*face as usize]), STRETCH_FILL),
                _ => theme::a(theme::TEXT, FILL),
            };
            let first = shapes.vertices.len() as u32;
            corners.iter().for_each(|c| shapes.colored_vertex(at[*c as usize], ink));
            shapes.add_triangle(first, first + 1, first + 2);
        }
        // The chosen lines lie on top of the others.
        for is_chosen in [false, true] {
            for face in &sheet.faces {
                for c in mesh.corners(*face) {
                    let next = mesh.next_corner(c as u32) as usize;
                    let both = chosen[c] && chosen[next] && (element != Element::Face || whole[*face as usize]);
                    if both == is_chosen {
                        let (ink, wide) = if both { (theme::ACCENT, 2.0 * LINE) } else { (theme::TEXT_SECONDARY, LINE) };
                        line(&mut shapes, rect, at[c], at[next], wide, ink);
                    }
                }
            }
        }
        let pins = mesh.layer(PINNED, "");
        for c in sheet.corners(mesh).map(|c| c as usize).filter(|c| rect.contains(at[*c])) {
            if element == Element::Point {
                let ink = if chosen[c] { theme::ACCENT } else { theme::TEXT_SECONDARY };
                shapes.add_colored_rect(Rect::from_center_size(at[c], egui::Vec2::splat(2.0 * DOT)), ink);
            }
            if pins.is_some_and(|pins| pins[c]) {
                // Around the dot, which still shows whether the vertex is chosen.
                let ends = [egui::vec2(0.0, -PIN), egui::vec2(PIN, 0.0), egui::vec2(0.0, PIN), egui::vec2(-PIN, 0.0)].map(|by| at[c] + by);
                (0..4).for_each(|k| line(&mut shapes, rect, ends[k], ends[(k + 1) % 4], 2.0 * LINE, theme::TEXT));
            }
        }
        shapes
    }
    fn chosen(&self) -> Option<&BTreeSet<u32>> {
        self.chosen.as_ref().map(|(_, corners)| corners).filter(|c| !c.is_empty())
    }
    /// The corners of the box around what is chosen.
    fn chosen_bounds(&self) -> Option<(Vec2, Vec2)> {
        let places = &self.sheet()?.places;
        bounds(self.chosen()?.iter().filter_map(|c| places.get(*c as usize).copied()))
    }
}

/// What is held over the map.
pub enum HeldFlat {
    Slip {
        slip: Box<Slip>,
        torn: bool,
        shown: Option<Action>,
    },
    /// From the corner where the drag began, a UV.
    Box(Option<Vec2>),
}

impl Modelling {
    /// Opens an area of the module.
    pub(super) fn show_area(&mut self, area: Area) {
        self.give_up();
        self.counted = None;
        let was = std::mem::replace(&mut self.area, area);
        if (was == Area::Texture) != (area == Area::Texture) {
            self.texture_on(area == Area::Texture);
        }
        if was == Area::Sculpt || area == Area::Sculpt {
            self.sculpt_on(area == Area::Sculpt);
        }
        if area == Area::Uv && self.mode() == Mode::Object {
            self.set_mode(Mode::Edit);
        }
    }
    /// The map, and what is left of `rect` for the 3D view.
    pub(super) fn flat_ui(&mut self, ui: &mut egui::Ui, rect: Rect) -> Rect {
        self.view.options.checker = self.area == Area::Uv && self.flat.back == Back::Squares;
        if self.area != Area::Uv {
            self.flat.is_over = false;
        }
        if matches!(self.area, Area::Model | Area::Sculpt) {
            return rect;
        }
        let at = rect.left() + (rect.width() * self.flat.share).round();
        let grip = Rect::from_center_size(pos2(at, rect.center().y), vec2(GRIP, rect.height()));
        let left = Rect::from_min_max(rect.min, pos2(at - SEAM / 2.0, rect.bottom()));
        let right = Rect::from_min_max(pos2(at + SEAM / 2.0, rect.top()), rect.max);
        // The model is what is painted, so it comes first there.
        let model = if self.area == Area::Texture {
            self.flat_picture(ui, right);
            left
        } else {
            self.flat_view(ui, left);
            right
        };
        let resp = ui.interact(grip, ui.scope_id().with("modelling_views"), Sense::drag());
        let resp = kit::name(ui, resp, "The line between the two views").on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
            self.flat.share = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(SHARES[0], SHARES[1]);
        }
        model
    }
    fn flat_view(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        self.flat.rect = rect;
        self.view.mark(self.work.state());
        self.flat.update(self.work.state(), self.view.marked(), self.work.is_going_on());
        ui.painter().rect_filled(rect, 0.0, theme::DOCK);
        let Some((_, id)) = self.work.state().edited() else {
            let has_mesh = self.work.selection().active().and_then(|a| self.work.doc().mesh_of(a)).is_some();
            let (what, button): (_, &[&str]) =
                if has_mesh { ("Its map shows in Edit mode", &["Edit the mesh"]) } else { ("Select a mesh to see its map", &[]) };
            if theme::empty_part(ui, rect, what, "", button).is_some() {
                self.set_mode(Mode::Edit);
            }
            return;
        };
        self.flat.view.apply_fit(rect, WHOLE, AIR);
        let resp = ui.interact(rect, ui.scope_id().with("modelling_flat"), Sense::click_and_drag());
        let resp = kit::name(ui, resp, "UV map");
        let is_moving_view = self.flat.view.input(ui, &resp, rect);
        let pointer = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(rect.center());
        let mouse = self.flat.place(pointer);
        if self.held.is_none() && rect.contains(pointer) != self.flat.is_over && ctx.input(|i| i.pointer.hover_pos()).is_some() {
            // Over a panel or a menu it stays as it was.
            self.flat.is_over = resp.contains_pointer() || (self.flat.is_over && !self.view.rect.contains(pointer));
        }
        match &self.held {
            Some(holding) if matches!(holding.what, Held::Flat(_)) => self.flat_held(&ctx, &resp, mouse),
            None if !is_moving_view && !self.spent_press => self.flat_pointer(&resp, id, mouse),
            _ => {}
        }
        let hovers = resp.contains_pointer() && self.held.is_none() && !is_moving_view;
        self.draw_flat(ui, id, hovers.then_some(mouse), mouse);
        if self.held.is_none() && !self.spent_press {
            menu::right_click(&resp, |ui| _ = self.lines(ui, keys::UV_MENU));
        }
    }

    fn flat_pointer(&mut self, resp: &egui::Response, id: Id, mouse: Vec2) {
        let (mods, from) = resp.ctx.input(|i| (i.modifiers, i.pointer.press_origin()));
        if resp.clicked() || resp.drag_started() {
            self.finish_field();
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let from = from.map_or(mouse, |p| self.flat.place(p));
            let is_in = |(low, high): (Vec2, Vec2)| from.cmpge(low).all() && from.cmple(high).all();
            match self.tool {
                Tool::Handles(mode) if self.flat.chosen_bounds().is_some_and(is_in) => self.slip(mode, from, false, true),
                _ => self.hold(Held::Flat(HeldFlat::Box(Some(from))), true),
            }
        } else if resp.clicked() {
            let by = self.flat.by(self.work.selection().element());
            let reach = REACH / self.flat.view.zoom;
            let found = self.flat_mesh(id).and_then(|(sheet, mesh)| sheet.pick(mesh, by, mouse, reach));
            match found {
                Some(found) => self.flat_take(&found, if mods.shift { Join::Add } else { Join::Replace }, true),
                None if !mods.shift => self.flat_take(&Found::default(), Join::Replace, false),
                None => {}
            }
        }
    }
    fn flat_mesh(&self, id: Id) -> Option<(&Sheet, &Mesh)> {
        Some((self.flat.sheet()?, &self.work.doc().body(id)?.mesh))
    }
    /// Selects what was found. `is_click`: a second one takes it out again.
    fn flat_take(&mut self, found: &Found, how: Join, is_click: bool) {
        let by_island = self.flat.by_island;
        self.work.change("Select", |state| {
            let Some((_, id)) = state.edited() else { return };
            if state.selection.flat.is_apart {
                let mut now = state.uv_corners(id);
                let is_again = is_click && how == Join::Add && found.corners.is_subset(&now);
                match how {
                    Join::Replace => now.clone_from(&found.corners),
                    Join::Add if !is_again => now.extend(&found.corners),
                    _ => now.retain(|c| !found.corners.contains(c)),
                }
                return state.set_uv_corners(id, now);
            }
            if by_island {
                state.set_element(Element::Face);
            }
            let kind = state.selection.element();
            choose(state, |choice, mesh| {
                choice.become_kind(kind, mesh);
                match found.pieces.first() {
                    Some(piece) if is_click && found.pieces.len() == 1 => choice.click(*piece, how == Join::Add),
                    _ => {
                        let is_again = is_click && how == Join::Add && found.pieces.is_subset(choice.pieces());
                        choice.join(found.pieces.iter().copied(), if is_again { Join::Remove } else { how });
                    }
                }
            });
        });
    }

    /// Does an action that only the map knows, or that means something else there. False for all others.
    pub(super) fn run_flat(&mut self, id: &str) -> bool {
        match id {
            "project_view" => self.act(Action::Uv(UvTool::ProjectView { seen: self.view.seen() })),
            "rip" => self.slip_from_mouse(GizmoMode::Translate, true),
            "overlapping" | "outside" => {
                let Some(report) = self.flat.sheet().map(|s| &s.report) else { return true };
                let pieces = if id == "outside" { report.outside.clone() } else { report.overlapping.clone() };
                if pieces.is_empty() {
                    self.refused = Some(if id == "outside" { "No faces lie outside the sheet" } else { "No faces overlap" });
                    return true;
                }
                self.set_element(Element::Face);
                self.flat.by_island = false;
                let Some((_, mesh)) = self.work.state().edited() else { return true };
                let Some(corners) = self.work.doc().body(mesh).map(|b| b.mesh.corners_of(&pieces)) else { return true };
                self.flat_take(&Found { pieces, corners }, Join::Replace, false);
            }
            "uv_points" => self.flat_by(Element::Point, false),
            "uv_edges" => self.flat_by(Element::Edge, false),
            "uv_faces" => self.flat_by(Element::Face, false),
            "uv_islands" => self.flat_by(Element::Face, true),
            _ if !self.flat.has_keys() || self.mode() != Mode::Edit => return false,
            "move" => self.slip_from_mouse(GizmoMode::Translate, false),
            "rotate" => self.slip_from_mouse(GizmoMode::Rotate, false),
            "scale" => self.slip_from_mouse(GizmoMode::Scale, false),
            "box" => self.hold(Held::Flat(HeldFlat::Box(None)), false),
            "brush" => self.refused = Some("The brush selects in the 3D view"),
            "frame" => match self.flat.chosen_bounds() {
                Some((low, high)) => {
                    let part = Rect::from_min_max(pos2(low.x, 1.0 - high.y), pos2(high.x, 1.0 - low.y)).expand(1e-3);
                    self.flat.view.fit_part(self.flat.rect, WHOLE, part, AIR);
                }
                None => self.flat.view.request_fit(),
            },
            "frame_all" => self.flat.view.request_fit(),
            "loops" | "rings" if self.work.selection().flat.is_apart => {
                self.refused = Some("This needs the same selection on the map and in the 3D view");
            }
            "island_here" | "linked" => self.grow_to_islands(id == "island_here"),
            "all" | "nothing" | "invert" | "more" | "less" if self.work.selection().flat.is_apart => {
                let Some((_, mesh)) = self.work.state().edited() else { return true };
                let Some((sheet, body)) = self.flat_mesh(mesh) else { return true };
                let all: BTreeSet<u32> = sheet.corners(body).collect();
                let now = self.work.state().uv_corners(mesh);
                let corners = match id {
                    "all" => all,
                    "nothing" => BTreeSet::new(),
                    "more" => sheet.more(body, &now),
                    "less" => sheet.less(body, &now),
                    _ => all.difference(&now).copied().collect(),
                };
                self.work.change("Select", |state| state.set_uv_corners(mesh, corners));
            }
            _ => return false,
        }
        true
    }
    pub(super) fn flat_by(&mut self, element: Element, by_island: bool) {
        self.set_element(element);
        self.flat.by_island = by_island;
        if by_island && self.flat.chosen().is_some() {
            self.grow_to_islands(false);
        }
    }
    /// Selects the whole islands of what is chosen, or adds the one under the mouse.
    fn grow_to_islands(&mut self, is_here: bool) {
        let Some((_, id)) = self.work.state().edited() else { return };
        let Some((sheet, mesh)) = self.flat_mesh(id) else { return };
        let found = if is_here {
            sheet.pick(mesh, By::Island, self.flat_mouse, 0.0)
        } else {
            Some(sheet.islands_of(mesh, &self.work.state().uv_corners(id)))
        };
        let was = std::mem::replace(&mut self.flat.by_island, true);
        if let Some(found) = found {
            self.flat_take(&found, Join::Add, false);
        }
        self.flat.by_island = was;
    }

    fn slip_from_mouse(&mut self, mode: GizmoMode, torn: bool) {
        self.slip(mode, self.flat_mouse, torn, false);
    }
    /// Lets what is chosen on the map follow the mouse.
    fn slip(&mut self, mode: GizmoMode, from: Vec2, torn: bool, by_drag: bool) {
        let Some((low, high)) = self.flat.chosen_bounds() else {
            self.refused = Some("Select something first");
            return;
        };
        let is_joined = |chosen: &BTreeSet<u32>| self.flat.sheet().is_some_and(|s| s.spots.grown(chosen).len() > chosen.len());
        if torn && !self.flat.chosen().is_some_and(is_joined) {
            self.refused = Some(NOTHING_TO_RIP);
            return;
        }
        let slip = Box::new(Slip::new(mode, (low + high) / 2.0, from));
        self.hold(Held::Flat(HeldFlat::Slip { slip, torn, shown: None }), by_drag);
    }
    /// The mouse and the keys while something is held over the map.
    fn flat_held(&mut self, ctx: &egui::Context, resp: &egui::Response, mouse: Vec2) {
        let Some(mut holding) = self.held.take() else { return };
        let Held::Flat(held) = &mut holding.what else { return self.held = Some(holding) };
        let (mods, events) = ctx.input(|i| (i.modifiers, i.events.clone()));
        let fresh = std::mem::take(&mut holding.fresh);
        let pressed = |button| resp.contains_pointer() && ctx.input(|i| i.pointer.button_pressed(button));
        let press = !fresh && !holding.by_drag && pressed(PointerButton::Primary);
        let mut keep = holding.by_drag && !ctx.input(|i| i.pointer.primary_down());
        let drop = !fresh && (theme::esc(ctx) || pressed(PointerButton::Secondary));
        for event in events.iter().filter(|_| !fresh && !theme::keys_taken(ctx)) {
            match (event, &mut *held) {
                (Event::Key { key: Key::Enter, pressed: true, .. }, _) => keep = true,
                (Event::Key { key, pressed: true, modifiers, .. }, HeldFlat::Slip { slip, .. }) if !modifiers.command && !modifiers.alt => {
                    slip.press(*key);
                }
                (Event::Text(text), HeldFlat::Slip { slip, .. }) => slip.text(text),
                _ => {}
            }
        }
        self.spent_press |= press || drop;
        let mut tried = Ok(());
        match held {
            HeldFlat::Slip { slip, torn, shown } => {
                slip.mouse_to(mouse, mods.shift);
                let shift = slip.shift((self.set.snap != mods.command).then_some(STEPS));
                let action = Action::Uv(UvTool::Move { shift, torn: *torn });
                if shown.as_ref() != Some(&action) {
                    tried = self.work.try_out(&action);
                    *shown = Some(action);
                }
                keep |= press;
            }
            HeldFlat::Box(start @ None) if press => {
                (*start, holding.by_drag, keep) = (Some(mouse), true, false);
            }
            HeldFlat::Box(None) => keep = false,
            HeldFlat::Box(Some(_)) => {}
        }
        self.held = Some(holding);
        if drop || tried.is_err() {
            self.give_up();
            self.refused = tried.err();
        } else if keep {
            self.keep_flat(mouse, mods);
        } else {
            ctx.request_repaint();
        }
    }
    fn keep_flat(&mut self, mouse: Vec2, mods: egui::Modifiers) {
        let Some(Held::Flat(held)) = self.held.take().map(|h| h.what) else { return };
        match held {
            HeldFlat::Slip { shown: Some(action), .. } => {
                self.work.keep(&action);
                self.note(Ok(()), action);
            }
            HeldFlat::Box(Some(start)) => {
                let by = self.flat.by(self.work.selection().element());
                let edited = self.work.state().edited();
                let found = edited.and_then(|(_, id)| self.flat_mesh(id)).map(|(sheet, mesh)| sheet.pick_in(mesh, by, start, mouse));
                self.flat_take(&found.unwrap_or_default(), Join::of(mods), false);
            }
            HeldFlat::Slip { .. } | HeldFlat::Box(None) => self.work.cancel(),
        }
    }
    /// What goes on over the map, for the bottom line.
    pub(super) fn flat_words(held: &HeldFlat) -> String {
        match held {
            HeldFlat::Slip { slip, shown, .. } => {
                let shift = match shown {
                    Some(Action::Uv(UvTool::Move { shift, .. })) => *shift,
                    _ => slip.shift(None),
                };
                format!("{}   X Y axis   Click keeps   Esc gives up", slip.words(&shift))
            }
            HeldFlat::Box(_) => "Box select: drag a box   Shift adds   Ctrl takes out".into(),
        }
    }

    fn draw_flat(&mut self, ui: &egui::Ui, id: Id, hover: Option<Vec2>, mouse: Vec2) {
        self.flat_mouse = mouse;
        let Some((sheet, mesh)) = self.flat_mesh(id) else { return };
        let (flat, state, rect) = (&self.flat, self.work.state(), self.flat.rect);
        let p = ui.painter_at(rect);
        let paper = flat.view.content_rect(rect, WHOLE);
        if flat.back == Back::Squares {
            unit_grid(&p, paper, SQUARES, SQUARES, paper.width() / SQUARES as f32, Stroke::new(1.0, theme::CONTROL));
        }
        p.rect_stroke(paper, 0.0, Stroke::new(1.0, theme::TEXT_MUTED), StrokeKind::Middle);

        let element = state.selection.element();
        let key = flat.chosen.as_ref().map(|(key, _)| *key).unwrap_or_default();
        let hover = hover.map(|uv| (key, flat.by(element), uv, REACH / flat.view.zoom));
        let hovered = match (&flat.hovered, hover) {
            (_, None) => None,
            (Some((was, found)), Some(now)) if *was == now => Some((now, found.clone())),
            (_, Some(now)) => Some((now, sheet.pick(mesh, now.1, now.2, now.3))),
        };
        let drawn_key = (key, element, flat.back, paper, rect);
        let drawn = match &flat.drawn {
            Some((was, shapes)) if *was == drawn_key => shapes.clone(),
            _ => Arc::new(flat.shapes(sheet, mesh, element)),
        };
        p.add(drawn.clone());
        let mut shapes = egui::Mesh::default();
        if let Some((_, Some(found))) = &hovered {
            let at = |c: u32| flat.on_screen(sheet.places[c as usize]);
            for c in &found.corners {
                let next = mesh.next_corner(*c);
                if element == Element::Point {
                    shapes.add_colored_rect(Rect::from_center_size(at(*c), egui::Vec2::splat(2.0 * DOT + 2.0)), theme::TEXT);
                } else if found.corners.contains(&next) {
                    line(&mut shapes, rect, at(*c), at(next), 2.0 * LINE, theme::TEXT);
                }
            }
        }
        p.add(shapes);
        if let (Tool::Handles(_), None, Some((low, high))) = (self.tool, &self.held, flat.chosen_bounds()) {
            let around = Rect::from_two_pos(flat.on_screen(low), flat.on_screen(high)).expand(DOT * 2.0);
            p.rect_stroke(around, 0.0, Stroke::new(1.0, theme::TEXT), StrokeKind::Outside);
        }
        if let Some(Held::Flat(HeldFlat::Box(Some(start)))) = self.held.as_ref().map(|h| &h.what) {
            marquee(&p, flat.on_screen(*start), flat.on_screen(mouse), theme::ACCENT);
        }
        let map = state.uv_map(id);
        view_text(&p, rect.min + vec2(size::INSET, size::GAP_M), &format!("UV map: {map}"), theme::TEXT);
        (self.flat.drawn, self.flat.hovered) = (Some((drawn_key, drawn)), hovered);
    }
}

/// Green for a face that keeps its shape, red for one pulled to twice its length or more.
fn stretch_ink(stretch: f32) -> Color32 {
    let share = (stretch * 2.0).clamp(0.0, 1.0);
    let (from, to, part) =
        if share < 0.5 { (theme::SUCCESS, theme::WARNING, share * 2.0) } else { (theme::WARNING, theme::DANGER, share * 2.0 - 1.0) };
    from.lerp_to_gamma(to, part)
}
/// A line as two triangles: a map has too many for a shape each.
pub(super) fn line(shapes: &mut egui::Mesh, view: Rect, a: egui::Pos2, b: egui::Pos2, half: f32, ink: Color32) {
    if !view.intersects(Rect::from_two_pos(a, b).expand(1.0)) {
        return;
    }
    let side = (b - a).normalized().rot90() * half;
    let first = shapes.vertices.len() as u32;
    [a - side, a + side, b + side, b - side].into_iter().for_each(|p| shapes.colored_vertex(p, ink));
    shapes.add_triangle(first, first + 1, first + 2);
    shapes.add_triangle(first, first + 2, first + 3);
}
