//! Buttons, menus, and what opens dialogs and windows.
use crate::Gallery;
use egui::{Sense, Ui, vec2};
use kiln_controls::choice::{self, Choice};
use kiln_controls::menu::Item;
use kiln_controls::*;
use kiln_look::colours::*;
use kiln_look::{Density, Icon};

impl Gallery {
    pub(crate) fn press(&mut self, ui: &mut Ui) {
        section::heading(ui, "Density");
        let densities = [(Density::Compact, "Compact"), (Density::Comfortable, "Comfortable"), (Density::Large, "Large")];
        if choice::row(ui, &mut self.density, &densities.map(|(density, name)| Choice::new(density, name))) {
            self.density.apply(ui.ctx());
        }
        section::heading(ui, "Buttons");
        ui.horizontal_wrapped(|ui| {
            for button in [Button::new("Import"), Button::main("Export"), Button::quiet("Cancel")] {
                self.clicks += usize::from(button.show(ui).clicked());
            }
            Button::main("Delete for good").removes().with_icon(Icon::Delete).show(ui);
            Button::new("Save").with_icon(Icon::Save).keys("Ctrl+S").tip("Writes the project").show(ui);
            Button::new("Remove").with_icon(Icon::Delete).removes().show(ui);
            Button::quiet("Discard").removes().show(ui);
            Button::new("Chosen").chosen(true).show(ui);
        });
        ui.horizontal_wrapped(|ui| {
            let off =
                [Button::new("Import a file"), Button::main("Export all"), Button::quiet("Not now"), Button::main("Delete").removes()];
            for button in off {
                button.on_if(false).why_off("Open a project first").show(ui);
            }
        });
        ui.horizontal(|ui| {
            Button::icon(Icon::Undo, "Undo").keys("Ctrl+Z").show(ui);
            Button::icon(Icon::Redo, "Redo").on_if(false).why_off("Nothing was undone").show(ui);
            Button::icon(Icon::Delete, "Delete the layer").removes().show(ui);
            Button::icon(Icon::Play, "Play").show(ui);
            Button::icon(Icon::Grid, "Show the grid").switches(&mut self.grid).show(ui);
            Button::icon(Icon::Snap, "Snap").switches(&mut self.on).show(ui);
            button::link(ui, "A link");
        });
        ui.horizontal(|ui| {
            Button::tool(Icon::Brush, "Brush").keys("B").tip("Paints").chosen(true).show(ui);
            Button::tool(Icon::Eraser, "Eraser").keys("E").show(ui);
        });
        section::heading(ui, "Menus");
        ui.horizontal_wrapped(|ui| {
            Button::new("Edit").menu(ui, |ui| self.menu(ui));
            Button::quiet("View").with_icon(Icon::Eye).menu_that_stays(ui, |ui| {
                Item::tick(&mut self.grid, "Grid").show(ui);
                Item::tick(&mut self.on, "Snap").show(ui);
            });
            Button::icon(Icon::Menu, "More").menu(ui, |ui| self.menu(ui));
            let area = by_hand::area(ui, vec2(120.0, 22.0), Sense::click(), "Right-click here");
            ui.painter().rect_filled(area.rect, 4.0, BAR);
            menu::right_click(&area, |ui| self.menu(ui));
            let card = Button::new("Card").show(ui);
            menu::card(ui, &card, |ui| Slider::new(&mut self.part, 0.0..=1.0, "Strength").percent().show(ui));
            if Button::new("At the pointer").show(ui).clicked() {
                self.menu_at = ui.ctx().pointer_latest_pos();
            }
        });
        section::heading(ui, "Dialogs and windows");
        ui.horizontal_wrapped(|ui| {
            self.dialog |= Button::new("Ask a name").show(ui).clicked();
            self.delete |= Button::new("Ask before deleting").show(ui).clicked();
            self.answers |= Button::new("Ask with three answers").show(ui).clicked();
            self.window |= Button::new("Open a window").show(ui).clicked();
        });
    }

    /// A menu with a line of every kind.
    pub(crate) fn menu(&mut self, ui: &mut Ui) {
        if Item::new("Duplicate").icon(Icon::Duplicate).keys("Ctrl+D").show(ui).clicked() {
            self.clicks += 1;
        }
        Item::new("Paste").icon(Icon::Paste).keys("Ctrl+V").on_if(false).why_off("Nothing was copied").show(ui);
        Item::new("Turn into").sub(ui, |ui| {
            Item::new("A sprite").thing(Icon::Image, GROUP_8).show(ui);
            Item::new("A mesh").thing(Icon::Mesh, GROUP_6).show(ui);
        });
        Item::tick(&mut self.grid, "Show the grid").show(ui);
        for (i, name) in ["Normal", "Multiply"].into_iter().enumerate() {
            Item::new(name).choose(ui, &mut self.blend, i);
        }
        Item::new("Move to").sub(ui, |ui| {
            let names = ["Background", "Trees", "People"];
            let found = menu::find(ui, "Find a group", "Add", &names, |ui, i| Item::new(names[i]).show(ui));
            if found.is_some() {
                ui.close();
            }
        });
        Item::new("Delete").icon(Icon::Delete).keys("Del").removes().show(ui);
    }
}
