//! Settings' "Text and size" page: how close things stand, how large everything is, and ligatures.
use crate::theme::{self, kit};
use eframe::egui;

const DENSITY_GLYPHS: [(u8, &str); 3] = [(1, "rows_compact"), (0, "rows"), (2, "rows_large")];
/// The step between two sizes on offer, in percent.
const SIZE_STEP: usize = 5;

/// Every size on offer, in percent.
fn sizes() -> impl Iterator<Item = u32> {
    let percent = |scale: f32| (scale * 100.0).round() as u32;
    (percent(theme::UI_SCALE_MIN)..=percent(theme::UI_SCALE_MAX)).step_by(SIZE_STEP)
}

pub(super) fn ui(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    theme::section(ui, "Size");
    kit::form_row(ui, "Density", "How close rows and controls stand. Each one also sets the interface size that suits it", |ui| {
        let mut density = theme::density();
        let items = theme::DENSITIES.map(|(kind, name, _, tip)| {
            let glyph = DENSITY_GLYPHS.iter().find(|d| d.0 == kind).map_or("rows", |d| d.1);
            (kind, glyph, name, tip)
        });
        if theme::segmented_icons(ui, &mut density, &items) {
            theme::set_density(&ctx, density);
            if let Some(d) = theme::DENSITIES.iter().find(|d| d.0 == density) {
                ctx.set_zoom_factor(d.2);
            }
        }
    });
    kit::form_row(ui, "Interface size", "Everything in Kiln, text and controls. Ctrl + and Ctrl - also work", |ui| {
        let now = (ctx.zoom_factor() * 100.0).round() as u32;
        let mut picked = now;
        kit::ComboBox::from_id_salt("interface_size").selected_text(format!("{now}%")).show_ui(ui, |ui| {
            for size in sizes() {
                kit::selectable_value(ui, &mut picked, size, format!("{size}%"));
            }
        });
        if picked != now {
            ctx.set_zoom_factor(picked as f32 / 100.0);
        }
    });
    theme::section(ui, "Text");
    super::edit_look(ui, |ui, cfg| {
        kit::form_row(ui, "Ligatures", "Join pairs such as -> and != into one symbol, in every module", |ui| {
            kit::switch(ui, &mut cfg.ligatures, "", "Turn off to see every character you typed");
        });
    });
}
