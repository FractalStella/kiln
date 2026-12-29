//! Lists, folds, cards and tabs.
use crate::Gallery;
use egui::{Id, Sense, Ui};
use kiln_controls::choice::{self};
use kiln_controls::list::row::{Part, Row};
use kiln_controls::list::view;
use kiln_controls::menu::Item;
use kiln_controls::*;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_look::{Icon, State};

impl Gallery {
    pub(crate) fn lists(&mut self, ui: &mut Ui) {
        section::heading(ui, "Lists");
        for i in 0..self.layers.len() {
            let mut picked = self.layer;
            let (name, visible, locked) = &mut self.layers[i];
            let row = Row::new(Id::unique(("layer", i)), name).depth(usize::from(i == 1)).selected(self.layer == i).lock(*locked);
            let row = row.renaming(self.renaming == Some(i));
            let mut named = None;
            let out = row.fold((i == 0).then_some(true)).show(ui, |ui, part| match part {
                Part::Name => named = list::row::rename(ui, Id::unique("rename"), &mut self.words, name),
                Part::Eye => drop(button::eye(ui, visible, "Show the layer")),
                Part::Picture => drop(button::mark(ui, Icon::Paper, TEXT_SECONDARY)),
                _ => {}
            });
            if out.lock_clicked {
                *locked = !*locked;
            }
            if out.row.clicked() {
                picked = i;
            }
            menu::right_click_under(&out.row, |ui| {
                if Item::new("Rename").show(ui).clicked() {
                    (self.renaming, self.words) = (Some(i), name.clone());
                }
            });
            if let Some(new) = named {
                (*name, self.renaming) = (new, None);
            }
            self.layer = picked;
        }
        ui.horizontal(|ui| {
            view::mode_button(ui, &mut self.list);
            button::lock(ui, &mut self.locked);
            list::row::picture(ui, None);
        });
        let cells = view::cells(self.list, ui.available_width(), gap::S);
        for name in ["Soft round", "Ink"] {
            let resp = by_hand::area_chosen(ui, cells.cell, Sense::click(), name, name == "Ink");
            view::ground(ui.painter(), self.list, resp.rect, State::of(&resp, name == "Ink"));
            let parts = view::parts(self.list, resp.rect);
            if let Some(preview) = parts.preview {
                ui.painter().rect_filled(preview, 2.0, BAR);
            }
            let font = egui::FontId::proportional(kiln_look::sizes::text::BODY);
            ui.painter().text(parts.name_at, egui::Align2::LEFT_CENTER, name, font, TEXT);
        }
        ui.horizontal(|ui| {
            for name in ["Oak", "A leaf with a long name"] {
                view::picture_tile(ui, name, None, name == "Oak");
            }
        });
        scroll::list_with_buttons(ui, "names", 110.0, |ui| {
            for i in 1..=12 {
                button::link(ui, &format!("Name {i}"));
            }
        });
        section::heading(ui, "Pages and folds");
        choice::page(ui, "Looks", Icon::Eye, true);
        choice::page(ui, "Keyboard", Icon::Keyboard, false);
        Fold::new("A fold").starts_open(true).show(ui, |ui| {
            Tick::new(&mut self.grid, "In the fold").show(ui);
            Fold::new("A quiet one inside").starts_open(true).show(ui, |ui| Tick::new(&mut self.on, "Further in").show(ui));
        });
        section::card(ui, "A card of a page", "", Icon::Gear, |ui| {
            Property::new("Autosave")
                .about("Writes the project every few minutes.")
                .show(ui, |ui| Tick::new(&mut self.on, "Autosave").bare().show(ui));
        });
        section::card_that_folds(ui, &mut self.card, "A card that folds", "", Icon::Gear, |ui| {
            Tick::new(&mut self.grid, "In the card").show(ui);
        });
        section::item_card(ui, Icon::Mesh, GROUP_2, true, |ui| ui.label("One of a list of cards"));
        section::group(ui, |ui| Tick::new(&mut self.on, "In a group").show(ui));
        section::heading_with(ui, Sense::hover(), |ui| {
            section::title(ui, "Heading with a button");
            Button::icon(Icon::Plus, "Add one").small().show(ui);
        });
        if section::folds(ui, self.card, "Fold by hand".into()).clicked() {
            self.card = !self.card;
        }
        section::heading(ui, "Tabs");
        let open = self.tab;
        tabs::strip(ui, |ui| {
            tabs::scroll(ui, "documents", |ui| {
                for (i, name) in ["Forest.png", "Castle.png"].into_iter().enumerate() {
                    let doc = tabs::Document { name, open: i == open, unsaved: i == 0, close: Some("Close") };
                    if tabs::document(ui, &doc, tabs::icon(Icon::Image)).tab.clicked() {
                        self.tab = i;
                    }
                }
            });
        });
        tabs::strip(ui, |ui| {
            let panel = |name, count, alert| tabs::Panel { name, count, alert, tip: "" };
            tabs::panels(ui, &[panel("Layers", 0, false), panel("Problems", 3, true)], 0);
        });
    }
}
