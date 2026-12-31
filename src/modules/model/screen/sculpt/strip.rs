//! The bar and the strip of the Sculpt area: the brushes, each with a picture of what it does, and the symmetry.
use super::super::{bars::NO_RIGHT_LABELS, scene::Look};
use super::{Does, Kind, Modelling, Offer, Pull, keys};
use crate::{
    gfx::gfx3d::mesh::sculpt::MOST_AROUND,
    theme::{self, kit},
    ui::menu,
};
use eframe::egui;

/// The brushes that go into the list of all as the strip gets shorter, the rarest first.
pub(super) const GO: [&[Does]; 3] = [
    &[Does::Dab(Kind::Blob), Does::Dab(Kind::Scrape), Does::Pull(Pull::Elastic), Does::Pull(Pull::Pose)],
    &[Does::Dab(Kind::Sharp), Does::Dab(Kind::Flatten), Does::Pull(Pull::Thumb), Does::Dab(Kind::Cloth), Does::Dab(Kind::FaceSet)],
    &[Does::Dab(Kind::Strips), Does::Dab(Kind::Layer), Does::Dab(Kind::Pinch), Does::Dab(Kind::SnakeHook)],
];
/// In how many ways the strip is drawn: with all its brushes, and with fewer and fewer of them.
pub(in super::super) const FOLDS: usize = GO.len() + 1;
const AXES: [&str; 3] = ["X", "Y", "Z"];
const AXIS_IDS: [&str; 3] = ["sculpt_x", "sculpt_y", "sculpt_z"];

impl Modelling {
    /// The right end of the bar, laid out from its end.
    pub(in super::super) fn bar_sculpt(&mut self, ui: &mut egui::Ui, fold: usize) {
        let named = |label| if fold < NO_RIGHT_LABELS { label } else { "" };
        let tips =
            ["Plain clay, with the mask dark and the face sets in colours", "The materials in an even light", "As the game lights it"]
                .map(|tip| keys::SCULPT.tip(tip, "look"));
        let looks = [
            (Look::Solid, "cube", named("Solid"), tips[0].as_str()),
            (Look::Material, "swatches", named("Material"), tips[1].as_str()),
            (Look::Lit, "light", named("Lit"), tips[2].as_str()),
        ];
        kit::segmented_icons(ui, &mut self.view.look, &looks);
        self.overlays(ui, named("Overlays"));
        let around = self.sculpt.symmetry.around;
        let name = if around > 1 { format!("{around} around {}", AXES[self.sculpt.symmetry.axis.min(2)]) } else { "Around".to_owned() };
        let tip = "Repeats every stroke around an axis of the object, as for wheels and flowers";
        menu::pick(ui, "radial", if fold < NO_RIGHT_LABELS { &name } else { "" }, around > 1, tip, |ui| {
            let symmetry = &mut self.sculpt.symmetry;
            kit::prop_row(ui, "Times", "1 for no copies", |ui| {
                ui.add(theme::drag_value(&mut symmetry.around).speed(0.1).range(1..=MOST_AROUND));
            });
            theme::enabled_group(ui, symmetry.around > 1, "Set Times to 2 or more", |ui| {
                for (axis, label) in AXES.into_iter().enumerate() {
                    menu::value(ui, &mut symmetry.axis, axis, &format!("Around {label}"));
                }
            });
        });
        for (axis, id) in AXIS_IDS.into_iter().enumerate().rev() {
            let mut is_on = self.sculpt.symmetry.mirror[axis];
            let tip = keys::SCULPT.tip(&format!("Mirrors every stroke on {} of the object", AXES[axis]), id);
            let toggle = theme::named(kit::toggle_value(ui, &mut is_on, AXES[axis]), keys::label(&keys::SCULPT, id));
            if toggle.on_hover_text(tip).changed() {
                self.run_named(id);
            }
        }
        if fold == 0 {
            ui.label("Symmetry");
        }
    }
    /// The brushes, and a list of all of them.
    pub(in super::super) fn sculpt_tiles(&mut self, ui: &mut egui::Ui, fold: usize) {
        let shows = |does: &Does| !GO[..fold.min(GO.len())].iter().any(|gone| gone.contains(does));
        for (at, group) in Does::GROUPS.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            for (does, id, tip) in group.iter().filter(|(does, ..)| shows(does)) {
                let picture = self.sculpt.pictures.of(ui.ctx(), *does);
                let name = keys::label(&keys::SCULPT, id);
                if theme::picture_tile(ui, picture, name, self.sculpt.does == *does, &keys::SCULPT.label(id), tip).clicked() {
                    self.run_named(id);
                }
            }
        }
        ui.separator();
        // Lit up for a brush that has no tile. It always says the same, or the tiles would move when one is picked.
        let does = self.sculpt.does;
        let is_listed = !shows(&does) || !Does::GROUPS.iter().copied().flatten().any(|(d, ..)| *d == does);
        let name = format!("All {} brushes", Does::all().count());
        menu::pick(ui, "search", &name, is_listed, &keys::SCULPT.tip("Every brush, to find by its name", "sculpt_brushes"), |ui| {
            self.find_brush(ui);
        });
    }
    /// A list of every brush. True when one was picked.
    pub(in super::super) fn find_brush(&mut self, ui: &mut egui::Ui) -> bool {
        let all: Vec<&Offer> = Does::all().collect();
        let names: Vec<&str> = all.iter().map(|(_, id, _)| keys::label(&keys::SCULPT, id)).collect();
        let row = |ui: &mut egui::Ui, i: usize| menu::item(ui, "", &keys::SCULPT.row(names[i], all[i].1)).on_hover_text(all[i].2);
        let Some(menu::Found::Row(i)) = menu::find(ui, "Find a brush", "", &names, row) else { return false };
        ui.close();
        self.run_named(all[i].1);
        true
    }
}
