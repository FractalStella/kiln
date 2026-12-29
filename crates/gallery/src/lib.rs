//! Every control Kiln has on one page, in every state, to look at and try: the gallery.
//!
//! - **Add a new control here too.** `tests/nothing_missing.rs` fails until it is.
//! - `cargo run -p kiln_gallery --example gallery` opens it in a window of its own.
//! - Kiln opens it only in beta versions; stable ones have no way to it. The window of Kiln decides that, not this folder.
//! - The tests in `tests/every_control.rs` draw this page, so what is here is also checked: names, text that is cut off,
//!   things that move under the pointer.
mod lists;
mod messages;
mod pick;
mod press;
mod set;

use egui::{Id, ScrollArea, Ui, UiBuilder, vec2};
use kiln_controls::list::view::ListMode;
use kiln_controls::*;
use kiln_look::Density;
use kiln_look::colours::*;
use kiln_look::sizes::gap;

/// The least width of a column of the page.
const COLUMN: f32 = 300.0;

/// The page's own copy of everything its controls set.
pub struct Gallery {
    pub density: Density,
    pub clicks: usize,
    pub on: bool,
    pub grid: bool,
    pub size: f32,
    pub angle: f32,
    pub part: f32,
    pub count: u32,
    pub place: [f32; 3],
    pub name: String,
    pub search: String,
    pub notes: String,
    pub secret: String,
    pub mode: usize,
    pub blend: usize,
    pub paint: [u8; 3],
    pub glass: [u8; 4],
    pub nothing: Option<[u8; 3]>,
    pub due: String,
    pub tile: usize,
    pub layers: Vec<(String, bool, bool)>,
    pub layer: usize,
    pub tab: usize,
    pub list: ListMode,
    pub dialog: bool,
    pub delete: bool,
    pub window: bool,
    pub answers: bool,
    pub menu_at: Option<egui::Pos2>,
    pub spaces: [u32; 3],
    pub swatches: Vec<[u8; 3]>,
    pub renaming: Option<usize>,
    pub words: String,
    pub locked: bool,
    pub card: bool,
}

impl Default for Gallery {
    fn default() -> Self {
        let layer = |name: &str| (name.to_owned(), true, false);
        Gallery {
            density: Density::Comfortable,
            clicks: 0,
            on: true,
            grid: false,
            size: 24.0,
            angle: -30.0,
            part: 0.35,
            count: 12,
            place: [1.5, -20.25, 300.0],
            name: "Forest".into(),
            search: "oak".into(),
            notes: "Two lines\nof notes".into(),
            secret: "secret".into(),
            mode: 0,
            blend: 1,
            paint: [214, 60, 52],
            glass: [70, 160, 180, 120],
            nothing: None,
            due: "2026-12-24".into(),
            tile: 0,
            layers: ["Sky", "Trees", "A layer whose name is far too long for its row"].map(layer).into(),
            layer: 1,
            tab: 0,
            list: ListMode::Tiles,
            dialog: false,
            delete: false,
            window: false,
            answers: false,
            menu_at: None,
            spaces: [4, 8, 12],
            swatches: vec![[214, 60, 52], [100, 170, 90], [80, 120, 210], [240, 200, 80]],
            renaming: None,
            words: String::new(),
            locked: true,
            card: true,
        }
    }
}

impl Gallery {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, DOCK);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| self.columns(ui));
        });
        self.windows(ui);
    }

    /// The parts of the page in as many columns as fit, each part in the column that is shortest so far.
    fn columns(&mut self, ui: &mut Ui) {
        let parts: [fn(&mut Gallery, &mut Ui); 5] = [Self::press, Self::set, Self::pick, Self::lists, Self::messages];
        let count = ((ui.available_width() / COLUMN) as usize).clamp(1, parts.len());
        let width = (ui.available_width() - gap::XXL * (count - 1) as f32) / count as f32;
        let start = ui.cursor().min;
        let mut ends = vec![start.y; count];
        for (i, part) in parts.into_iter().enumerate() {
            let shortest = (0..count).min_by(|a, b| ends[*a].total_cmp(&ends[*b])).unwrap_or(0);
            let left = start.x + shortest as f32 * (width + gap::XXL);
            let place = egui::Rect::from_min_size(egui::pos2(left, ends[shortest]), vec2(width, 0.0));
            let mut column = ui.new_child(UiBuilder::new().max_rect(place).id_salt(i));
            part(self, &mut column);
            ends[shortest] = column.min_rect().bottom() + gap::L;
        }
        let bottom = ends.into_iter().fold(start.y, f32::max);
        ui.advance_cursor_after_rect(egui::Rect::from_min_max(start, egui::pos2(start.x, bottom)));
    }

    /// What floats over the page.
    fn windows(&mut self, ui: &mut Ui) {
        let (ctx, clicks) = (ui.ctx().clone(), self.clicks);
        if self.dialog && !dialog::ask_text(&ctx, "Rename the canvas", &mut self.name, "Forest", "Rename").waiting() {
            self.dialog = false;
        }
        let question = "Delete “Forest”? This cannot be undone.";
        if self.delete && !dialog::confirm(&ctx, "Delete a canvas", question, "Delete").waiting() {
            self.delete = false;
        }
        if self.answers {
            let ask = Dialog::new("Save before closing?").main("Save").other("Do not save", "The changes are lost");
            self.answers = ask.show(&ctx, |ui, _| drop(ui.label("“Forest” has changes."))).waiting();
        }
        if let Some(at) = self.menu_at {
            let menu = menu::at_point(&ctx, Id::unique("gallery_menu"), at, "Add", |ui| self.menu(ui));
            if menu::leaves(&ctx, menu.response.rect) || self.clicks != clicks {
                self.menu_at = None;
            }
        }
        let mut open = self.window;
        if open {
            Window::new("A window").open(&mut open).default_size([320.0, 200.0]).show(&ctx, |ui| {
                Slider::new(&mut self.part, 0.0..=1.0, "Strength").percent().show(ui);
                window::footer_block(ui, |ui| {
                    ui.label("Applies to every layer.");
                    window::footer(ui, |ui| Button::main("Apply").show(ui));
                });
            });
        }
        self.window = open;
    }
}
