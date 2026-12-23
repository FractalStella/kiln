use super::*;
use crate::ui::window;

const ZOOM_MIN: f32 = theme::UI_SCALE_MIN;
const ZOOM_MAX: f32 = theme::UI_SCALE_MAX;
const SIZE_PRESETS: [f32; 4] = [0.9, 1.0, 1.25, 1.5];
const PREVIEW: egui::Vec2 = vec2(300.0, 190.0);
const PREVIEW_SIDE_W: f32 = 96.0;
const DISPLAY_INK: egui::Color32 = theme::GROUP_6;
const SOUND_INK: egui::Color32 = theme::GROUP_4;
const USAGE_INK: egui::Color32 = theme::GROUP_3;
pub(super) const PREFS_TITLE: &str = "Preferences";
const DEBUG_INK: egui::Color32 = theme::GROUP_8;
const DENSITY_GLYPHS: [(u8, &str); 3] = [(1, "rows_compact"), (0, "rows"), (2, "rows_large")];
const TEST_TONE_HZ: f32 = 660.0;
const TEST_TONE_S: f32 = 0.25;
const TEST_TONE_RATE: f32 = 44_100.0;
const TEST_TONE_GAIN: f32 = 0.4;

impl Shell {
    // QA-0054 (owner's pick: preview pane). The size slider only changes the small preview while it is dragged:
    // zooming the real window under the mouse made the dialog jump. It is applied when the slider is let go.
    pub(super) fn prefs_window(&mut self, ctx: &egui::Context) {
        if !matches!(self.info, Some(Info::Prefs)) {
            self.prefs_zoom = None;
            return;
        }
        let live = ctx.zoom_factor();
        let mut zoom = self.prefs_zoom.unwrap_or(live);
        let mut apply: Option<f32> = None;
        let mut open = true;
        window::Window::new(PREFS_TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        theme::grid("prefs").num_columns(2).show(ui, |ui| {
                            icon_label(ui, "rows", "Layout", DISPLAY_INK);
                            ui.horizontal(|ui| {
                                for (kind, name, density_zoom, tip) in theme::DENSITIES {
                                    let glyph = DENSITY_GLYPHS.iter().find(|d| d.0 == kind).map_or("rows", |d| d.1);
                                    if theme::icon_text_button(ui, glyph, name, self.prefs.density == kind, tip).clicked() {
                                        self.prefs.density = kind;
                                        theme::set_density(ctx, kind);
                                        apply = Some(density_zoom);
                                    }
                                }
                            });
                            ui.end_row();
                            icon_label(ui, "scale", "Interface size", DISPLAY_INK);
                            let r = ui
                                .add(
                                    theme::slider(&mut zoom, ZOOM_MIN..=ZOOM_MAX)
                                        .step_by(0.05)
                                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                                )
                                .on_hover_text("Drag to see it in the preview; Kiln changes when you let go. Ctrl + and Ctrl - also work");
                            // While the button is held the value only moves the preview; it is applied on release (or at once from the keyboard).
                            if r.drag_stopped() || (r.changed() && !r.is_pointer_button_down_on()) {
                                apply = Some(zoom);
                            }
                            ui.end_row();
                            ui.label("");
                            ui.horizontal(|ui| {
                                for p in SIZE_PRESETS {
                                    let label = format!("{:.0}%", p * 100.0);
                                    if theme::icon_text_button(ui, "fit", &label, (live - p).abs() < 0.01, "Use this interface size")
                                        .clicked()
                                    {
                                        apply = Some(p);
                                    }
                                }
                            });
                            ui.end_row();
                            icon_label(ui, "volume", "Volume", SOUND_INK);
                            ui.horizontal(|ui| {
                                let mut level = 1.0 - self.prefs.volume_down;
                                if ui
                                    .add_enabled(
                                        !self.prefs.muted,
                                        theme::slider(&mut level, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                                    )
                                    .on_disabled_hover_text("Turn Mute off to change the volume")
                                    .on_hover_text("Every sound Kiln plays. A running game keeps its own volume")
                                    .changed()
                                {
                                    self.prefs.volume_down = 1.0 - level;
                                }
                                if theme::icon_btn_if(ui, !self.prefs.muted, "play", "Play a test sound at this volume")
                                    .on_disabled_hover_text("Turn Mute off to hear it")
                                    .clicked()
                                {
                                    crate::sfx::play::pcm(std::sync::Arc::new(test_tone()), TEST_TONE_GAIN, 0.0, 0);
                                }
                            });
                            ui.end_row();
                            icon_label(ui, "mute", "Mute", SOUND_INK);
                            crate::forge_ui::toggle(ui, &mut self.prefs.muted, "", "No sound from Kiln. A running game keeps its own");
                            ui.end_row();
                            icon_label(ui, "chart", "Feature usage", USAGE_INK);
                            let mut counting = crate::ui::usage::is_on();
                            if crate::forge_ui::toggle(
                                ui,
                                &mut counting,
                                "",
                                "Count which features you use, on this computer only. File > Feature usage shows it. The only switch for it",
                            ) {
                                self.set_usage(counting);
                            }
                            ui.end_row();
                            // Test builds only (owner, 2026-12-21): tools for checking Kiln itself.
                            if crate::update::is_preview(crate::update::VERSION) {
                                icon_label(ui, "bug", "Debug", DEBUG_INK);
                                ui.horizontal(|ui| {
                                    let mut overlay = theme::dev();
                                    if theme::kit::switch(ui, &mut overlay, "Developer overlay", "")
                                        .on_hover_text("Timings and counters over the window (Ctrl+Shift+D)")
                                        .clicked()
                                    {
                                        theme::toggle_dev();
                                    }
                                    let mut names = crate::ui::usage::names_shown();
                                    if theme::kit::switch(ui, &mut names, "Control names", "")
                                        .on_hover_text("Every control's name over it; red outline: no name")
                                        .clicked()
                                    {
                                        crate::ui::usage::toggle_names();
                                    }
                                });
                                ui.end_row();
                            }
                        });
                    });
                    ui.add_space(theme::SPACE_L);
                    preview(ui, zoom / live).on_hover_text("Kiln at this layout and size. It follows the size slider while you drag it");
                });
            });
        if let Some(z) = apply {
            ctx.set_zoom_factor(z);
        }
        self.prefs_zoom = if apply.is_some() || zoom == live { None } else { Some(zoom) };
        if !open || theme::pressed_outside_windows(ctx) {
            self.info = None;
        }
    }
}

fn icon_label(ui: &mut egui::Ui, glyph: &str, text: &str, ink: egui::Color32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(theme::text::ICON, theme::text::ICON), egui::Sense::hover());
        theme::glyph(ui.painter(), glyph, rect.center(), ink);
        ui.label(egui::RichText::new(text).color(theme::TEXT_SECONDARY));
    });
}

fn test_tone() -> crate::sfx::Pcm {
    let n = (TEST_TONE_S * TEST_TONE_RATE) as usize;
    let data = (0..n)
        .map(|i| {
            let t = i as f32 / TEST_TONE_RATE;
            let fade = 1.0 - i as f32 / n as f32;
            (std::f32::consts::TAU * TEST_TONE_HZ * t).sin() * fade * fade
        })
        .collect();
    crate::sfx::Pcm { data, rate: TEST_TONE_RATE }
}

// A small Kiln drawn with the current layout's spacing, scaled by how far the size slider is from the real size.
fn preview(ui: &mut egui::Ui, scale: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(PREVIEW, egui::Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    let sp = ui.spacing().clone();
    let s = scale;
    let body = egui::FontId::proportional(theme::text::BODY * s);
    let heading = egui::FontId::new(theme::text::HEADING * s, theme::semibold());
    let row = sp.interact_size.y * s;
    let gap = sp.item_spacing.y * s;
    let pad = sp.button_padding * s;
    p.rect_filled(rect, theme::SPACE_M, theme::BACKGROUND);
    let strip = egui::Rect::from_min_size(rect.min, vec2(rect.width(), row + 2.0 * gap));
    p.rect_filled(strip, 0.0, theme::DOCK);
    let mut x = strip.left() + gap;
    for (name, on) in [("Paint", true), ("Model", false)] {
        let g = p.layout_no_wrap(name.to_string(), body.clone(), if on { theme::TEXT } else { theme::TEXT_SECONDARY });
        let r = egui::Rect::from_min_size(egui::pos2(x, strip.top() + gap), vec2(g.size().x + 2.0 * pad.x, row));
        p.rect_filled(r, theme::SPACE_S * s, if on { theme::SELECTED } else { theme::CONTROL });
        if on {
            p.line_segment([r.left_bottom(), r.right_bottom()], egui::Stroke::new(theme::SPACE_XS * s, theme::ACCENT));
        }
        p.galley(egui::pos2(r.left() + pad.x, r.center().y - g.size().y / 2.0), g, theme::TEXT);
        x = r.right() + gap;
    }
    let side = egui::Rect::from_min_max(strip.left_bottom(), egui::pos2(rect.left() + PREVIEW_SIDE_W * s, rect.bottom()));
    p.rect_filled(side, 0.0, theme::DOCK);
    let mut y = side.top() + gap;
    for (name, ink) in [("Brush", theme::GROUP_1), ("Layers", theme::GROUP_6), ("Colour", theme::GROUP_2)] {
        let dot = theme::SPACE_S * s;
        p.circle_filled(egui::pos2(side.left() + gap + dot, y + row / 2.0), dot, ink);
        let g = p.layout_no_wrap(name.to_string(), body.clone(), theme::TEXT_SECONDARY);
        p.galley(egui::pos2(side.left() + 2.0 * gap + 2.0 * dot, y + (row - g.size().y) / 2.0), g, theme::TEXT);
        y += row + gap;
    }
    let card = egui::Rect::from_min_max(
        egui::pos2(side.right() + 2.0 * gap, side.top() + 2.0 * gap),
        egui::pos2(rect.right() - 2.0 * gap, rect.bottom() - 2.0 * gap),
    );
    p.rect_filled(card, theme::SPACE_M * s, theme::DOCK);
    let mut y = card.top() + 2.0 * gap;
    let g = p.layout_no_wrap("Heading".to_string(), heading, theme::TEXT);
    let h = g.size().y;
    p.galley(egui::pos2(card.left() + 2.0 * gap, y), g, theme::TEXT);
    y += h + gap;
    for w in [0.9, 0.6] {
        let bar =
            egui::Rect::from_min_size(egui::pos2(card.left() + 2.0 * gap, y), vec2((card.width() - 4.0 * gap) * w, theme::SPACE_M * s));
        p.rect_filled(bar, theme::SPACE_S * s, theme::CONTROL);
        y += theme::SPACE_M * s + gap;
    }
    let g = p.layout_no_wrap("Add".to_string(), body, theme::TEXT);
    let b = egui::Rect::from_min_size(egui::pos2(card.left() + 2.0 * gap, y + gap), vec2(g.size().x + 2.0 * pad.x, row));
    p.rect_filled(b, theme::SPACE_S * s, theme::CONTROL);
    p.galley(egui::pos2(b.left() + pad.x, b.center().y - g.size().y / 2.0), g, theme::TEXT);
    // The owner's mockup frames the preview: without it the small Kiln's panels melt into the window.
    p.rect_stroke(rect, theme::SPACE_M, egui::Stroke::new(theme::BORDER_WIDTH, theme::SEPARATOR), egui::StrokeKind::Inside);
    resp
}
