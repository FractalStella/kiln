use super::*;
use crate::gfx::brush::settings::key;
#[test]
fn table_ids_unique_and_sections_known() {
    let mut ids: Vec<&str> = TABLE.iter().map(|s| s.id.0).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    for s in TABLE {
        assert!(SECTIONS.contains(&s.sec), "{}", s.id);
        assert!(s.apps & ALL != 0);
    }
    let v = Vals::default();
    assert_eq!(v.num(key::SIZE), 24.0);
    assert!(v.on(key::TAPER_SIZE));
    assert_eq!(v.dynm(key::SIZE_DYN).src, PRESS);
}

#[test]
fn every_setting_has_a_key_and_every_key_a_setting() {
    for s in TABLE {
        assert!(KEYS.contains(&s.id), "{} has no constant in settings/keys.rs", s.id);
    }
    for k in KEYS {
        assert!(find(*k).is_some(), "key {k} is not in TABLE");
    }
    assert_eq!(KEYS.len(), TABLE.len());
}
