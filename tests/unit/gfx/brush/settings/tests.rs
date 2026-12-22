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

#[test]
fn locked_sections_keep_their_values_when_another_brush_is_picked() {
    use crate::gfx::brush::model::Brush;
    let mut old = Brush::default();
    old.vals.set(key::GRAIN_DEPTH, 77.0);
    old.vals.set(key::SIZE, 10.0);
    old.pics[1].builtin = "Gesso".into();
    let mut new = Brush::default();
    new.vals.set(key::SIZE, 50.0);
    new.keep_locked(&old, &["Grain & texture".to_string()]);
    assert_eq!(new.vals.num(key::GRAIN_DEPTH), 77.0);
    assert_eq!(new.pics[1].builtin, "Gesso");
    assert_eq!(new.vals.num(key::SIZE), 50.0, "an unlocked section follows the new brush");
}
