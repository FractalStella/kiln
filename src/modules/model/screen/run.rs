//! Doing what a key, a menu row or a button names (`keys`).
use super::{
    Area, Last, Modelling, Tool,
    hold::Held,
    keys::{self, Line},
    select::{self, choose},
};
use crate::{
    gfx::gfx3d::{
        GizmoMode,
        camera::ViewName,
        mesh::choice::{Choice, Element, Join},
        transform::Orient,
    },
    modules::model::{
        act::{
            Action, Refusal,
            mesh::MeshTool,
            objects::ObjectTool,
            transform::{Pivot, centre},
        },
        doc::{Kind, pictures::Shows, work::Mode},
    },
    ui::{key_list::KeyList, menu},
};
use eframe::egui;
use glam::Vec3;

/// The actions that bring in a reference picture.
const PICTURES: [(&str, Shows); 3] = [("picture_front", Shows::Front), ("picture_side", Shows::Side), ("picture_top", Shows::Top)];

/// A menu that a key opens where the mouse is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Add,
    Delete,
    Merge,
    Apply,
    Look,
    Orientation,
    Pivot,
    Brushes,
}
impl Menu {
    fn of(id: &str, mode: Mode) -> Option<Menu> {
        Some(match (id, mode) {
            ("add", _) => Menu::Add,
            ("delete", Mode::Edit) => Menu::Delete,
            ("merge", _) => Menu::Merge,
            ("apply", _) => Menu::Apply,
            ("look", _) => Menu::Look,
            ("orientation", _) => Menu::Orientation,
            ("pivot", _) => Menu::Pivot,
            ("sculpt_brushes", _) => Menu::Brushes,
            _ => return None,
        })
    }
    fn title(self) -> &'static str {
        match self {
            Menu::Add => "Add",
            Menu::Delete => "Delete",
            Menu::Merge => "Merge",
            Menu::Apply => "Apply",
            Menu::Look => "Shading",
            Menu::Orientation => "Orientation",
            Menu::Pivot => "Pivot",
            Menu::Brushes => "Brushes",
        }
    }
}

impl Modelling {
    /// Does an action by its name in `keys`.
    pub(super) fn run_named(&mut self, id: &str) {
        self.give_up();
        self.refused = None;
        let mode = self.mode();
        let is_done = match self.area {
            Area::Texture => self.run_texture(id),
            Area::Sculpt => self.run_sculpt(id),
            Area::Model | Area::Uv => self.run_flat(id),
        };
        if is_done {
            return;
        }
        if let Some(tool) = self.flat.tool(id) {
            return self.act(Action::Uv(tool));
        }
        if let Some(menu) = Menu::of(id, mode) {
            let at = self.view.rect.min + egui::vec2(self.mouse.x, self.mouse.y);
            self.asked = Some((menu, self.view.rect.clamp(at)));
            return;
        }
        if let Some(pick) = keys::pick_of(id) {
            return self.work.change("Select", |state| select::select(state, pick));
        }
        if let Some(action) = keys::action_of(mode, id, self.set.cursor) {
            return self.act(action);
        }
        if let Some(tool) = keys::pulled(id) {
            return self.pull(tool);
        }
        match id {
            "move" => self.grab(GizmoMode::Translate, None),
            "rotate" => self.grab(GizmoMode::Rotate, None),
            "scale" => self.grab(GizmoMode::Scale, None),
            "snap" => self.set.snap ^= true,
            "soft" => self.set.soft ^= true,
            "box" => self.hold(Held::Box(None), false),
            "brush" => self.hold(Held::Brush { from: None, taken: Default::default() }, false),
            "isolate" => {
                let done = self.work.change("Isolate", |state| state.turn_isolated());
                self.refused = (!done).then_some("Select an object first");
            }
            _ if PICTURES.iter().any(|p| p.0 == id) => {
                crate::ui::files::pick(id, || crate::ui::files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS));
            }
            super::import::ASK => self.ask_import(),
            "linked_here" => self.linked_here(),
            "mode" => self.turn_mode(),
            "uv_area" => self.show_area(if self.area == Area::Uv { Area::Model } else { Area::Uv }),
            "texture_area" => self.show_area(if self.is_texturing() { Area::Model } else { Area::Texture }),
            "sculpt_area" => self.show_area(if self.is_sculpting() { Area::Model } else { Area::Sculpt }),
            "points" => self.flat_by(Element::Point, false),
            "edges" => self.flat_by(Element::Edge, false),
            "faces" => self.flat_by(Element::Face, false),
            "frame" => {
                let bounds = self.bounds(true).or_else(|| self.bounds(false));
                self.view.frame(bounds);
            }
            "frame_all" => {
                let bounds = self.bounds(false);
                self.view.frame(bounds);
            }
            "front" => self.look_from(ViewName::Front),
            "side" => self.look_from(ViewName::Right),
            "top" => self.look_from(ViewName::Top),
            "other_side" => {
                let ahead = self.view.cam.forward();
                self.view.look_along(-ahead);
            }
            "flat" => self.view.cam.flat ^= true,
            "xray" => self.view.options.xray ^= true,
            "panels" => self.no_panels ^= true,
            "repeat" => match self.last.as_ref().map(|last| last.action.clone()) {
                // The edge it was cut at is another one by now, so a new one is picked.
                Some(Action::Mesh(MeshTool::LoopCut { cuts, .. })) if mode == Mode::Edit => {
                    self.hold(Held::LoopAim { edge: None, cuts }, false);
                }
                Some(action) => self.act(action),
                None => self.refused = Some("Nothing to repeat yet"),
            },
            "cursor_home" => self.set.cursor = Vec3::ZERO,
            "cursor_here" => match centre(self.work.state(), Pivot::Middle, self.set.cursor) {
                Some(place) => self.set.cursor = place,
                None => self.refused = Some("Select something first"),
            },
            "duplicate" if mode == Mode::Object => self.make(Action::Object(ObjectTool::Duplicate { linked: false, by: Vec3::ZERO })),
            "duplicate" => self.make(Action::Mesh(MeshTool::Duplicate { by: Vec3::ZERO })),
            "link_copy" => self.make(Action::Object(ObjectTool::Duplicate { linked: true, by: Vec3::ZERO })),
            "extrude" => self.make(Action::Mesh(MeshTool::Extrude { by: Vec3::ZERO, each: false })),
            "extrude_each" => self.make(Action::Mesh(MeshTool::Extrude { by: Vec3::ZERO, each: true })),
            "loop_cut" => self.hold(Held::LoopAim { edge: None, cuts: 1 }, false),
            "knife" => self.hold(Held::Knife(vec![]), false),
            "rename" => match self.work.selection().active() {
                Some(id) => self.list.rename(self.work.doc(), id),
                None => self.refused = Some("Select an object first"),
            },
            "hide" => self.hide(false),
            "hide_others" => self.hide(true),
            "reveal" => self.work.change("Show hidden", |state| {
                let hidden: Vec<_> = state.doc.objects().iter().filter(|o| o.hidden).map(|o| o.id).collect();
                for id in &hidden {
                    if let Some(o) = state.doc.object_mut(*id) {
                        o.hidden = false;
                    }
                }
                state.selection.set(hidden);
            }),
            _ => {}
        }
    }

    /// Brings in the reference pictures that were chosen in a file window.
    pub(super) fn take_pictures(&mut self) {
        for (id, shows) in PICTURES {
            let Some(path) = crate::ui::files::take(id) else { continue };
            self.give_up();
            let name = path.file_stem().map_or("Picture".into(), |s| s.to_string_lossy().into_owned());
            let added = std::fs::read(path).ok().and_then(|file| {
                self.work.change("Add a reference picture", |state| {
                    let new = state.doc.add_picture(&name, file, shows)?;
                    state.selection.set([new]);
                    Some(new)
                })
            });
            self.refused = added.is_none().then_some("Kiln cannot read that file as a picture");
        }
    }
    /// Does an action at once.
    pub(super) fn act(&mut self, action: Action) {
        self.give_up();
        let done = self.work.act(&action);
        self.note(done, action);
    }
    /// Remembers an action that was done, for the panel and for repeating it.
    pub(super) fn note(&mut self, done: Result<(), Refusal>, action: Action) {
        self.refused = done.err();
        if done.is_ok() {
            if let Action::Uv(tool) = &action {
                self.flat.remember(tool);
            }
            self.last = Some(Last { first: action.clone(), action, left: self.work.revision() });
        }
    }
    /// The last action, while nothing has happened since that a change to it would undo.
    pub(super) fn adjustable(&self) -> Option<&Action> {
        // Another selection is a step of undo too, but not another scene.
        let newest = |a: &Action| self.work.next_step(false) == Some(a.label());
        let Last { action, left, .. } = self.last.as_ref()?;
        (*left == self.work.revision() && newest(action) && !self.work.is_going_on()).then_some(action)
    }
    pub(super) fn adjust(&mut self, action: Action) {
        let first = self.last.as_ref().map(|last| last.first.clone());
        let done = self.work.act_again(&action);
        self.note(done, action);
        if let (Some(last), Some(first)) = (&mut self.last, first) {
            // After a refusal that is what it was anyway.
            last.first = first;
        }
    }

    pub(super) fn set_mode(&mut self, mode: Mode) {
        self.give_up();
        self.refused = (!self.work.change("Mode", |state| state.set_mode(mode))).then_some("Select a mesh to edit it");
    }
    fn turn_mode(&mut self) {
        let other = if self.mode() == Mode::Object { Mode::Edit } else { Mode::Object };
        self.set_mode(other);
    }
    pub(super) fn set_element(&mut self, element: Element) {
        self.give_up();
        self.work.change("Select", |state| state.set_element(element));
    }
    fn look_from(&mut self, name: ViewName) {
        self.view.cam.set_view(name);
    }
    fn hide(&mut self, others: bool) {
        let name = if others { "Hide others" } else { "Hide" };
        self.work.change(name, |state| {
            let chosen = state.selection.objects().clone();
            // Hiding an object hides what is under it, so those above a chosen one stay.
            let kept = state.doc.with_kin(&chosen);
            let gone: Vec<_> = state
                .doc
                .objects()
                .iter()
                .map(|o| o.id)
                .filter(|id| if others { !kept.contains(id) } else { chosen.contains(id) })
                .collect();
            for id in &gone {
                if let Some(o) = state.doc.object_mut(*id) {
                    o.hidden = true;
                }
            }
            if !others {
                state.selection.set([]);
            }
        });
    }
    fn linked_here(&mut self) {
        let kind = self.work.selection().element();
        if let Some(piece) = self.view.piece_at(self.work.state(), self.mouse, kind) {
            self.work.change("Select", |state| {
                choose(state, |choice, mesh| {
                    let mut here = Choice::new(kind, [piece]);
                    here.grow_linked(mesh);
                    choice.join(here.pieces().iter().copied(), Join::Add);
                });
            });
        }
    }
    /// The box around what is selected, or around all that shows.
    pub(super) fn bounds(&self, selected: bool) -> Option<(Vec3, Vec3)> {
        let state = self.work.state();
        let mut places: Vec<Vec3> = vec![];
        if let Some((object, mesh)) = state.edited().filter(|_| selected) {
            let (world, body) = (state.doc.world(object), state.doc.body(mesh)?);
            places.extend(state.choice(mesh)?.points(&body.mesh).into_iter().map(|p| world.transform_point3(body.mesh.point(p))));
        } else {
            for o in state.doc.objects().iter().filter(|o| state.is_shown(o.id)) {
                if selected && !state.selection.objects().contains(&o.id) {
                    continue;
                }
                let world = state.doc.world(o.id);
                match o.kind {
                    Kind::Mesh(_) | Kind::Picture(_) => {
                        let Some((low, high)) = self.view.results.body_of(&state.doc, o.id).and_then(|b| b.mesh.bounds()) else { continue };
                        let corner = |k: u32| Vec3::select(glam::BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), high, low);
                        places.extend((0..8).map(|k| world.transform_point3(corner(k))));
                    }
                    Kind::Empty => places.push(world.w_axis.truncate()),
                    Kind::Folder => {}
                }
            }
        }
        let low = places.iter().copied().reduce(Vec3::min)?;
        Some((low, places.into_iter().reduce(Vec3::max)?))
    }

    /// The rows of a menu; a click on one does it. True when one was clicked.
    pub(super) fn lines(&mut self, ui: &mut egui::Ui, lines: &[Line]) -> bool {
        let mut is_chosen = false;
        for line in lines {
            match line {
                Line::Gap => {
                    ui.separator();
                }
                Line::Sub(title, more) => {
                    is_chosen |= menu::sub(ui, "", title, |ui| self.lines(ui, more)).inner == Some(true);
                }
                Line::Do(id) => is_chosen |= self.line(ui, id),
            }
        }
        is_chosen
    }
    /// The keys of an area that answers alone.
    pub(super) fn own_keys(&self) -> Option<&'static KeyList> {
        match self.area {
            Area::Texture => Some(&keys::TEXTURE),
            Area::Sculpt => Some(&keys::SCULPT),
            Area::Model | Area::Uv => None,
        }
    }
    /// The row of one action.
    pub(super) fn line(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let own = self.own_keys().filter(|list| list.find(id).is_some());
        let Some(list) = own.or_else(|| keys::list_of(self.mode(), id)) else { return false };
        let label = keys::label(list, id);
        // What an area with keys of its own only lends has no key there.
        let row = if self.own_keys().is_some() && own.is_none() { label.to_owned() } else { list.row(label, id) };
        let is_chosen = menu::item(ui, icon(id), &row).clicked();
        if is_chosen {
            self.run_named(id);
            ui.close();
        }
        is_chosen
    }
    /// The menu that a key opened. A choice, Esc or a press beside it closes it.
    pub(super) fn asked_menu(&mut self, ctx: &egui::Context) {
        let Some((menu, at)) = self.asked else { return };
        let mut is_chosen = false;
        let shown = menu::at_point(ctx, egui::Id::unique("modelling_asked"), at, menu.title(), |ui| {
            is_chosen = match menu {
                Menu::Add if self.mode() == Mode::Object => self.lines(ui, keys::ADD_OBJECT),
                Menu::Add => self.lines(ui, keys::ADD),
                Menu::Delete => self.lines(ui, keys::DELETE),
                Menu::Merge => self.lines(ui, keys::MERGE),
                Menu::Apply => self.lines(ui, keys::APPLY),
                Menu::Look => self.look_rows(ui),
                Menu::Orientation => self.orientation_rows(ui),
                Menu::Brushes => self.find_brush(ui),
                Menu::Pivot => self.pivot_rows(ui),
            }
        });
        let beside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.contains(p)));
        // A submenu lies outside the menu it belongs to.
        let beside = beside && !egui::Popup::is_any_open(ctx);
        if is_chosen || self.held.is_some() || beside || crate::theme::esc(ctx) {
            // Unless the choice opened another one.
            if self.asked.is_some_and(|(now, _)| now == menu) {
                self.asked = None;
            }
        }
    }
    pub(super) fn orientation_rows(&mut self, ui: &mut egui::Ui) -> bool {
        let row = |is_chosen, (orient, label)| menu::value(ui, &mut self.set.orient, orient, label).clicked() || is_chosen;
        Orient::ALL.into_iter().fold(false, row)
    }
    pub(super) fn pivot_rows(&mut self, ui: &mut egui::Ui) -> bool {
        let row = |is_chosen, (pivot, label)| menu::value(ui, &mut self.set.pivot, pivot, label).clicked() || is_chosen;
        Pivot::ALL.into_iter().fold(false, row)
    }
    pub(super) fn look_rows(&mut self, ui: &mut egui::Ui) -> bool {
        let row =
            |is_chosen, (look, label, tip)| menu::value(ui, &mut self.view.look, look, label).on_hover_text(tip).clicked() || is_chosen;
        super::scene::Look::ALL.into_iter().fold(false, row)
    }
    pub(super) fn handles(&self) -> Option<GizmoMode> {
        match self.tool {
            Tool::Handles(mode) => Some(mode),
            _ => None,
        }
    }
}

/// The icon of an action, in the strip and in a menu; "" where none says more than the words.
pub(super) fn icon(id: &str) -> &'static str {
    match id {
        "move" => "move",
        "import" => "import",
        "rotate" => "rotate",
        "scale" => "scale",
        "extrude" => "extrude",
        "inset" => "inset",
        "bevel" => "bevel",
        "loop_cut" => "loopcut",
        "knife" => "knife",
        "subdivide" => "subdiv",
        "slide" => "slide",
        "seam" => "cut",
        "not_seam" => "clear",
        "unwrap" => "expand",
        "auto" => "sparkle",
        "uv_quads" => "table",
        "relax" => "wind",
        "pack" => "tidy",
        "straighten" => "distribute_across",
        "stitch" => "connector",
        "weld" => "merge",
        "rip" => "fork",
        "pin" => "pin",
        "unpin" => "unpin",
        "flip_x" => "mirror",
        "flip_y" => "mirror_h",
        "same_scale" => "measure",
        "stack" => "layers",
        "bridge" => "bridge",
        "dissolve" => "dissolve",
        "crease" => "crease",
        "smooth" => "smooth",
        "fill" => "bucket",
        "join" => "group",
        "parent" => "fork",
        "drop" => "align_bottom",
        "duplicate" => "duplicate",
        "delete" => "delete",
        "rename" => "rename",
        "hide" => "eye_off",
        "reveal" => "eye",
        "split" => "split",
        "separate" => "separate",
        "merge" => "merge",
        "folder" => "folder",
        "cube" => "cube",
        "grid" => "grid",
        "all" => "select_all",
        "nothing" => "deselect",
        "invert" => "invert",
        "more" => "grow",
        "less" => "shrink",
        "box" => "dashed",
        "linked" => "linked",
        "link_copy" => "link",
        "frame" | "frame_all" => "fit",
        "paint_brush" => "brush",
        "paint_spray" => "scatter",
        "paint_erase" => "eraser",
        "paint_smudge" => "smudge",
        "paint_soften" => "droplet",
        "paint_clone" => "stamp",
        "paint_line" => "line",
        "paint_rect" => "rect",
        "paint_ellipse" => "ellipse",
        "paint_text" => "text",
        "paint_decal" => "decal",
        "decal_move" => "move",
        "decal_size" => "scale",
        "decal_turn" => "rotate",
        "paint_gradient" => "ramp",
        "paint_fill" => "bucket",
        "paint_pick" => "eyedropper",
        "paint_mirror" => "mirror",
        "swap_colours" => "swap",
        "add_layer" | "new_sheet" => "plus",
        "open_in_paint" => "open",
        "fill_layer" => "filled_layer",
        "rasterize_layer" => "pixels",
        "sculpt_x" | "sculpt_y" | "sculpt_z" => "mirror",
        "sculpt_brushes" => "search",
        "add_level" | "add_sculpt_layer" => "plus",
        "level_up" => "subdiv",
        "level_down" => "minus",
        "drop_levels" => "delete",
        "reshape" => "fit_shape",
        "remesh" => "grid",
        "bake_bumps" => "image",
        "filter_smooth" => "smooth",
        "filter_relax" => "wind",
        "mask_clear" | "clear_sets" => "clear",
        "mask_fill" => "bucket",
        "mask_invert" => "invert",
        "mask_blur" => "droplet",
        "mask_grow" => "grow",
        "mask_shrink" => "shrink",
        "show_sets" => "eye",
        _ => "",
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/run/tests.rs"]
mod tests;
