//! Paint's drop-down panels under the tool bar (owner 2026-12-16, mockup paint-redesign/docks/brush_dropdown.png):
//! the brush settings under the brush button, like Procreate's, and the gradient's stops and the symmetry's settings
//! under their buttons. They replace the Tool properties dock. The brush settings are one list of sections (the
//! dock's Tip/Stroke/Paint/Pressure/Tilt tabs and the category icons of the compact settings merged), so every
//! setting is listed once.

use super::tools::Opts;
use super::{Paint, Tool};
use crate::gfx::brush::editor::{self, View, flag, num};
use crate::gfx::brush::engines;
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::{APPS, DIR, Dyn, RAND, ROUND_TIP, Vals, find, paint_app_index};
use crate::gfx::brush::settings::{Key, key};
use crate::theme::{self, size};
use eframe::egui::{self, Rect, Sense, vec2};

/// Which drop-down is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Drop {
    Brush,
    Gradient,
    Symmetry,
}

/// The brush panel's section list's width.
const LIST_W: f32 = 170.0;
/// The header's stroke sample, drawn this tall.
const SAMPLE_H: f32 = 44.0;
/// A brush's size range in pixels.
const SIZE_RANGE: std::ops::RangeInclusive<f32> = 1.0..=500.0;
/// The gradient's two-colour strip.
const STRIP_H: f32 = 18.0;

/// The sections in order: name, icon, what it holds, and whether the smooth eraser (which has no shape, colour or
/// paint of its own) shows it.
const SECTIONS: [(&str, &str, &str, bool); 13] = [
    ("Tip shape", "nib", "The tip's picture, size, roundness and edge", true),
    ("Stroke", "pen", "Opacity, flow, spacing and how the stroke blends", true),
    ("Pressure", "pencil", "What a harder press changes", true),
    ("Tilt", "tilt", "What leaning the pen changes", true),
    ("Motion", "wind", "What the stroke's speed and direction change", true),
    ("Paint mixing", "paint", "How colours mix, and a brush that carries paint", false),
    ("Engine", "effect", "How the brush lays down paint", false),
    ("Grain", "patterns", "The brush's texture and the canvas's paper", false),
    ("Colour dynamics", "sparkle", "Colour that changes along the stroke", false),
    ("Spray", "scatter", "Small dabs sprayed around the tip", false),
    ("Bristles", "bristles", "A tip of separate hairs, each leaving a line", false),
    ("Edges", "effect", "Watercolour edges", false),
    ("Stabilizer", "curve", "Smooths out a shaky hand", true),
];

impl Paint {
    /// Wires a tool bar button to drop-down `kind`: a click opens it under the button, a second click closes it.
    pub(super) fn drop_button(&mut self, r: &egui::Response, kind: Drop) {
        let open = self.drop_open(kind);
        if r.clicked() {
            self.docks.drop = (!open).then_some((kind, r.rect));
        } else if open {
            self.docks.drop = Some((kind, r.rect));
        }
        if self.drop_open(kind) {
            self.docks.drop_seen = true;
        }
    }

    pub(super) fn drop_open(&self, kind: Drop) -> bool {
        self.docks.drop.is_some_and(|(k, _)| k == kind)
    }

    /// The open drop-down, drawn after the tool bar. It closes when its button was not drawn this frame (another
    /// tool, the transform box), on Esc and on a press outside it.
    pub(super) fn drops_ui(&mut self, ctx: &egui::Context) {
        let seen = std::mem::take(&mut self.docks.drop_seen);
        let Some((kind, at)) = self.docks.drop else { return };
        if !seen {
            self.docks.drop = None;
            return;
        }
        let (id, width) = match kind {
            Drop::Brush => ("paint_brush_drop", size::DROP_WIDE),
            Drop::Gradient => ("paint_gradient_drop", size::DROP_NARROW),
            Drop::Symmetry => ("paint_symmetry_drop", size::DROP_NARROW),
        };
        let width = crate::theme::fit_width(ctx, width);
        let open = crate::ui::dock::drop_panel(ctx, id, at, width, |ui| match kind {
            Drop::Brush => self.brush_drop(ui),
            Drop::Gradient => inset(ui, |ui| self.gradient_drop(ui)),
            // No heading: the drop-down hangs under the Symmetry button, which already names it.
            Drop::Symmetry => inset(ui, |ui| self.symmetry_rows(ui)),
        });
        if !open {
            self.docks.drop = None;
        }
    }

    /// The settings of the brush the current tool draws with (the smooth eraser has its own, `ToolKit`).
    fn brush_drop(&mut self, ui: &mut egui::Ui) {
        let eraser = self.tool == Tool::Eraser;
        let reset = self.brush_drop_body(ui, eraser);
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
        let mut sec = self.brushes.brush_pop.filter(|p| SECTIONS.iter().any(|s| s.0 == *p && shows(s))).unwrap_or(SECTIONS[0].0);
        // As tall as the section list, no taller (a fixed height left half the panel empty), and within the window:
        // a longer section scrolls beside the list.
        let rows = SECTIONS.iter().filter(|s| shows(*s)).count() as f32 * size::ROW + size::GAP_S;
        let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - size::GAP_L;
        let body_h = rows.min(room.max(4.0 * size::ROW));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(vec2(LIST_W, body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(vec2(LIST_W, body_h));
                // Scrolls when the window is too short for every section (a big UI scale on a low screen).
                egui::ScrollArea::vertical().id_salt("paint_brush_drop_sections").auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for s in SECTIONS.iter().filter(|s| shows(*s)) {
                        if section_row(ui, s.0, s.1, s.2, sec == s.0).clicked() {
                            sec = s.0;
                        }
                    }
                });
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
        self.brushes.brush_pop = Some(sec);
        reset
    }

    /// The stroke sample, the brush's name (and "edited" once changed), "Draws like", Reset and Open in Brushes.
    /// True when Reset was pressed.
    fn brush_drop_header(&mut self, ui: &mut egui::Ui, eraser: bool) -> bool {
        let ctx = ui.ctx().clone();
        let brush = self.tool_brush().clone();
        // While a slider is held the last sample stays: one is made on release, not one per value passed (B17).
        let texture = match (self.brush_preview_ready(&brush), &self.brushes.brush_sample) {
            (Some(t), _) => t,
            (None, Some(last)) if ctx.input(|i| i.pointer.any_down()) => last.clone(),
            _ => self.brush_preview(&ctx, &brush),
        };
        self.brushes.brush_sample = Some(texture.clone());
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SAMPLE_H), Sense::hover());
        // The sample is an exact picture of the brush: drawn on the field colour, never over the wallpaper.
        ui.painter().rect_filled(rect, size::GAP_S, theme::FIELD);
        let t = texture.size_vec2();
        let scale = ((SAMPLE_H - 2.0 * size::GAP_S) / t.y).min((rect.width() - 2.0 * size::GAP_M) / t.x);
        let img = Rect::from_center_size(rect.center(), t * scale);
        ui.painter().image(texture.id(), img, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), theme::NO_TINT);
        resp.on_hover_text(format!("{}: the current brush", brush.name));
        let mine = &self.brushes.brushes_mine;
        let changed = !eraser && self.kit.edited(&|id| super::brush_panel::stored(mine, id));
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
                    crate::gfx::brush::library::send_to_editor(self.kit.brush());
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
        let app = self.tool_brush().vals.pick(key::PAINT_APP).min(APPS.len() - 1);
        let name = APPS.iter().find(|a| paint_app_index(a.0) == app).map_or("Kiln Paint", |a| a.1);
        let mut pick = app;
        crate::theme::kit::ComboBox::from_id_salt("paint_draws_like").selected_text(format!("Draws like {name}")).show_ui(ui, |ui| {
            for &(bit, name) in APPS.iter() {
                let k = paint_app_index(bit);
                let tip = if k == 0 {
                    "Paint's own rules: flow builds up to the opacity".to_string()
                } else {
                    format!("Paint this brush the way {name} does")
                };
                crate::theme::kit::selectable_value(ui, &mut pick, k, name).on_hover_text(tip);
            }
        });
        if pick != app {
            self.tool_brush_mut().vals.set(key::PAINT_APP, pick as f32);
        }
    }

    /// The rows of section `sec`, and under them the lock for the settings it shows.
    fn brush_section(&mut self, ui: &mut egui::Ui, sec: &str, eraser: bool) {
        self.brush_section_rows(ui, sec, eraser);
        if eraser {
            return;
        }
        // Locked brush settings: the table sections each dock section shows; the others have no lock.
        let tables: &[&str] = match sec {
            "Tip shape" => &["Tip shape"],
            "Grain" => &["Grain & texture"],
            "Stroke" => &["Brush", "Size & opacity"],
            "Colour dynamics" => &["Color dynamics"],
            "Spray" => &["Spray"],
            "Bristles" => &["Bristles"],
            "Edges" => &["Edges & effects"],
            _ => return,
        };
        let mut on = tables.iter().all(|t| self.kit.is_locked(t));
        if theme::icon_toggle(ui, &mut on, "anchor", &format!("Keep the {} settings when another brush is picked", sec.to_lowercase()))
            .changed()
        {
            for t in tables {
                self.kit.lock(t, on);
            }
        }
    }

    fn brush_section_rows(&mut self, ui: &mut egui::Ui, sec: &str, eraser: bool) {
        let tool = self.tool;
        if sec == "Grain" {
            table(ui, self.kit.brush_for_mut(tool), "Grain & texture", &[key::GRAIN_DEPTH_DYN]);
            paper_rows(ui, &mut self.opts);
            return;
        }
        if sec == "Tip shape" && !eraser {
            editor::pictures::picture(ui, self.kit.brush_for_mut(tool), 0, View::PAINT.owner);
        }
        let flat = self.tool_brush().vals.num(key::ROUNDNESS) < 99.9;
        // A flat tip or a picture shows its angle; a round computed tip looks the same at every angle.
        let turns = flat || self.tool_brush().vals.pick(key::TIP_KIND) != ROUND_TIP;
        let br = self.kit.brush_for_mut(tool);
        let b = &mut br.vals;
        match sec {
            "Tip shape" => {
                let tip = format!(
                    "How wide the brush is ({} and {} change it)",
                    super::actions::keys(&super::actions::SMALLER),
                    super::actions::keys(&super::actions::BIGGER)
                );
                num(ui, b, key::SIZE, "Size", &tip, SIZE_RANGE);
                if !eraser {
                    num(ui, b, key::ROUNDNESS, "Roundness", "100 % is a round tip; lower is a flat, calligraphy tip", 5.0..=100.0);
                    if flat {
                        num(ui, b, key::ANGLE, "Angle", "The flat tip's angle", -90.0..=90.0);
                    }
                }
                num(ui, b, key::HARDNESS, "Hardness", "How crisp the edge is", 0.0..=100.0);
                if !eraser {
                    table(ui, br, "Tip shape", &[key::ANGLE, key::ROUNDNESS, key::ANGLE_LOCK, key::ANGLE_FAN]);
                }
            }
            "Stroke" => {
                num(ui, b, key::OPACITY, "Opacity", "The darkest one stroke can get (number keys)", 1.0..=100.0);
                num(ui, b, key::FLOW, "Flow", "How fast colour builds up", 1.0..=100.0);
                if !eraser {
                    table(ui, br, "Brush", &[key::SIZE, key::OPACITY, key::FLOW, key::HARDNESS, key::MIXING]);
                    table(ui, br, "Size & opacity", &[]);
                }
            }
            "Pressure" if eraser => super::pressure_panel::rows_for(ui, b, &[key::SIZE_DYN, key::OPACITY_DYN]),
            "Pressure" => super::pressure_panel::rows(ui, b),
            "Tilt" => {
                let ids: &[Key] = match (eraser, turns) {
                    (true, _) => &[key::SIZE_DYN, key::OPACITY_DYN],
                    (false, false) => &[key::SIZE_DYN, key::OPACITY_DYN, key::FLOW_DYN, key::ROUNDNESS_DYN],
                    (false, true) => &[key::SIZE_DYN, key::OPACITY_DYN, key::FLOW_DYN, key::ROUNDNESS_DYN, key::ANGLE_DYN],
                };
                super::pressure_panel::tilt_rows(ui, b, ids);
            }
            "Motion" => motion(ui, br, turns, eraser),
            "Paint mixing" => paint_mixing(ui, b),
            "Engine" => engine_rows(ui, br),
            "Colour dynamics" => table(ui, br, "Color dynamics", &[]),
            "Spray" => table(ui, br, "Spray", &[]),
            "Bristles" => table(ui, br, "Bristles", &[]),
            "Edges" => table(ui, br, "Edges & effects", &[]),
            _ => {
                num(ui, b, key::STABILIZE, "Steady", "Smooths out a shaky hand", 0.0..=95.0);
                stabilizer(ui, br);
            }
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

/// The settings of table section `sec` that Paint's sections do not list by hand (`skip`, the pressure targets of
/// the Pressure section, the tip picture shown first in Tip shape).
fn table(ui: &mut egui::Ui, b: &mut Brush, sec: &str, skip: &[Key]) {
    let mut skip = skip.to_vec();
    skip.extend(super::pressure_panel::TARGETS.iter().map(|t| t.0));
    skip.push(key::TIP);
    editor::table(ui, b, View::PAINT, sec, &skip);
}

/// The stroke's motion (card 236), in three groups: the tip's angle (following the line, and at random), the stamps'
/// scatter, and what the hand's speed changes. `turns` is false for a round computed tip, which looks the same at every
/// angle; the eraser gets only the speed rows for its size and opacity.
fn motion(ui: &mut egui::Ui, br: &mut Brush, turns: bool, eraser: bool) {
    if !eraser {
        if turns {
            theme::section(ui, "Direction");
            super::pressure_panel::direction_rows(ui, &mut br.vals);
            angle_jitter(ui, &mut br.vals);
            // Only a tip that follows the line has a direction to lock or fan.
            if br.vals.dynm(key::ANGLE_DYN).src & DIR != 0 {
                for id in [key::ANGLE_LOCK, key::ANGLE_FAN] {
                    if let Some(s) = find(id) {
                        editor::row(ui, br, s, View::PAINT);
                    }
                }
            }
        }
        theme::section(ui, "Scatter");
        for id in [key::SCATTER, key::COUNT, key::COUNT_JITTER] {
            if let Some(s) = find(id) {
                editor::row(ui, br, s, View::PAINT);
            }
        }
    }
    theme::section(ui, "Speed");
    let ids: &[Key] = match (eraser, turns) {
        (true, _) => &[key::SIZE_DYN, key::OPACITY_DYN],
        (false, false) => &[key::SIZE_DYN, key::OPACITY_DYN, key::FLOW_DYN, key::SCATTER_DYN],
        (false, true) => &[key::SIZE_DYN, key::OPACITY_DYN, key::FLOW_DYN, key::SCATTER_DYN, key::ANGLE_DYN],
    };
    super::pressure_panel::speed_rows(ui, &mut br.vals, ids);
}

/// The random turn of each stamp: the angle dynamic's Random source and its amount.
fn angle_jitter(ui: &mut egui::Ui, b: &mut Vals) {
    let mut d = b.dynm(key::ANGLE_DYN);
    let mut jitter = if d.src & RAND != 0 { d.jitter * 100.0 } else { 0.0 };
    let strong = find(key::ANGLE_DYN).is_some_and(|s| b.changed(s));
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
        b.d.insert(key::ANGLE_DYN.0.into(), d);
    }
    r.context_menu(|ui| {
        if theme::menu_item_icon(ui, "undo", theme::TEXT_SECONDARY, "Back to default").clicked() {
            let mut d = b.dynm(key::ANGLE_DYN);
            (d.src, d.jitter) = (d.src & !RAND, Dyn::default().jitter);
            b.d.insert(key::ANGLE_DYN.0.into(), d);
            ui.close();
        }
    });
}

/// One settings row for each of `ids`, in the Brushes module's editor.
fn rows(ui: &mut egui::Ui, br: &mut Brush, ids: &[Key]) {
    for id in ids {
        if let Some(s) = find(*id) {
            editor::row(ui, br, s, View::PAINT);
        }
    }
}

/// The Engine section: which engine the brush uses and that engine's rows, then the brushes that move or filter the
/// picture instead of laying paint: smudge, deform and filter.
fn engine_rows(ui: &mut egui::Ui, br: &mut Brush) {
    rows(ui, br, &[key::ENGINE]);
    let own: &[Key] = match br.vals.pick(key::ENGINE) {
        engines::HATCHING => &[key::HATCH_ANGLE, key::HATCH_GAP, key::HATCH_THICK, key::HATCH_CROSS],
        engines::GRID => &[key::GRID_CELLS, key::GRID_DOT, key::GRID_JITTER, key::GRID_RAND_OP],
        engines::CURVE => &[key::CURVE_WIDTH, key::CURVE_REACH, key::CURVE_HISTORY, key::CURVE_OPACITY],
        engines::NORMAL => &[key::NORMAL_SRC, key::NORMAL_FLAT],
        engines::PARTICLES => &[
            key::PARTICLE_COUNT,
            key::PARTICLE_WEIGHT,
            key::PARTICLE_DX,
            key::PARTICLE_DY,
            key::PARTICLE_GRAVITY,
            key::PARTICLE_ITER,
            key::PARTICLE_WIDTH,
        ],
        engines::SKETCH => &[
            key::SKETCH_REACH,
            key::SKETCH_DENSITY,
            key::SKETCH_WIDTH,
            key::SKETCH_LINE,
            key::SKETCH_NEAR_MORE,
            key::SKETCH_NEAR_DARK,
            key::SKETCH_RAND_COLOUR,
            key::SKETCH_RAND_OPACITY,
        ],
        _ => &[],
    };
    rows(ui, br, own);
    theme::section(ui, "Smudge");
    rows(ui, br, &[key::SMEAR, key::SMEAR_MODE, key::SMEAR_RADIUS, key::SMEAR_LIGHT]);
    theme::section(ui, "Deform");
    rows(ui, br, &[key::DEFORM, key::DEFORM_AMOUNT]);
    // "Paints with" (Stroke) picks Filter; these say which filter and how strong, so they show only then.
    if br.vals.pick(key::PAINTS) == engines::PAINTS_FILTER {
        theme::section(ui, "Filter brush");
        rows(ui, br, &[key::FILTER_KIND, key::FILTER_AMOUNT]);
    }
}

/// How the steadied pen follows the real one: the mode, and the rows that mode uses (Steady 0 turns it all off).
fn stabilizer(ui: &mut egui::Ui, br: &mut Brush) {
    let ids: &[Key] = match br.vals.pick(key::STAB_MODE) {
        2 => &[key::STAB_MODE, key::STAB_RADIUS],
        3 => &[key::STAB_MODE, key::STAB_MASS, key::STAB_DRAG],
        _ => &[key::STAB_MODE],
    };
    rows(ui, br, ids);
}

/// Colour mixing and the wet brush's settings.
fn paint_mixing(ui: &mut egui::Ui, b: &mut Vals) {
    let mut mix = b.pick(key::MIXING);
    let items =
        [(0, "Digital", "Colours mix like light on a screen"), (1, "Pigment", "Colours mix like paint: yellow over blue gives green")];
    if theme::segmented(ui, &mut mix, &items) {
        b.set(key::MIXING, mix as f32);
    }
    flag(ui, b, key::WET_ON, "Carry paint", "The brush carries paint: it picks up the colour it passes over and drags it along");
    if b.on(key::WET_ON) {
        num(ui, b, key::WET_LOAD, "Load", "Paint on the brush at the start; 0 carries only what it picks up, like a finger", 0.0..=100.0);
        num(
            ui,
            b,
            key::WET_DRAG,
            "Drag",
            "How long the brush keeps its paint: low picks up the colour under it at once, high drags it far",
            0.0..=100.0,
        );
        num(ui, b, key::WET_DILUTION, "Water", "Thins the paint and mixes it with what is under it", 0.0..=100.0);
        num(ui, b, key::WET_BLUR, "Soften", "Takes the average colour around the tip, like the Blur brush", 0.0..=100.0);
        ui.horizontal_wrapped(|ui| {
            flag(ui, b, key::WET_CLEAN, "Clean brush", "Every stroke starts with fresh paint; off keeps what the last stroke carried");
            flag(ui, b, key::WET_ALL, "Sample all layers", "Picks up colour from every visible layer, not only this one");
            flag(ui, b, key::WET_DRY, "Dry brush", "As the paint runs low the stroke breaks up on the grain and gets thinner");
            flag(
                ui,
                b,
                key::WET_ENDLESS,
                "Never runs out",
                "Paint never runs low, so a long stroke keeps its colour and Dry brush stays solid",
            );
        });
    }
    // Thick paint and watercolour (QA-0208): they work with or without carried paint.
    num(ui, b, key::IMPASTO, "Impasto", "Thick paint: strokes stand up and catch the light", 0.0..=100.0);
    if b.num(key::IMPASTO) > 0.0 {
        num(ui, b, key::IMPASTO_LIGHT, "Light", "Where the light on thick paint comes from: 90 is the top", 0.0..=360.0);
    }
    num(ui, b, key::BLEED, "Bleed", "Paint runs into the paper when the pen lifts", 0.0..=100.0);
    if b.num(key::BLEED) > 0.0 {
        num(ui, b, key::WET_TIME, "Stays wet", "How long the paper stays wet for the next stroke", 0.0..=60.0);
    }
    num(ui, b, key::GRANULATE, "Granulation", "The pigment settles into the paper's grain, lighter on its peaks", 0.0..=100.0);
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
    editor::pictures::grain_picker(ui, &mut o.paper_kind);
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
