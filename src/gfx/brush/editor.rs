//! The one brush settings editor: every setting of the shared table (`settings::TABLE`) drawn as one kind of row,
//! for Paint's brush drop-down and the Brushes module alike. Paint picks which rows its sections show; Brushes lists
//! every setting of every app. A row is a slider, a switch, a drop-down, a dynamic (which pen inputs change the
//! setting, how low they take it and along which curve) or a picture.

pub mod pictures;

use super::engines;
use super::model::Brush;
use super::settings::{ANGLE_FROM, Dyn, FADE, K, KILN, Key, MIXES, RAND, S, SOURCES, TABLE, Vals, find, key};
use crate::theme::{self, size};
use eframe::egui::{self, Stroke, pos2, vec2};

/// Which apps' settings and pen inputs an editor shows, whether each row names its apps, and who owns the file
/// pickers a picture row opens.
#[derive(Clone, Copy)]
pub struct View {
    pub apps: u8,
    pub badges: bool,
    pub owner: &'static str,
}

impl View {
    /// Paint draws with Kiln Paint's rules only, so it shows only those settings, without app badges.
    pub const PAINT: View = View { apps: KILN, badges: false, owner: "paint" };
}

/// A pick-one setting's drop-down.
const COMBO_W: f32 = 130.0;
/// The curve graph under a dynamic.
const CURVE_H: f32 = 48.0;
/// A dynamic's curve: 1 is even, below reacts to a light touch, above only to a strong one.
const CURVE_RANGE: std::ops::RangeInclusive<f32> = 0.2..=5.0;

/// One setting `s` of `brush`, as its kind asks.
/// One setting's row, greyed with the reason when it does nothing with the brush as it is (`needs`), so Paint and
/// the Brushes module grey the same rows.
pub fn row(ui: &mut egui::Ui, brush: &mut Brush, s: &'static S, view: View) {
    match needs(&brush.vals, s.id) {
        Some(why) => {
            theme::enabled_group(ui, false, &why, |ui| shown_row(ui, brush, s, view));
        }
        None => shown_row(ui, brush, s, view),
    }
}

fn shown_row(ui: &mut egui::Ui, brush: &mut Brush, s: &'static S, view: View) {
    if !view.badges {
        return row_body(ui, brush, s, view);
    }
    ui.horizontal_top(|ui| {
        let w = super::badge::BADGES_W;
        ui.allocate_ui_with_layout(vec2(w, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(w);
            super::badge::badges(ui, s.apps);
        });
        ui.vertical(|ui| row_body(ui, brush, s, view));
    });
}

fn row_body(ui: &mut egui::Ui, brush: &mut Brush, s: &'static S, view: View) {
    let v = &mut brush.vals;
    let changed = v.changed(s);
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
        K::B(_) => flag_row(ui, v, s.id, s.label, s.help),
        K::C(opts, _) => {
            let mut x = v.pick(s.id).min(opts.len() - 1);
            let col = if changed { theme::TEXT } else { theme::TEXT_SECONDARY };
            ui.horizontal(|ui| {
                let r = ui.label(egui::RichText::new(s.label).color(col)).on_hover_text(s.help);
                reset_menu(&r, v, s.id);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    crate::theme::kit::ComboBox::from_id_salt((view.owner, s.id)).width(COMBO_W).selected_text(opts[x]).show_ui(ui, |ui| {
                        for (i, o) in opts.iter().enumerate() {
                            crate::theme::kit::selectable_value(ui, &mut x, i, *o);
                        }
                    });
                });
            });
            if x != v.pick(s.id) {
                v.set(s.id, x as f32);
            }
        }
        K::D(..) => dynamic(ui, v, s, view, changed),
        K::Img(slot) => {
            let col = if changed { theme::TEXT } else { theme::TEXT_SECONDARY };
            ui.label(egui::RichText::new(s.label).color(col)).on_hover_text(s.help);
            pictures::picture(ui, brush, slot, view.owner);
        }
    }
}

/// A dynamic: the name, then a toggle per pen input that can change it; while any is on, how low they take the
/// setting, the jitter of Random, and the curve, drawn.
fn dynamic(ui: &mut egui::Ui, v: &mut Vals, s: &'static S, view: View, changed: bool) {
    let mut d = v.dynm(s.id);
    let col = if changed { theme::TEXT } else { theme::TEXT_SECONDARY };
    ui.horizontal_wrapped(|ui| {
        let r = ui.label(egui::RichText::new(s.label).color(col)).on_hover_text(s.help);
        reset_menu(&r, v, s.id);
        for (bit, label, tip, apps) in SOURCES {
            if apps & s.apps & view.apps == 0 {
                continue;
            }
            let mut on = d.src & bit != 0;
            let names: Vec<&str> = super::settings::APPS.iter().filter(|(a, _)| apps & s.apps & a != 0).map(|(_, n)| *n).collect();
            if theme::icon_toggle(ui, &mut on, source_glyph(bit), &format!("{label}: {tip}. In: {}", names.join(", "))).changed() {
                set_source(v, s.id, bit, on, Dyn::default().min);
            }
        }
    });
    d = v.dynm(s.id);
    if d.src == 0 {
        return;
    }
    let before = d;
    let def = Dyn::default();
    let mut lowest = d.min * 100.0;
    let r = theme::slider_row(
        ui,
        "Lowest",
        "How low the pen inputs take it",
        d.min != def.min,
        theme::slider(&mut lowest, 0.0..=100.0).suffix(" %"),
    );
    if r.changed() {
        d.min = lowest / 100.0;
    }
    if d.src & (RAND | super::settings::FUZZ_STROKE) != 0 {
        let mut j = d.jitter * 100.0;
        let r = theme::slider_row(
            ui,
            "Jitter",
            "How much Random changes it per stamp",
            d.jitter != def.jitter,
            theme::slider(&mut j, 0.0..=100.0).suffix(" %"),
        );
        if r.changed() {
            d.jitter = j / 100.0;
        }
    }
    theme::slider_row(
        ui,
        "Curve",
        "1 is even. Below 1 reacts to a light touch, above 1 only to a strong one",
        d.curve != def.curve,
        theme::slider(&mut d.curve, CURVE_RANGE).logarithmic(true),
    );
    // With several inputs on: how they combine, and a curve for each of them.
    if (d.src & GRADED).count_ones() > 1 {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Combine").color(if d.mix != 0 { theme::TEXT } else { theme::TEXT_SECONDARY }))
                .on_hover_text("How the pen inputs together set the value");
            let mut mix = (d.mix as usize).min(MIXES.len() - 1);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::theme::kit::ComboBox::from_id_salt((view.owner, s.id, "combine")).width(COMBO_W).selected_text(MIXES[mix]).show_ui(
                    ui,
                    |ui| {
                        for (i, o) in MIXES.iter().enumerate() {
                            crate::theme::kit::selectable_value(ui, &mut mix, i, *o);
                        }
                    },
                );
            });
            d.mix = mix as u8;
        });
        for (bit, label, _, apps) in SOURCES {
            if d.src & bit == 0 || bit & GRADED == 0 || bit == FADE || apps & s.apps & view.apps == 0 {
                continue;
            }
            let idx = bit.trailing_zeros() as usize;
            let mut own = d.curve_of(bit);
            let r = theme::slider_row(
                ui,
                &format!("{label} curve"),
                "Curve for this input only. Matching the shared curve resets it",
                d.own[idx] > 0.0,
                theme::slider(&mut own, CURVE_RANGE).logarithmic(true),
            );
            if r.changed() {
                d.own[idx] = if (own - d.curve).abs() < 0.005 { 0.0 } else { own };
            }
        }
    }
    // Shown greyed rather than hidden for Random or Direction alone, so the rows below do not jump.
    theme::enabled_group(ui, d.src & GRADED != 0, "Random and Direction have no low or high end to turn round", |ui| {
        ui.horizontal(|ui| {
            crate::forge_ui::toggle_resp(ui, &mut d.reverse, "Reverse", "A light touch, upright pen or slow stroke gives the most");
        });
    });
    curve_graph(ui, d);
    if d != before {
        v.d.insert(s.id.0.into(), d);
    }
}

/// The pen inputs that run from a low to a high value, which Reverse can turn round (Random and Direction cannot).
const GRADED: u32 = !(RAND | super::settings::FUZZ_STROKE | super::settings::DIR);

/// The dynamic's response from a light touch (left) to a hard press (right).
fn curve_graph(ui: &mut egui::Ui, d: Dyn) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), CURVE_H), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, size::GAP_S, theme::FIELD);
    let pts: Vec<egui::Pos2> = (0..=32)
        .map(|i| {
            let x = i as f32 / 32.0;
            let y = d.min + (1.0 - d.min) * (if d.reverse { 1.0 - x } else { x }).powf(d.curve);
            pos2(r.left() + x * r.width(), r.bottom() - y * r.height())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0 * theme::BORDER_WIDTH, theme::ACCENT)));
    let font = egui::FontId::proportional(theme::text::SMALL);
    let inset = vec2(size::GAP_S, -size::GAP_S);
    p.text(r.left_bottom() + inset, egui::Align2::LEFT_BOTTOM, "light", font.clone(), theme::TEXT_MUTED);
    p.text(r.right_bottom() + vec2(-inset.x, inset.y), egui::Align2::RIGHT_BOTTOM, "hard press", font, theme::TEXT_MUTED);
}

/// The icon of a pen input.
pub fn source_glyph(bit: u32) -> &'static str {
    use super::settings::{
        DIR, DIST, ELEV, FADE, FUZZ_STROKE, PERSP, PRESS, PRESS_IN, ROT, SPEED, TANG, TILT, TILT_DIR, TILT_X, TILT_Y, TIME, WHEEL,
    };
    match bit {
        PRESS => "pressure",
        PRESS_IN => "nib",
        DIST => "measure",
        TIME => "loop",
        TILT => "tilt",
        SPEED => "wind",
        RAND => "sparkle",
        FUZZ_STROKE => "bolt",
        FADE => "fog",
        DIR => "curve",
        WHEEL => "sync",
        ROT => "rotate",
        TILT_X => "tilt",
        TILT_Y => "scale",
        TILT_DIR => "radial",
        ELEV => "up",
        TANG => "sync",
        PERSP => "camera",
        _ => "pen",
    }
}

/// Switches the pen input `src` (pressure, tilt) on or off for the dynamic `id`, keeping its other inputs (speed,
/// random...). The tip's angle follows one of the inputs that set it outright; a first switch-on starts at
/// `first_min`.
pub fn set_source(v: &mut Vals, id: Key, src: u32, on: bool, first_min: f32) {
    let mut d: Dyn = v.dynm(id);
    d.src = if on { d.src | src } else { d.src & !src };
    if on && id == key::ANGLE_DYN && src & ANGLE_FROM != 0 {
        d.src &= !(ANGLE_FROM & !src);
    }
    if on && d.min <= 0.0 {
        d.min = first_min;
    }
    v.d.insert(id.0.into(), d);
}

/// One brush number as a slider row with a name and range of its own: name, rail, value. `help` says what it does.
pub fn num(ui: &mut egui::Ui, v: &mut Vals, id: Key, label: &str, help: &str, range: std::ops::RangeInclusive<f32>) {
    let mut x = v.num(id);
    let suffix = match id {
        key::SIZE => " px",
        key::ANGLE | key::IMPASTO_LIGHT => "°",
        key::WET_TIME => " s",
        _ => " %",
    };
    let strong = find(id).is_some_and(|s| v.changed(s));
    let mut slider = theme::slider(&mut x, range).suffix(suffix);
    if id == key::SIZE {
        slider = slider.logarithmic(true).max_decimals(1);
    }
    let r = theme::slider_row(ui, label, help, strong, slider);
    if r.changed() {
        v.set(id, x);
    }
    reset_menu(&r, v, id);
}

/// An on/off brush setting as a chip, for a few switches side by side.
pub fn flag(ui: &mut egui::Ui, v: &mut Vals, id: Key, label: &str, tip: &str) {
    let mut on = v.on(id);
    if theme::chip_toggle(ui, &mut on, label).on_hover_text(tip).changed() {
        v.set(id, on as u8 as f32);
    }
}

/// An on/off brush setting as a switch row.
fn flag_row(ui: &mut egui::Ui, v: &mut Vals, id: Key, label: &str, tip: &str) {
    let mut x = v.on(id);
    ui.horizontal(|ui| {
        let r = crate::forge_ui::toggle_resp(ui, &mut x, label, tip);
        if r.changed() {
            v.set(id, x as u8 as f32);
        }
        reset_menu(&r, v, id);
    });
}

/// Right-click on a row: back to the setting's default.
pub fn reset_menu(r: &egui::Response, v: &mut Vals, id: Key) {
    r.context_menu(|ui| {
        if theme::menu_item_icon(ui, "undo", theme::TEXT_SECONDARY, "Back to default").clicked() {
            v.reset(id);
            ui.close();
        }
    });
}

/// Every setting of table section `sec` that `view` shows, but those in `skip` (listed by hand elsewhere).
pub fn table(ui: &mut egui::Ui, brush: &mut Brush, view: View, sec: &str, skip: &[Key]) {
    for s in TABLE.iter().filter(|s| s.sec == sec && s.apps & view.apps != 0 && s.id != key::PAINT_APP && !skip.contains(&s.id)) {
        row(ui, brush, s, view);
    }
}

/// The engine that draws the stroke instead of stamps, if the brush picks one (`engines::stroke::Other`).
fn engine_on(v: &Vals) -> Option<&'static str> {
    match v.pick(key::ENGINE) {
        engines::PARTICLES => Some("Particles"),
        engines::SKETCH => Some("Sketch"),
        _ => None,
    }
}

/// Why setting `id` does nothing with the brush as it is, if it does nothing: its row is greyed with this reason.
pub fn needs(v: &Vals, id: Key) -> Option<String> {
    let first = |k: Key, label: &str| (!v.on(k)).then(|| format!("Turn on {label} first"));
    let picked = |engine: usize, label: &str| (v.pick(key::ENGINE) != engine).then(|| format!("Pick {label} as the Brush engine first"));
    let replaced = || engine_on(v).map(|label| format!("The {label} engine draws the stroke instead of stamps"));
    match id {
        key::GRAIN_TURN => {
            (!v.on(key::GRAIN_MOVING)).then(|| "Turn on Grain per stamp first: a texture fixed to the canvas cannot turn".into())
        }
        key::BRISTLES_ON | key::SPRAY_ON | key::DUAL_ON => replaced(),
        key::PARTICLE_COUNT
        | key::PARTICLE_WEIGHT
        | key::PARTICLE_DX
        | key::PARTICLE_DY
        | key::PARTICLE_GRAVITY
        | key::PARTICLE_ITER
        | key::PARTICLE_WIDTH => picked(engines::PARTICLES, "Particles"),
        key::SKETCH_REACH
        | key::SKETCH_DENSITY
        | key::SKETCH_WIDTH
        | key::SKETCH_LINE
        | key::SKETCH_NEAR_MORE
        | key::SKETCH_NEAR_DARK
        | key::SKETCH_RAND_COLOUR
        | key::SKETCH_RAND_OPACITY => picked(engines::SKETCH, "Sketch"),
        key::BRISTLE_COUNT | key::BRISTLE_SIZE | key::BRISTLE_DRY | key::BRISTLE_JIT | key::BRISTLE_SOAK | key::BRISTLE_PICKUP => {
            first(key::BRISTLES_ON, "Use bristles").or_else(replaced)
        }
        // These only tell how a hair runs dry, which it never does at Runs dry 0.
        key::BRISTLE_PRESS_INK | key::BRISTLE_FADES | key::BRISTLE_GREYS => first(key::BRISTLES_ON, "Use bristles")
            .or_else(replaced)
            .or_else(|| (v.num(key::BRISTLE_DRY) <= 0.0).then(|| "Set Runs dry above 0 first".into())),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/editor/tests.rs"]
mod tests;
