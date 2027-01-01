//! Every control Kiln has on one page, in every state, to look at and try, all the panels and bars on another, and
//! the work areas on a third, the big canvas on a fourth, the code editor on a fifth, what stands around every module on a
//! sixth, and a canvas to draw on, with Paint's brushes and layers, on a seventh: the gallery.
//!
//! - **Add a new control here too.** `tests/nothing_missing.rs` fails until it is, and for a new option as well.
//! - `cargo run -p kiln_gallery --example gallery` opens it in a window of its own.
//! - Kiln opens it too, in beta versions only: a stable one gives no way to it (`crates/kiln/src/modules.rs`).
//! - The tests in `tests/every_control.rs` draw this page, so what is here is also checked: names, text that is cut off,
//!   things that move under the pointer.
pub mod around;
pub mod board;
pub mod code;
mod lists;
mod messages;
pub mod paint;
pub mod panels;
mod pick;
mod press;
/// Pretended modules, which the tests of the window use too.
#[path = "../../window/tests/common/pretend.rs"]
pub mod pretend;
mod set;
pub mod work;

use around::WindowPage;
use board::BoardPage;
use code::CodePage;
use egui::output::OutputEvent;
use egui::{Id, Key, Modifiers, ScrollArea, Ui, UiBuilder, vec2};
use kiln_controls::list::view::ListMode;
use kiln_controls::*;
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use paint::PaintPage;
use panels::PanelsPage;
use std::collections::HashMap;
use work::WorkPage;

/// The least width of a column of the page.
const COLUMN: f32 = 300.0;

/// What the controls of the page set. Each has a value of its own, so none changes because of another.
pub struct Gallery {
    /// The numbers and the switches, by the name of their control.
    numbers: HashMap<&'static str, f32>,
    switches: HashMap<&'static str, bool>,
    choices: HashMap<&'static str, usize>,
    texts: HashMap<&'static str, String>,
    pub count: u32,
    pub place: [f32; 3],
    pub turn: [f32; 3],
    pub spaces: [u32; 3],
    pub paint: [u8; 3],
    pub glass: [u8; 4],
    pub tag: Option<[u8; 3]>,
    pub swatches: Vec<[u8; 3]>,
    pub layers: Vec<(String, bool, bool)>,
    pub renaming: Option<usize>,
    pub list: ListMode,
    /// What floats over the page now.
    pub open: Option<Opened>,
    /// The name of what was pressed last.
    pub pressed: String,
    pub page: Page,
    pub panels: PanelsPage,
    pub work: WorkPage,
    pub board: BoardPage,
    pub code: CodePage,
    pub window: WindowPage,
    pub canvas: PaintPage,
}

/// Undo and redo by their keys, which Kiln's window hears by itself: how many steps should be done then. `unkept` is whether
/// there is a change that is no step yet.
fn undo_by_keys(ui: &Ui, done: usize, unkept: bool) -> Option<usize> {
    if keyboard::is_taken(ui.ctx()) {
        return None;
    }
    let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
    if pressed(Key::Z) {
        return Some(if unkept { done } else { done.saturating_sub(1) });
    }
    pressed(Key::Y).then_some(done + 1)
}

/// The pages of the gallery.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Page {
    #[default]
    Controls,
    Panels,
    Work,
    Board,
    Code,
    Window,
    /// The canvas of Paint.
    Paint,
}

/// What can float over the page.
#[derive(Clone, Copy, PartialEq)]
pub enum Opened {
    Name,
    Delete,
    Answers,
    Window,
    MenuAt(egui::Pos2),
}

impl Default for Gallery {
    fn default() -> Self {
        let layer = |name: &str| (name.to_owned(), true, false);
        Gallery {
            numbers: HashMap::new(),
            switches: HashMap::new(),
            choices: HashMap::new(),
            texts: HashMap::new(),
            count: 12,
            place: [1.5, -20.25, 300.0],
            turn: [0.0, 45.0, 90.0],
            spaces: [4, 8, 12],
            paint: [214, 60, 52],
            glass: [70, 160, 180, 120],
            tag: None,
            swatches: vec![[214, 60, 52], [100, 170, 90], [80, 120, 210], [240, 200, 80]],
            layers: ["Sky", "Trees", "A layer whose name is far too long for its row"].map(layer).into(),
            renaming: None,
            list: ListMode::Tiles,
            open: None,
            pressed: String::new(),
            page: Page::default(),
            panels: PanelsPage::default(),
            work: WorkPage::default(),
            board: BoardPage::default(),
            code: CodePage::default(),
            window: WindowPage::default(),
            canvas: PaintPage::default(),
        }
    }
}

impl Gallery {
    /// The gallery opened on a page.
    pub fn on(page: Page) -> Self {
        Gallery { page, ..Self::default() }
    }

    /// The value of the number called `name`, `first` until it is changed.
    fn number(&mut self, name: &'static str, first: f32) -> &mut f32 {
        self.numbers.entry(name).or_insert(first)
    }

    /// Whether the switch called `name` is on.
    fn switch(&mut self, name: &'static str, first: bool) -> &mut bool {
        self.switches.entry(name).or_insert(first)
    }

    /// Which one of the list called `name` is chosen.
    fn choice(&mut self, name: &'static str, first: usize) -> &mut usize {
        self.choices.entry(name).or_insert(first)
    }

    /// The words in the field called `name`.
    pub fn text(&mut self, name: &'static str, first: &str) -> &mut String {
        self.texts.entry(name).or_insert_with(|| first.to_owned())
    }

    pub fn show(&mut self, ui: &mut Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, kiln_look::see_through::fill(ui.ctx(), DOCK));
        self.top(ui);
        match self.page {
            Page::Panels => return self.panels.show(ui),
            Page::Work => return self.work.show(ui),
            Page::Board => return self.board.show(ui),
            Page::Code => return self.code.show(ui),
            Page::Window => return self.window.show(ui),
            Page::Paint => return self.canvas.show(ui),
            Page::Controls => {}
        }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| self.columns(ui));
        });
        self.floating(ui);
        self.hear(ui);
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

    /// Which page shows, and what was pressed, so a button that has nothing to do shows that it works.
    fn top(&mut self, ui: &mut Ui) {
        egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| {
            let pages = [
                (Page::Controls, "Controls"),
                (Page::Panels, "Panels"),
                (Page::Work, "Work areas"),
                (Page::Board, "Big canvas"),
                (Page::Code, "Code"),
                (Page::Window, "Window"),
                (Page::Paint, "Paint"),
            ];
            choice::row(ui, &mut self.page, &pages.map(|(page, name)| choice::Choice::new(page, name)));
            if self.page != Page::Controls {
                return;
            }
            let words = if self.pressed.is_empty() {
                "Press something to see its name here.".into()
            } else {
                format!("Last pressed: {}", self.pressed)
            };
            ui.add(egui::Label::new(words).truncate());
        });
    }

    /// Keeps the name of what was pressed in this frame, for [`Self::top`] in the next one.
    fn hear(&mut self, ui: &Ui) {
        let clicked = |event: &OutputEvent| match event {
            OutputEvent::Clicked(info) => info.label.clone().filter(|name| !name.is_empty()),
            _ => None,
        };
        if let Some(name) = ui.output(|out| out.events.iter().rev().find_map(clicked)) {
            self.pressed = name;
            ui.ctx().request_repaint();
        }
    }

    /// What floats over the page.
    fn floating(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        match self.open {
            None => {}
            Some(Opened::Name) => {
                let answer = dialog::ask_text(&ctx, "Rename the canvas", self.text("New name", "Forest"), "Forest", "Rename");
                if answer == Answer::Main {
                    *self.text("Name", "Forest") = self.text("New name", "").clone();
                }
                self.close_unless(answer.waiting());
            }
            Some(Opened::Delete) => {
                let question = "Delete “Forest”? This cannot be undone.";
                self.close_unless(dialog::confirm(&ctx, "Delete a canvas", question, Icon::Delete, "Delete").waiting());
            }
            Some(Opened::Answers) => {
                let ask = Dialog::new("Close without saving?").main("Close").icon(Icon::Close).tip("The changes are lost").destroys();
                let ask = ask.cancel("Keep working").other("Save first", "").more("Save a copy", "", None).more(
                    "Save online",
                    "",
                    Some("You are offline"),
                );
                self.close_unless(ask.wide().show(&ctx, |ui, _| drop(ui.label("“Forest” has changes."))).waiting());
            }
            Some(Opened::MenuAt(at)) => {
                let menu = menu::at_point(&ctx, Id::unique("gallery_menu"), at, "Add", |ui| self.menu(ui));
                self.close_unless(!menu.inner && !menu::leaves(&ctx, menu.response.rect));
            }
            Some(Opened::Window) => {
                let mut open = true;
                Window::new("A window").open(&mut open).default_size([320.0, 200.0]).show(&ctx, |ui| {
                    Slider::new(self.number("In the window", 0.35), 0.0..=1.0, "In the window").percent().show(ui);
                    window::footer_block(ui, |ui| {
                        ui.label("Applies to every layer.");
                        window::footer(ui, |ui| Button::main("Apply").show(ui));
                    });
                });
                self.close_unless(open);
            }
        }
    }

    fn close_unless(&mut self, open: bool) {
        if !open {
            self.open = None;
            self.texts.remove("New name");
        }
    }
}
