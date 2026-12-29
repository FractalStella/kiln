//! The gallery in a window of its own: `cargo run -p kiln_gallery --example gallery`.
use eframe::egui;
use kiln_gallery::Gallery;

struct App(Gallery);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }
}

fn main() -> eframe::Result {
    let window = egui::ViewportBuilder::default().with_inner_size([1360.0, 900.0]);
    let options = eframe::NativeOptions { viewport: window, ..Default::default() };
    let start = |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        kiln_look::apply(&cc.egui_ctx);
        Ok(Box::new(App(Gallery::default())))
    };
    eframe::run_native("Kiln controls", options, Box::new(start))
}
