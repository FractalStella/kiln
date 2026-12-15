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
    assert_eq!(BUILTIN.iter().filter(|b| b.1 == "Ember by SweaterWeather").count(), 2, "the second one is adult (QA-0095)");
    assert!(BUILTIN.iter().any(|b| b.1 == "Ember by Itov"));
    assert_eq!(BUILTIN.iter().filter(|b| b.1 == "Ember by NehNeh").count(), 5);
}
#[test]
fn adult_backgrounds_are_listed_only_when_the_setting_is_on() {
    assert!(!Config::default().show_adult, "off by default");
    assert!(ADULT.iter().all(|id| BUILTIN.iter().any(|b| b.0 == *id)), "every adult id is a built-in picture");
    let off: Vec<String> = choices_for(false).into_iter().map(|c| c.0).collect();
    let on: Vec<String> = choices_for(true).into_iter().map(|c| c.0).collect();
    for id in ADULT {
        assert!(!off.iter().any(|o| o == id), "{id} must not be listed when off");
        assert!(on.iter().any(|o| o == id), "{id} is listed when on");
    }
    assert!(off.iter().any(|o| o == "ember_pauline"), "the others stay");
}
#[test]
fn an_adult_pick_from_before_falls_back_to_the_default_when_off() {
    let adult = ADULT[0].to_string();
    let mut cfg = Config { builtin: adult.clone(), builtin_pool: vec![adult.clone(), "ember_pauline".into()], ..Config::default() };
    cfg.builtin_by.insert("home".into(), adult.clone());
    cfg.builtin_by.insert("paint".into(), "ember_pauline".into());
    let mut shown = cfg.clone();
    shown.show_adult = true;
    shown.drop_adult();
    assert_eq!(shown.builtin, adult, "kept while the setting is on");
    cfg.drop_adult();
    assert_eq!(cfg.builtin, Config::default().builtin);
    assert_eq!(cfg.builtin_pool, ["ember_pauline"]);
    assert!(!cfg.builtin_by.contains_key("home"));
    assert_eq!(cfg.builtin_by.get("paint").map(String::as_str), Some("ember_pauline"));
    let old: Config = serde_json::from_str(r#"{"on":true,"opacity":0.3}"#).unwrap();
    assert!(!old.show_adult, "an older saved file reads as off");
}

#[test]
fn strength_zero_draws_nothing_and_one_stays_readable() {
    assert!(alpha_off(0.0));
    assert!(!alpha_off(0.01));
    assert_eq!(picture_alpha(0.0, BUILTIN_MAX_ALPHA), 0.0);
    assert_eq!(picture_alpha(1.0, BUILTIN_MAX_ALPHA), BUILTIN_MAX_ALPHA);
    assert_eq!(picture_alpha(7.0, OWN_MAX_ALPHA), OWN_MAX_ALPHA, "a stored value past the slider is capped");
    assert_eq!(picture_alpha(-1.0, OWN_MAX_ALPHA), 0.0);
    assert!(BUILTIN_MAX_ALPHA <= 0.4 && OWN_MAX_ALPHA < 1.0, "the interface stays readable at the maximum");
}
#[test]
fn paint_shows_the_background_once_and_the_other_art_modules_stay_off() {
    let mut cfg = Config::default();
    cfg.show_paint_once();
    assert!(!cfg.builtin_off.iter().any(|g| g == "art" || g == "paint"), "Paint is on (QA-0127)");
    assert!(cfg.builtin_off.iter().any(|g| g == "rig"), "the rest of the art group stays off");
    assert!(cfg.builtin_off.iter().any(|g| g == "3d"));
    cfg.builtin_off.push("paint".into());
    cfg.show_paint_once();
    assert!(cfg.builtin_off.iter().any(|g| g == "paint"), "a later choice to hide it stays");
    let mut none = Config { builtin_off: vec![], ..Config::default() };
    none.show_paint_once();
    assert!(none.builtin_off.is_empty(), "someone who turned art on keeps everything on");
}
