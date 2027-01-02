//! Tests of the settings of a brush, and that each of them does something.

mod common;

use std::collections::HashSet;

use common::{across, halves, paint};
use kiln_brushes::settings::{Follow, INPUTS, Key, Kind, PRESS, ROUND_TIP, SECTIONS, TABLE, Values, find, key};
use kiln_brushes::{Brush, Damp, Filters, Group, Pen, Setup, Source, Stroke};
use kiln_layers::Pixels;

#[test]
fn every_setting_has_an_id_a_place_and_words() {
    let ids: HashSet<_> = TABLE.iter().map(|setting| setting.id.0).collect();
    assert_eq!(ids.len(), TABLE.len());
    for setting in TABLE {
        assert!(SECTIONS.contains(&setting.section), "{}", setting.section);
        assert!(!setting.label.is_empty() && !setting.help.is_empty(), "{}", setting.id.0);
        assert!(find(setting.id.0).is_some_and(|found| found.id == setting.id));
        match setting.kind {
            Kind::Number { least, most, usual, .. } => assert!(least <= usual && usual <= most && least < most, "{}", setting.id.0),
            Kind::Choice(choices, usual) => {
                let keys: HashSet<_> = choices.iter().map(|choice| choice.key).collect();
                assert!(usize::from(usual) < choices.len() && keys.len() == choices.len(), "{}", setting.id.0);
            }
            _ => {}
        }
    }
    assert!(find("nothing").is_none());
    let inputs: HashSet<_> = INPUTS.iter().map(|input| (input.bit, input.key)).collect();
    assert!(inputs.len() == INPUTS.len() && INPUTS.iter().all(|input| input.bit.count_ones() == 1));
}

#[test]
fn values_hold_only_what_was_changed() {
    let (mut values, usual) = (Values::default(), Values::default());
    assert!(!values.is_changed(key::SIZE) && values.num(key::SIZE) == 24.0);
    values.set(key::SIZE, 80.0);
    values.set_follow(key::SIZE_BY, Follow { curve: 2.0, ..values.follow(key::SIZE_BY) });
    assert!(values.is_changed(key::SIZE) && values.is_changed(key::SIZE_BY) && values != usual);
    values.set(key::SIZE, 24.0);
    values.set_follow(key::SIZE_BY, usual.follow(key::SIZE_BY));
    assert!(values == usual);
    values.set(key::WET_ON, 1.0);
    values.reset(key::WET_ON);
    assert!(values == usual);
}

#[test]
fn kept_sections_stay_when_another_brush_is_picked() {
    let (mut old, mut new) = (Brush::default(), Brush::default());
    old.values.set(key::SIZE, 77.0);
    old.values.set(key::GRAIN_ON, 1.0);
    old.pictures[kiln_brushes::brush::GRAIN].built_in = "Canvas".into();
    new.values.set(key::GRAIN_SCALE, 300.0);
    new.take(&old, &["Grain & texture"]);
    assert!(new.on(key::GRAIN_ON) && new.num(key::GRAIN_SCALE) == 100.0 && new.num(key::SIZE) == 24.0);
    assert_eq!(new.pictures[kiln_brushes::brush::GRAIN].built_in, "Canvas");
}

/// What a stroke cannot show by itself.
const NOT_IN_A_STROKE: [(Key, &str); 12] = [
    (key::SHAKE, "the layer that is painted on shakes"),
    (key::SHAKE_WAVE, "the same"),
    (key::WET_CLEAN, "about the next stroke: mixing.rs"),
    (key::WET_ALL, "needs other layers: mixing.rs"),
    (key::WET_TIME, "about the next stroke: mixing.rs"),
    (key::BUILD_UP, "needs a pen that rests: strokes.rs"),
    (key::AIRBRUSH_RATE, "the same"),
    (key::TAPER_END, "no stroke uses it"),
    (key::TIP_FRAMES, "needs a tip with several pictures: files.rs"),
    (key::TIP_MODE, "needs a tip in colour"),
    (key::TIP_LIGHTNESS, "the same"),
    (key::SMEAR_COLOUR, "the same"),
];

/// What has to be on for a setting to show.
fn needed(id: Key, section: &str) -> Vec<(Key, f32)> {
    let name = id.0;
    let round = (key::TIP_KIND, ROUND_TIP as f32);
    match section {
        "Brush" if name.starts_with("dither") => vec![(key::PAINTS, 1.0)],
        "Brush" if name == "paint_mode" => vec![(key::OPACITY, 50.0), (key::FLOW, 30.0)],
        "Brush" if name == "hardness" => vec![round],
        "Brush" if name == "mixing" => vec![(key::OPACITY, 50.0)],
        "Brush" if name == "spacing_even" => vec![(key::ROUNDNESS, 20.0), (key::SPACING, 60.0)],
        "Tip shape" if name.starts_with("tip_") && id != key::TIP_KIND => vec![round, (key::HARDNESS, 55.0)],
        "Tip shape" if name.starts_with("sharp") => vec![(key::SHARPNESS, 45.0)],
        "Grain & texture" => {
            let on = vec![(key::GRAIN_ON, 1.0), (key::GRAIN_DEPTH, 75.0), round];
            let more = match name {
                _ if name.starts_with("grain_cut") => {
                    vec![(key::GRAIN_CUTOFF, 1.0), (key::GRAIN_CUT_LOW, 25.0), (key::GRAIN_CUT_HIGH, 70.0)]
                }
                "grain_turn" => vec![(key::GRAIN_MOVING, 1.0), (key::ANGLE, 40.0)],
                _ => vec![],
            };
            [on, more].concat()
        }
        "Size & opacity" if name == "hardness_by" => vec![round, (key::HARDNESS, 80.0)],
        "Dual brush" => vec![(key::DUAL_ON, 1.0), (key::DUAL_SCATTER, 30.0)],
        "Spray" => vec![(key::SPRAY_ON, 1.0)],
        "Bristles" => vec![(key::BRISTLES_ON, 1.0), round, (key::BRISTLE_DRY, 40.0), (key::BRISTLE_PICKUP, 25.0), (key::SIZE, 50.0)],
        "Taper / start & end" => vec![(key::TAPER_START, 40.0)],
        "Edges & effects" => vec![(key::POOL_ON, 1.0), round],
        "Stabilization" => {
            let mode = match name {
                "steady_string" => 2.0,
                "steady_mass" | "steady_drag" => 3.0,
                _ => 0.0,
            };
            vec![(key::STEADY, 60.0), (key::STEADY_MODE, mode)]
        }
        "Scatter & count" => vec![(key::SCATTER, 60.0), (key::COUNT, 3.0)],
        "Colour dynamics" if name == "gradient_by" => vec![(key::COLOUR_FROM, 1.0)],
        "Colour dynamics" => vec![(key::DARKEN, 60.0), (key::HUE_JITTER, 20.0)],
        "Wet paint & mixing" => match name {
            "mix_on" | "paint_amount" => vec![(key::MIX_ON, 1.0), (key::PAINT_AMOUNT, 50.0)],
            "smear" => vec![round],
            "bleed" | "granulate" | "impasto" | "impasto_light" => vec![round, (key::HARDNESS, 60.0), (key::IMPASTO, 50.0)],
            _ => vec![round, (key::HARDNESS, 60.0), (key::WET_ON, 1.0), (key::WET_LOAD, 60.0)],
        },
        "Engine" => match name.split('_').next() {
            Some("smear") => vec![(key::SMEAR, 80.0), round, (key::SIZE, 40.0)],
            Some("particle") => vec![(key::ENGINE, 5.0)],
            Some("sketch") => vec![(key::ENGINE, 6.0), (key::SKETCH_DENSITY, 60.0)],
            Some("hatch") => vec![(key::ENGINE, 1.0), round, (key::SIZE, 50.0)],
            Some("grid") => vec![(key::ENGINE, 2.0), round, (key::SIZE, 50.0)],
            Some("curve") => vec![(key::ENGINE, 3.0)],
            Some("normal") => vec![(key::ENGINE, 4.0)],
            Some("filter") => vec![(key::PAINTS, 4.0)],
            Some("deform") => vec![(key::DEFORM, 3.0), (key::DEFORM_AMOUNT, 90.0), round, (key::SIZE, 50.0)],
            _ => vec![],
        },
        _ => vec![],
    }
}

/// A filter whose result tells which one it is and how strong.
static FILTERS: Filters = Filters {
    run: |kind, amount, part| vec![[kind as u8 * 9, (amount * 255.0) as u8, 0, 255]; part.pixels.len()],
    reach: |_, _| 0,
    colours: |_, _, _| vec![],
};

/// A wavy stroke of a hand that presses, leans and hurries more and more.
fn seen(brush: &Brush) -> Pixels {
    let (mut pixels, mut damp) = (halves(), Damp::default());
    let source = Some(Source { off: (-40, 9), all: None });
    let setup = Setup { source, filters: Some(&FILTERS), ..paint([200, 40, 30]) };
    let mut stroke = Stroke::new(brush, setup, &Group::seeded(5));
    for pen in across() {
        let t = (pen.at.0 - 30.0) / 140.0;
        let at = (pen.at.0, 60.0 + (t * 7.0).sin() * 30.0);
        stroke.follow(&mut pixels, &Pen { at, pressure: 0.2 + 0.7 * t, tilt: t * 0.8, direction: t * 3.0, speed: 1500.0 * t, ..pen }, true);
    }
    stroke.finish(&mut pixels, &mut damp, 0.0);
    pixels
}

#[test]
fn every_setting_changes_the_stroke() {
    let mut idle = vec![];
    for setting in TABLE.iter().filter(|setting| NOT_IN_A_STROKE.iter().all(|(id, _)| *id != setting.id)) {
        let mut brush = Brush::default();
        needed(setting.id, setting.section).into_iter().for_each(|(id, value)| brush.values.set(id, value));
        let with = |value: f32| {
            let mut brush = brush.clone();
            brush.values.set(setting.id, value);
            seen(&brush)
        };
        let changes = match setting.kind {
            Kind::Number { least, most, .. } => {
                // Not as large as it goes: some settings are larger than the picture.
                let most = most.min(100.0);
                with(least + (most - least) * 0.2) != with(least + (most - least) * 0.9)
            }
            Kind::Switch(_) => with(0.0) != with(1.0),
            Kind::Choice(choices, _) => (1..choices.len()).any(|place| with(0.0) != with(place as f32)),
            Kind::Follows(..) => {
                let with = |inputs: u32| {
                    let mut brush = brush.clone();
                    brush.values.set_follow(setting.id, Follow { inputs, min: 0.0, ..Follow::default() });
                    seen(&brush)
                };
                with(0) != with(PRESS)
            }
            Kind::Picture(place) => {
                let with = |name: &str| {
                    let mut brush = brush.clone();
                    brush.pictures[usize::from(place)].built_in = name.into();
                    seen(&brush)
                };
                let all = kiln_brushes::tips::built_in::GRAINS;
                let names = if place == 1 { [all[0], all[1]] } else { ["Star", "Leaf"] };
                with(names[0]) != with(names[1])
            }
        };
        if !changes {
            idle.push(setting.id.0);
        }
    }
    assert!(idle.is_empty(), "{idle:?}");
}

#[test]
fn every_input_moves_a_setting_that_follows_it() {
    let with = |inputs: u32, pen: Pen| {
        let mut brush = common::round(40.0, &[]);
        brush.values.set_follow(key::SIZE_BY, Follow { inputs, min: 0.1, ..Follow::default() });
        let mut pixels = Pixels::new(common::SIZE);
        let mut stroke = Stroke::new(&brush, Setup { vanishing: Some((20.0, 20.0)), ..paint([0; 3]) }, &Group::seeded(5));
        for (step, at) in across().into_iter().enumerate() {
            stroke.follow(&mut pixels, &Pen { at: at.at, time: step as f64 * 0.2, ..pen }, true);
        }
        stroke.finish(&mut pixels, &mut Damp::default(), 0.0);
        pixels
    };
    let pen = Pen {
        pressure: 0.4,
        tilt: 0.5,
        direction: 1.0,
        speed: 900.0,
        rotation: Some(0.3),
        wheel: Some(0.4),
        ..Pen::mouse((0.0, 0.0), 0.0)
    };
    let still = with(0, pen);
    for input in INPUTS {
        assert!(with(input.bit, pen) != still, "{}", input.name);
    }
}

#[test]
fn settings_go_through_text_and_wrong_text_changes_nothing() {
    use kiln_brushes::file::{read_settings, settings_text};
    let stored = &kiln_brushes::packs::all()[0];
    let mut changed = stored.clone();
    changed.values.set(key::SIZE, 77.0);
    let mut again = stored.clone();
    read_settings(settings_text(&changed), &mut again);
    assert!(again == changed);
    for wrong in [serde_json::Value::Null, serde_json::json!([1, 2]), serde_json::json!("size")] {
        read_settings(wrong, &mut again);
        assert!(again == changed, "the brush stays as it was");
    }
}
