use super::*;
use crate::gfx::brush::settings::RAND;
use crate::gfx::brush::settings::key;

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
fn every_pressure_target_is_a_brush_dynamic() {
    for (id, ..) in TARGETS.into_iter().chain(TILT_TARGETS) {
        let s = find(id).unwrap_or_else(|| panic!("{id} is not a brush setting"));
        assert!(matches!(s.k, crate::gfx::brush::settings::K::D(..)), "{id} is not a dynamic");
    }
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
fn kiln_paint_brushes_can_follow_tilt() {
    let kiln = crate::gfx::brush::settings::KILN;
    for (id, ..) in TILT_TARGETS {
        assert!(find(id).is_some_and(|s| s.apps & kiln != 0), "{id} is not a Kiln Paint setting");
    }
    assert!(crate::gfx::brush::settings::SOURCES.iter().any(|s| s.0 == TILT && s.3 & kiln != 0));
}

#[test]
fn wetness_on_a_kiln_brush_follows_carry_paint() {
    let mut v = Vals::default();
    assert!(wet_ready(&v, key::SIZE_DYN, KILN).0);
    let (ready, switch) = wet_ready(&v, key::WET_DYN, KILN);
    assert!(!ready && switch.contains("Carry paint"));
    v.set(key::WET_ON, 1.0);
    assert!(wet_ready(&v, key::WET_DYN, KILN).0);
    assert!(!wet_ready(&v, key::WET_DYN, crate::gfx::brush::settings::CSP).0, "Clip Studio brushes mix with Color mixing");
}
