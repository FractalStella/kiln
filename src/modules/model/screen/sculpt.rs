//! The Sculpt area: the mesh of the active object as clay, under brushes that push, smooth and pull it. The strokes work on
//! the detail level that shows (`doc::detail`); the scene and the game keep the simple mesh.
use super::{Area, Modelling, keys, view::View};
use crate::{
    gfx::gfx3d::{
        mesh::{
            Mesh,
            levels::{Levels, Refusal},
            sculpt::{
                Clay, Symmetry,
                brush::{self, Brush, Dab, Kind},
                pull::{Hold, Pull},
                whole::{Filter, MaskChange},
            },
        },
        pick::ray_plane,
        transform::PropShape,
    },
    modules::model::doc::{
        Body, Id, Kind as Thing,
        work::{Mode, State},
    },
    platform::tablet,
    theme,
};
use eframe::egui::{self, Event, Key, PointerButton, Pos2};
use glam::{Mat4, Vec2, Vec3};
use std::{collections::HashMap, ops::RangeInclusive};

mod bake;
mod panels;
mod pictures;
mod rebuild;
mod strip;
mod trim;
pub(super) use strip::FOLDS;

/// How wide a brush can be from its middle, in points of the view.
const RADII: RangeInclusive<f32> = 2.0..=500.0;
/// What the keys for a smaller and a bigger brush make of it.
const WIDER: f32 = 1.15;
/// How far the mouse goes for all of the strength while F sets it, and what a point of Twist turns, in radians.
const STRENGTH_WAY: f32 = 200.0;
const TWIST: f32 = 0.01;
/// The strength that the brush for Shift begins with.
const SMOOTHS: f32 = 0.7;

/// How often the share of what is worked on is shown anew.
const BUSY: std::time::Duration = std::time::Duration::from_millis(100);
const NO_MESH: &str = "Select a mesh object to sculpt it";
const NO_FACES: &str = "It has no faces to sculpt";
const NO_HIT: &str = "The mouse is not over the mesh";

/// What the mouse does in the Sculpt area.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Does {
    Dab(Kind),
    Pull(Pull),
    /// Cuts away what lies under an outline.
    Trim,
}
type Offer = (Does, &'static str, &'static str);
impl Does {
    /// The groups of the strip: each brush with the name of its action in `keys`, and what its tip says besides.
    const GROUPS: [&'static [Offer]; 4] = [
        &[
            (Does::Dab(Kind::Draw), "sculpt_draw", "Lifts the surface under it"),
            (Does::Dab(Kind::Sharp), "sculpt_sharp", "Draws a fine ridge, or with Ctrl a cut"),
            (Does::Dab(Kind::Clay), "sculpt_clay", "Fills up to a level, like clay put on"),
            (Does::Dab(Kind::Strips), "sculpt_strips", "Square strips of clay, to build up muscles and folds"),
            (Does::Dab(Kind::Layer), "sculpt_layer", "One even height for each stroke"),
            (Does::Dab(Kind::Inflate), "sculpt_inflate", "Swells each part the way it looks"),
            (Does::Dab(Kind::Blob), "sculpt_blob", "Round lumps"),
        ],
        &[
            (Does::Dab(Kind::Crease), "sculpt_crease", "A fold that pulls its sides together"),
            (Does::Dab(Kind::Smooth), "sculpt_smooth", "Evens the surface out. With another brush, Shift does it too"),
            (Does::Dab(Kind::Flatten), "sculpt_flatten", "Presses hills down and lifts hollows to one level"),
            (Does::Dab(Kind::Scrape), "sculpt_scrape", "Takes off only what stands out"),
            (Does::Dab(Kind::Pinch), "sculpt_pinch", "Pulls the surface together, for sharp edges"),
        ],
        &[
            (Does::Pull(Pull::Grab), "sculpt_grab", "Takes hold of the clay and moves it with the mouse"),
            (Does::Pull(Pull::Elastic), "sculpt_elastic", "Grab that takes everything around along, as rubber does"),
            (Does::Dab(Kind::SnakeHook), "sculpt_hook", "Pulls out horns and tails"),
            (Does::Pull(Pull::Thumb), "sculpt_thumb", "Smears the clay along the surface"),
            (Does::Pull(Pull::Pose), "sculpt_pose", "Bends a limb where it begins under the ring"),
            (Does::Dab(Kind::Cloth), "sculpt_cloth", "Drags the surface into folds, as cloth"),
        ],
        &[
            (Does::Dab(Kind::Mask), "sculpt_mask", "Keeps what you paint from the other brushes"),
            (Does::Dab(Kind::FaceSet), "sculpt_set", "Paints a part that can be shown or masked alone"),
            (Does::Trim, "sculpt_trim", "Cuts away what lies under an outline you draw, right through"),
        ],
    ];
    /// The brushes that only the list of all has.
    const MORE: [Offer; 5] = [
        (Does::Dab(Kind::ClayThumb), "sculpt_press", "Presses the clay flat and drags it along"),
        (Does::Dab(Kind::Fill), "sculpt_fill", "Lifts only the hollows"),
        (Does::Dab(Kind::Nudge), "sculpt_nudge", "Pushes the surface sideways, without a hill"),
        (Does::Dab(Kind::Relax), "sculpt_relax", "Spreads the faces evenly and keeps the form"),
        (Does::Pull(Pull::Twist), "sculpt_twist", "Turns what is under it, as you drag left or right"),
    ];
    pub(super) fn all() -> impl Iterator<Item = &'static Offer> {
        Self::GROUPS.into_iter().flatten().chain(&Self::MORE)
    }
    fn offer(self) -> Option<&'static Offer> {
        Self::all().find(|(does, ..)| *does == self)
    }
    fn label(self) -> &'static str {
        self.offer().map_or("", |(_, id, _)| keys::label(&keys::SCULPT, id))
    }
    /// Whether it follows the mouse through the air, not over the surface.
    fn drags(self) -> bool {
        matches!(self, Does::Dab(Kind::SnakeHook | Kind::Cloth | Kind::Nudge))
    }
    /// Whether it can work the other way round.
    fn turns_round(self) -> bool {
        use Kind::{ClayThumb, Cloth, Flatten, Nudge, Relax, Smooth, SnakeHook};
        !matches!(self, Does::Trim | Does::Pull(_) | Does::Dab(Smooth | Relax | SnakeHook | Cloth | Nudge | ClayThumb | Flatten))
    }
    /// Why it has no size, and why no strength.
    fn why_no_size(self) -> Option<Refusal> {
        (self == Does::Trim).then_some("Trim cuts along the outline you draw, so it has no size")
    }
    fn why_no_strength(self) -> Option<Refusal> {
        match self {
            Does::Trim => Some("Trim cuts right through, so it has no strength"),
            Does::Pull(_) => Some("What it holds follows the mouse all the way"),
            Does::Dab(Kind::FaceSet) => Some("A face belongs to a set or it does not"),
            Does::Dab(_) => None,
        }
    }
    /// Whether it works to a plane, which can lie higher or deeper.
    fn has_plane(self) -> bool {
        use Kind::{Clay, ClayThumb, Fill, Flatten, Scrape, Strips};
        matches!(self, Does::Dab(Clay | Strips | ClayThumb | Flatten | Fill | Scrape))
    }
}

/// How a brush is set; each keeps its own.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Feel {
    strength: f32,
    /// How much it smooths besides, 0 to 1.
    smooths: f32,
    /// How high its plane lies, in radii.
    offset: f32,
    /// From one dab to the next, in radii.
    spacing: f32,
    falloff: PropShape,
    carves: bool,
}
impl Feel {
    fn of(does: Does) -> Feel {
        let strength = match does {
            Does::Dab(Kind::Smooth) => SMOOTHS,
            Does::Dab(Kind::Mask | Kind::SnakeHook | Kind::Cloth | Kind::Nudge | Kind::FaceSet) | Does::Pull(_) | Does::Trim => 1.0,
            Does::Dab(_) => 0.5,
        };
        // A crease goes in, as in cloth and skin.
        let carves = does == Does::Dab(Kind::Crease);
        Feel { strength, smooths: 0.0, offset: 0.0, spacing: 0.15, falloff: PropShape::Smooth, carves }
    }
}

/// The mesh that is sculpted, ready for the brushes.
struct Ready {
    object: Id,
    mesh: Id,
    /// The body it was made of.
    key: u64,
    clay: Clay,
}
enum Work {
    Dabs {
        brush: Brush,
        stroke: brush::Stroke,
        /// The last dab, in the view and on the mesh: none there when it was beside it.
        last: (Vec2, Option<Vec3>),
        /// Between two dabs, in points of the view.
        step: f32,
        drags: bool,
    },
    Pull {
        hold: Hold,
        from: Vec2,
    },
    /// The outline as far as it is drawn, in the view.
    Trim(Vec<Vec2>),
}
/// A stroke that goes on.
struct Going {
    work: Work,
    name: &'static str,
    world: Mat4,
    /// Where it began in the scene: what is dragged stays as far from the eye.
    began: Vec3,
}
/// The size or the strength follows the mouse until a click.
struct Sizing {
    from: Vec2,
    was: f32,
    is_strength: bool,
}

pub(super) struct Sculpting {
    pub(super) does: Does,
    /// From the middle to the edge, in points of the view. All brushes share it.
    radius: f32,
    feels: HashMap<Does, Feel>,
    symmetry: Symmetry,
    pen_sizes: bool,
    pen_strengthens: bool,
    front_only: bool,
    holds_edges: bool,
    /// Splits long edges under the brush, down to this length in metres.
    grows: bool,
    finest: f32,
    ready: Option<Ready>,
    going: Option<Going>,
    sizing: Option<Sizing>,
    force: Option<f32>,
    pictures: pictures::Pictures,
    baking: Option<bake::Baking>,
    rebuild: rebuild::Rebuild,
    /// The sculpt layer whose name is typed, and whether its field has had the keyboard yet.
    renaming: Option<(usize, String, bool)>,
}
impl Default for Sculpting {
    fn default() -> Sculpting {
        Sculpting {
            does: Does::Dab(Kind::Draw),
            radius: 40.0,
            feels: HashMap::new(),
            symmetry: Symmetry { mirror: [true, false, false], ..Default::default() },
            pen_sizes: false,
            pen_strengthens: true,
            front_only: false,
            holds_edges: false,
            grows: false,
            finest: 0.02,
            ready: None,
            going: None,
            sizing: None,
            force: None,
            pictures: pictures::Pictures::default(),
            baking: None,
            rebuild: rebuild::Rebuild::default(),
            renaming: None,
        }
    }
}
impl Sculpting {
    fn feel(&self) -> Feel {
        self.feel_of(self.does)
    }
    fn feel_of(&self, does: Does) -> Feel {
        self.feels.get(&does).copied().unwrap_or_else(|| Feel::of(does))
    }
    fn set_radius(&mut self, radius: f32) {
        self.radius = radius.clamp(*RADII.start(), *RADII.end());
    }
    /// The number that F or Shift+F changes.
    fn sized(&mut self, is_strength: bool, to: f32) {
        if is_strength {
            let feel = Feel { strength: to.clamp(0.0, 1.0), ..self.feel() };
            self.feels.insert(self.does, feel);
        } else {
            self.set_radius(to);
        }
    }
    /// What was for the scene that was here. The brushes stay as they are set.
    pub(super) fn forget(&mut self) {
        (self.ready, self.going, self.sizing, self.renaming) = (None, None, None, None);
        self.stop_baking();
        self.rebuild.stop();
    }
}

/// How much larger things are at a place of the scene than in an object's own space.
fn size_of(world: Mat4) -> f32 {
    world.determinant().abs().cbrt().max(f32::MIN_POSITIVE)
}

impl Modelling {
    pub(super) fn is_sculpting(&self) -> bool {
        self.area == Area::Sculpt
    }
    /// Whether the mouse is a brush at work, or sets its size.
    pub(super) fn is_shaping(&self) -> bool {
        self.sculpt.going.is_some() || self.sculpt.sizing.is_some()
    }
    /// The object that is sculpted, and its mesh.
    fn sculpted(&self) -> Option<(Id, Id)> {
        let active = self.work.selection().active().filter(|_| self.is_sculpting())?;
        Some((active, self.work.doc().mesh_of(active)?))
    }
    /// Gets the clay ready for the object that is active now, and lets the view show it. Call it before the scene is drawn.
    pub(super) fn follow_sculpt(&mut self) {
        let Some((object, mesh)) = self.sculpted() else {
            self.sculpt.ready = None;
            self.view.results.sculpted = None;
            return;
        };
        let Some(body) = self.work.doc().body(mesh) else { return };
        let was = self.sculpt.ready.as_ref().filter(|r| r.mesh == mesh);
        if was.is_some_and(|r| r.key == body.key() && r.object == object) {
            return;
        }
        let shown = body.sculpted();
        self.view.results.sculpted = Some((object, Body::new(shown.clone(), body.slots.clone())));
        let key = body.key();
        let clay = match self.sculpt.ready.take().filter(|r| r.mesh == mesh && r.clay.mesh().is_same(&shown)) {
            Some(ready) => ready.clay,
            None => Clay::new(shown),
        };
        self.sculpt.ready = Some(Ready { object, mesh, key, clay });
    }
    /// Shows the clay as it is in the middle of a stroke.
    fn show_clay(&mut self) {
        let Some(ready) = &self.sculpt.ready else { return };
        let slots = self.work.doc().body(ready.mesh).map(|b| b.slots.clone()).unwrap_or_default();
        self.view.results.sculpted = Some((ready.object, Body::new(ready.clay.mesh().clone(), slots)));
    }
    /// Whether a mesh is still the one that work beside the window began with.
    fn is_as_it_was(&self, (mesh, key): (Id, u64)) -> bool {
        self.work.doc().body(mesh).is_some_and(|b| b.key() == key)
    }
    /// Makes one step of what was done to the clay.
    fn keep_clay(&mut self, name: &str) {
        let Some(ready) = &mut self.sculpt.ready else { return };
        ready.clay.tidy();
        let (id, mesh) = (ready.mesh, ready.clay.mesh().clone());
        self.work.change(name, |state| {
            if let Some(body) = state.doc.body_mut(id) {
                body.set_sculpted(mesh);
            }
        });
        if let (Some(ready), Some(body)) = (&mut self.sculpt.ready, self.work.doc().body(id)) {
            ready.key = body.key();
        }
        self.show_clay();
    }
    /// The clay, or why there is none.
    fn clay(&mut self) -> Result<&mut Clay, Refusal> {
        self.follow_sculpt();
        let ready = self.sculpt.ready.as_mut().ok_or(NO_MESH)?;
        if ready.clay.mesh().face_count() == 0 { Err(NO_FACES) } else { Ok(&mut ready.clay) }
    }
    /// Why the clay takes no strokes: the sculpt layer that they would go on does not show.
    fn why_not_shape(&self) -> Option<Refusal> {
        self.sculpted().and_then(|(_, mesh)| self.work.doc().body(mesh)).and_then(Body::why_not_sculpt)
    }
    /// Changes all of the clay as one step.
    fn change_clay(&mut self, name: &str, change: impl FnOnce(&mut Clay)) {
        match self.clay() {
            Ok(clay) => {
                change(clay);
                self.keep_clay(name);
            }
            Err(why) => self.refused = Some(why),
        }
    }
    /// Changes the mesh that shows in more than its points and its mask. `change` says why it does nothing.
    fn change_sculpted(&mut self, name: &str, change: impl FnOnce(&mut Mesh) -> Result<(), Refusal>) {
        let mut mesh = match self.clay() {
            Ok(clay) => clay.mesh().clone(),
            Err(why) => return self.refused = Some(why),
        };
        let Some(id) = self.sculpt.ready.as_ref().map(|r| r.mesh) else { return };
        match change(&mut mesh) {
            Err(why) => self.refused = Some(why),
            Ok(()) => self.work.change(name, |state| {
                if let Some(body) = state.doc.body_mut(id) {
                    body.set_sculpted(mesh);
                }
            }),
        }
    }
    /// Changes the detail levels or the sculpt layers as one step.
    fn change_levels(&mut self, name: &str, change: impl FnOnce(&mut Levels, &Mesh) -> Result<Mesh, Refusal>) {
        self.give_up();
        let Some((_, mesh)) = self.sculpted() else { return self.refused = Some(NO_MESH) };
        // A copy: after a refusal nothing may have changed.
        let mut doc = self.work.doc().clone();
        let Some(body) = doc.body_mut(mesh) else { return };
        match body.change_levels(change) {
            Ok(()) => self.work.change(name, |state| state.doc = doc),
            Err(why) => self.refused = Some(why),
        }
    }
    fn show_level(&mut self, finer: bool) {
        let Some(levels) = self.sculpted().and_then(|(_, m)| self.work.doc().body(m)).and_then(Body::listed_levels) else {
            return self.refused = Some("It has one detail level: add one in the Detail panel");
        };
        let (now, top) = (levels.level(), levels.top());
        let to = if finer { now + 1 } else { now.wrapping_sub(1) };
        if to > top {
            return self.refused = Some(if finer { "This is the finest level" } else { "This is the simple mesh" });
        }
        self.change_levels("Show a detail level", |levels, mesh| levels.show(mesh, to));
    }

    /// Opens the Sculpt area, or leaves it.
    pub(super) fn sculpt_on(&mut self, is_on: bool) {
        if is_on && self.mode() == Mode::Edit {
            self.set_mode(Mode::Object);
        }
        self.follow_sculpt();
    }
    /// Does an action of `keys::SCULPT`. False for those that every area has.
    pub(super) fn run_sculpt(&mut self, id: &str) -> bool {
        if let Some((does, ..)) = Does::all().find(|(_, name, _)| *name == id) {
            self.sculpt.does = *does;
            return true;
        }
        let label = keys::label(&keys::SCULPT, id);
        if let Some((_, filter)) = FILTERS.iter().find(|f| f.0 == id) {
            if let Some(why) = self.why_not_shape() {
                self.refused = Some(why);
                return true;
            }
            let seed = self.work.revision() as u32;
            self.change_clay(label, |clay| clay.filter(*filter, 1.0, seed));
            return true;
        }
        if let Some((_, change)) = MASKS.iter().find(|m| m.0 == id) {
            self.change_clay(label, |clay| clay.change_mask(*change));
            return true;
        }
        let set = self.set_under_mouse();
        match id {
            "sculpt_size" => self.begin_sizing(false),
            "sculpt_strength" => self.begin_sizing(true),
            "sculpt_smaller" => self.sculpt.set_radius(self.sculpt.radius / WIDER),
            "sculpt_bigger" => self.sculpt.set_radius(self.sculpt.radius * WIDER),
            "sculpt_x" => self.sculpt.symmetry.mirror[0] ^= true,
            "sculpt_y" => self.sculpt.symmetry.mirror[1] ^= true,
            "sculpt_z" => self.sculpt.symmetry.mirror[2] ^= true,
            "add_level" => self.change_levels(label, |levels, mesh| levels.add_level(mesh)),
            "level_up" => self.show_level(true),
            "level_down" => self.show_level(false),
            "drop_levels" => self.change_levels(label, |levels, mesh| {
                if levels.level() == levels.top() {
                    return Err("There is no finer level than this one");
                }
                levels.drop_finer(mesh).map(|()| mesh.clone())
            }),
            "reshape" => self.change_levels(label, |levels, mesh| {
                if levels.level() == 0 {
                    Err("Show a finer level first: the simple mesh takes its form")
                } else {
                    levels.reshape_simpler(mesh)
                }
            }),
            "add_sculpt_layer" => self.change_levels(label, |levels, mesh| {
                let name = crate::util::text::free_name(
                    levels.layers().len(),
                    |n| format!("Layer {n}"),
                    |name| levels.layers().iter().any(|l| l.name == name),
                );
                levels.add_layer(mesh, name).map(|()| mesh.clone())
            }),
            "bake_bumps" => self.begin_baking(),
            "remesh" => self.begin_rebuilding(),
            "set_from_mask" => {
                self.change_sculpted(label, |m| if m.set_from_mask() { Ok(()) } else { Err("Paint a mask over some faces first") })
            }
            "sets_from_parts" => self.change_sculpted(label, |m| {
                m.sets_from_parts();
                Ok(())
            }),
            "clear_sets" => self.change_sculpted(label, |m| {
                m.clear_sets();
                Ok(())
            }),
            "show_set" => self.change_sculpted(label, |m| set.map(|set| m.show_only_set(set)).ok_or(NO_HIT)),
            "mask_set" => self.change_sculpted(label, |m| set.map(|set| m.mask_all_but_set(set)).ok_or(NO_HIT)),
            "show_sets" => self.change_sculpted(label, |m| {
                m.reveal(crate::gfx::gfx3d::mesh::choice::Element::Face);
                Ok(())
            }),
            _ => return false,
        }
        true
    }

    /// A ray through a place of the view, in the space of the clay.
    fn clay_ray(&self, at: Vec2, world: Mat4) -> (Vec3, Vec3) {
        let (from, way) = self.view.eye().ray(at);
        let back = world.inverse();
        (back.transform_point3(from), back.transform_vector3(way))
    }
    fn set_under_mouse(&self) -> Option<i32> {
        let ready = self.sculpt.ready.as_ref()?;
        let touch = ready.clay.touch(self.clay_ray(self.mouse, self.work.doc().world(ready.object)))?;
        Some(ready.clay.mesh().face_set(touch.face))
    }

    /// The 3D view of the Sculpt area: the mouse is the brush.
    pub(super) fn sculpted_view(&mut self, ui: &mut egui::Ui, resp: &egui::Response) {
        self.follow_sculpt();
        let is_turning = !self.is_shaping() && self.view.steer(ui.ctx(), resp);
        if self.sculpt.sizing.is_some() {
            self.size_input(ui.ctx(), resp);
        } else if !is_turning {
            self.sculpt_input(ui, resp);
        }
        self.view.hover = Default::default();
        self.view.draw(ui, resp.rect, self.work.state(), &Default::default(), true);
        if self.sculpt.going.is_none() {
            self.view.cube(ui);
        }
        self.view_words(&ui.painter_at(resp.rect), resp.rect);
        self.sculpt_ring(ui, resp);
    }
    fn begin_sizing(&mut self, is_strength: bool) {
        let does = self.sculpt.does;
        if let Some(why) = if is_strength { does.why_no_strength() } else { does.why_no_size() } {
            return self.refused = Some(why);
        }
        let was = if is_strength { self.sculpt.feel().strength } else { self.sculpt.radius };
        self.sculpt.sizing = Some(Sizing { from: self.mouse, was, is_strength });
    }
    /// The size follows the mouse to the right and back. A click or Enter keeps it, a right-click or Esc does not.
    fn size_input(&mut self, ctx: &egui::Context, resp: &egui::Response) {
        let Some(Sizing { from, was, is_strength }) = self.sculpt.sizing.take() else { return };
        if resp.secondary_clicked() || theme::esc(ctx) {
            return self.sculpt.sized(is_strength, was);
        }
        let way = self.mouse.x - from.x;
        self.sculpt.sized(is_strength, was + if is_strength { way / STRENGTH_WAY } else { way });
        let is_enter = |e: &Event| matches!(e, Event::Key { key: Key::Enter, pressed: true, .. });
        if resp.clicked() || resp.drag_stopped() || ctx.input(|i| i.events.iter().any(is_enter)) {
            return;
        }
        self.sculpt.sizing = Some(Sizing { from, was, is_strength });
        ctx.request_repaint();
    }

    fn sculpt_input(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        let ctx = ui.ctx();
        let rect = resp.rect;
        let mut drew = false;
        let events = tablet::merged(ctx.viewport_id(), &ctx.input(|i| i.events.clone()));
        let is_end = |e: &&Event| matches!(e, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. });
        let way = |view: &View, from: usize| -> Vec<Vec2> {
            let moved = |e: &Event| if let Event::PointerMoved(pos) = e { Some(view.place(*pos)) } else { None };
            events[from..].iter().take_while(|e| !is_end(e)).filter_map(moved).collect()
        };
        if self.sculpt.going.is_some() {
            self.grow_under(&way(&self.view, 0));
        }
        for (i, event) in events.iter().cloned().enumerate() {
            match event {
                Event::Touch { phase, force, .. } => self.sculpt.force = crate::modules::pen_force(self.sculpt.force, phase, force),
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers, .. }
                    if self.sculpt.going.is_none() && rect.contains(pos) && resp.contains_pointer() =>
                {
                    self.finish_field();
                    self.refused = None;
                    self.press_clay(self.view.place(pos), modifiers);
                    self.grow_under(&way(&self.view, i));
                    drew = true;
                }
                Event::PointerMoved(pos) if self.sculpt.going.is_some() => {
                    self.drag_clay(self.view.place(pos));
                    drew = true;
                }
                Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } => self.end_shaping(),
                _ => {}
            }
        }
        if self.sculpt.going.is_some() && theme::esc(ctx) {
            self.drop_shaping();
        }
        // A press that was let go where the window does not see it.
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.end_shaping();
        }
        if drew && self.sculpt.going.is_some() {
            self.show_clay();
            ctx.request_repaint();
        }
    }
    fn press_clay(&mut self, at: Vec2, mods: egui::Modifiers) {
        if let Err(why) = self.clay() {
            if !self.take_other(at) {
                self.refused = Some(why);
            }
            return;
        }
        let Some(ready) = &self.sculpt.ready else { return };
        let world = self.work.doc().world(ready.object);
        if self.sculpt.does == Does::Trim && !mods.shift {
            return self.begin_trim(at, world);
        }
        let Some(touch) = ready.clay.touch(self.clay_ray(at, world)) else {
            self.take_other(at);
            return;
        };
        if let Some(why) = self.why_not_shape() {
            return self.refused = Some(why);
        }
        let s = &self.sculpt;
        let does = if mods.shift { Does::Dab(Kind::Smooth) } else { s.does };
        let feel = s.feel_of(does);
        let began = world.transform_point3(touch.at);
        let force = if s.pen_sizes { s.force.unwrap_or(1.0) } else { 1.0 };
        let radius = s.radius * force * self.view.point_size(began) / size_of(world);
        let work = match does {
            Does::Trim => return,
            Does::Pull(pull) => {
                let hold = ready.clay.hold(pull, touch.at, (radius, feel.falloff), &s.symmetry);
                Work::Pull { hold, from: at }
            }
            Does::Dab(kind) => {
                let ahead = world.inverse().transform_vector3(self.view.cam.forward());
                let brush = Brush {
                    kind,
                    radius,
                    strength: feel.strength,
                    falloff: feel.falloff,
                    symmetry: s.symmetry,
                    is_inverse: does.turns_round() && feel.carves != mods.command,
                    smooths: feel.smooths,
                    offset: feel.offset,
                    faces: s.front_only.then_some(-ahead),
                    holds_edges: s.holds_edges,
                };
                let step = (feel.spacing * s.radius * force).max(1.0);
                Work::Dabs { brush, stroke: brush::Stroke::default(), last: (at, Some(touch.at)), step, drags: does.drags() }
            }
        };
        self.sculpt.going = Some(Going { work, name: does.label(), world, began });
        self.grow_under(&[at]);
        self.dab_clay(touch.at, Vec3::ZERO);
    }
    /// A press beside the mesh, on another object, takes that one. False when there is none.
    fn take_other(&mut self, at: Vec2) -> bool {
        let hit = self.view.object_at(self.work.state(), at).map(|hit| hit.id);
        let is_mesh = |id: &Id| self.work.doc().object(*id).is_some_and(|o| matches!(o.kind, Thing::Mesh(_)));
        let Some(id) = hit.filter(|id| is_mesh(id) && self.sculpted().is_none_or(|(now, _)| now != *id)) else { return false };
        self.work.change("Select", |state: &mut State| state.selection.click(id, false));
        true
    }
    /// Why no faces can be added under the brush.
    fn why_not_grow(&self) -> Option<Refusal> {
        let body = self.sculpted().and_then(|(_, mesh)| self.work.doc().body(mesh));
        body.is_some_and(Body::is_detailed).then_some("It has levels or sculpt layers, which need these faces")
    }
    /// Splits long edges where the mouse goes in this frame. All of it at once, because the clay is made again for it.
    fn grow_under(&mut self, way: &[Vec2]) {
        if way.is_empty() || !self.sculpt.grows || self.why_not_grow().is_some() {
            return;
        }
        let Some(Going { work: Work::Dabs { brush, last, drags, .. }, world, began, .. }) = &self.sculpt.going else { return };
        if matches!(brush.kind, Kind::Mask | Kind::FaceSet) {
            return;
        }
        let (world, began) = (*world, *began);
        // Half the brush as the pen made it, on the screen.
        let step = (brush.radius * size_of(world) / self.view.point_size(began) / 2.0).max(1.0);
        let (sides, mut from, mut places) = (brush.symmetry.sides(), last.0, Vec::from_iter(last.1));
        for to in way {
            let count = (from.distance(*to) / step).ceil().max(1.0) as usize;
            let along = (1..=count).map(|i| from.lerp(*to, i as f32 / count as f32));
            places.extend(along.filter_map(|at| if *drags { self.through_air(at, began, world) } else { self.on_clay(at, world) }));
            from = *to;
        }
        let places: Vec<Vec3> = places.iter().flat_map(|at| sides.iter().map(|side| side.of(*at))).collect();
        let finest = self.sculpt.finest / size_of(world);
        if let (Some(ready), Some(Going { work: Work::Dabs { brush, stroke, .. }, .. })) = (&mut self.sculpt.ready, &mut self.sculpt.going)
        {
            ready.clay.refine(&places, brush.radius, finest, stroke);
        }
    }
    /// The place of the clay under one of the view.
    fn on_clay(&self, at: Vec2, world: Mat4) -> Option<Vec3> {
        self.sculpt.ready.as_ref()?.clay.touch(self.clay_ray(at, world)).map(|t| t.at)
    }
    /// The place under one of the view that is as far from the eye as where the stroke `began`, in the space of the clay.
    fn through_air(&self, at: Vec2, began: Vec3, world: Mat4) -> Option<Vec3> {
        ray_plane(self.view.eye().ray(at), began, self.view.cam.forward()).map(|p| world.inverse().transform_point3(p))
    }
    /// One touch of the brush at a place of the clay.
    fn dab_clay(&mut self, at: Vec3, travel: Vec3) {
        let pen = self.sculpt.force.filter(|_| self.sculpt.pen_strengthens).unwrap_or(1.0);
        let (Some(ready), Some(going)) = (&mut self.sculpt.ready, &mut self.sculpt.going) else { return };
        if let Work::Dabs { brush, stroke, .. } = &mut going.work {
            ready.clay.dab(brush, Dab { at, travel, force: pen }, stroke);
        }
    }
    fn drag_clay(&mut self, to: Vec2) {
        let Some(Going { work, world, began, .. }) = &self.sculpt.going else { return };
        let (world, began) = (*world, *began);
        match work {
            Work::Pull { from, .. } => {
                let (Some(now), start, angle) =
                    (self.through_air(to, began, world), world.inverse().transform_point3(began), (to.x - from.x) * TWIST)
                else {
                    return;
                };
                let (Some(ready), Some(Going { work: Work::Pull { hold, .. }, .. })) = (&mut self.sculpt.ready, &self.sculpt.going) else {
                    return;
                };
                ready.clay.pull(hold, now - start, angle);
            }
            Work::Trim(_) => self.draw_trim(to),
            Work::Dabs { last: (from, _), step, drags, .. } => {
                let (from, step, drags) = (*from, *step, *drags);
                let count = (from.distance(to) / step).floor() as usize;
                let places: Vec<Vec2> = (1..=count).map(|i| from + (to - from).normalize_or_zero() * step * i as f32).collect();
                let through: Vec<Option<Vec3>> = places.iter().map(|at| self.through_air(*at, began, world).filter(|_| drags)).collect();
                for (at, through) in places.into_iter().zip(through) {
                    self.next_dab(at, through, world);
                }
            }
        }
    }
    /// The next dab of a stroke. `through`: where a brush that drags the clay through the air is now.
    fn next_dab(&mut self, at: Vec2, through: Option<Vec3>, world: Mat4) {
        let now = through.or_else(|| self.on_clay(at, world));
        let Some(Going { work: Work::Dabs { last, brush, .. }, .. }) = &mut self.sculpt.going else { return };
        let was = std::mem::replace(last, (at, now)).1;
        // Beside the mesh the stroke waits until it comes back, and begins there anew.
        let Some(now) = now else { return };
        let travel = was.map_or(Vec3::ZERO, |was| now - was);
        if through.is_some() {
            self.dab_clay(was.unwrap_or(now), travel);
        } else {
            // From a near part to one far behind it nothing is dragged along.
            let travel = travel.clamp_length_max(brush.radius);
            self.dab_clay(now, travel);
        }
    }
    /// Ends a stroke, which is one step of undo, or the setting of the size.
    pub(super) fn end_shaping(&mut self) {
        self.sculpt.sizing = None;
        let Some(going) = self.sculpt.going.take() else { return };
        let is_empty = match &going.work {
            Work::Trim(outline) => return self.trim(outline, going.world),
            Work::Dabs { stroke, .. } => stroke.is_empty(),
            Work::Pull { hold, .. } => hold.is_empty(),
        };
        if !is_empty {
            self.keep_clay(going.name);
        }
    }
    /// Gives up the stroke that goes on.
    fn drop_shaping(&mut self) {
        self.sculpt.going = None;
        self.sculpt.ready = None;
        self.follow_sculpt();
    }

    /// The ring of the brush, with its strength while that is set.
    fn sculpt_ring(&self, ui: &egui::Ui, resp: &egui::Response) {
        let sizing = self.sculpt.sizing.as_ref();
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|_| resp.contains_pointer());
        let Some(at) = sizing.map(|s| resp.rect.min + egui::vec2(s.from.x, s.from.y)).or(hover) else { return };
        let p = ui.painter_at(resp.rect);
        if self.sculpt.does == Does::Trim && sizing.is_none() {
            return self.draw_outline(&p, resp.rect.min);
        }
        super::texture::ring(&p, at, self.sculpt.radius);
        let strength = self.sculpt.feel().strength;
        if sizing.is_some_and(|s| s.is_strength) {
            super::texture::ring(&p, at, self.sculpt.radius * strength);
        }
        if sizing.is_some() {
            let words = if sizing.is_some_and(|s| s.is_strength) {
                format!("Strength {:.0} %", strength * 100.0)
            } else {
                format!("Radius {:.0} px", self.sculpt.radius)
            };
            let below = Pos2::new(at.x + theme::size::GAP_M, at.y + theme::size::GAP_M);
            super::view_text(&p, below, &words, theme::TEXT);
        }
    }
    /// The work that goes on beside the window, for the bottom line.
    pub(super) fn sculpt_words(&self, ctx: &egui::Context) -> Option<String> {
        let baking = self.sculpt.baked().map(|share| format!("Baking bumps: {:.0} %", share * 100.0));
        let words = baking.or_else(|| self.sculpt.rebuild.is_going().then(|| rebuild::REBUILDING.to_owned()))?;
        ctx.request_repaint_after(BUSY);
        Some(words)
    }
    /// What the bottom line says of the clay; from its end.
    pub(super) fn sculpt_facts(&self) -> Option<Vec<super::bars::Fact>> {
        let ready = self.sculpt.ready.as_ref().filter(|_| self.is_sculpting())?;
        let body = self.work.doc().body(ready.mesh)?;
        let faces = |mesh: &Mesh| crate::util::text::pl(format!("{} face(s)", mesh.face_count()));
        let mut facts =
            vec![("Game", format!("{} in the game", faces(&body.mesh))), ("Faces", format!("{} here", faces(ready.clay.mesh())))];
        facts.push(("Brush", self.sculpt.does.label().to_owned()));
        if let Some(levels) = body.listed_levels() {
            facts.push(("Layer", levels.layers()[levels.active()].name.clone()));
        }
        Some(facts)
    }
}

/// The actions that change all of the clay, and those that change its mask.
const FILTERS: [(&str, Filter); 6] = [
    ("filter_smooth", Filter::Smooth),
    ("filter_sharpen", Filter::Sharpen),
    ("filter_inflate", Filter::Inflate),
    ("filter_deflate", Filter::Deflate),
    ("filter_roughen", Filter::Roughen),
    ("filter_relax", Filter::Relax),
];
const MASKS: [(&str, MaskChange); 7] = [
    ("mask_clear", MaskChange::Clear),
    ("mask_fill", MaskChange::Fill),
    ("mask_invert", MaskChange::Invert),
    ("mask_blur", MaskChange::Blur),
    ("mask_sharpen", MaskChange::Sharpen),
    ("mask_grow", MaskChange::Grow),
    ("mask_shrink", MaskChange::Shrink),
];

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/sculpt/tests.rs"]
mod tests;
