use super::*;
#[test]
fn a_random_background_comes_only_from_the_chosen_ones() {
    let pool: Vec<String> = ["ember_glow", "ember_pauline", "gone_picture"].map(String::from).to_vec();
    assert_eq!(usable_pool(&pool), ["ember_pauline", "ember_glow"]);
    let mut seen = std::collections::BTreeSet::new();
    for roll in 0..20 {
        seen.insert(draw_from(&pool, None, roll).unwrap());
    }
    assert_eq!(seen.len(), 2);
    for roll in 0..20 {
        assert_eq!(draw_from(&pool, Some("ember_glow"), roll).as_deref(), Some("ember_pauline"), "another means a different one");
    }
    assert_eq!(draw_from(&pool[..1], Some("ember_glow"), 3).as_deref(), Some("ember_glow"));
    assert_eq!(draw_from(&[], None, 1), None);
    let all: Vec<String> = BUILTIN.iter().map(|b| b.0.to_string()).collect();
    let mut draws = Draws::default();
    let paint = draws.for_module(&all, "paint", 1).unwrap();
    assert_eq!(draws.for_module(&all, "paint", 7), Some(paint.clone()), "an open module keeps its picture");
    for roll in 0..12 {
        draws.closed("story");
        let before = draws.last.clone().unwrap();
        let next = draws.for_module(&all, "story", roll).unwrap();
        assert_ne!(next, before, "a newly opened module differs from the last one drawn");
    }
    let mut seen = std::collections::BTreeSet::new();
    for roll in 0..40 {
        draws.closed("paint");
        seen.insert(draws.for_module(&all, "paint", roll).unwrap());
    }
    assert!(seen.len() > 2, "opening it again draws again: {seen:?}");
    let now = draws.for_module(&all, "customize", 3).unwrap();
    draws.again(&all, "customize", 5);
    assert_ne!(draws.for_module(&all, "customize", 0).unwrap(), now);
    let only = vec!["deep_slate".to_string()];
    assert_eq!(draws.for_module(&only, "paint", 2).as_deref(), Some("deep_slate"), "a picture that was unticked is dropped");
    let cfg = Config { builtin: "deep_slate".into(), ..Config::default() };
    assert_eq!(current_builtin(&cfg, "paint"), "deep_slate");
}
#[test]
fn every_builtin_picture_decodes_at_full_size() {
    for (id, name, bytes) in BUILTIN {
        if bytes.is_empty() {
            assert!(gradient_of(id).is_some(), "{name}");
            continue;
        }
        let picture = image::load_from_memory(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((picture.width(), picture.height()), (2560, 1440), "{name}");
    }
    assert!(BUILTIN.iter().any(|b| b.1 == "Ember by MissPauline"));
    assert!(BUILTIN.iter().any(|b| b.1 == "Ember by SweaterWeather"));
    assert!(BUILTIN.iter().any(|b| b.1 == "Ember by Itov"));
    assert_eq!(BUILTIN.iter().filter(|b| b.1 == "Ember by NehNeh").count(), 4);
}
