//! The gallery in a window of its own: `cargo run -p kiln_gallery --example gallery`.
use eframe::egui;
use kiln_gallery::{Gallery, Page};
use kiln_project::project::Project;
use kiln_window::KilnWindow;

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
        // `-- panels`, `-- work`, `-- nodes`, `-- code` and `-- window` open it there.
        let word = std::env::args().nth(1).unwrap_or_default();
        let folder = std::env::temp_dir().join("Kiln gallery");
        std::fs::create_dir_all(&folder)?;
        // All of Kiln's window, with modules that do nothing. What it remembers stays in that folder.
        if word == "kiln" {
            return Ok(Box::new(App::Kiln(Box::new(kiln_gallery::pretend::start(&cc.egui_ctx, &folder.join("kiln"), Default::default())))));
        }
        let mut gallery = Gallery::on(match word.as_str() {
            "panels" => Page::Panels,
            "work" | "nodes" => Page::Work,
            "code" => Page::Code,
            "window" => Page::Window,
            _ => Page::Controls,
        });
        if word == "nodes" {
            gallery.work.show_nodes();
        }
        // A project to save into, which stays there for the next time.
        gallery.window.files.project = Project::open(&folder).or_else(|_| Project::create(&folder, "Kiln gallery")).ok();
        Ok(Box::new(App::Gallery(Box::new(gallery))))
    };
    eframe::run_native("Kiln controls", options, Box::new(start))
}
