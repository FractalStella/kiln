//! Paint's drop-down panels under the tool bar (owner 2026-12-16, mockup paint-redesign/docks/brush_dropdown.png):
//! the brush settings under the brush button, like Procreate's, and the gradient's stops and the symmetry's settings
//! under their buttons. They replace the Tool properties dock. The brush settings are one list of sections (the
//! dock's Tip/Stroke/Paint/Pressure/Tilt tabs and the category icons of the compact settings merged), so every
//! setting is listed once.

use super::tools::Opts;
use super::{Paint, Tool};
use crate::gfx::brush::settings::{APPS, Dyn, K, KILN, PRESS, RAND, ROUND_TIP, S, TABLE, Vals, find, paint_app_index};
use crate::theme::{self, size};
use eframe::egui::{self, Rect, Sense, vec2};

/// Which drop-down is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Drop {
    Brush,
    Gradient,
    Symmetry,
}

/// The brush panel's width and its section list's width.
const BRUSH_W: f32 = 500.0;
const LIST_W: f32 = 170.0;
/// The gradient and symmetry panels' width.
const SMALL_W: f32 = 300.0;
/// The header's stroke sample, drawn this tall.
const SAMPLE_H: f32 = 44.0;
/// A brush's size range in pixels.
const SIZE_RANGE: std::ops::RangeInclusive<f32> = 1.0..=500.0;
/// A pick-one setting's drop-down.
const COMBO_W: f32 = 130.0;
/// The gradient's two-colour strip.
const STRIP_H: f32 = 18.0;

/// The sections in order: name, icon, what it holds, and whether the smooth eraser (which has no shape, colour or
/// paint of its own) shows it.
const SECTIONS: [(&str, &str, &str, bool); 11] = [
    ("Tip shape", "nib", "The tip's picture, size, roundness and edge", true),
    ("Stroke", "pen", "Opacity, flow, spacing and how the stroke blends", true),
    ("Pressure", "pencil", "What a harder press changes", true),
    ("Tilt", "tilt", "What leaning the pen changes", true),
    ("Motion", "wind", "What the stroke's speed and direction change", true),
    ("Paint mixing", "paint", "How colours mix, and a brush that carries paint", false),
    ("Grain", "patterns", "The brush's texture and the canvas's paper", false),
    ("Colour dynamics", "sparkle", "Colour that changes along the stroke", false),
    ("Spray", "scatter", "Small dabs sprayed around the tip", false),
    ("Edges", "effect", "Watercolour edges", false),
    ("Stabilizer", "curve", "Smooths out a shaky hand", true),
];

impl Paint {
    /// Wires a tool bar button to drop-down `kind`: a click opens it under the button, a second click closes it.
    pub(super) fn drop_button(&mut self, r: &egui::Response, kind: Drop) {
        let open = self.drop_open(kind);
        if r.clicked() {
            self.drop = (!open).then_some((kind, r.rect));
        } else if open {
            self.drop = Some((kind, r.rect));
        }
        if self.drop_open(kind) {
            self.drop_seen = true;
        }
    }

    pub(super) fn drop_open(&self, kind: Drop) -> bool {
        self.drop.is_some_and(|(k, _)| k == kind)
    }

    /// The open drop-down, drawn after the tool bar. It closes when its button was not drawn this frame (another
    /// tool, the transform box), on Esc and on a press outside it.
    pub(super) fn drops_ui(&mut self, ctx: &egui::Context) {
        let seen = std::mem::take(&mut self.drop_seen);
        let Some((kind, at)) = self.drop else { return };
        if !seen {
            self.drop = None;
            return;
        }
        let (id, width) = match kind {
            Drop::Brush => ("paint_brush_drop", BRUSH_W),
            Drop::Gradient => ("paint_gradient_drop", SMALL_W),
            Drop::Symmetry => ("paint_symmetry_drop", SMALL_W),
        };
        // A design width, never wider than the window: a small window shows the panel narrower, not cut off.
        let width = width.min(ctx.content_rect().width() - 2.0 * size::GAP_L);
        let open = crate::ui::dock::drop_panel(ctx, id, at, width, |ui| match kind {
            Drop::Brush => self.brush_drop(ui),
            Drop::Gradient => inset(ui, |ui| self.gradient_drop(ui)),
            // No heading: the drop-down hangs under the Symmetry button, which already names it.
            Drop::Symmetry => inset(ui, |ui| self.symmetry_rows(ui)),
        });
        if !open {
            self.drop = None;
        }
    }

    /// The brush settings. The smooth eraser edits its own brush: it is swapped in for the panel's run, then put back.
    fn brush_drop(&mut self, ui: &mut egui::Ui) {
        let eraser = self.tool == Tool::Eraser;
        if eraser {
            std::mem::swap(&mut self.opts.brush, &mut self.opts.eraser_brush);
        }
        let reset = self.brush_drop_body(ui, eraser);
        if eraser {
            std::mem::swap(&mut self.opts.brush, &mut self.opts.eraser_brush);
        }
        if reset {
            self.reset_brush();
        }
    }

    /// Header, then the section list on the left and the picked section's rows on the right. True when Reset was
    /// pressed. `brush_pop` keeps the section shown.
    fn brush_drop_body(&mut self, ui: &mut egui::Ui, eraser: bool) -> bool {
        let reset = inset(ui, |ui| self.brush_drop_header(ui, eraser));
        let line = |ui: &mut egui::Ui, size: egui::Vec2| {
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(r, 0.0, theme::SEPARATOR);
        };
        let w = ui.available_width();
        line(ui, vec2(w, theme::BORDER_WIDTH));
        let shows = |s: &(&str, &str, &str, bool)| s.3 || !eraser;
        let mut sec = self.brush_pop.filter(|p| SECTIONS.iter().any(|s| s.0 == *p && shows(s))).unwrap_or(SECTIONS[0].0);
        // As tall as the section list, no taller (a fixed height left half the panel empty), and within the window:
        // a longer section scrolls beside the list.
        let rows = SECTIONS.iter().filter(|s| shows(*s)).count() as f32 * size::ROW + size::GAP_S;
        let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - size::GAP_L;
        let body_h = rows.min(room.max(4.0 * size::ROW));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(vec2(LIST_W, body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(vec2(LIST_W, body_h));
                ui.spacing_mut().item_spacing.y = 0.0;
                for s in SECTIONS.iter().filter(|s| shows(*s)) {
                    if section_row(ui, s.0, s.1, s.2, sec == s.0).clicked() {
                        sec = s.0;
                    }
                }
            });
            line(ui, vec2(theme::BORDER_WIDTH, body_h));
            ui.allocate_ui_with_layout(vec2(ui.available_width(), body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_height(body_h);
                // A section header inside the rows (Paper) runs its line to the clip rect's edges: keep it to this
                // column, off the list. The picked section has no header of its own: its list row names it.
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                egui::Frame::NONE.inner_margin(egui::Margin::symmetric(size::INSET as i8, 0)).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("paint_brush_drop_rows").auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = size::GAP_S;
                        self.brush_section(ui, sec, eraser);
                    });
                });
            });
        });
        self.brush_pop = Some(sec);
        reset
    }

    /// The stroke sample, the brush's name (and "edited" once changed), "Draws like", Reset and Open in Brushes.
    /// True when Reset was pressed.
    fn brush_drop_header(&mut self, ui: &mut egui::Ui, eraser: bool) -> bool {
        let ctx = ui.ctx().clone();
        let brush = self.opts.brush.clone();
        // While a slider is held the last sample stays: one is made on release, not one per value passed (B17).
        let texture = match (self.brush_preview_ready(&brush), &self.brush_sample) {
            (Some(t), _) => t,
            (None, Some(last)) if ctx.input(|i| i.pointer.any_down()) => last.clone(),
            _ => self.brush_preview(&ctx, &brush),
        };
        self.brush_sample = Some(texture.clone());
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SAMPLE_H), Sense::hover());
        // The sample is an exact picture of the brush: drawn on the field colour, never over the wallpaper.
        ui.painter().rect_filled(rect, size::GAP_S, theme::FIELD);
        let t = texture.size_vec2();
        let scale = ((SAMPLE_H - 2.0 * size::GAP_S) / t.y).min((rect.width() - 2.0 * size::GAP_M) / t.x);
        let img = Rect::from_center_size(rect.center(), t * scale);
        ui.painter().image(texture.id(), img, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), theme::NO_TINT);
        resp.on_hover_text(format!("{}: the current brush", brush.name));
        let changed = !eraser && self.brush_original(&brush.uuid).is_some_and(|b| !b.same_as(&brush));
        let mut reset = false;
        ui.horizontal(|ui| {
            let name = if eraser { "Eraser" } else { brush.name.as_str() };
            ui.add(egui::Label::new(egui::RichText::new(name).size(theme::text::PANEL).strong().color(theme::TEXT)).truncate());
            if changed {
                ui.label(egui::RichText::new("edited").color(theme::TEXT_MUTED));
            }
            if eraser {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_btn(ui, "open", "Open in Brushes: every setting, tip and grain pictures included").clicked() {
                    crate::gfx::brush::library::send_to_editor(&self.opts.brush);
                    crate::modules::request_tab("brushes");
                }
                reset = theme::icon_btn_if(ui, changed, "undo", "Reset the brush to how it is saved").clicked();
                self.draws_like(ui);
            });
        });
        reset
    }

    /// "Draws like" as a drop-down: whose rules the brush paints by.
    fn draws_like(&mut self, ui: &mut egui::Ui) {
        let app = self.opts.brush.vals.pick("paint_app").min(APPS.len() - 1);
        let name = APPS.iter().find(|a| paint_app_index(a.0) == app).map_or("Kiln Paint", |a| a.1);
        let mut pick = app;
        egui::ComboBox::from_id_salt("paint_draws_like").selected_text(format!("Draws like {name}")).show_ui(ui, |ui| {
            for &(bit, name) in APPS.iter() {
                let k = paint_app_index(bit);
                let tip = if k == 0 {
                    "Paint's own rules: flow builds up to the opacity".to_string()
                } else {
                    format!("Paint this brush the way {name} does")
                };
                ui.selectable_value(&mut pick, k, name).on_hover_text(tip);
            }
        });
        if pick != app {
            self.opts.brush.vals.set("paint_app", pick as f32);
        }
    }

    /// The rows of section `sec`.
    fn brush_section(&mut self, ui: &mut egui::Ui, sec: &str, eraser: bool) {
        if sec == "Grain" {
            table(ui, &mut self.opts.brush.vals, "Grain & texture", &["grain_depth_dyn"]);
            paper_rows(ui, &mut self.opts);
            return;
        }
        if sec == "Tip shape" && !eraser {
            super::tip_picker::tip_picker(ui, &mut self.opts.brush);
        }
        let flat = self.opts.brush.vals.num("roundness") < 99.9;
        // A flat tip or a picture shows its angle; a round computed tip looks the same at every angle.
        let turns = flat || self.opts.brush.vals.pick("tip_kind") != ROUND_TIP;
        let b = &mut self.opts.brush.vals;
        match sec {
            "Tip shape" => {
                let tip = format!(
                    "How wide the brush is ({} and {} change it)",
                    super::actions::keys(&super::actions::SMALLER),
                    super::actions::keys(&super::actions::BIGGER)
                );
                num(ui, b, "size", "Size", &tip, SIZE_RANGE);
                if !eraser {
                    num(ui, b, "roundness", "Roundness", "100 % is a round tip; lower is a flat, calligraphy tip", 5.0..=100.0);
                    if flat {
                        num(ui, b, "angle", "Angle", "The flat tip's angle", -90.0..=90.0);
                    }
                }
                num(ui, b, "hardness", "Hardness", "How crisp the edge is", 0.0..=100.0);
                if !eraser {
                    table(ui, b, "Tip shape", &["angle", "roundness"]);
                }
            }
            "Stroke" => {
                num(ui, b, "opacity", "Opacity", "The darkest one stroke can get (number keys)", 1.0..=100.0);
                num(ui, b, "flow", "Flow", "How fast colour builds up", 1.0..=100.0);
                if !eraser {
                    table(ui, b, "Brush", &["size", "opacity", "flow", "hardness", "mixing"]);
                    table(ui, b, "Size & opacity", &[]);
                }
            }
            "Pressure" if eraser => super::pressure_panel::rows_for(ui, b, &["size_dyn", "opacity_dyn"]),
            "Pressure" => super::pressure_panel::rows(ui, b),
            "Tilt" => {
                let ids: &[&str] = match (eraser, turns) {
                    (true, _) => &["size_dyn", "opacity_dyn"],
                    (false, false) => &["size_dyn", "opacity_dyn", "flow_dyn", "roundness_dyn"],
                    (false, true) => &["size_dyn", "opacity_dyn", "flow_dyn", "roundness_dyn", "angle_dyn"],
                };
                super::pressure_panel::tilt_rows(ui, b, ids);
            }
            "Motion" => motion(ui, b, turns, eraser),
            "Paint mixing" => paint_mixing(ui, b),
            "Colour dynamics" => table(ui, b, "Color dynamics", &[]),
            "Spray" => table(ui, b, "Spray", &[]),
            "Edges" => table(ui, b, "Edges & effects", &[]),
            _ => num(ui, b, "stabilize", "Steady", "Smooths out a shaky hand", 0.0..=95.0),
        }
    }

    /// The gradient's stops: the two colours' strip with Add stops, or the multi-stop editor with Two colours, then
    /// the preset gradients.
    fn gradient_drop(&mut self, ui: &mut egui::Ui) {
        let ends = (self.paint_colour(1), self.paint_colour(2));
        let o = &mut self.opts;
        theme::section(ui, "Gradient");
        if o.gstops.len() >= 2 {
            super::gradient::editor(ui, &mut o.gstops, egui::Id::unique("paint_gradient_stops"));
            if theme::icon_text_button(ui, "switch", "Two colours", false, "Back to the brush and second colour").clicked() {
                o.gstops.clear();
            }
        } else {
            let (s, e) = super::gradient::ends(o.gmode, ends.0, ends.1);
            let two = [super::gradient::Stop { at: 0.0, col: s }, super::gradient::Stop { at: 1.0, col: e }];
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STRIP_H), Sense::hover());
            super::gradient::strip(&ui.painter_at(rect), rect, &two);
            if theme::icon_text_button(ui, "plus", "Add stops", false, "Edit the gradient with several colours").clicked() {
                o.gstops = two.to_vec();
            }
        }
        theme::section(ui, "Presets");
        super::gradient::preset_row(ui, &mut o.gstops);
    }
}

/// `add` inset like a dock's body.
fn inset<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, add).inner
}

/// One entry of the section list: icon and name across the list's width, lit while it is the one shown.
fn section_row(ui: &mut egui::Ui, name: &str, icon: &str, tip: &str, on: bool) -> egui::Response {
    let slot = theme::selected_row_slot(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on {
        theme::selected_row_paint(ui, slot, rect);
    } else if r.hovered() {
        ui.painter().rect_filled(rect, 0.0, theme::HOVER);
    }
    let p = ui.painter();
    let icon_at = egui::pos2(rect.left() + size::INSET + size::ICON / 2.0, rect.center().y);
    theme::glyph(p, icon, icon_at, if on { theme::TEXT } else { theme::TEXT_SECONDARY });
    let text_at = egui::pos2(rect.left() + size::INSET + size::ICON + size::GAP_M, rect.center().y);
    let col = if on { theme::TEXT } else { theme::TEXT_SECONDARY };
    p.text(text_at, egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(theme::text::PANEL), col);
    r.on_hover_text(tip)
}

/// One brush number as a slider row: name, rail, value. `help` says what it does.
fn num(ui: &mut egui::Ui, v: &mut Vals, id: &str, label: &str, help: &str, range: std::ops::RangeInclusive<f32>) {
    let mut x = v.num(id);
    let suffix = match id {
        "size" => " px",
        "angle" | "impasto_light" => "°",
        "wet_time" => " s",
        _ => " %",
    };
    let strong = find(id).is_some_and(|s| v.changed(s));
    let mut slider = theme::slider(&mut x, range).suffix(suffix);
    if id == "size" {
        slider = slider.logarithmic(true).max_decimals(1);
    }
    let r = theme::slider_row(ui, label, help, strong, slider);
    if r.changed() {
        v.set(id, x);
    }
    reset_menu(&r, v, id);
}

/// Right-click on a row: back to the setting's default.
fn reset_menu(r: &egui::Response, v: &mut Vals, id: &str) {
    r.context_menu(|ui| {
        if theme::menu_item_icon(ui, "undo", theme::TEXT_SECONDARY, "Back to default").clicked() {
            v.reset(id);
            ui.close();
        }
    });
}

/// Every setting of the shared brush table in section `sec` that Kiln Paint draws with, but those in `skip` (listed
/// by hand elsewhere) and the pressure ones the Pressure section lists.
fn table(ui: &mut egui::Ui, v: &mut Vals, sec: &str, skip: &[&str]) {
    let pressure: Vec<&str> = super::pressure_panel::TARGETS.iter().map(|t| t.0).collect();
    for s in TABLE.iter().filter(|s| {
        s.sec == sec
            && s.apps & KILN != 0
            && !matches!(s.k, K::Img(_))
            && s.id != "paint_app"
            && !skip.contains(&s.id)
            && !pressure.contains(&s.id)
    }) {
        match needs(s.id) {
            Some((on, why)) => {
                let enabled = v.on(on);
                theme::enabled_group(ui, enabled, why, |ui| row(ui, v, s));
            }
            None => row(ui, v, s),
        }
    }
}

/// The switch a setting only works with, and why it is greyed without it.
fn needs(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "grain_turn" => Some(("grain_moving", "Turn on Grain per stamp first: a texture fixed to the canvas cannot turn")),
        _ => None,
    }
}

/// One setting of the brush table: a slider row, a switch, a drop-down, or a pressure switch with its lowest value.
fn row(ui: &mut egui::Ui, v: &mut Vals, s: &'static S) {
    let changed = v.changed(s);
    let col = if changed { theme::TEXT } else { theme::TEXT_SECONDARY };
    match s.k {
        K::N(lo, hi, _, unit) => {
            let mut x = v.num(s.id);
            let mut sl = theme::slider(&mut x, lo..=hi).suffix(if unit.is_empty() { String::new() } else { format!(" {unit}") });
            if hi - lo > 300.0 {
                sl = sl.logarithmic(lo >= 0.0);
            }
            let r = theme::slider_row(ui, s.label, s.help, changed, sl);
            if r.changed() {
                v.set(s.id, x);
            }
            reset_menu(&r, v, s.id);
        }
        K::B(_) => {
            let mut x = v.on(s.id);
            ui.horizontal(|ui| {
                if crate::forge_ui::toggle(ui, &mut x, s.label, s.help) {
                    v.set(s.id, x as u8 as f32);
                }
            });
        }
        K::C(opts, _) => {
            let mut x = v.pick(s.id).min(opts.len() - 1);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(s.label).color(col)).on_hover_text(s.help);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt(("paint_drop", s.id)).width(COMBO_W).selected_text(opts[x]).show_ui(ui, |ui| {
                        for (i, o) in opts.iter().enumerate() {
                            ui.selectable_value(&mut x, i, *o);
                        }
                    });
                });
            });
            if x != v.pick(s.id) {
                v.set(s.id, x as f32);
            }
        }
        K::D(..) => {
            let mut d = v.dynm(s.id);
            let mut on = d.src & PRESS != 0;
            ui.horizontal(|ui| {
                if crate::forge_ui::toggle(ui, &mut on, &format!("{}: pressure", s.label), s.help) {
                    d.src = if on { d.src | PRESS } else { d.src & !PRESS };
                    v.d.insert(s.id.into(), d);
                }
            });
            if on {
                let mut m = d.min * 100.0;
                let r = theme::slider_row(
                    ui,
                    "Lightest touch",
                    "How low a light touch goes",
                    changed,
                    theme::slider(&mut m, 0.0..=100.0).suffix(" %"),
                );
                if r.changed() {
                    d.min = m / 100.0;
                    v.d.insert(s.id.into(), d);
                }
            }
        }
        K::Img(_) => {}
    }
}

/// The stroke's motion (card 236), in three groups: the tip's angle (following the line, and at random), the stamps'
/// scatter, and what the hand's speed changes. `turns` is false for a round computed tip, which looks the same at every
/// angle; the eraser gets only the speed rows for its size and opacity.
fn motion(ui: &mut egui::Ui, b: &mut Vals, turns: bool, eraser: bool) {
    if !eraser {
        if turns {
            theme::section(ui, "Direction");
            super::pressure_panel::direction_rows(ui, b);
            angle_jitter(ui, b);
        }
        theme::section(ui, "Scatter");
        for id in ["scatter", "count", "count_jitter"] {
            if let Some(s) = find(id) {
                row(ui, b, s);
            }
        }
    }
    theme::section(ui, "Speed");
    let ids: &[&str] = if eraser { &["size_dyn", "opacity_dyn"] } else { &["size_dyn", "opacity_dyn", "flow_dyn", "scatter_dyn"] };
    super::pressure_panel::speed_rows(ui, b, ids);
}

/// The random turn of each stamp: the angle dynamic's Random source and its amount.
fn angle_jitter(ui: &mut egui::Ui, b: &mut Vals) {
    let mut d = b.dynm("angle_dyn");
    let mut jitter = if d.src & RAND != 0 { d.jitter * 100.0 } else { 0.0 };
    let strong = find("angle_dyn").is_some_and(|s| b.changed(s));
    let r = theme::slider_row(
        ui,
        "Angle jitter",
        "Turns each stamp a random amount: 100 % is any angle",
        strong,
        theme::slider(&mut jitter, 0.0..=100.0).suffix(" %"),
    );
    if r.changed() {
        d.jitter = jitter / 100.0;
        d.src = if jitter > 0.0 { d.src | RAND } else { d.src & !RAND };
        b.d.insert("angle_dyn".into(), d);
    }
    r.context_menu(|ui| {
        if theme::menu_item_icon(ui, "undo", theme::TEXT_SECONDARY, "Back to default").clicked() {
            let mut d = b.dynm("angle_dyn");
            (d.src, d.jitter) = (d.src & !RAND, Dyn::default().jitter);
            b.d.insert("angle_dyn".into(), d);
            ui.close();
        }
    });
}

/// Colour mixing and the wet brush's settings.
fn paint_mixing(ui: &mut egui::Ui, b: &mut Vals) {
    let mut mix = b.pick("mixing");
    let items =
        [(0, "Digital", "Colours mix like light on a screen"), (1, "Pigment", "Colours mix like paint: yellow over blue gives green")];
    if theme::segmented(ui, &mut mix, &items) {
        b.set("mixing", mix as f32);
    }
    flag(ui, b, "wet_on", "Carry paint", "The brush carries paint: it picks up the colour it passes over and drags it along");
    if b.on("wet_on") {
        num(ui, b, "wet_load", "Load", "Paint on the brush at the start; 0 carries only what it picks up, like a finger", 0.0..=100.0);
        num(
            ui,
            b,
            "wet_drag",
            "Drag",
            "How long the brush keeps its paint: low picks up the colour under it at once, high drags it far",
            0.0..=100.0,
        );
        num(ui, b, "wet_dilution", "Water", "Thins the paint and mixes it with what is under it", 0.0..=100.0);
        num(ui, b, "wet_blur", "Soften", "Takes the average colour around the tip, like the Blur brush", 0.0..=100.0);
        ui.horizontal_wrapped(|ui| {
            flag(ui, b, "wet_clean", "Clean brush", "Every stroke starts with fresh paint; off keeps what the last stroke carried");
            flag(ui, b, "wet_all", "Sample all layers", "Picks up colour from every visible layer, not only this one");
            flag(ui, b, "wet_dry", "Dry brush", "As the paint runs low the stroke breaks up on the grain and gets thinner");
        });
    }
    // Thick paint and watercolour (QA-0208): they work with or without carried paint.
    num(ui, b, "impasto", "Impasto", "Thick paint: strokes stand up and catch the light", 0.0..=100.0);
    if b.num("impasto") > 0.0 {
        num(ui, b, "impasto_light", "Light", "Where the light on thick paint comes from: 90 is the top", 0.0..=360.0);
    }
    num(ui, b, "bleed", "Bleed", "Paint runs into the paper when the pen lifts", 0.0..=100.0);
    if b.num("bleed") > 0.0 {
        num(ui, b, "wet_time", "Stays wet", "How long the paper stays wet for the next stroke", 0.0..=60.0);
    }
    num(ui, b, "granulate", "Granulation", "The pigment settles into the paper's grain, lighter on its peaks", 0.0..=100.0);
}

/// An on/off brush setting as a chip.
fn flag(ui: &mut egui::Ui, v: &mut Vals, id: &str, label: &str, tip: &str) {
    let mut on = v.on(id);
    if theme::chip_toggle(ui, &mut on, label).on_hover_text(tip).changed() {
        v.set(id, on as u8 as f32);
    }
}

/// The canvas's paper texture (QA-0206): on or off, which grain, its size and depth. Shared by every brush, so it
/// sits under the brush's own grain.
fn paper_rows(ui: &mut egui::Ui, o: &mut Opts) {
    theme::section(ui, "Paper (every brush)");
    ui.horizontal(|ui| {
        crate::forge_ui::toggle(ui, &mut o.paper, "Paper", "Paper texture: every brush stroke catches on it");
    });
    if !o.paper {
        return;
    }
    super::tip_picker::grain_picker(ui, &mut o.paper_kind);
    let (lo, hi) = super::tools::PAPER_SCALE;
    theme::slider_row(ui, "Paper size", "How big the paper's grain is", false, theme::slider(&mut o.paper_scale, lo..=hi).suffix(" %"));
    theme::slider_row(
        ui,
        "Paper depth",
        "How deep the paper's valleys are",
        false,
        theme::slider(&mut o.paper_depth, 0.0..=100.0).suffix(" %"),
    );
}
