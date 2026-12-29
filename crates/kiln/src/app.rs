//! Kiln in its window: what eframe calls.
use crate::arguments::Arguments;
use crate::place::Follow;
use crate::program::Kiln;
use crate::timings::Timings;
use crate::version;
use egui::{Context, Ui};
use kiln_settings::folders::Folders;
use kiln_updates::update;
use kiln_window::{KilnWindow, Level, Request};

/// Kiln while it runs.
pub struct App {
    window: KilnWindow,
    timings: Timings,
    place: Option<Follow>,
    /// The Kiln on the disk, until it is told that the window is open.
    installed: Option<update::Kiln>,
}

impl App {
    /// Starts everything that is in the window. `trouble` is what the user must know of the start itself.
    pub fn new(ctx: &Context, folders: Folders, arguments: &Arguments, place: Option<Follow>, trouble: Option<String>) -> App {
        kiln_look::apply(ctx);
        let mut window = KilnWindow::start(ctx, folders, Box::new(Kiln::new(version::is_beta())));
        for file in &arguments.files {
            // The window can be in another folder than the terminal.
            window.do_it(Request::Open(std::path::absolute(file).unwrap_or_else(|_| file.clone())), ctx);
        }
        if let Some(module) = &arguments.module {
            match crate::modules::all(version::is_beta()).iter().find(|kind| kind.id == module) {
                Some(kind) => window.do_it(Request::Show(kind.id), ctx),
                None => window.say(Level::Warning, format!("There is no module {module}")),
            }
        }
        if let Some(trouble) = trouble {
            window.say(Level::Warning, trouble);
        }
        App { window, timings: Timings::default(), place, installed: None }
    }

    /// Tells this Kiln on the disk when the window is open: the sign that an update worked.
    pub fn watched(mut self, installed: Option<update::Kiln>) -> App {
        self.installed = installed;
        self
    }

    /// Kiln's window.
    pub fn window(&mut self) -> &mut KilnWindow {
        &mut self.window
    }

    /// Draws a frame. `took` is how long the last one took, in seconds.
    pub fn show(&mut self, ui: &mut Ui, took: Option<f32>) {
        let ctx = ui.ctx().clone();
        self.window.show(ui);
        self.timings.show(&ctx, took);
        if let Some(place) = &mut self.place {
            place.look(&ctx);
        }
        // The first frame was drawn without trouble.
        if let Some(installed) = self.installed.take() {
            installed.started();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.show(ui, frame.info().cpu_usage);
    }
}
