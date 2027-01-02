//! Tests of the brushes that Kiln comes with, and of the pictures that show brushes.

mod common;

use std::collections::HashSet;

use kiln_brushes::packs::{self, BLUR, CLONE, DITHER, HEAL, PACKS, SMUDGE, SPRAY, USUAL};
use kiln_brushes::settings::{Kind, TABLE, key};
use kiln_brushes::stroke::Paints;
use kiln_brushes::tips::{Mask, built_in};
use kiln_brushes::{Brush, Filters, pressed, ring, sample};
use kiln_pictures::save::png_small;

#[test]
fn every_brush_of_kilns_can_be_found_and_says_what_it_is_for() {
    let ids: HashSet<_> = packs::all().iter().map(|brush| brush.id.as_str()).collect();
    assert_eq!(ids.len(), packs::all().len());
    for brush in packs::all() {
        assert!(packs::find(&brush.id).is_some_and(|found| found == brush));
        assert!(!brush.name.is_empty() && !brush.note.is_empty(), "{}", brush.id);
        assert!(packs::GROUPS.contains(&brush.group.as_str()), "{}: {}", brush.id, brush.group);
        // The id becomes the name of a file when the user changes the brush.
        assert!(brush.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'), "{}", brush.id);
    }
    for id in [USUAL, SMUDGE, BLUR, SPRAY, DITHER, CLONE, HEAL] {
        assert!(packs::find(id).is_some(), "{id}");
    }
}

#[test]
fn every_pack_has_brushes_with_names_of_their_own() {
    for pack in &PACKS {
        let names: Vec<_> = packs::all().iter().filter(|brush| brush.pack == pack.id).map(|brush| &brush.name).collect();
        assert!(!names.is_empty() && names.iter().collect::<HashSet<_>>().len() == names.len(), "{}", pack.id);
        assert_eq!(packs::name_of(pack.id), pack.name);
    }
    assert_eq!(packs::name_of(""), "");
}

#[test]
fn every_setting_of_the_packs_is_one_that_a_user_could_pick() {
    for brush in packs::all() {
        for setting in TABLE {
            let value = brush.num(setting.id);
            let fits = match setting.kind {
                Kind::Number { least, most, .. } => (least..=most).contains(&value),
                Kind::Switch(_) => value == 0.0 || value == 1.0,
                Kind::Choice(choices, _) => value.fract() == 0.0 && (0.0..choices.len() as f32).contains(&value),
                Kind::Follows(..) | Kind::Picture(_) => true,
            };
            assert!(fits, "{}: {} is {value}", brush.id, setting.id.0);
        }
        let [tip, grain, second] = &brush.pictures;
        assert!(built_in::TIPS.contains(&tip.built_in.as_str()) && built_in::TIPS.contains(&second.built_in.as_str()), "{}", brush.id);
        assert!(built_in::GRAINS.contains(&grain.built_in.as_str()), "{}", brush.id);
    }
}

/// A filter that makes everything black.
static BLACK: Filters = Filters { run: |_, _, part| vec![[0, 0, 0, 255]; part.pixels.len()], reach: |_, _| 0, colours: |_, _, _| vec![] };

#[test]
fn every_brush_draws_a_sample_that_is_always_the_same() {
    for brush in packs::all() {
        let draw = || sample(brush, [200, 30, 30], [160, 60], 24.0, Some(&BLACK));
        let seen = draw();
        assert!(seen == draw(), "{}", brush.id);
        // Those without paint of their own show on stripes.
        let plain = sample(brush, [200, 30, 30], [160, 60], 24.0, None);
        assert!(!seen.is_empty(), "{}", brush.id);
        assert!(Paints::of(brush) != Paints::Filter || seen != plain, "{}", brush.id);
    }
}

#[test]
fn every_picture_of_kilns_has_some_paint_and_some_gap() {
    let tips = built_in::TIPS.iter().map(|name| (name, built_in::tip(name)));
    let grains = built_in::GRAINS.iter().map(|name| (name, built_in::grain(name)));
    for (name, mask) in tips.chain(grains) {
        assert_eq!(mask.a.len(), mask.w * mask.h, "{name}");
        assert!(mask.a.iter().any(|v| *v > 128) && mask.a.iter().any(|v| *v < 128), "{name}");
    }
}

#[test]
fn a_picture_paints_where_it_is_dark_or_where_it_is_solid() {
    let opaque = Mask::from_rgba(2, 1, &[0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
    assert_eq!(opaque.a, [255, 0]);
    let clear = Mask::from_rgba(2, 1, &[255, 255, 255, 255, 0, 0, 0, 0]).unwrap();
    assert_eq!(clear.a, [255, 0]);
    assert!(Mask::from_rgba(2, 1, &[0; 4]).is_none() && Mask::from_rgba(0, 0, &[]).is_none());
    let png = png_small(2, 1, &[0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
    assert!(Mask::from_png(&png).is_some_and(|mask| mask.a == [255, 0]));
    assert!(Mask::from_png(b"no picture").is_none());
}

#[test]
fn the_ring_shows_what_a_stamp_covers() {
    let reach = |brush: &Brush| ring(brush).iter().map(|(x, y)| x.hypot(*y)).fold(0.0, f32::max);
    let (hard, soft) = (common::round(40.0, &[]), common::round(40.0, &[(key::HARDNESS, 0.0)]));
    assert!(reach(&hard) > 0.95 && reach(&soft) < 0.9 && reach(&soft) > 0.2);
    let picture = Brush::default();
    assert_eq!(ring(&picture), picture.tip_outline());
    assert!(reach(&picture) > 0.3);
}

#[test]
fn a_ring_shrinks_with_a_light_touch_only_when_the_size_follows_it() {
    use kiln_brushes::settings::{Follow, PRESS};
    let mut brush = Brush::default();
    brush.values.set_follow(key::SIZE, Follow { inputs: 0, ..brush.follow(key::SIZE) });
    assert_eq!(pressed(&brush, 0.1), 1.0);
    brush.values.set_follow(key::SIZE, Follow { inputs: PRESS, min: 0.2, curve: 1.0, reverse: false, ..brush.follow(key::SIZE) });
    assert!([(0.0, 0.2), (0.5, 0.6), (1.0, 1.0)].iter().all(|(force, share)| (pressed(&brush, *force) - share).abs() < 1e-5));
}
