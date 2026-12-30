//! Notes, progress, and cards for a place that is empty or broken.
use crate::Gallery;
use egui::{Sense, Ui, vec2};
use kiln_controls::message::{self, Card};
use kiln_controls::*;
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;

impl Gallery {
    /// What Kiln says when something is empty, wrong or not ready.
    pub(crate) fn messages(&mut self, ui: &mut Ui) {
        section::heading(ui, "Messages");
        message::note(ui, INFO, "Changes are saved as you make them.");
        message::note(ui, WARNING, "Two people changed this picture. Pick which one to keep, or keep both as layers.");
        message::failure(ui, "Blender did not download.", "error: dns lookup failed");
        message::progress(ui, 0.4, "Downloading, 40 %");
        message::loading_list(ui, "Reading the folder", "12 files", Some(0.6), 2);
        message::empty_note(ui, Icon::Paper, "No notes", "Notes you write show here.");
        ui.label("What a program said, folded away:");
        message::details(ui, "exit code 1");
        ui.label("What a program says while it works:");
        let lines = ["Cloning into 'game'...", "Receiving objects: 100% (8/8), done.", "fatal: the disk is full"].map(String::from);
        message::terminal(ui, "gallery_terminal", &lines, "What Git says shows here", 80.0);
        section::heading(ui, "Cards for a whole place");
        let cards = [
            Card::empty("No layers yet", "Add one to start drawing.").action("Add a layer").action_with_icon(Icon::Folder, "Import"),
            Card::loading("Opening the project", "Reading 240 files"),
            Card::error("The file did not open", "It may be damaged.", "unexpected end of file"),
            Card::offline("Your work is safe on this computer."),
            Card::missing_file("The picture is gone", "It was moved or deleted."),
            Card::new(Icon::Gear, INFO, "Set up Android", "Kiln needs one more program.").action("Set up").part().small_print("240 MB"),
        ];
        for card in cards {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
            card.show(ui, rect);
            ui.add_space(gap::XXL);
        }
    }
}
