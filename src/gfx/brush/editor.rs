//! The one brush settings editor, for Paint's brush panel and the Brushes module alike: `panel::panel` draws every
//! setting of the shared table (`settings::TABLE`) in groups that fold. This file draws the rows: a row is a slider, a
//! switch, a drop-down, a dynamic (which pen inputs change the setting, how low they take it and along which curve) or a
//! picture.

pub mod panel;
pub mod pictures;

use super::engines;
use super::kiln::{PRESSURE_OPACITY_MIN, PRESSURE_SIZE_MIN};
use super::live::Paints;
use super::model::Brush;
use super::settings::{ANGLE_FROM, Dyn, FADE, K, Key, MIXES, PRESS, RAND, S, SOURCES, SPEED, TILT, Vals, find, key};
use crate::theme::kit::{ComboBox, PropRow, selectable_value, switch};
use crate::theme::{self, size};
use crate::ui::curve::CurveView;
use crate::ui::menu;
use eframe::egui::{self, vec2};
use panel::Host;

/// The curve graph under a dynamic.
const CURVE_H: f32 = 48.0;
/// A dynamic's curve: 1 is even, below reacts to a light touch, above only to a strong one.
const CURVE_RANGE: std::ops::RangeInclusive<f32> = 0.2..=5.0;
/// Every amount shows at most this many decimals, so they read alike.
const DECIMALS: usize = 1;
/// A range wider than this spreads its small values out.
const WIDE_RANGE: f32 = 300.0;

/// One setting's row, greyed with the reason when it does nothing with the brush as it is (`needs`). True when its pen
/// button was pressed.
fn row(ui: &mut egui::Ui, brush: &mut Brush, s: &'static S, host: &dyn Host) -> bool {
    gated(ui, needs(&brush.vals, s.id), |ui| row_body(ui, brush, s, host))
}

/// `add`, greyed with the reason `why` when there is one.
fn gated<R>(ui: &mut egui::Ui, why: Option<String>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    match why {
        Some(why) => theme::enabled_group(ui, false, &why, add).inner,
        None => add(ui),
    }
}

fn row_body(ui: &mut egui::Ui, brush: &mut Brush, s: &'static S, host: &dyn Host) -> bool {
    let v = &mut brush.vals;
    let changed = v.changed(s);
    let help = match host.hint(s.id) {
        Some(more) => format!("{}. {more}", s.help),
        None => s.help.to_string(),
    };
    let line = PropRow::new(s.label).help(&help).changed(changed);
    match s.k {
        K::N(lo, hi, _, unit) => {
            let mut x = v.num(s.id);
            let suffix = if unit.is_empty() { String::new() } else { format!(" {unit}") };
            let bar = theme::slider(&mut x, lo..=hi).suffix(suffix).max_decimals(DECIMALS).logarithmic(hi - lo > WIDE_RANGE);
            let dynamic = dynamic_of(s.id).filter(|d| host.shows(*d));
            let (r, pressed) = line
                .show(ui, |ui| {
                    let r = ui.add(bar.named(s.label)).on_hover_text(help.as_str());
                    (r, pen_button(ui, v, s.label, dynamic))
                })
                .inner;
            if r.changed() {
                v.set(s.id, x);
            }
            reset_menu(&r, v, s.id);
            return pressed;
        }
        K::B(_) => {
            let mut on = v.on(s.id);
            let r = line.show(ui, |ui| switch(ui, &mut on, "", s.label)).inner;
            if r.changed() {
                v.set(s.id, on as u8 as f32);
            }
            reset_menu(&r, v, s.id);
        }
        K::C(opts, _) => {
            let was = v.pick(s.id).min(opts.len() - 1);
            let mut x = was;
            let r = line.show(ui, |ui| with_pen_room(ui, |ui| pick_one(ui, (host.owner(), s.id), &mut x, opts))).inner;
            if x != was {
                v.set(s.id, x as f32);
            }
            reset_menu(&r, v, s.id);
        }
        K::D(..) => dynamic(ui, v, s, s.label, host),
        K::Img(slot) => {
            ui.label(egui::RichText::new(s.label).color(theme::TEXT_SECONDARY)).on_hover_text(s.help);
            pictures::picture(ui, brush, slot, host.owner());
        }
    }
    false
}

/// A drop-down of `names` that fills its row's value column.
fn pick_one(ui: &mut egui::Ui, id: impl egui::AsIdSalt, now: &mut usize, names: &[&str]) -> egui::Response {
    ComboBox::from_id_salt(id)
        .truncate()
        .selected_text(names[(*now).min(names.len() - 1)])
        .show_ui(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                selectable_value(ui, now, i, *name);
            }
        })
        .response
}

/// A slider in a property row whose name is marked once the value is `changed`.
fn slide(ui: &mut egui::Ui, label: &str, help: &str, changed: bool, bar: theme::kit::Slider<'_>) -> egui::Response {
    PropRow::new(label)
        .help(help)
        .changed(changed)
        .show(ui, |ui| with_pen_room(ui, |ui| ui.add(bar.named(label))))
        .inner
        .on_hover_text(help)
}

/// The room of a pen button, in rows without one: the values all end at one line.
fn pen_room(ui: &mut egui::Ui) {
    ui.allocate_exact_size(vec2(size::ICON_BUTTON, theme::BORDER_WIDTH), egui::Sense::hover());
}

/// `add` and the room of a pen button after it.
fn with_pen_room<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let out = add(ui);
    pen_room(ui);
    out
}

/// The button after an amount that lets pen pressure change it (`dynamic`). True when it was pressed.
fn pen_button(ui: &mut egui::Ui, v: &mut Vals, label: &str, dynamic: Option<Key>) -> bool {
    let Some(id) = dynamic else {
        pen_room(ui);
        return false;
    };
    let mut on = v.dynm(id).src & PRESS != 0;
    let tip = format!("Pen pressure changes {}. Its curve and the other pen inputs are under {}", label.to_lowercase(), panel::PEN);
    let pressed = gated(ui, needs(v, id), |ui| theme::icon_toggle(ui, &mut on, "pressure", &tip).changed());
    if pressed {
        set_source(v, id, PRESS, on, first_min(id, PRESS));
    }
    pressed
}

/// The dynamic that changes the amount `id`, for the pen button on its row.
fn dynamic_of(id: Key) -> Option<Key> {
    Some(match id {
        key::SIZE => key::SIZE_DYN,
        key::OPACITY => key::OPACITY_DYN,
        key::FLOW => key::FLOW_DYN,
        key::HARDNESS => key::HARDNESS_DYN,
        key::SPACING => key::SPACING_DYN,
        key::ROUNDNESS => key::ROUNDNESS_DYN,
        key::ANGLE => key::ANGLE_DYN,
        key::SHARPNESS => key::SHARPNESS_DYN,
        key::GRAIN_DEPTH => key::GRAIN_DEPTH_DYN,
        key::WET_LOAD => key::WET_LOAD_DYN,
        key::SCATTER => key::SCATTER_DYN,
        key::SPRAY_SIZE => key::SPRAY_SIZE_DYN,
        key::SPRAY_DENSITY => key::SPRAY_DENSITY_DYN,
        key::DARKEN => key::DARKEN_DYN,
        _ => return None,
    })
}

/// How low the pen input `src` takes the dynamic `id` when it is first switched on: a light touch or a fast stroke
/// still paints, and an upright pen draws like one.
fn first_min(id: Key, src: u32) -> f32 {
    match (src, id) {
        (PRESS, key::SIZE_DYN) => PRESSURE_SIZE_MIN,
        (PRESS, key::OPACITY_DYN) => PRESSURE_OPACITY_MIN,
        (TILT, key::SIZE_DYN | key::OPACITY_DYN) => 0.3,
        (SPEED, key::SIZE_DYN | key::OPACITY_DYN) => 0.4,
        (PRESS | TILT | SPEED, key::FLOW_DYN) => 0.15,
        (PRESS | TILT, key::ROUNDNESS_DYN) => 0.25,
        _ => Dyn::default().min,
    }
}

/// The names of the pen inputs in `src`: "Pressure, Tilt".
fn input_names(src: u32) -> String {
    SOURCES.iter().filter(|(bit, ..)| src & bit != 0).map(|(_, name, _)| *name).collect::<Vec<_>>().join(", ")
}

/// A dynamic: a list of the pen inputs that can change it, behind the names of those that do; while any is on, how low
/// they take the setting, the jitter of Random, and the curve, drawn. `title` names its first row.
fn dynamic(ui: &mut egui::Ui, v: &mut Vals, s: &'static S, title: &str, host: &dyn Host) {
    let mut d = v.dynm(s.id);
    let now = if d.src == 0 { "Nothing".to_string() } else { input_names(d.src) };
    let r = PropRow::new(title)
        .help(s.help)
        .changed(v.changed(s))
        .show(ui, |ui| {
            with_pen_room(ui, |ui| {
                menu::drop_down(ui, now, |ui| {
                    for (bit, label, tip) in SOURCES {
                        let mut on = v.dynm(s.id).src & bit != 0;
                        if menu::check(ui, &mut on, label).on_hover_text(tip).changed() {
                            set_source(v, s.id, bit, on, first_min(s.id, bit));
                        }
                    }
                })
            })
        })
        .inner;
    reset_menu(&r, v, s.id);
    d = v.dynm(s.id);
    if d.src == 0 {
        return;
    }
    let before = d;
    let def = Dyn::default();
    let mut lowest = d.min * 100.0;
    let bar = theme::slider(&mut lowest, 0.0..=100.0).suffix(" %").max_decimals(DECIMALS);
    if slide(ui, "Lowest", "How low the pen inputs take it", d.min != def.min, bar).changed() {
        d.min = lowest / 100.0;
    }
    if d.src & (RAND | super::settings::FUZZ_STROKE) != 0 {
        let mut j = d.jitter * 100.0;
        let bar = theme::slider(&mut j, 0.0..=100.0).suffix(" %").max_decimals(DECIMALS);
        if slide(ui, "Jitter", "How much Random changes it per stamp", d.jitter != def.jitter, bar).changed() {
            d.jitter = j / 100.0;
        }
    }
    let changed = d.curve != def.curve;
    let bar = theme::slider(&mut d.curve, CURVE_RANGE).logarithmic(true);
    slide(ui, "Curve", "1 is even. Below 1 reacts to a light touch, above 1 only to a strong one", changed, bar);
    // With several inputs on: how they combine, and a curve for each of them.
    if (d.src & GRADED).count_ones() > 1 {
        let mut mix = (d.mix as usize).min(MIXES.len() - 1);
        PropRow::new("Combine")
            .help("How the pen inputs together set the value")
            .changed(d.mix != 0)
            .show(ui, |ui| with_pen_room(ui, |ui| pick_one(ui, (host.owner(), s.id, "combine"), &mut mix, &MIXES)));
        d.mix = mix as u8;
        for (bit, label, _) in SOURCES {
            if d.src & bit == 0 || bit & GRADED == 0 || bit == FADE {
                continue;
            }
            let idx = bit.trailing_zeros() as usize;
            let mut own = d.curve_of(bit);
            let bar = theme::slider(&mut own, CURVE_RANGE).logarithmic(true);
            let help = "Curve for this input only. Matching the shared curve resets it";
            if slide(ui, &format!("{label} curve"), help, d.own[idx] > 0.0, bar).changed() {
                d.own[idx] = if (own - d.curve).abs() < 0.005 { 0.0 } else { own };
            }
        }
    }
    // Shown greyed rather than hidden for Random or Direction alone, so the rows below do not jump.
    theme::enabled_group(ui, d.src & GRADED != 0, "Random and Direction have no low or high end to turn round", |ui| {
        let changed = d.reverse;
        PropRow::new("Reverse")
            .help("A light touch, upright pen or slow stroke gives the most")
            .changed(changed)
            .show(ui, |ui| switch(ui, &mut d.reverse, "", "Reverse"));
    });
    curve_graph(ui, d);
    if d != before {
        v.d.insert(s.id.0.into(), d);
    }
}

/// The random turn of each stamp, a shortcut to the angle dynamic's Random input and its amount.
fn angle_jitter(ui: &mut egui::Ui, v: &mut Vals) {
    let id = key::ANGLE_DYN;
    let mut d = v.dynm(id);
    let mut jitter = if d.src & RAND != 0 { d.jitter * 100.0 } else { 0.0 };
    let on = jitter > 0.0;
    let bar = theme::slider(&mut jitter, 0.0..=100.0).suffix(" %").max_decimals(DECIMALS);
    let help = "Turns each stamp a random amount: 100 % is any angle";
    let r = PropRow::new("Angle jitter")
        .help(help)
        .changed(on)
        .show(ui, |ui| with_pen_room(ui, |ui| ui.add(bar.named("Angle jitter")).on_hover_text(help)))
        .inner;
    if r.changed() {
        d.jitter = jitter / 100.0;
        d.src = if jitter > 0.0 { d.src | RAND } else { d.src & !RAND };
        v.d.insert(id.0.into(), d);
    }
    menu::right_click(&r, |ui| {
        if menu::item(ui, "reset", "Back to default").clicked() {
            let mut d = v.dynm(id);
            (d.src, d.jitter) = (d.src & !RAND, Dyn::default().jitter);
            v.d.insert(id.0.into(), d);
            ui.close();
        }
    });
}

/// The pen inputs that run from a low to a high value, which Reverse can turn round (Random and Direction cannot).
const GRADED: u32 = !(RAND | super::settings::FUZZ_STROKE | super::settings::DIR);

/// The dynamic's response from a light touch (left) to a hard press (right). The words stand under it, where the curve
/// never crosses them, and it ends where the fields above it do.
fn curve_graph(ui: &mut egui::Ui, d: Dyn) {
    let line: Vec<[f32; 2]> = (0..=32)
        .map(|i| {
            let x = i as f32 / 32.0;
            [x, d.min + (1.0 - d.min) * (if d.reverse { 1.0 - x } else { x }).powf(d.curve)]
        })
        .collect();
    ui.scope(|ui| {
        ui.set_max_width((ui.available_width() - size::ICON_BUTTON - size::GAP_S).max(0.0));
        CurveView::new(0.0..=1.0, 0.0..=1.0, &line, CURVE_H).show(ui);
        ui.horizontal(|ui| {
            let word = |text: &str| egui::RichText::new(text).size(theme::text::SMALL).color(theme::TEXT_MUTED);
            ui.label(word("Light press"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(word("Hard press")));
        });
    });
}

/// Switches the pen input `src` (pressure, tilt) on or off for the dynamic `id`, keeping its other inputs (speed,
/// random...). The tip's angle follows one of the inputs that set it outright; a first switch-on starts at
/// `first_min`.
fn set_source(v: &mut Vals, id: Key, src: u32, on: bool, first_min: f32) {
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

/// Right-click on a row: back to the setting's default.
fn reset_menu(r: &egui::Response, v: &mut Vals, id: Key) {
    menu::right_click(r, |ui| {
        if menu::item(ui, "reset", "Back to default").clicked() {
            v.reset(id);
            ui.close();
        }
    });
}

/// The "paints" value of Dither.
const PAINTS_DITHER: usize = 1;

/// The engine that draws the stroke instead of stamps, if the brush picks one (`engines::stroke::Other`).
fn engine_on(v: &Vals) -> Option<&'static str> {
    match v.pick(key::ENGINE) {
        engines::PARTICLES => Some("Particles"),
        engines::SKETCH => Some("Sketch"),
        _ => None,
    }
}

/// The engine setting `id` belongs to: the other engines do not read it.
fn engine_of(id: Key) -> Option<usize> {
    Some(match id {
        key::HATCH_ANGLE | key::HATCH_GAP | key::HATCH_THICK | key::HATCH_CROSS => engines::HATCHING,
        key::GRID_CELLS | key::GRID_DOT | key::GRID_JITTER | key::GRID_RAND_OP => engines::GRID,
        key::CURVE_WIDTH | key::CURVE_REACH | key::CURVE_HISTORY | key::CURVE_OPACITY => engines::CURVE,
        key::NORMAL_SRC | key::NORMAL_FLAT => engines::NORMAL,
        key::PARTICLE_COUNT
        | key::PARTICLE_WEIGHT
        | key::PARTICLE_DX
        | key::PARTICLE_DY
        | key::PARTICLE_GRAVITY
        | key::PARTICLE_ITER
        | key::PARTICLE_WIDTH => engines::PARTICLES,
        key::SKETCH_REACH
        | key::SKETCH_DENSITY
        | key::SKETCH_WIDTH
        | key::SKETCH_LINE
        | key::SKETCH_NEAR_MORE
        | key::SKETCH_NEAR_DARK
        | key::SKETCH_RAND_COLOUR
        | key::SKETCH_RAND_OPACITY => engines::SKETCH,
        _ => return None,
    })
}

/// Whether setting `id` belongs to an engine the brush does not use.
fn other_engine(v: &Vals, id: Key) -> bool {
    engine_of(id).is_some_and(|e| v.pick(key::ENGINE) != e)
}

/// Why setting `id` does nothing with the brush as it is, if it does nothing: its row is greyed with this reason.
pub fn needs(v: &Vals, id: Key) -> Option<String> {
    let name = |k: Key| find(k).map_or("", |s| s.label);
    let first = |k: Key| (!v.on(k)).then(|| format!("Turn on {} first", name(k)));
    let above = |k: Key| (v.num(k) <= 0.0).then(|| format!("Set {} above 0 first", name(k)));
    // The choice `at` of the drop-down `k`.
    let picked = |k: Key, at: usize| {
        let choice = match find(k).map(|s| s.k) {
            Some(K::C(opts, _)) => opts.get(at).copied().unwrap_or(""),
            _ => "",
        };
        (v.pick(k) != at).then(|| format!("Pick {choice} under {} first", name(k)))
    };
    let replaced = || engine_on(v).map(|label| format!("The {label} engine draws the stroke instead of stamps"));
    if let Some(engine) = engine_of(id) {
        return picked(key::ENGINE, engine);
    }
    match id {
        key::GRAIN_TURN => {
            (!v.on(key::GRAIN_MOVING)).then(|| "Turn on Grain per stamp first: a texture fixed to the canvas cannot turn".into())
        }
        key::WIGGLE | key::WIGGLE_SIZE if Paints::with(v).copies() => Some("A brush that copies the picture cannot wiggle".into()),
        key::WIGGLE_SIZE => above(key::WIGGLE),
        key::BRISTLES_ON | key::SPRAY_ON | key::DUAL_ON => replaced(),
        key::BRISTLE_COUNT | key::BRISTLE_SIZE | key::BRISTLE_DRY | key::BRISTLE_JIT | key::BRISTLE_SOAK | key::BRISTLE_PICKUP => {
            first(key::BRISTLES_ON).or_else(replaced)
        }
        // These only tell how a hair runs dry, which it never does at Runs dry 0.
        key::BRISTLE_PRESS_INK | key::BRISTLE_FADES | key::BRISTLE_GREYS => {
            first(key::BRISTLES_ON).or_else(replaced).or_else(|| above(key::BRISTLE_DRY))
        }
        key::SPRAY_SIZE | key::SPRAY_SIZE_DYN | key::SPRAY_DENSITY | key::SPRAY_DENSITY_DYN | key::SPRAY_DEV | key::SPRAY_DIR => {
            first(key::SPRAY_ON).or_else(replaced)
        }
        key::DUAL_TIP
        | key::DUAL_BLEND
        | key::DUAL_SIZE
        | key::DUAL_SPACING
        | key::DUAL_SCATTER
        | key::DUAL_BOTH
        | key::DUAL_COUNT
        | key::DUAL_FLIP => first(key::DUAL_ON).or_else(replaced),
        key::WET_LOAD | key::WET_LOAD_DYN | key::WET_DRAG | key::WET_DILUTION | key::WET_CLEAN | key::WET_ALL | key::WET_DRY => {
            first(key::WET_ON)
        }
        // Dry bristles run out too, but not of wet paint: say which setting stops that.
        key::WET_ENDLESS if !v.on(key::WET_ON) && needs(v, key::BRISTLE_FADES).is_none() => {
            let (dry, at) = (name(key::BRISTLE_DRY), panel::SHAPE);
            Some(format!("Only for a {}. To stop the bristles running out, set {dry} to 0 under {at} > Bristles", name(key::WET_ON)))
        }
        key::WET_ENDLESS => first(key::WET_ON),
        // Smear blurs with it too.
        key::WET_BLUR if v.num(key::SMEAR) <= 0.0 => first(key::WET_ON),
        key::WET_DYN if !v.on(key::MIX_ON) => first(key::WET_ON),
        key::PAINT_AMOUNT => first(key::MIX_ON),
        key::SMEAR_COLOUR | key::SMEAR_MODE | key::SMEAR_RADIUS | key::SMEAR_LIGHT => above(key::SMEAR),
        key::IMPASTO_LIGHT => above(key::IMPASTO),
        key::WET_TIME => above(key::BLEED),
        key::WC_RANGE | key::WC_OPACITY | key::WC_DARK | key::WC_BLUR | key::WC_RELEASE => first(key::WC_ON),
        key::DITHER_PAT | key::DITHER_DENSITY => picked(key::PAINTS, PAINTS_DITHER),
        key::FILTER_KIND | key::FILTER_AMOUNT => picked(key::PAINTS, engines::PAINTS_FILTER),
        key::AIRBRUSH_RATE => first(key::BUILD_UP),
        key::STAB_RADIUS => picked(key::STAB_MODE, 2),
        key::STAB_MASS | key::STAB_DRAG => picked(key::STAB_MODE, 3),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/editor/tests.rs"]
mod tests;
