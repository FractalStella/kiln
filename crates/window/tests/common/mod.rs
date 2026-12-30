//! Kiln's window with the pretended modules of the gallery, in folders of its own, and used as a user does.
#![allow(dead_code, unused_imports)]
#[path = "../../../controls/tests/common/mod.rs"]
mod controls;
pub mod pretend;
pub use controls::seen;

use egui::accesskit::Role;
use egui::{Context, Event, Key, Modifiers, Rect, Vec2, ViewportId, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_project::project::Project;
use kiln_saving::choose::answer_with;
use kiln_window::{KilnWindow, Request};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub const LARGE: Vec2 = vec2(1400.0, 800.0);

/// The events for the other windows, by the title they begin with, and the titles of those that were drawn.
#[derive(Default)]
pub struct Others {
    pub events: Vec<(String, Vec<Event>)>,
    pub drawn: Vec<String>,
    /// The windows whose panels let a wallpaper through, by their titles. Kiln's own has none.
    pub see_through: Vec<String>,
    pub close: Option<String>,
}

pub struct Kiln {
    pub harness: Harness<'static, Option<KilnWindow>>,
    /// What the system's window for files answers.
    pub files: Arc<Mutex<Vec<PathBuf>>>,
    pub others: Rc<RefCell<Others>>,
    pub wallpapers: Arc<Mutex<pretend::Wallpapers>>,
}

/// Starts Kiln with what it keeps in `folder`.
pub fn start(folder: &Path, size: Vec2) -> Kiln {
    start_with(folder, size, |wallpapers| pretend::Pretended { wallpapers, ..Default::default() })
}

/// [`start`] with another program behind the window.
pub fn start_with(folder: &Path, size: Vec2, program: impl Fn(Arc<Mutex<pretend::Wallpapers>>) -> pretend::Pretended + 'static) -> Kiln {
    let (files, others) = (Arc::new(Mutex::new(vec![])), Rc::new(RefCell::new(Others::default())));
    draw_others(others.clone());
    let (answers, folder) = (files.clone(), folder.to_owned());
    let wallpapers = Arc::new(Mutex::new(pretend::Wallpapers::default()));
    let (theirs, seen) = (wallpapers.clone(), others.clone());
    let mut harness = Harness::builder().with_size(size).with_step_dt(0.05).with_context_setup(kiln_look::apply).build_ui_state(
        move |ui, window: &mut Option<KilnWindow>| {
            let begin = || {
                let answers = answers.clone();
                answer_with(ui.ctx(), move |_| std::mem::take(&mut *answers.lock().unwrap()));
                ui.ctx().set_embed_viewports(false);
                pretend::start(ui.ctx(), &folder, program(theirs.clone()))
            };
            window.get_or_insert_with(begin).show(ui);
            if !ui.visuals().panel_fill.is_opaque() {
                seen.borrow_mut().see_through.push(String::new());
            }
        },
        None,
    );
    harness.run_steps(4);
    Kiln { harness, files, others, wallpapers }
}

/// Draws the windows of modules, as the system would: each with a screen and events of its own.
fn draw_others(others: Rc<RefCell<Others>>) {
    Context::set_immediate_viewport_renderer(move |ctx, mut window| {
        let title = window.builder.title.clone().unwrap_or_default();
        let mut input = egui::RawInput {
            viewport_id: window.ids.this,
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 700.0))),
            time: Some(ctx.input(|i| i.time)),
            ..Default::default()
        };
        {
            let mut others = others.borrow_mut();
            others.drawn.push(title.clone());
            if let Some(at) = others.events.iter().position(|(name, _)| title.starts_with(name)) {
                input.events = others.events.remove(at).1;
            }
            let mut events = vec![];
            if others.close.take_if(|name| title.starts_with(&**name)).is_some() {
                events.push(egui::ViewportEvent::Close);
            }
            input.viewports = [(window.ids.this, egui::ViewportInfo { parent: Some(window.ids.parent), events, ..Default::default() })]
                .into_iter()
                .collect();
        }
        let mut out = ctx.run_ui(input, |ui| {
            (window.viewport_ui_cb)(ui);
            if !ui.visuals().panel_fill.is_opaque() {
                others.borrow_mut().see_through.push(title.clone());
            }
        });
        out.textures_delta.clear();
    });
}

impl Kiln {
    pub fn window(&mut self) -> &mut KilnWindow {
        self.harness.state_mut().as_mut().unwrap()
    }
    pub fn step(&mut self) {
        self.harness.run_steps(4);
    }
    /// Presses keys in Kiln's window.
    pub fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.step();
    }
    pub fn ctrl(&mut self, key: Key) {
        self.key(Modifiers::COMMAND | Modifiers::CTRL, key);
    }
    /// Presses keys in the window of a module.
    pub fn key_in(&mut self, title: &str, modifiers: Modifiers, key: Key) {
        let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        self.others.borrow_mut().events.push((title.into(), vec![event(true), event(false)]));
        self.step();
    }
    /// Clicks the control with this name.
    pub fn click(&mut self, name: &str) {
        self.harness.get_by_label(name).click();
        self.step();
    }
    pub fn click_button(&mut self, name: &str) {
        self.harness.get_by_role_and_label(Role::Button, name).click();
        self.step();
    }
    pub fn shows(&self, name: &str) -> bool {
        self.harness.query_all_by_label(name).next().is_some()
    }
    pub fn shows_part(&self, name: &str) -> bool {
        self.harness.query_all_by_label_contains(name).next().is_some()
    }
    /// Waits for what a thread does.
    pub fn until(&mut self, what: &str, is_so: impl Fn(&KilnWindow) -> bool) {
        let since = Instant::now();
        while !is_so(self.harness.state().as_ref().unwrap()) {
            assert!(since.elapsed() < Duration::from_secs(10), "it never came: {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.harness.step();
        }
        self.step();
    }
    /// The names of what is open, with a * after those that are not saved.
    pub fn open(&mut self) -> Vec<String> {
        let mark = |unsaved| if unsaved { "*" } else { "" };
        self.window().open.all().iter().map(|opened| opened.name() + mark(opened.is_unsaved())).collect()
    }
    /// The name of what is in Kiln's window.
    pub fn front(&mut self) -> String {
        self.window().open.shown().map_or("Home".into(), |opened| opened.name())
    }
    /// What Kiln said last.
    pub fn said(&mut self) -> String {
        self.window().messages.list().first().map(|message| message.words.clone()).unwrap_or_default()
    }
    /// Whether Kiln closed itself.
    pub fn is_closed(&self) -> bool {
        self.harness.output().viewport_output.get(&ViewportId::ROOT).is_some_and(|out| out.commands.contains(&egui::ViewportCommand::Close))
    }
    /// The system asks Kiln's window to close.
    pub fn ask_to_close(&mut self) {
        let view = self.harness.input_mut().viewports.entry(ViewportId::ROOT).or_default();
        view.events.push(egui::ViewportEvent::Close);
        self.harness.step();
    }
    /// Opens a module from Home.
    pub fn go(&mut self, kind: &str) {
        self.key(Modifiers::ALT, Key::Home);
        self.click(&format!("Open {kind}"));
    }
}

/// Writes a drawing with so many strokes.
pub fn drawing(file: &Path, strokes: usize) {
    let mut entries = kiln_documents::entries::Entries::default();
    entries.add_json("strokes.json", &vec!["line"; strokes]).unwrap();
    let document = kiln_documents::document::Document { kind: "draw".into(), kiln_version: "1.0.0".parse().unwrap(), entries };
    kiln_documents::document::save(file, &document).unwrap();
}

/// How many strokes a drawing has.
pub fn strokes(file: &Path) -> usize {
    let opened = kiln_documents::document::open(file).unwrap();
    opened.document.entries.json::<Vec<String>>("strokes.json").unwrap().unwrap().len()
}

/// A folder with a project `Moss` in it.
pub fn project(folder: &Path, name: &str) -> PathBuf {
    let place = folder.join(name);
    fs::create_dir_all(&place).unwrap();
    Project::create(&place, name).unwrap();
    place
}
