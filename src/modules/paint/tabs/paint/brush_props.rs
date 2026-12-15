//! The current brush's settings in Paint's Tool properties dock (QA-0126): a header with the brush's sample stroke,
//! then Tip, Stroke, Pen pressure and Pen tilt folded groups of bar sliders, as the painting apps lay brush settings out.

use super::Paint;
use crate::gfx::brush::settings::{APPS, Vals, paint_app_index};
use crate::theme::{self, BarSlider, GROUP_2, GROUP_4, GROUP_5};
use eframe::egui;

/// The header's sample stroke is drawn this much taller than the list's rows.
const HEADER_H: f32 = 28.0;
/// Size of the "Draws like" badges.
const BADGE: f32 = 22.0;
/// A brush's size range in pixels.
const SIZE_RANGE: std::ops::RangeInclusive<f32> = 1.0..=500.0;

/// One brush number as a bar slider; true when it changed. `tip` says what it does.
fn bar(
    ui: &mut egui::Ui,
    v: &mut Vals,
    id: &str,
    label: &str,
    tip: &str,
    icon: (&str, egui::Color32),
    range: std::ops::RangeInclusive<f32>,
) {
    let mut x = v.num(id);
    let suffix = match id {
        "size" => " px",
        "angle" | "impasto_light" => "°",
        "wet_time" => " s",
        _ => " %",
    };
    let mut slider = BarSlider::new(&mut x, range, label).icon(icon.0, icon.1).suffix(suffix);
    if id == "size" {
        slider = slider.logarithmic().decimals(1);
    }
    if ui.add(slider).on_hover_text(tip).changed() {
        v.set(id, x);
    }
}

impl Paint {
    /// The current brush's settings; its other settings (tip picture, grain, dual tip, spray, colour jitter) are edited in the
    /// Brushes module, which shares the brush library. `eraser` is the smooth eraser, which has no shape, colour or "draws like".
    pub(super) fn brush_properties(&mut self, ui: &mut egui::Ui, eraser: bool) -> bool {
        let changed = self.brush_original(&self.opts.brush.uuid).is_some_and(|b| !b.same_as(&self.opts.brush));
        let mut reset = false;
        if !eraser {
            reset = self.brush_header(ui, changed);
        }
        let size_tip = format!(
            "How wide the brush is ({} and {} change it)",
            super::actions::keys(&super::actions::SMALLER),
            super::actions::keys(&super::actions::BIGGER)
        );
        let flat = self.opts.brush.vals.num("roundness") < 99.9;
        let id = ui.make_persistent_id("brush_props");
        let saved: u8 = ui.data_mut(|d| d.get_persisted(id.with("tab"))).unwrap_or(0);
        let mut tabs = vec![(0u8, "nib", "Tip", "Size, shape and edge of the brush"), (1, "pen", "Stroke", "Opacity, flow and steadiness")];
        if !eraser {
            tabs.push((2, "paint", "Paint", "How colours mix, and a brush that carries paint"));
        }
        tabs.push((3, "pencil", "Pressure", "What a harder press changes"));
        tabs.push((4, "tilt", "Tilt", "What leaning the pen changes"));
        let mut tab = if tabs.iter().any(|t| t.0 == saved) { saved } else { 0 };
        ui.horizontal_wrapped(|ui| {
            for &(k, icon, name, tip) in &tabs {
                if theme::icon_text_button(ui, icon, if k == tab { name } else { "" }, k == tab, &format!("{name}: {tip}")).clicked() {
                    tab = k;
                    ui.data_mut(|d| d.insert_persisted(id.with("tab"), tab));
                }
            }
        });
        ui.add_space(2.0);
        if tab == 0 && !eraser {
            super::tip_picker::tip_picker(ui, &mut self.opts.brush);
        }
        let b = &mut self.opts.brush.vals;
        match tab {
            0 => {
                bar(ui, b, "size", "Size", &size_tip, ("scale", GROUP_2), SIZE_RANGE);
                if !eraser {
                    bar(
                        ui,
                        b,
                        "roundness",
                        "Round",
                        "100 % is a round tip; lower is a flat, calligraphy tip",
                        ("nib", GROUP_2),
                        5.0..=100.0,
                    );
                    if flat {
                        bar(ui, b, "angle", "Angle", "The flat tip's angle", ("rotate", GROUP_2), -90.0..=90.0);
                    }
                }
                bar(ui, b, "hardness", "Hard", "How crisp the edge is", ("blend", GROUP_2), 0.0..=100.0);
            }
            1 => {
                bar(ui, b, "opacity", "Opacity", "The darkest one stroke can get (number keys)", ("mask", GROUP_5), 1.0..=100.0);
                bar(ui, b, "flow", "Flow", "How fast colour builds up", ("fog", GROUP_5), 1.0..=100.0);
                bar(ui, b, "stabilize", "Steady", "Smooths out a shaky hand", ("curve", GROUP_5), 0.0..=95.0);
            }
            2 => Self::paint_tab(ui, b),
            3 => {
                if eraser {
                    super::pressure_panel::rows_for(ui, b, &["size_dyn", "opacity_dyn"]);
                } else {
                    super::pressure_panel::rows(ui, b);
                }
            }
            _ => {
                let ids: &[&str] = match (eraser, flat) {
                    (true, _) => &["size_dyn", "opacity_dyn"],
                    (false, false) => &["size_dyn", "opacity_dyn", "flow_dyn", "roundness_dyn"],
                    (false, true) => &["size_dyn", "opacity_dyn", "flow_dyn", "roundness_dyn", "angle_dyn"],
                };
                super::pressure_panel::tilt_rows(ui, b, ids);
            }
        }
        reset
    }

    /// Colour mixing and the wet brush's settings.
    fn paint_tab(ui: &mut egui::Ui, b: &mut Vals) {
        let mut mix = b.pick("mixing");
        let items =
            [(0, "Digital", "Colours mix like light on a screen"), (1, "Pigment", "Colours mix like paint: yellow over blue gives green")];
        if theme::segmented(ui, &mut mix, &items) {
            b.set("mixing", mix as f32);
        }
        flag(ui, b, "wet_on", "Carry paint", "The brush carries paint: it picks up the colour it passes over and drags it along");
        if b.on("wet_on") {
            bar(
                ui,
                b,
                "wet_load",
                "Load",
                "Paint on the brush at the start; 0 carries only what it picks up, like a finger",
                ("paint", GROUP_4),
                0.0..=100.0,
            );
            bar(
                ui,
                b,
                "wet_drag",
                "Drag",
                "How long the brush keeps its paint: low picks up the colour under it at once, high drags it far",
                ("curve", GROUP_4),
                0.0..=100.0,
            );
            bar(ui, b, "wet_dilution", "Water", "Thins the paint and mixes it with what is under it", ("fog", GROUP_4), 0.0..=100.0);
            bar(
                ui,
                b,
                "wet_blur",
                "Soften",
                "Takes the average colour around the tip, like the Blur brush",
                ("blend", GROUP_4),
                0.0..=100.0,
            );
            ui.horizontal_wrapped(|ui| {
                flag(ui, b, "wet_clean", "Clean brush", "Every stroke starts with fresh paint; off keeps what the last stroke carried");
                flag(ui, b, "wet_all", "Sample all layers", "Picks up colour from every visible layer, not only this one");
                flag(ui, b, "wet_dry", "Dry brush", "As the paint runs low the stroke breaks up on the grain and gets thinner");
            });
        }
        // Thick paint and watercolour (QA-0208): they work with or without carried paint.
        bar(
            ui,
            b,
            "impasto",
            "Impasto",
            "Thick paint: the stroke stands up and catches the light on its ridges",
            ("sculpt", GROUP_4),
            0.0..=100.0,
        );
        if b.num("impasto") > 0.0 {
            bar(
                ui,
                b,
                "impasto_light",
                "Light",
                "Where the light on thick paint comes from: 90 is the top",
                ("light", GROUP_4),
                0.0..=360.0,
            );
        }
        bar(
            ui,
            b,
            "bleed",
            "Bleed",
            "When the pen lifts the paint runs out into the paper, further where it is still wet",
            ("liquid", GROUP_4),
            0.0..=100.0,
        );
        if b.num("bleed") > 0.0 {
            bar(
                ui,
                b,
                "wet_time",
                "Stays wet",
                "How long a bled stroke keeps the paper wet for the next one",
                ("loop", GROUP_4),
                0.0..=60.0,
            );
        }
        bar(
            ui,
            b,
            "granulate",
            "Granulation",
            "The pigment settles into the paper's grain, lighter on its peaks",
            ("patterns", GROUP_4),
            0.0..=100.0,
        );
    }

    /// Sample stroke with the name under it, the settings window, Reset and "Draws like". True when Reset was pressed.
    fn brush_header(&mut self, ui: &mut egui::Ui, changed: bool) -> bool {
        let ctx = ui.ctx().clone();
        let brush = self.opts.brush.clone();
        let texture = self.brush_preview(&ctx, &brush);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEADER_H), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 4.0, theme::FIELD);
        let img = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width() - 8.0, HEADER_H - 8.0));
        p.image(texture.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), theme::NO_TINT);
        resp.on_hover_text(format!("{}: the current brush", brush.name));
        let mut reset = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&brush.name).size(theme::text::HEADING).color(theme::TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let open = self.brush_pop.is_some();
                let tip = "Every setting Paint uses, by category, in a small window (Open in Brushes there for the rest)";
                let mut shown = open;
                if theme::icon_toggle(ui, &mut shown, "gear", tip).clicked() {
                    self.brush_pop = if open { None } else { Some("Brush") };
                }
                if changed {
                    reset = theme::icon_btn(ui, "undo", "Reset brush to how it is saved").clicked();
                }
            });
        });
        let app = self.opts.brush.vals.pick("paint_app").min(3);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Draws like").color(theme::TEXT_SECONDARY));
            for &(bit, name) in APPS.iter() {
                let k = paint_app_index(bit);
                let tip = if k == 0 {
                    "Paint's own rules: flow builds up to the opacity".to_string()
                } else {
                    format!("Paint this brush the way {name} does")
                };
                if crate::gfx::brush::badge::pick(ui, bit, app == k, BADGE).on_hover_text(format!("{name}: {tip}")).clicked() {
                    self.opts.brush.vals.set("paint_app", k as f32);
                }
            }
        });
        reset
    }
}

/// An on/off setting as a chip.
fn flag(ui: &mut egui::Ui, v: &mut Vals, id: &str, label: &str, tip: &str) {
    let mut on = v.on(id);
    if theme::chip_toggle(ui, &mut on, label).on_hover_text(tip).changed() {
        v.set(id, on as u8 as f32);
    }
}
