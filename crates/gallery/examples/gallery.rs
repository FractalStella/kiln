//! The gallery in a window of its own: `cargo run -p kiln_gallery --example gallery`.
use eframe::egui;
use kiln_gallery::pretend::{DrawHome, Pretended, start as start_kiln};
use kiln_gallery::{Gallery, Page};
use kiln_home::Home;
use kiln_project::project::Project;
use kiln_settings::folders::Folders;
use kiln_window::KilnWindow;
use std::cell::RefCell;
use std::rc::Rc;

/// The graphics card of the window, which is given in the same way as in Kiln.
#[path = "../../kiln/src/card.rs"]
mod card;

/// The gallery, or all of Kiln's window with pretended modules in it.
enum App {
    Gallery(Box<Gallery>),
    Kiln(Box<KilnWindow>),
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        match self {
            App::Gallery(gallery) => gallery.show(ui),
            App::Kiln(window) => window.show(ui),
        }
    }
}

fn main() -> eframe::Result {
    let window = egui::ViewportBuilder::default().with_inner_size([1360.0, 900.0]);
    let options = eframe::NativeOptions { viewport: window, ..Default::default() };
    let start = |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        kiln_look::apply(&cc.egui_ctx);
        if let Some(state) = &cc.wgpu_render_state {
            card::give(&cc.egui_ctx, state);
        }
        // `-- panels`, `-- work`, `-- board`, `-- code`, `-- window` and `-- paint` open it there.
        let word = std::env::args().nth(1).unwrap_or_default();
        let folder = std::env::temp_dir().join("Kiln gallery");
        std::fs::create_dir_all(&folder)?;
        // All of Kiln's window, with modules that do nothing. What it remembers stays in that folder.
        if word == "kiln" {
            let folder = folder.join("kiln");
            let home = Rc::new(RefCell::new(Home::open(Folders::inside(&folder), semver::Version::new(1, 0, 0)).0));
            let (same, third, fourth) = (home.clone(), home.clone(), home.clone());
            let draw: DrawHome = Box::new(move |ui, kinds, kiln| home.borrow_mut().show(ui, kinds, |_| {}, kiln));
            let pretended = Pretended {
                home: Some(draw),
                go_on: Some(Box::new(move |ctx, kiln| same.borrow_mut().go_on(ctx, kiln))),
                set_up: Some(Box::new(move |project| third.borrow_mut().set_up(project))),
                make_project: Some(Box::new(move |kind| fourth.borrow_mut().new_project_for(kind))),
                ..Pretended::default()
            };
            return Ok(Box::new(App::Kiln(Box::new(start_kiln(&cc.egui_ctx, &folder, pretended)))));
        }
        let mut gallery = Gallery::on(match word.as_str() {
            "panels" => Page::Panels,
            "work" => Page::Work,
            "board" => Page::Board,
            "code" => Page::Code,
            "window" => Page::Window,
            "paint" => Page::Paint,
            _ => Page::Controls,
        });
        // A project to save into, which stays there for the next time.
        gallery.window.files.project = Project::open(&folder).or_else(|_| Project::create(&folder, "Kiln gallery")).ok();
        Ok(Box::new(App::Gallery(Box::new(gallery))))
    };
    eframe::run_native("Kiln controls", options, Box::new(start))
}
