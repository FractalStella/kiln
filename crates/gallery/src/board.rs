//! The page of the big canvas: a pretended project with two modules, Pictures and Shapes. Canvases of Pictures can be scribbled
//! in. What is done on the board has one undo, and what is drawn in a canvas its own.
use crate::pretend::project::Project;
use egui::{Key, Modifiers, Ui};
use kiln_controls::Button;
use kiln_look::Icon;
use kiln_look::sizes::gap;
use kiln_nodes::board::Item;
use kiln_panels::bar::{self, Slots};
use kiln_work::canvas::{self, ZoomKeys};
use kiln_work::history::{self, UndoKeys};
use std::cell::RefCell;

const UNDO: UndoKeys = UndoKeys { undo: "Ctrl+Z", redo: "Ctrl+Y" };
/// How many canvases the button adds.
const MANY: usize = 500;

/// The page.
pub struct BoardPage {
    pub project: Project,
}

impl Default for BoardPage {
    fn default() -> Self {
        BoardPage { project: Project::start() }
    }
}

impl BoardPage {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut to = self.keys(ui);
        // Both ends of the bar change it, one after the other.
        let project = RefCell::new(&mut self.project);
        let left = |ui: &mut Ui| {
            let mut project = project.borrow_mut();
            let drawing = project.view.works_in().and_then(|open| project.drawings.get(&open));
            let pressed = match drawing {
                Some(undo) => history::undo_buttons(ui, undo.past(), None, UNDO),
                None => history::undo_buttons(ui, project.steps.past(), project.view.unkept(), UNDO),
            };
            to = pressed.or(to);
            if Button::icon(Icon::Plus, "Add").keys("Shift+A").show(ui).clicked() {
                project.view.open_add();
            }
            if Button::quiet("Show what is selected").show(ui).clicked() {
                project.view.show_picked();
            }
            if Button::quiet(format!("Add {MANY} canvases")).tip("To see that a large project stays fast").show(ui).clicked() {
                project.fill(MANY);
            }
        };
        let right = |ui: &mut Ui| canvas::zoom_buttons(ui, project.borrow_mut().view.canvas(), true, ZoomKeys::default());
        bar::module(ui, "board", Slots::new().left(left).right(right));
        let project = project.into_inner();
        let facts = |ui: &mut Ui| {
            let board = project.view.in_sight();
            let canvases = board.iter().filter(|place| matches!(place.item, Item::Canvas(_))).count();
            let all = project.papers.len();
            bar::fact(ui, "canvases", &format!("{canvases} of {all} canvases in sight"));
            bar::fact(ui, "nodes", &format!("{} nodes", board.len() - canvases));
        };
        let open = project.view.open().and_then(|open| Some(project.boards.get(&open.document)?.name(open.item)));
        let words = open.map_or(String::new(), |name| format!("You are in {name}"));
        bar::status(ui, "board_status", |ui| _ = ui.label(words), facts);
        ui.spacing_mut().item_spacing.y = gap::S;
        if let Some(to) = to {
            project.go_to(to);
        }
        project.show(ui);
    }

    /// Undo and redo by their keys. In Kiln the window hears them.
    fn keys(&self, ui: &Ui) -> Option<usize> {
        if kiln_controls::keyboard::is_taken(ui.ctx()) {
            return None;
        }
        let done = self.project.done();
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        if pressed(Key::Z) {
            return Some(if self.project.view.unkept().is_some() { done } else { done.saturating_sub(1) });
        }
        pressed(Key::Y).then_some(done + 1)
    }
}
