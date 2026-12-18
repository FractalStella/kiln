use super::*;
use crate::gfx::brush::settings::key;

#[test]
fn every_pressure_target_is_a_brush_dynamic() {
    for (id, ..) in TARGETS.into_iter().chain(TILT_TARGETS) {
        let s = find(id).unwrap_or_else(|| panic!("{id} is not a brush setting"));
        assert!(matches!(s.k, crate::gfx::brush::settings::K::D(..)), "{id} is not a dynamic");
    }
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
