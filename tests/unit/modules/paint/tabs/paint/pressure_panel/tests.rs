use super::*;
use crate::gfx::brush::settings::RAND;

#[test]
fn pressure_switch_keeps_other_sources_and_sets_a_first_minimum() {
    let mut v = Vals::default();
    v.d.insert("flow_dyn".into(), Dyn { src: RAND, min: 0.0, ..Dyn::default() });
    set_pressure(&mut v, "flow_dyn", true, 0.3);
    let d = v.dynm("flow_dyn");
    assert_eq!(d.src, RAND | PRESS);
    assert_eq!(d.min, 0.3);
    set_pressure(&mut v, "flow_dyn", false, 0.3);
    assert_eq!(v.dynm("flow_dyn").src, RAND);
}

#[test]
fn every_pressure_target_is_a_brush_dynamic() {
    for (id, ..) in TARGETS {
        let s = find(id).unwrap_or_else(|| panic!("{id} is not a brush setting"));
        assert!(matches!(s.k, crate::gfx::brush::settings::K::D(..)), "{id} is not a dynamic");
    }
}
