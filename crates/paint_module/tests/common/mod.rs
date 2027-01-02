//! Kiln's window with the real Paint in it, in folders of its own, and used as a user does.
#![allow(dead_code)] // Each file of tests uses only some of it.
pub mod by_name;
pub mod canvas;
#[path = "../../../controls/tests/common/mod.rs"]
pub mod controls;
pub mod layers;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Ui, Vec2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_layers::{Area, Kind as LayerKind, Layers, Made};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint::Drawing;
use kiln_paint::file::{self, EXTENSION, Saved};
use kiln_paint_module::PAINT;
use kiln_project::project::Project;
use kiln_settings::folders::Folders;
use kiln_window::{KilnWindow, Kind, OpenProject, Program, Request, Requests};
use semver::Version;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub const LARGE: Vec2 = vec2(1400.0, 900.0);
pub const VERSION: Version = Version::new(1, 0, 0);

struct OnlyPaint;

impl Program for OnlyPaint {
    fn version(&self) -> Version {
        VERSION
    }
    fn kinds(&self) -> &[&'static Kind] {
        static KINDS: &[&Kind] = &[&PAINT];
        KINDS
    }
    fn home(&mut self, _: &mut Ui, _: &mut Requests) {}
}

pub struct Kiln {
    pub harness: Harness<'static, Option<KilnWindow>>,
    pub moss: PathBuf,
    /// The folder of everything. It goes with this.
    pub at: TempDir,
}

/// Kiln with a project open in which these drawings are.
pub fn with_drawings(drawings: &[(&str, &Drawing)]) -> Kiln {
    let at = tempfile::tempdir().unwrap();
    let moss = at.path().join("Moss");
    fs::create_dir_all(moss.join("source/art")).unwrap();
    Project::create(&moss, "Moss").unwrap();
    for (name, drawing) in drawings {
        write(&moss.join("source/art").join(name).with_extension(EXTENSION), drawing);
    }
    let folder = at.path().join("kiln");
    let harness = Harness::builder().with_size(LARGE).with_step_dt(0.05).with_context_setup(kiln_look::apply).build_ui_state(
        move |ui, window: &mut Option<KilnWindow>| {
            window.get_or_insert_with(|| KilnWindow::start(ui.ctx(), Folders::inside(&folder), Box::new(OnlyPaint))).show(ui);
        },
        None,
    );
    let mut kiln = Kiln { harness, moss, at };
    kiln.step();
    kiln.open_project();
    kiln
}

impl Kiln {
    pub fn window(&mut self) -> &mut KilnWindow {
        self.harness.state_mut().as_mut().unwrap()
    }
    pub fn project(&mut self) -> &mut OpenProject {
        self.window().open.as_mut().expect("a project is open")
    }
    pub fn step(&mut self) {
        self.harness.run_steps(4);
    }
    /// Waits for what a thread does.
    pub fn until(&mut self, what: &str, is_so: impl Fn(&KilnWindow) -> bool) {
        let since = Instant::now();
        while !is_so(self.harness.state().as_ref().unwrap()) {
            assert!(since.elapsed() < Duration::from_secs(20), "it never came: {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.harness.step();
        }
        self.step();
    }
    pub fn ask(&mut self, request: Request) {
        let ctx = self.harness.ctx.clone();
        self.window().do_it(request, &ctx);
        self.step();
    }
    pub fn open_project(&mut self) {
        let moss = self.moss.clone();
        self.ask(Request::Project(Some(moss)));
        self.until("the project", |kiln| kiln.open.is_some());
    }
    /// Closes the project and opens it again.
    pub fn again(&mut self) {
        self.ask(Request::Project(None));
        assert!(self.window().open.is_none(), "it closes without a question");
        self.open_project();
    }
    pub fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.step();
    }
    pub fn ctrl(&mut self, key: Key) {
        self.key(Modifiers::COMMAND | Modifiers::CTRL, key);
    }
    pub fn click_button(&mut self, name: &str) {
        self.harness.get_by_role_and_label(Role::Button, name).click();
        self.step();
    }
    pub fn shows(&self, name: &str) -> bool {
        self.harness.query_all_by_label(name).next().is_some()
    }
    /// Types over what is in a field.
    pub fn fill_in(&mut self, field: &str, words: &str) {
        let field = self.harness.get_by_role_and_label(Role::TextInput, field);
        field.focus();
        field.type_text(words);
        self.step();
    }
    pub fn save(&mut self) {
        self.ctrl(Key::S);
        self.until("it to be saved", |kiln| kiln.open.as_ref().is_some_and(|open| !open.has_unsaved() && !open.is_saving()));
    }
    /// What Kiln said, the newest first.
    pub fn said(&mut self) -> Vec<String> {
        self.window().messages.list().iter().map(|message| message.words.clone()).collect()
    }
    pub fn art(&self, name: &str) -> PathBuf {
        self.moss.join("source/art").join(name).with_extension(EXTENSION)
    }
    pub fn document(&mut self, name: &str) -> Id {
        let file = self.art(name);
        self.project().in_file(&file).unwrap_or_else(|| panic!("{name} is not on the big canvas"))
    }
    pub fn is_open(&mut self, name: &str) -> bool {
        let id = self.document(name);
        self.project().documents[&id].is_open()
    }
    /// Goes into the first canvas of a drawing, and waits until its pixels are there.
    pub fn go_into(&mut self, name: &str) -> Place {
        let file = self.art(name);
        self.ask(Request::Open(file.clone()));
        self.until("the drawing", |kiln| {
            let open = kiln.open.as_ref().and_then(|open| Some(open.documents[&open.in_file(&file)?].is_open()));
            open == Some(true)
        });
        self.window().views[0].board.open().expect("the user is in a canvas")
    }
    /// The names of the files with drawings, in the order of the alphabet.
    pub fn files(&self) -> Vec<String> {
        let all = fs::read_dir(self.moss.join("source/art")).unwrap();
        let mut all: Vec<String> = all.map(|file| file.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned()).collect();
        all.sort();
        all
    }
}

/// Writes a drawing as Kiln does.
pub fn write(path: &Path, drawing: &Drawing) {
    file::save(path, drawing, &Saved::default(), &VERSION).unwrap();
}

/// Reads one again, without a mistake in it.
pub fn read(path: &Path) -> Drawing {
    let read = file::open(path, &Saved::default()).unwrap();
    assert!(read.wrongs.is_empty() && read.mended.is_empty() && read.kept.is_empty());
    read.drawing
}

/// Every pixel of every layer of a canvas.
pub fn pixels(layers: &Layers) -> Vec<Vec<[u8; 4]>> {
    let all = layers.list().iter().filter_map(|layer| match &layer.kind {
        LayerKind::Paint(pixels) => Some(pixels.read(Area::whole(layers.size()))),
        _ => None,
    });
    all.collect()
}

/// What a canvas looks like.
pub fn mixed(layers: &Layers) -> Vec<[u8; 4]> {
    layers.picture(&mut Made::default(), None).read(Area::whole(layers.size()))
}

/// A canvas with a white background and a pattern on the layer above it, other for every seed.
pub fn patterned(size: [u32; 2], seed: u8) -> Layers {
    let mut layers = Layers::blank(size, [255; 4]);
    let top = layers.list()[1].id;
    let all = (0..size[0] * size[1]).map(|n| [n as u8, (n / size[0]) as u8, seed, 255]).collect::<Vec<_>>();
    layers.get_mut(top).unwrap().paint().unwrap().write(Area::whole(size), &all);
    layers
}

/// The only canvas of a drawing, as it is in Kiln now.
pub fn now(kiln: &KilnWindow, name: &str) -> Option<Layers> {
    let open = kiln.open.as_ref()?;
    let id = *open.documents.iter().find(|(_, document)| document.file.file_stem().is_some_and(|stem| stem == name))?.0;
    let board = open.boards.get(&id)?;
    let copy = open.modules.peek("paint", |module| module.copy(id))?;
    let entries = (PAINT.files?.write)(&copy, board).ok()?;
    let saved = Saved::default();
    file::from_entries(entries, Some(id), &saved).ok()?.drawing.canvases.into_values().next()
}
