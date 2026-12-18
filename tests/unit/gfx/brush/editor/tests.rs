use super::*;
use crate::gfx::brush::settings::{PRESS, TILT};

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
