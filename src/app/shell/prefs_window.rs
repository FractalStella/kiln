use super::*;

const ZOOM_MIN: f32 = 0.7;
const ZOOM_MAX: f32 = 2.0;
const SIZE_PRESETS: [f32; 4] = [0.9, 1.0, 1.25, 1.5];
const PREVIEW: egui::Vec2 = vec2(300.0, 190.0);
const PREVIEW_SIDE_W: f32 = 96.0;
const PREVIEW_ROUND: f32 = 6.0;
const DISPLAY_INK: egui::Color32 = theme::INFO;
const SOUND_INK: egui::Color32 = theme::SUCCESS;
const TEST_TONE_HZ: f32 = 660.0;
const TEST_TONE_S: f32 = 0.25;
const TEST_TONE_RATE: f32 = 44_100.0;
const TEST_TONE_GAIN: f32 = 0.4;

impl Shell {
    // QA-0054 (owner's pick: preview pane). The size slider only changes the small preview while it is dragged:
    // zooming the real window under the mouse made the dialog jump. It is applied when the slider is let go.
    pub(super) fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.show_prefs {
            self.prefs_zoom = None;
            return;
        }
        let live = ctx.zoom_factor();
        let mut zoom = self.prefs_zoom.unwrap_or(live);
        let mut apply: Option<f32> = None;
        let mut open = true;
        egui::Window::new("Preferences")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        theme::grid("prefs").num_columns(2).show(ui, |ui| {
                            icon_label(ui, "grid", "Layout", DISPLAY_INK);
                            ui.horizontal(|ui| {
                                for (kind, name, density_zoom, tip) in theme::DENSITIES {
                                    if theme::icon_text_button(ui, "grid", name, self.prefs.density == kind, tip).clicked() {
                                        self.prefs.density = kind;
                                        theme::set_density(ctx, kind);
                                        apply = Some(density_zoom);
                                    }
                                }
                            });
                            ui.end_row();
                            icon_label(ui, "fit", "Interface size", DISPLAY_INK);
                            let r = ui
                                .add(
                                    theme::slider(&mut zoom, ZOOM_MIN..=ZOOM_MAX)
                                        .step_by(0.05)
                                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                                )
                                .on_hover_text("Drag to see it in the preview; Kiln changes when you let go. Ctrl + and Ctrl - also work");
                            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                                apply = Some(zoom);
                            }
                            ui.end_row();
                            ui.label("");
                            ui.horizontal(|ui| {
                                for p in SIZE_PRESETS {
                                    let label = format!("{:.0}%", p * 100.0);
                                    if ui
                                        .selectable_label((live - p).abs() < 0.01, label)
                                        .on_hover_text("Use this interface size")
                                        .clicked()
                                    {
                                        apply = Some(p);
                                    }
                                }
                            });
                            ui.end_row();
                            icon_label(ui, "music", "Volume", SOUND_INK);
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
                                if theme::icon_btn(ui, "play", "Play a test sound at this volume").clicked() {
                                    crate::sfx::play::set_master(if self.prefs.muted { 0.0 } else { 1.0 - self.prefs.volume_down });
                                    crate::sfx::play::pcm(std::sync::Arc::new(test_tone()), TEST_TONE_GAIN, 0.0, 0);
                                }
                            });
                            ui.end_row();
                            icon_label(ui, "music", "Mute", SOUND_INK);
                            crate::forge_ui::toggle(ui, &mut self.prefs.muted, "", "No sound from Kiln. A running game keeps its own");
                            ui.end_row();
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
        self.show_prefs = open && !theme::pressed_outside_windows(ctx);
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
    p.rect_filled(rect, PREVIEW_ROUND, theme::BACKGROUND);
    let strip = egui::Rect::from_min_size(rect.min, vec2(rect.width(), row + 2.0 * gap));
    p.rect_filled(strip, 0.0, theme::SURFACE);
    let mut x = strip.left() + gap;
    for (name, on) in [("Paint", true), ("Code", false)] {
        let g = p.layout_no_wrap(name.to_string(), body.clone(), if on { theme::TEXT } else { theme::TEXT_SECONDARY });
        let r = egui::Rect::from_min_size(egui::pos2(x, strip.top() + gap), vec2(g.size().x + 2.0 * pad.x, row));
        p.rect_filled(r, 4.0 * s, if on { theme::SURFACE_SELECTED } else { theme::SURFACE_RAISED });
        if on {
            p.line_segment([r.left_bottom(), r.right_bottom()], egui::Stroke::new(2.0 * s, theme::ACCENT));
        }
        p.galley(egui::pos2(r.left() + pad.x, r.center().y - g.size().y / 2.0), g, theme::TEXT);
        x = r.right() + gap;
    }
    let side = egui::Rect::from_min_max(strip.left_bottom(), egui::pos2(rect.left() + PREVIEW_SIDE_W * s, rect.bottom()));
    p.rect_filled(side, 0.0, theme::SURFACE);
    let mut y = side.top() + gap;
    for (name, ink) in [("Brush", theme::ACCENT), ("Layers", theme::INFO), ("Colour", theme::DECORATION)] {
        let dot = 4.0 * s;
        p.circle_filled(egui::pos2(side.left() + gap + dot, y + row / 2.0), dot, ink);
        let g = p.layout_no_wrap(name.to_string(), body.clone(), theme::TEXT_SECONDARY);
        p.galley(egui::pos2(side.left() + 2.0 * gap + 2.0 * dot, y + (row - g.size().y) / 2.0), g, theme::TEXT);
        y += row + gap;
    }
    let card = egui::Rect::from_min_max(
        egui::pos2(side.right() + 2.0 * gap, side.top() + 2.0 * gap),
        egui::pos2(rect.right() - 2.0 * gap, rect.bottom() - 2.0 * gap),
    );
    p.rect_filled(card, PREVIEW_ROUND * s, theme::SURFACE);
    let mut y = card.top() + 2.0 * gap;
    let g = p.layout_no_wrap("Heading".to_string(), heading, theme::TEXT);
    let h = g.size().y;
    p.galley(egui::pos2(card.left() + 2.0 * gap, y), g, theme::TEXT);
    y += h + gap;
    for w in [0.9, 0.6] {
        let bar = egui::Rect::from_min_size(egui::pos2(card.left() + 2.0 * gap, y), vec2((card.width() - 4.0 * gap) * w, 6.0 * s));
        p.rect_filled(bar, 3.0 * s, theme::SURFACE_RAISED);
        y += 6.0 * s + gap;
    }
    let g = p.layout_no_wrap("Add".to_string(), body, theme::TEXT);
    let b = egui::Rect::from_min_size(egui::pos2(card.left() + 2.0 * gap, y + gap), vec2(g.size().x + 2.0 * pad.x, row));
    p.rect_filled(b, 4.0 * s, theme::SURFACE_RAISED);
    p.galley(egui::pos2(b.left() + pad.x, b.center().y - g.size().y / 2.0), g, theme::TEXT);
    p.rect_stroke(rect, PREVIEW_ROUND, egui::Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
    resp
}
