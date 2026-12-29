//! Choices, colours and dates.
use crate::Gallery;
use egui::Ui;
use kiln_controls::choice::{self, Choice, Tile};
use kiln_controls::menu::Item;
use kiln_controls::*;
use kiln_look::Icon;
use kiln_look::colours::*;

impl Gallery {
    pub(crate) fn pick(&mut self, ui: &mut Ui) {
        section::heading(ui, "Choices");
        choice::row(ui, &mut self.mode, &[Choice::new(0, "Draw").with_icon(Icon::Pen), Choice::new(1, "Erase"), Choice::new(2, "Fill")]);
        let icons = [(0, Icon::AlignLeft, "Left"), (1, Icon::AlignCentre, "Centre"), (2, Icon::AlignRight, "Right")];
        choice::even_row(ui, &mut self.mode, &icons.map(|(i, icon, name)| Choice::icon(i, icon, name)));
        let blends = [(0, "Normal"), (1, "Multiply"), (2, "A way of blending with a long name")];
        Property::new("Blend").show(ui, |ui| DropDown::of(ui, "Blend", &mut self.blend, &blends));
        Property::new("Person").show(ui, |ui| {
            let mark = |p: &egui::Painter, at: egui::Rect| person::draw(p, at.center(), at.width(), "", [160, 100, 200]);
            DropDown::new("Person", "Ada Lovelace").drawn(mark).show(ui, |ui| Item::round(true, "Ada Lovelace").show(ui));
        });
        Property::new("Off").show(ui, |ui| DropDown::new("Another blend", "Normal").on_if(false).show(ui, |_| ()));
        let about = [("2D game", "Sprites and tiles", Icon::Image, GROUP_8), ("3D game", "Models and lights", Icon::Cube, GROUP_6)];
        let tiles = about.map(|(name, about, icon, colour)| Tile { name, about, icon, colour, tip: "" });
        if let Some(tile) = choice::tiles(ui, 130.0, &tiles, Some(self.tile)) {
            self.tile = tile;
        }
        section::heading(ui, "Colours and dates");
        Property::new("Colour").show(ui, |ui| colour::button(ui, &mut self.paint, "Colour"));
        Property::new("Glass").show(ui, |ui| colour::button(ui, &mut self.glass, "Glass"));
        Property::new("Tag").show(ui, |ui| colour::choice(ui, &[[214, 60, 52], [100, 170, 90], [80, 120, 210]], &mut self.nothing));
        Property::new("Due").show(ui, |ui| date::field(ui, &mut self.due, "Due", "No date"));
        let mut hsv = colour::wheel::hsv_from_rgb(self.paint);
        ui.vertical_centered(|ui| {
            if colour::wheel::wheel(ui, &mut hsv, colour::wheel::Shape::Triangle, 120.0) {
                self.paint = colour::wheel::rgb_from_hsv(hsv);
            }
        });
        colour::values(ui, &mut hsv, false).inspect(|_| self.paint = colour::wheel::rgb_from_hsv(hsv));
        match colour::Swatches::new(&self.swatches, 18.0).picked(Some(self.paint)).second().removable().show(ui) {
            Some(colour::Press::Pick(colour)) => self.paint = colour,
            Some(colour::Press::Second(colour)) => self.nothing = Some(colour),
            Some(colour::Press::Remove(at)) => drop(self.swatches.remove(at)),
            None => {}
        }
        ui.horizontal(|ui| {
            chip::show(ui, "Ready", SUCCESS);
            chip::show(ui, "Late", DANGER);
            person::show(ui, 24.0, "Ada Lovelace", [160, 100, 200]);
        });
    }
}
