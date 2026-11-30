use super::*;

pub const GAP: f32 = 8.0;

pub const ROW_H: f32 = 28.0;

pub const LABEL_W: f32 = 150.0;

pub fn hit_rules(style: &mut egui::Style) {
    style.interaction.interact_radius = 8.0;
    style.interaction.resize_grab_radius_side = 8.0;
    style.interaction.resize_grab_radius_corner = 14.0;
    style.spacing.icon_width = 18.0;
    style.spacing.icon_width_inner = 10.0;
    style.spacing.scroll.handle_min_length = 24.0;
}

pub fn spacing_rules(style: &mut egui::Style) {
    style.spacing.item_spacing = vec2(GAP, GAP);
    style.spacing.button_padding = vec2(12.0, 5.0);
    style.spacing.interact_size = vec2(32.0, ROW_H);
    style.spacing.combo_height = 320.0;
}

pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.spacing_mut().button_padding = vec2(12.0, 5.0);
        ui.set_min_height(ROW_H);
        add(ui)
    })
    .inner
}

pub fn grid(id: impl std::hash::Hash + std::fmt::Debug) -> egui::Grid {
    egui::Grid::new(id).spacing([GAP * 2.0, GAP]).min_row_height(ROW_H)
}

pub fn cell_label(ui: &mut egui::Ui, text: impl Into<egui::RichText>) -> egui::Response {
    ui.add(egui::Label::new(text.into().color(BONE2)).truncate())
}

pub fn sbtn(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add_sized([0.0, 24.0], egui::Button::new(text).min_size(vec2(0.0, 24.0)))
}

pub fn sbtn_on(ui: &mut egui::Ui, on: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add_enabled(on, egui::Button::new(text).min_size(vec2(0.0, 24.0)))
}

pub fn enter_pressed(ui: &egui::Ui) -> bool {
    ui.input(|i| i.key_pressed(egui::Key::Enter))
}

pub fn esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

pub fn enter_ctx(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Enter))
}

pub fn submitted(ui: &egui::Ui, r: &egui::Response) -> bool {
    r.lost_focus() && enter_pressed(ui)
}

pub fn autofocus(r: &egui::Response) {
    if r.ctx.memory(|m| m.focused().is_none()) {
        r.request_focus();
    }
}

pub fn focus(ctx: &egui::Context, id: egui::Id) {
    ctx.memory_mut(|m| m.request_focus(id));
}
