use super::*;
use crate::gfx::brush::kiln;
use std::collections::HashSet;

/// Shelves, canvases and Quick access hold a brush by its id, so no two may share one, the retired ones included.
#[test]
fn every_built_in_brush_has_an_id_of_its_own() {
    let mut seen = HashSet::new();
    for b in kiln::builtins().iter().chain(kiln::retired()) {
        assert!(seen.insert(&b.uuid), "two brushes are {}", b.uuid);
    }
}

#[test]
fn every_pack_has_brushes_that_say_what_they_are_for() {
    for pack in PACKS {
        let brushes: Vec<&Brush> = kiln::builtins().iter().filter(|b| b.pack == pack.id).collect();
        assert!(!brushes.is_empty(), "{} is empty", pack.name);
        for b in brushes {
            assert!(b.uuid.starts_with(&format!("kiln-{}-", pack.id)), "{} is not named after its pack", b.uuid);
            assert!(!b.note.is_empty(), "{} has no note", b.uuid);
        }
    }
}

/// A name is given once in a pack, so a search or a tip tells two brushes apart.
#[test]
fn names_do_not_repeat_within_a_pack() {
    let mut seen = HashSet::new();
    for b in kiln::builtins() {
        assert!(seen.insert((&b.pack, &b.name)), "{} twice in {}", b.name, b.pack);
    }
}

/// The brushes from before the packs are still found by the ids that canvases, pins and favourites hold.
#[test]
fn a_brush_from_before_the_packs_is_still_found() {
    for id in ["kiln-builtin-hard-round", "kiln-builtin-oil-brush", "kiln-builtin-watercolour"] {
        assert!(kiln::builtins().iter().all(|b| b.uuid != id), "{id} is still listed");
        assert_eq!(kiln::find(id).map(|b| b.uuid.as_str()), Some(id));
    }
    assert_eq!(kiln::default_brush().uuid, kiln::DEFAULT);
}

#[test]
fn every_airbrush_narrows_under_a_light_press() {
    let airbrushes: Vec<&Brush> = kiln::builtins().iter().filter(|b| b.name.to_lowercase().contains("airbrush")).collect();
    assert!(!airbrushes.is_empty());
    for b in airbrushes {
        assert!(b.vals.dynm(crate::gfx::brush::settings::key::SIZE_DYN).src & crate::gfx::brush::settings::PRESS != 0, "{}", b.uuid);
    }
}
