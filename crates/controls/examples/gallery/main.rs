//! A small window with every control in every state: `cargo run -p kiln_controls --example gallery`.
mod page;

use eframe::egui;

struct Gallery(page::Page);

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }
}

fn main() -> eframe::Result {
    let window = egui::ViewportBuilder::default().with_inner_size([1360.0, 900.0]);
    let options = eframe::NativeOptions { viewport: window, ..Default::default() };
    let start = |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        kiln_look::apply(&cc.egui_ctx);
        Ok(Box::new(Gallery(page::Page::default())))
    };
    eframe::run_native("Kiln controls", options, Box::new(start))
}
