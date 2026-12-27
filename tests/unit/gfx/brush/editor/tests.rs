use super::*;

#[test]
fn pressure_switch_keeps_other_sources_and_sets_a_first_minimum() {
    let mut v = Vals::default();
    v.d.insert("flow_dyn".into(), Dyn { src: RAND, min: 0.0, ..Dyn::default() });
    set_source(&mut v, key::FLOW_DYN, PRESS, true, 0.3);
    let d = v.dynm(key::FLOW_DYN);
    assert_eq!(d.src, RAND | PRESS);
    assert_eq!(d.min, 0.3);
    set_source(&mut v, key::FLOW_DYN, PRESS, false, 0.3);
    assert_eq!(v.dynm(key::FLOW_DYN).src, RAND);
}

#[test]
fn tilt_switch_keeps_pressure_on_the_same_dynamic() {
    let mut v = Vals::default();
    set_source(&mut v, key::SIZE_DYN, PRESS, true, 0.2);
    set_source(&mut v, key::SIZE_DYN, TILT, true, 0.3);
    let d = v.dynm(key::SIZE_DYN);
    assert_eq!(d.src, PRESS | TILT);
    assert_eq!(d.min, 0.2, "the minimum already set is kept");
    set_source(&mut v, key::SIZE_DYN, TILT, false, 0.3);
    assert_eq!(v.dynm(key::SIZE_DYN).src, PRESS);
}

#[test]
fn every_pen_button_switches_a_dynamic() {
    let with: Vec<&S> = super::super::settings::TABLE.iter().filter(|s| dynamic_of(s.id).is_some()).collect();
    assert!(with.len() > 10);
    for s in with {
        let id = dynamic_of(s.id).unwrap();
        assert!(matches!(s.k, K::N(..)), "{} is not an amount", s.id);
        assert!(find(id).is_some_and(|d| matches!(d.k, K::D(..))), "{id} is not a dynamic");
    }
}

#[test]
fn a_light_touch_still_paints_when_pressure_is_first_switched_on() {
    let mut v = Vals::default();
    for (id, src) in [(key::OPACITY_DYN, PRESS), (key::SIZE_DYN, TILT), (key::FLOW_DYN, SPEED)] {
        v.d.insert(id.into(), Dyn::default());
        set_source(&mut v, id, src, true, first_min(id, src));
        assert!(v.dynm(id).min > 0.0, "{id}");
    }
    assert_eq!(first_min(key::ANGLE_DYN, TILT), 0.0, "an angle has no lowest");
}

#[test]
fn a_setting_without_its_switch_says_which() {
    let mut v = Vals::default();
    assert!(needs(&v, key::SIZE).is_none());
    for id in [key::WET_DYN, key::WET_LOAD_DYN, key::WET_DRAG, key::WET_BLUR] {
        assert!(needs(&v, id).is_some_and(|why| why.contains("Wet brush")), "{id}");
    }
    assert!(needs(&v, key::WET_ENDLESS).is_some_and(|why| why.contains("Turn on Wet brush")));
    v.set(key::BRISTLES_ON, 1.0);
    v.set(key::BRISTLE_DRY, 60.0);
    assert!(
        needs(&v, key::WET_ENDLESS).is_some_and(|why| why.contains("set Runs dry to 0 under Size and shape")),
        "bristles run out by themselves"
    );
    v.set(key::BRISTLES_ON, 0.0);
    v.set(key::SMEAR, 50.0);
    assert!(needs(&v, key::WET_BLUR).is_none(), "Soften also blurs a smear");
    v.set(key::MIX_ON, 1.0);
    assert!(needs(&v, key::WET_DYN).is_none());
    assert!(needs(&v, key::GRID_DOT).is_some_and(|why| why.contains("Pick Grid under Brush engine")));
    v.set(key::ENGINE, engines::GRID as f32);
    assert!(needs(&v, key::GRID_DOT).is_none());
    assert!(needs(&v, key::DITHER_PAT).is_some_and(|why| why.contains("Dither")));
    assert!(needs(&v, key::STAB_MASS).is_some_and(|why| why.contains("Dyna")));
    assert!(needs(&v, key::STAB_RADIUS).is_some_and(|why| why.contains("Pulled string")));
}
