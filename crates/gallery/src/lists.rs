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
            let chosen = *self.choice("Layer", 1);
            let mut words = self.texts.remove("Layer").unwrap_or_default();
            let open = *self.switch("Layers", true);
            if i == 1 && !open {
                self.texts.insert("Layer", words);
                continue;
            }
            let (name, visible, locked) = &mut self.layers[i];
            let row = Row::new(Id::unique(("layer", i)), name).depth(usize::from(i == 1)).selected(chosen == i).lock(*locked);
            let row = row.renaming(self.renaming == Some(i));
            let mut named = None;
            let out = row.fold((i == 0).then_some(open)).show(ui, |ui, part| match part {
                Part::Name => named = list::row::rename(ui, Id::unique("rename"), &mut words, name),
                Part::Eye => drop(button::eye(ui, visible, "Show the layer")),
                Part::Picture => drop(button::mark(ui, Icon::Paper, TEXT_SECONDARY)),
                _ => {}
            });
            if out.lock_clicked {
                *locked = !*locked;
            }
            menu::right_click_under(&out.row, |ui| {
                if Item::new("Rename").show(ui).clicked() {
                    (self.renaming, words) = (Some(i), name.clone());
                }
            });
            if let Some(new) = named {
                (*name, self.renaming) = (new, None);
            }
            if out.row.clicked() {
                *self.choice("Layer", 1) = i;
            }
            if out.fold_clicked {
                *self.switch("Layers", true) = !open;
            }
            self.texts.insert("Layer", words);
        }
        let shown = self.switch("Bone", true);
        let bone = Row::new(Id::unique("bone"), "Arm").said("Arm, a bone").marked(true).eye_right().column("Bone", 40.0, "What it is");
        bone.ink(if *shown { TEXT } else { TEXT_MUTED }).show(ui, |ui, part| {
            if let Part::Eye = part {
                button::eye(ui, shown, "Show the bone");
            }
        });
        ui.horizontal(|ui| {
            view::mode_button(ui, &mut self.list);
            button::lock(ui, self.switch("Locked", true));
            list::row::picture(ui, None);
        });
        let cells = view::cells(self.list, ui.available_width(), gap::S);
        for (i, name) in ["Soft round", "Ink"].into_iter().enumerate() {
            let brush = self.choice("Brush", 1);
            let resp = by_hand::area_chosen(ui, cells.cell, Sense::click(), name, *brush == i);
            if resp.clicked() {
                *brush = i;
            }
            let state = State::of(&resp, *brush == i);
            view::ground(ui.painter(), self.list, resp.rect, state);
            let parts = view::parts(self.list, resp.rect);
            if let Some(preview) = parts.preview {
                ui.painter().rect_filled(preview, 2.0, BAR);
            }
            let font = egui::FontId::proportional(kiln_look::sizes::text::BODY);
            ui.painter().text(parts.name_at, egui::Align2::LEFT_CENTER, name, font, TEXT);
        }
        ui.horizontal(|ui| {
            for (i, name) in ["Oak", "A leaf with a long name"].into_iter().enumerate() {
                let picture = self.choice("Picture", 0);
                if view::picture_tile(ui, name, None, *picture == i).clicked() {
                    *picture = i;
                }
            }
        });
        ui.horizontal(|ui| {
            let picture = self.choice("Picture", 0);
            let lines = |p: &egui::Painter, room: egui::Rect| _ = p.line_segment([room.left_bottom(), room.right_top()], (1.0, TEXT));
            if view::drawn_tile(ui, "A wide one", view::WIDE_TILE, *picture == 2, lines).clicked() {
                *picture = 2;
            }
        });
        scroll::list_with_buttons(ui, "names", 110.0, |ui| {
            for i in 1..=12 {
                button::link(ui, &format!("Name {i}"));
            }
        });
        section::heading(ui, "Pages and folds");
        for (i, (name, icon)) in [("Looks", Icon::Eye), ("Keyboard", Icon::Keyboard)].into_iter().enumerate() {
            let page = self.choice("Page", 0);
            if choice::page(ui, name, icon, *page == i).clicked() {
                *page = i;
            }
        }
        let unfold = Button::new("Open the fold below").show(ui).clicked();
        Fold::new("Shadow").starts_open(true).unfold(unfold).reveal().icon(Icon::Image, GROUP_2).show(ui, |ui| {
            Tick::new(self.switch("Shadow", false), "Cast a shadow").show(ui);
            Fold::new("Rarely used").plain().starts_open(true).show(ui, |ui| Tick::new(self.switch("Soft", true), "Soft edges").show(ui));
        });
        if Fold::new("Only a heading").head(ui) {
            ui.label("The page draws this line itself.");
        }
        section::card(ui, "A card of a page", "", Icon::Gear, |ui| {
            Property::new("Autosave")
                .about("Writes the project every few minutes.")
                .show(ui, |ui| Tick::new(self.switch("Autosave", true), "Autosave").bare().show(ui));
            Property::new("Keep copies").page_row().show(ui, |ui| Tick::new(self.switch("Copies", true), "Keep copies").bare().show(ui));
        });
        let mut open = *self.switch("Card", true);
        section::card_that_folds(ui, &mut open, "A card that folds", "", Icon::Gear, |ui| {
            Tick::new(self.switch("In the card", false), "In the card").show(ui);
        });
        *self.switch("Card", true) = open;
        section::item_card(ui, Icon::Mesh, GROUP_2, true, |ui| ui.label("One of a list of cards"));
        section::group(ui, |ui| Tick::new(self.switch("In a group", true), "In a group").show(ui));
        section::heading_with(ui, Sense::hover(), |ui| {
            section::title(ui, "Heading with a button");
            Button::icon(Icon::Plus, "Add one").small().show(ui);
        });
        let more = self.switch("More", false);
        if section::folds(ui, *more, "More settings".into()).clicked() {
            *more = !*more;
        }
        section::heading(ui, "Tabs");
        let mut open = *self.choice("Document", 0);
        let was = *self.choice("Closed", 2);
        let mut closed = was;
        tabs::strip(ui, |ui| {
            tabs::scroll(ui, "documents", |ui| {
                for (i, name) in ["Forest.png", "Castle.png"].into_iter().enumerate().filter(|(i, _)| *i != was) {
                    let doc = tabs::Document { name, open: i == open, unsaved: i == 0, close: (was == 2).then_some("Close"), window: None };
                    let out = tabs::document(ui, &doc, tabs::icon(Icon::Image));
                    if out.closed {
                        (closed, open) = (i, 1 - i);
                    } else if out.tab.clicked() {
                        open = i;
                    }
                }
                if closed != 2 && Button::icon(Icon::Plus, "Open it again").show(ui).clicked() {
                    closed = 2;
                }
            });
        });
        (*self.choice("Document", 0), *self.choice("Closed", 2)) = (open, closed);
        tabs::strip(ui, |ui| {
            let panel = |name, count, alert| tabs::Panel { name, count, alert, tip: "" };
            let front = self.choice("Panel", 0);
            if let Some(picked) = tabs::panels(ui, &[panel("Layers", 0, false), panel("Problems", 3, true)], *front) {
                *front = picked;
            }
        });
    }
}
