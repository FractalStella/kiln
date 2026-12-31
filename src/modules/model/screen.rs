//! The new Model's screen (hidden until it takes the old one's place, docs/status/tasks.md). `keys` names what it can
//! do, `run` does it, `hold` is what goes on under the mouse, and `bars` and `docks` draw what stands around the view.
use crate::{
    gfx::gfx3d::{GizmoMode, transform::Orient},
    modules::{
        OpenAs, Tab, TabCtx, UndoNext,
        model::{
            act::{
                self,
                transform::{Falloff, Pivot},
            },
            doc::{
                Doc,
                work::{Mode, Selection, Work},
            },
        },
    },
    project::{
        auto_export::ForgeFile,
        entries::{Entries, Loaded},
    },
    theme,
    ui::{actions, key_list::KeyList},
};
use eframe::egui::{self, Pos2};
use glam::{Vec2, Vec3};
use std::{collections::HashMap, path::Path};

mod aim;
mod bars;
mod docks;
mod export;
mod flat;
mod held;
mod hold;
mod import;
pub mod keys;
mod materials;
mod paintings;
mod run;
mod scene;
mod select;
mod snap;
mod steps;
mod texture;
mod view;

/// What is worked on, as picked in the bar.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
enum Area {
    #[default]
    Model,
    /// The map of the mesh beside the 3D view.
    Uv,
    /// The pictures of the materials, on the model and flat.
    Texture,
}
/// The action done last.
struct Last {
    action: act::Action,
    /// As it was before the panel changed its settings.
    first: act::Action,
    /// The revision it left.
    left: u64,
}
/// What a click or a drag in the view does.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Tool {
    #[default]
    Select,
    Cursor,
    /// Shows handles to drag.
    Handles(GizmoMode),
}

/// What the bar and the wheel set for the tools.
#[derive(Clone, Copy)]
struct Settings {
    orient: Orient,
    pivot: Pivot,
    snap: bool,
    snap_to: snap::Snap,
    soft: bool,
    falloff: Falloff,
    cursor: Vec3,
    /// How far the selecting brush reaches, in points of the view.
    brush: f32,
}
impl Default for Settings {
    fn default() -> Settings {
        Settings {
            orient: Default::default(),
            pivot: Default::default(),
            snap: false,
            snap_to: Default::default(),
            soft: false,
            falloff: Default::default(),
            cursor: Vec3::ZERO,
            brush: 24.0,
        }
    }
}

/// What the bottom line says about the scene, and the scene and selection that it was counted in.
type Counted = (u64, Selection, Vec<bars::Fact>);

pub struct Modelling {
    work: Work,
    /// Tells the scene that is open from any other, for what comes back from Paint.
    link: u64,
    view: view::View,
    tool: Tool,
    held: Option<hold::Holding>,
    /// The action done last, and the state that it left behind: only from there its settings can still be changed.
    last: Option<Last>,
    set: Settings,
    /// A menu that a key opened, and where.
    asked: Option<(run::Menu, Pos2)>,
    /// Why the last thing asked for did nothing, or what to know about how it was done.
    refused: Option<act::Refusal>,
    no_panels: bool,
    list: docks::List,
    counted: Option<Counted>,
    /// The material of the mesh that the panel shows, by its place.
    slot: usize,
    stand: std::cell::Cell<Option<hold::Stand>>,
    /// Where the mouse is, in the view.
    mouse: Vec2,
    /// The press that ended what was held is still down, so that its release is no click.
    spent_press: bool,
    /// The view still has to turn to the scene, once its size is known.
    to_frame: bool,
    area: Area,
    flat: flat::Flat,
    texture: texture::Texturing,
    /// Where the mouse is on the UV map.
    flat_mouse: Vec2,
    exporting: export::Exporting,
    importing: import::Importing,
}

pub fn new(gpu: &crate::gpu::Gpu, rs: &eframe::egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(Modelling {
        work: Work::default(),
        link: crate::modules::model::doc::stamp(),
        view: view::View::new(gpu, rs),
        tool: Tool::Select,
        held: None,
        last: None,
        set: Settings::default(),
        asked: None,
        refused: None,
        no_panels: false,
        list: docks::List::default(),
        counted: None,
        slot: 0,
        stand: Default::default(),
        mouse: Vec2::ZERO,
        spent_press: false,
        to_frame: true,
        area: Area::default(),
        flat: Default::default(),
        texture: Default::default(),
        flat_mouse: Vec2::ZERO,
        exporting: Default::default(),
        importing: Default::default(),
    })
}

impl Modelling {
    fn mode(&self) -> Mode {
        self.work.selection().mode()
    }
    fn show(&mut self, doc: Doc, paintings: paintings::Paintings) {
        self.view.paintings = paintings;
        self.held = None;
        self.last = None;
        self.asked = None;
        self.list = docks::List::default();
        self.counted = None;
        self.flat.forget();
        self.texture.forget();
        self.stand.set(None);
        self.work = Work::new(doc);
        self.link = crate::modules::model::doc::stamp();
        // These were for the scene that was here.
        self.importing = Default::default();
        self.exporting = Default::default();
        self.to_frame = true;
    }
}

impl Tab for Modelling {
    fn id(&self) -> &'static str {
        keys::TAB
    }
    fn while_hidden(&mut self, _ctx: &egui::Context) {
        self.take_painted();
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.take_pictures();
        self.take_decal();
        self.take_painted();
        self.take_imports();
        self.view.paintings.shows = self.shown_maps();
        self.view.paintings.follow(self.work.doc());
        self.bar(ui);
        self.strip(ui);
        self.status(ui);
        self.docks(ui);
        let rect = ui.available_rect_before_wrap();
        let rect = self.flat_ui(ui, rect);
        self.view_ui(ui, rect);
        if self.work.doc().objects().is_empty() && self.held.is_none() {
            let key = keys::BOTH.label("add");
            let how = if key.is_empty() { key } else { format!("{key} adds one where the mouse is") };
            if theme::empty_state(ui, rect, "Nothing here yet", &how, &["Add object"]).is_some() {
                self.run_named("add");
            }
        }
        self.asked_menu(ui.ctx());
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn export_files(&mut self, for_game: bool, stem: &str, _cx: &mut TabCtx) -> Vec<ForgeFile> {
        stem.clone_into(&mut self.exporting.saved_as);
        if for_game { self.game_files(stem) } else { vec![] }
    }
    fn on_hide(&mut self, _ctx: &egui::Context) {
        self.give_up();
    }
    fn key_lists(&self, _ctx: &egui::Context) -> &'static [&'static KeyList] {
        // The keys of a drag are its own: X is an axis then, and does not delete.
        match self.mode() {
            _ if self.held.is_some() => keys::WHILE_HELD,
            _ if self.is_texturing() => keys::IN_TEXTURE,
            Mode::Edit if self.flat.has_keys() => keys::IN_FLAT,
            mode => keys::lists(mode),
        }
    }
    fn run(&mut self, action: &actions::Action, _cx: &mut TabCtx) {
        self.run_named(action.id);
    }
    fn undo_step(&mut self, redo: bool) -> bool {
        // What waits goes back one change at a time. Before its first it is kept, to be undone as a step that redo brings back.
        if self.waiting().is_some() {
            let done = self.step_placed(redo);
            if done || redo {
                return done;
            }
        }
        self.give_up();
        loop {
            let was = self.work.state().clone();
            if !self.work.step(redo) {
                return false;
            }
            // Strokes are kept for fewer steps than the scene: one that is gone would be an undo that does nothing.
            if was.selection != *self.work.selection() || !self.view.paintings.is_lost(&was.doc, self.work.doc()) {
                return true;
            }
        }
    }
    fn undo_next(&self, redo: bool) -> UndoNext {
        if let Some((name, _)) = self.waiting() {
            let can = !redo || self.can_redo_placed();
            return if can { UndoNext::Step(name.to_owned()) } else { UndoNext::Nothing };
        }
        self.work.next_step(redo).map_or(UndoNext::Nothing, |name| UndoNext::Step(name.to_owned()))
    }
    fn revision(&self) -> Option<u64> {
        let kept = self.work.revision();
        Some(self.waiting().map_or(kept, |(_, mark)| mark ^ kept))
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let mut out = Entries::new();
        self.work.doc().save(&mut out);
        let mut out = out.into_vec();
        let pictures = self.view.paintings.save(self.work.doc());
        match &mut cx.shared.autosave.later {
            Some(later) => later.push(pictures),
            None => out.extend(pictures()),
        }
        out
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let from = Loaded(entries);
        if let Some(doc) = Doc::load(&from) {
            let paintings = paintings::Paintings::load(&doc, &from);
            self.show(doc, paintings);
        }
    }
    /// A model that is dropped here is added to the scene. Anywhere else the old Model opens it.
    fn open(&mut self, path: &Path, how: OpenAs, _cx: &mut TabCtx) -> bool {
        how == OpenAs::Here && self.import(path)
    }
    fn picture_area(&self) -> Option<egui::Rect> {
        Some(self.view.rect)
    }
    fn example(&mut self, cx: &mut TabCtx) {
        self.test_scenario(cx);
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.show(example(), Default::default());
        self.run_named("all");
        // Edit mode has the most to show: its tools, and the modifier over the mesh.
        self.set_mode(Mode::Edit);
        self.list.opened = self.work.selection().active().map(|id| (id, 0));
    }
}

/// A crate with a barrel beside it, for tests and pictures.
fn example() -> Doc {
    use crate::{
        gfx::gfx3d::mesh::{modify::BevelOn, shapes::Shape},
        modules::model::doc::{
            Place,
            steps::{Modifier, Step},
        },
    };
    let mut doc = Doc::default();
    let place = |x: f32, y: f32| Place { at: [x, y, 0.0], ..Default::default() };
    let wood = doc.add_material("Wood");
    if let Some(m) = doc.material_mut(wood) {
        m.colour = [0.55, 0.36, 0.2];
    }
    doc.add_sheet(wood, [512, 512]);
    doc.add_mesh("Crate", Shape::Cube { size: 1.0 }.mesh(), vec![wood], None, place(-0.8, 0.5));
    let barrel = Shape::Cylinder { radius: 0.4, height: 1.1, sides: 24, filled: true };
    let barrel = doc.add_mesh("Barrel", barrel.mesh(), vec![wood], None, place(0.6, 0.55));
    let round = Modifier::Bevel { width: 0.03, segments: 2, shape: 0.5, clamp: true, on: BevelOn::Angle(0.6) };
    if let Some(o) = doc.object_mut(barrel) {
        o.steps = vec![Step::new(round)];
    }
    doc
}

/// The colour of an axis in the 2D parts of the screen.
fn axis_ink(axis: usize) -> egui::Color32 {
    crate::gfx::gfx3d::gizmo::axis_color(axis)
}
/// A text in the view, over the picture.
fn view_text(painter: &egui::Painter, at: Pos2, text: &str, ink: egui::Color32) {
    painter.text(at, egui::Align2::LEFT_TOP, text, egui::FontId::proportional(theme::text::SMALL), ink);
}
