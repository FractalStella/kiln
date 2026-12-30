//! Not moved yet: comes with the update button. Settings' "Updates" page: which versions Kiln offers, and in test builds the tools for checking Kiln itself.
use crate::theme::{self, kit};
use crate::update::{self, Channel};
use eframe::egui::{self, RichText};

pub(super) fn ui(ui: &mut egui::Ui) {
    theme::section(ui, "Versions to get");
    let now = update::channel();
    ui.horizontal_wrapped(|ui| {
        for c in Channel::ALL {
            if theme::icon_text_button(ui, c.glyph(), c.label(), now == c, c.about()).clicked() && now != c {
                update::set_channel(if c == update::build_channel() { None } else { Some(c) });
                update::check(ui.ctx());
            }
        }
    });
    ui.add(egui::Label::new(RichText::new(now.about()).color(theme::TEXT_SECONDARY)).wrap());
    let this = format!("This build is {} ({}).", update::build_channel().label(), update::VERSION);
    ui.add(egui::Label::new(RichText::new(this).color(theme::TEXT_MUTED)).wrap());
    // Test builds only (owner, 2026-12-21): tools for checking Kiln itself.
    if update::is_preview(update::VERSION) {
        testing(ui);
    }
}

fn testing(ui: &mut egui::Ui) {
    theme::section(ui, "For testing");
    kit::setting_row(ui, "Developer overlay", "Timings and counters over the window (Ctrl+Shift+D)", |ui| {
        let mut on = theme::dev();
        if kit::switch(ui, &mut on, "", "Show the developer overlay").changed() {
            theme::toggle_dev();
        }
    });
    kit::setting_row(ui, "Control names", "Every control's name over it; red outline: no name", |ui| {
        let mut on = crate::ui::usage::names_shown();
        if kit::switch(ui, &mut on, "", "Show control names").changed() {
            crate::ui::usage::toggle_names();
        }
    });
}
