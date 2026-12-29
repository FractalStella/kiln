//! Sliders, numbers, ticks and text.
use crate::Gallery;
use egui::{Id, Ui};
use kiln_controls::menu::Item;
use kiln_controls::*;
use kiln_look::Icon;
use kiln_look::colours::*;

impl Gallery {
    pub(crate) fn set(&mut self, ui: &mut Ui) {
        section::heading(ui, "Sliders and numbers");
        Slider::new(self.number("Size", 24.0), 1.0..=500.0, "Size").unit(" px").logarithmic().tip("How wide the brush is").show(ui);
        Slider::new(self.number("Angle", -30.0), -180.0..=180.0, "Angle").unit("°").decimals(0).icon(Icon::Rotate, GROUP_2).show(ui);
        Slider::new(self.number("Opacity", 0.35), 0.0..=1.0, "Opacity").percent().show(ui);
        Slider::new(self.number("Off", 0.35), 0.0..=1.0, "Always off")
            .on_if(false)
            .why_off("Always off here, to show how it looks")
            .show(ui);
        Slider::new(self.number("Hardness", 24.0), 1.0..=500.0, "Hardness").name_inside().unit(" px").show(ui);
        ui.horizontal(|ui| {
            Slider::new(self.number("Fader", 0.35), 0.0..=1.0, "Fader").upright().show(ui);
            Slider::new(self.number("Flow", 0.35), 0.0..=1.0, "Flow").without_number().bare().show(ui);
        });
        Slider::new(self.number("Steps", 40.0), 0.0..=100.0, "In steps of 20").step(20.0).show(ui);
        let quality = |v: f64| if v < 0.5 { "Low".into() } else { "High".into() };
        Slider::new(self.number("Quality", 0.2), 0.0..=1.0, "Quality").written(quality, |_| None).show(ui);
        Property::new("Copies").show(ui, |ui| Number::new(&mut self.count, "Copies").range(1..=64).show(ui));
        let changed = *self.number("Width", 32.0) != 24.0;
        Property::new("Width").changed(changed).strong(changed).show(ui, |ui| {
            let width = self.number("Width", 32.0);
            Number::new(width, "Width").range(1.0..=4096.0).most_decimals(1).unit(" px").show(ui);
            if changed && Button::icon(Icon::Reset, "Back to 24 px").show(ui).clicked() {
                *width = 24.0;
            }
        });
        Property::new("Hue").show(ui, |ui| Number::new(self.number("Hue", 210.0), "Hue").before("H ").unit("°").decimals(0).show(ui));
        Vector::new("Position", &mut self.place).unit("m").most_decimals(2).show(ui);
        Vector::new("Rotation", &mut self.turn).unit_each("°").ink(WARNING).show(ui);
        section::heading(ui, "Ticks");
        Tick::new(self.switch("Snap to the grid", true), "Snap to the grid").show(ui);
        Tick::new(self.switch("Mixed", false), "On for some of the chosen layers").some(true).show(ui);
        Tick::new(self.switch("Always off", true), "Always off too").on_if(false).why_off("Always off here, to show how it looks").show(ui);
        ui.horizontal(|ui| {
            for (i, name) in ["Left", "Middle", "Right"].into_iter().enumerate() {
                Round::new(self.choice("Side", 0), i, name).show(ui);
            }
        });
        Property::new("Visible").show(ui, |ui| Tick::new(self.switch("Visible", true), "Visible").bare().show(ui));
        section::heading(ui, "Text");
        Property::new("Name").show(ui, |ui| Field::line(self.text("Name", "Forest"), "Name").show(ui));
        Property::new("Author").show(ui, |ui| Field::line(self.text("Author", ""), "Author").hint("Ada Lovelace").show(ui));
        Property::new("Folder").show(ui, |ui| Field::line(self.text("Folder", "art/trees"), "Folder").code().show(ui));
        Property::new("Password").show(ui, |ui| Field::line(self.text("Password", "secret"), "Password").secret().show(ui));
        Property::new("Wrong").show(ui, |ui| Field::line(self.text("Wrong", "Forest?"), "A wrong name").wrong(true).show(ui));
        Property::new("Off").show(ui, |ui| Field::line(self.text("Off", "Forest"), "An old name").on_if(false).show(ui));
        Field::search(self.text("Search", "oak"), "Search brushes").width(f32::INFINITY).show(ui);
        Field::lines(self.text("Notes", "Two lines\nof notes"), 2, "Notes").width(f32::INFINITY).show(ui);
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
        let snaps = *self.switch("Snap to the grid", true);
        tip::group_on_if(ui, snaps, "Turn on “Snap to the grid” first", |ui| {
            Slider::new(self.number("Spacing", 16.0), 1.0..=500.0, "Spacing").unit(" px").show(ui);
            Tick::new(self.switch("Edges", false), "Also at the edges").show(ui);
        });
        ui.horizontal(|ui| {
            property::name(ui, "A wider name column", 150.0);
            Number::new(self.number("Wider", 8.0), "A wider name column").range(0.0..=64.0).decimals(0).show(ui);
        });
        let row = Property::new("For a wide page")
            .wide()
            .ink(WARNING)
            .show_row(ui, |ui| Tick::new(self.switch("Page", true), "For a wide page").bare().show(ui));
        menu::right_click(&row.response, |ui| Item::new("Copy the value").show(ui));
    }
}
