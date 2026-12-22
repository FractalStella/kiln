use super::*;
use crate::gfx::brush::settings::find;
use crate::gfx::brush::settings::key;

#[test]
fn every_pressure_target_is_a_brush_dynamic() {
    for (id, ..) in TARGETS.into_iter().chain(TILT_TARGETS) {
        let s = find(id).unwrap_or_else(|| panic!("{id} is not a brush setting"));
        assert!(matches!(s.k, crate::gfx::brush::settings::K::D(..)), "{id} is not a dynamic");
    }
}

#[test]
fn wetness_follows_carry_paint() {
    let mut v = Vals::default();
    assert!(wet_ready(&v, key::SIZE_DYN).0);
    let (ready, switch) = wet_ready(&v, key::WET_DYN);
    assert!(!ready && switch.contains("Carry paint"));
    v.set(key::WET_ON, 1.0);
    assert!(wet_ready(&v, key::WET_DYN).0);
}
