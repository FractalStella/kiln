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
        choice::row(
            ui,
            self.choice("Tool", 0),
            &[Choice::new(0, "Draw").with_icon(Icon::Pen), Choice::new(1, "Erase"), Choice::new(2, "Fill")],
        );
        let icons = [(0, Icon::AlignLeft, "Left"), (1, Icon::AlignCentre, "Centre"), (2, Icon::AlignRight, "Right")];
        choice::even_row(ui, self.choice("Text side", 0), &icons.map(|(i, icon, name)| Choice::icon(i, icon, name)));
        let blends = [(0, "Normal"), (1, "Multiply"), (2, "A way of blending with a long name")];
        Property::new("Blend").show(ui, |ui| DropDown::of(ui, "Blend", self.choice("Blend", 1), &blends));
        Property::new("Person").show(ui, |ui| {
            let mark = |p: &egui::Painter, at: egui::Rect| person::draw(p, at.center(), at.width(), "", [160, 100, 200]);
            DropDown::new("Person", "Ada Lovelace").drawn(mark).show(ui, |ui| Item::round(true, "Ada Lovelace").show(ui));
        });
        Property::new("Quality").show(ui, |ui| {
            let list = [(0, "Draft"), (1, "Final")];
            DropDown::new("Quality", "").width(90.0).tip("How sharp the picture is").pick(ui, self.choice("Quality", 0), &list);
        });
        Property::new("Font").show(ui, |ui| {
            let names = ["Inter", "Chakra Petch", "JetBrains Mono"];
            let font = self.choice("Font", 3);
            let shown = names.get(*font).copied().unwrap_or("None");
            let ink = if *font < names.len() { TEXT } else { TEXT_MUTED };
            DropDown::new("Font", shown).ink(ink).show_that_stays(ui, |ui| {
                if let Some(menu::Found::Row(i)) = menu::find(ui, "Find a font", "", &names, |ui, i| Item::new(names[i]).show(ui)) {
                    *font = i;
                    ui.close();
                }
            });
        });
        Property::new("Off").show(ui, |ui| DropDown::new("Another blend", "Normal").on_if(false).show(ui, |_| ()));
        let about = [("2D game", "Sprites and tiles", Icon::Image, GROUP_8), ("3D game", "Models and lights", Icon::Cube, GROUP_6)];
        let tiles = about.map(|(name, about, icon, colour)| Tile { name, about, icon, colour, tip: "" });
        if let Some(tile) = choice::tiles(ui, 130.0, &tiles, Some(*self.choice("Game", 0))) {
            *self.choice("Game", 0) = tile;
        }
        section::heading(ui, "Colours and dates");
        Property::new("Colour").show(ui, |ui| colour::button(ui, &mut self.paint, "Colour"));
        Property::new("See-through").show(ui, |ui| colour::button(ui, &mut self.glass, "See-through"));
        Property::new("Tag").show(ui, |ui| colour::choice(ui, &[[214, 60, 52], [100, 170, 90], [80, 120, 210]], &mut self.tag));
        Property::new("Due").show(ui, |ui| date::field(ui, self.text("Due", "2026-12-24"), "Due", "No date"));
        let mut hsv = colour::wheel::hsv_from_rgb(self.paint);
        ui.vertical_centered(|ui| {
            if colour::wheel::wheel(ui, &mut hsv, colour::wheel::Shape::Triangle, 120.0) {
                self.paint = colour::wheel::rgb_from_hsv(hsv);
            }
        });
        colour::values(ui, &mut hsv, false).inspect(|_| self.paint = colour::wheel::rgb_from_hsv(hsv));
        // The first one was changed already, to see how that looks.
        let as_began = || self.swatches.iter().enumerate().map(|(n, own)| if n == 0 { [70, 90, 200] } else { *own }).collect::<Vec<_>>();
        let began = self.began.get_or_insert_with(as_began);
        let notes = ["40% of the picture".to_owned()];
        if let Some(colour::Press::Change(at, colour)) = colour::Swatches::new(&self.swatches, 24.0).edits(began).notes(&notes).show(ui) {
            self.swatches[at] = colour;
        }
        let rows = colour::Swatches::new(&self.swatches, 18.0).picked(Some(self.paint)).second().removable();
        match rows.changes().gives(true).moves().show(ui) {
            Some(colour::Press::Pick(colour)) => self.paint = colour,
            Some(colour::Press::Second(colour)) => self.tag = Some(colour),
            Some(colour::Press::Remove(at)) => {
                self.swatches.remove(at);
                began.remove(at);
            }
            Some(colour::Press::Change(at, colour)) => self.swatches[at] = colour,
            Some(colour::Press::Give(at)) => self.swatches[at] = self.paint,
            Some(colour::Press::Move(from, to)) => {
                for list in [&mut self.swatches, began] {
                    let colour = list.remove(from);
                    list.insert(to, colour);
                }
            }
            None => {}
        }
        ui.horizontal(|ui| {
            chip::show(ui, "Ready", SUCCESS);
            chip::show(ui, "Late", DANGER);
            person::show(ui, 24.0, "Ada Lovelace", [160, 100, 200]);
        });
    }
}
