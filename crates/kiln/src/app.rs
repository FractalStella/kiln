//! Kiln in its window: what eframe calls.
use crate::arguments::Arguments;
use crate::input::Shared;
use crate::place::{Follow, onto_a_screen};
use crate::program::Kiln;
use crate::timings::Timings;
use crate::updates::Installed;
use egui::{Context, RawInput, Rect, Ui, ViewportCommand, pos2, vec2};
use kiln_settings::folders::Folders;
use kiln_updates::update;
use kiln_window::{KilnWindow, Level, Request};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What went wrong before the window opened.
pub struct Trouble {
    pub words: &'static str,
    /// What the system said, for the page Messages.
    pub why: String,
}

/// Kiln while it runs.
pub struct App {
    window: KilnWindow,
    timings: Timings,
    place: Option<Follow>,
    input: Option<Shared>,
    /// The Kiln on the disk, until it is told that the window is open.
    installed: Option<update::Kiln>,
    /// Set when Kiln starts again after it closed.
    restarts: Arc<AtomicBool>,
    /// The number of the first frame. egui can draw one frame in several passes, and each calls [`App::show`].
    first: Option<u64>,
}

impl App {
    /// Starts everything that is in the window. `installed` is this Kiln on the disk, which new versions replace: it is told
    /// when the window is open, the sign that an update worked. A beta has a screen that a finished Kiln does not have.
    pub fn new(ctx: &Context, folders: Folders, arguments: &Arguments, is_beta: bool, installed: Option<Installed>) -> App {
        kiln_look::apply(ctx);
        let (program, trouble) = Kiln::new(ctx, &folders, is_beta, installed.clone());
        let mut window = KilnWindow::start(ctx, folders, Box::new(program));
        for (words, why) in trouble {
            window.fail(words, why);
        }
        for file in &arguments.files {
            // The window can be in another folder than the terminal.
            window.do_it(Request::Open(std::path::absolute(file).unwrap_or_else(|_| file.clone())), ctx);
        }
        if let Some(module) = &arguments.module {
            let screens = crate::modules::screens(is_beta).iter().map(|screen| screen.id);
            match crate::modules::all().iter().map(|kind| kind.id).chain(screens).find(|id| id == module) {
                Some(id) => window.do_it(Request::Show(id), ctx),
                None => window.say(Level::Warning, format!("There is no module {module}")),
            }
        }
        let installed = installed.map(|installed| installed.kiln);
        App { window, timings: Timings::default(), place: None, input: None, installed, restarts: Arc::default(), first: None }
    }

    /// Writes down where the window is.
    pub fn follows(mut self, place: Option<Follow>) -> App {
        self.place = place;
        self
    }

    /// Takes pens and drops from here.
    pub fn hears(mut self, input: Shared) -> App {
        self.input = Some(input);
        self
    }

    /// Says what went wrong before the window opened.
    pub fn tells(mut self, trouble: Option<Trouble>) -> App {
        if let Some(Trouble { words, why }) = trouble {
            self.window.fail(words, why);
        }
        self
    }

    /// Says here that the user wants Kiln to start again. It can only do that after its window closed.
    pub fn restarts(mut self, restarts: Arc<AtomicBool>) -> App {
        self.restarts = restarts;
        self
    }

    /// Kiln's window.
    pub fn window(&mut self) -> &mut KilnWindow {
        &mut self.window
    }

    /// Draws a frame. `took` is how long the last one took, in seconds.
    pub fn show(&mut self, ui: &mut Ui, took: Option<f32>) {
        let ctx = ui.ctx().clone();
        let failures = self.input.as_ref().map(|input| input.get().failures());
        for (window, failure) in failures.unwrap_or_default() {
            self.window.warn_in(window, failure.words, failure.why);
        }
        self.window.show(ui);
        self.restarts.store(self.window.restarts(), Ordering::Relaxed);
        self.timings.show(&ctx, took);
        if let Some(place) = &mut self.place {
            place.look(&ctx);
        }
        // The first frame is on the screen when the second one is drawn: the graphics card had no trouble with it.
        let frame = ctx.cumulative_frame_nr();
        if frame == *self.first.get_or_insert(frame) {
            ctx.request_repaint();
        } else if let Some(installed) = self.installed.take() {
            installed.started();
        }
    }

    /// Moves the window onto a screen when it opened beside all of them: the one it was on is gone.
    fn come_back(&self, ctx: &Context, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else { return };
        // Wayland does not say where a window is, and never opens one beside the screens.
        let Ok(at) = window.outer_position() else { return };
        let size = window.inner_size();
        let rect = |x: i32, y: i32, wide: u32, high: u32| Rect::from_min_size(pos2(x as f32, y as f32), vec2(wide as f32, high as f32));
        let screens = window.available_monitors().map(|screen| {
            let (at, size) = (screen.position(), screen.size());
            rect(at.x, at.y, size.width, size.height)
        });
        if let Some(better) = onto_a_screen(rect(at.x, at.y, size.width, size.height), &screens.collect::<Vec<_>>()) {
            let better = better / ctx.pixels_per_point();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(better.size()));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(better.min));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if self.first.is_none() {
            self.come_back(ui.ctx(), frame);
        }
        self.show(ui, frame.info().cpu_usage);
    }

    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        if let Some(input) = &self.input {
            input.get().feed(ctx, raw);
        }
    }
}
