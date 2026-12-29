//! Sliders, numbers, ticks and text.
use crate::Gallery;
use egui::{Id, Ui};
use kiln_controls::*;
use kiln_look::Icon;
use kiln_look::colours::*;

impl Gallery {
    pub(crate) fn set(&mut self, ui: &mut Ui) {
        section::heading(ui, "Sliders and numbers");
        Slider::new(&mut self.size, 1.0..=500.0, "Size").unit(" px").logarithmic().tip("How wide the brush is").show(ui);
        Slider::new(&mut self.angle, -180.0..=180.0, "Angle").unit("°").decimals(0).icon(Icon::Rotate, GROUP_2).show(ui);
        Slider::new(&mut self.part, 0.0..=1.0, "Opacity").percent().show(ui);
        Slider::new(&mut self.part, 0.0..=1.0, "Not now").on_if(false).why_off("Pick a layer first").show(ui);
        Slider::new(&mut self.size, 1.0..=500.0, "Name inside").name_inside().unit(" px").show(ui);
        ui.horizontal(|ui| {
            Slider::new(&mut self.part, 0.0..=1.0, "Fader").upright().show(ui);
            Slider::new(&mut self.part, 0.0..=1.0, "Flow").without_number().bare().show(ui);
        });
        Property::new("Copies").show(ui, |ui| Number::new(&mut self.count, "Copies").range(1..=64).show(ui));
        Property::new("Width").changed(true).show(ui, |ui| {
            Number::new(&mut self.size, "Width").range(1.0..=4096.0).most_decimals(1).unit(" px").show(ui);
            Button::icon(Icon::Reset, "Back to 24 px").show(ui);
        });
        Vector::new("Position", &mut self.place).unit("m").most_decimals(2).show(ui);
        section::heading(ui, "Ticks");
        Tick::new(&mut self.on, "Snap to the grid").show(ui);
        Tick::new(&mut self.grid, "Some of them").some(true).show(ui);
        Tick::new(&mut self.on, "Off for now").on_if(false).why_off("Turn the grid on first").show(ui);
        ui.horizontal(|ui| {
            for (i, name) in ["Left", "Middle", "Right"].into_iter().enumerate() {
                Round::new(&mut self.mode, i, name).show(ui);
            }
        });
        Property::new("Visible").show(ui, |ui| Tick::new(&mut self.on, "Visible").bare().show(ui));
        section::heading(ui, "Text");
        Property::new("Name").show(ui, |ui| Field::line(&mut self.name, "Name").show(ui));
        Property::new("Password").show(ui, |ui| Field::line(&mut self.secret, "Password").secret().show(ui));
        Property::new("Wrong").show(ui, |ui| Field::line(&mut self.name, "A wrong name").wrong(true).show(ui));
        Property::new("Off").show(ui, |ui| Field::line(&mut self.name, "An old name").on_if(false).show(ui));
        Field::search(&mut self.search, "Search brushes").width(f32::INFINITY).show(ui);
        Field::lines(&mut self.notes, 2, "Notes").width(f32::INFINITY).show(ui);
        Property::new("Spaces").show(ui, |ui| {
            let words = self.spaces.map(|n| n.to_string()).join(" ");
            let (_, typed) = field::typed(ui, Id::unique("gallery_spaces"), words, |words| Field::line(words, "Spaces"));
            let numbers: Vec<u32> = typed.iter().flat_map(|words| words.split(' ')).filter_map(|word| word.parse().ok()).collect();
            if let Ok(spaces) = numbers.try_into() {
                self.spaces = spaces;
            }
        });
        Property::new("Size on disk").show(ui, |ui| property::shown_value(ui, "12 MB", false));
        section::heading(ui, "Several at once");
        tip::group_on_if(ui, self.on, "Turn Snap to the grid on first", |ui| {
            Slider::new(&mut self.size, 1.0..=500.0, "Spacing").unit(" px").show(ui);
            Tick::new(&mut self.grid, "Also at the edges").show(ui);
        });
        ui.horizontal(|ui| {
            property::name(ui, "A row laid out by hand", 150.0);
            Number::new(&mut self.count, "By hand").range(1..=64).show(ui);
        });
    }
}
