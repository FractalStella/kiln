use super::*;
use crate::gfx::brush::settings::{PRESS, SECTIONS};

/// A place that shows every setting, or only `only`.
struct Plain {
    only: Option<Vec<Key>>,
    locked: Vec<String>,
}

impl Host for Plain {
    fn owner(&self) -> &'static str {
        "test"
    }
    fn shows(&self, id: Key) -> bool {
        self.only.as_ref().is_none_or(|o| o.contains(&id))
    }
    fn locked(&self, secs: &[&str]) -> Option<bool> {
        Some(secs.iter().all(|s| self.locked.iter().any(|l| l == s)))
    }
}

fn plain() -> Plain {
    Plain { only: None, locked: vec![] }
}

/// The words a tall panel shows once its folds have settled.
fn words(brush: &mut Brush, state: &mut State, host: &mut Plain) -> Vec<String> {
    fn gather(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Vec(all) => all.iter().for_each(|s| gather(s, out)),
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(440.0, 4000.0));
    let mut out = vec![];
    for frame in 0..30 {
        let time = Some(f64::from(frame) * 0.1);
        let input = egui::RawInput { screen_rect: Some(screen), time, ..Default::default() };
        let shown = theme::run_headless(&ctx, input, |ui| panel(ui, brush, state, host));
        out.clear();
        shown.shapes.iter().for_each(|s| gather(&s.shape, &mut out));
    }
    out
}

fn has(words: &[String], text: &str) -> bool {
    words.iter().any(|w| w == text)
}

#[test]
fn every_setting_stands_in_one_group_once() {
    let listed: Vec<Key> = GROUPS.iter().flat_map(|g| g.parts).flat_map(|p| p.keys).copied().collect();
    for s in TABLE {
        // The dynamics are the list of `PEN`.
        let times = listed.iter().filter(|k| **k == s.id).count();
        assert_eq!(times, usize::from(!is_dynamic(s)), "{} is listed {times} times", s.id);
    }
    let host = plain();
    let shown: usize = GROUPS.iter().map(|g| g.settings(&host).len()).sum();
    assert_eq!(shown, TABLE.len());
}

#[test]
fn every_lock_keeps_known_sections_and_every_named_part_folds() {
    for g in &GROUPS {
        assert!(g.parts[0].name.is_empty(), "the first rows of {} need no heading", g.name);
        for p in g.parts {
            assert!(p.lock.iter().all(|sec| SECTIONS.contains(sec)), "{}: {:?}", g.name, p.lock);
        }
        assert!(g.parts[1..].iter().all(|p| !p.name.is_empty()), "{}", g.name);
    }
}

#[test]
fn everyday_is_open_and_the_rest_unfolds_when_asked() {
    let (mut brush, mut state) = (Brush::default(), State::default());
    let first = words(&mut brush, &mut state, &mut plain());
    assert!(has(&first, "Opacity") && has(&first, "Follows"), "{first:?}");
    assert!(has(&first, "Engine") && !has(&first, "Brush engine"), "{first:?}");
    state.to = Some("Engine");
    let open = words(&mut brush, &mut state, &mut plain());
    assert!(has(&open, "Brush engine"), "{open:?}");
    assert!(!has(&open, "Hatch angle"), "an engine's settings wait for that engine");
    brush.vals.set(key::ENGINE, crate::gfx::brush::engines::HATCHING as f32);
    state.to = Some("Engine");
    assert!(has(&words(&mut brush, &mut state, &mut plain()), "Hatch angle"));
}

#[test]
fn the_search_finds_what_is_folded_away() {
    let mut state = State { search: "hatch angle".into(), ..Default::default() };
    let found = words(&mut Brush::default(), &mut state, &mut plain());
    assert!(has(&found, "Hatch angle") && !has(&found, "Opacity"), "{found:?}");
    state.search = "no such thing".into();
    assert!(has(&words(&mut Brush::default(), &mut state, &mut plain()), "No setting matches"));
}

#[test]
fn changed_leaves_only_what_differs() {
    let mut brush = Brush::default();
    brush.vals = Vals::default();
    brush.vals.set(key::GRAIN_DEPTH, 40.0);
    let mut state = State { only_changed: true, ..Default::default() };
    let shown = words(&mut brush, &mut state, &mut plain());
    assert!(has(&shown, "Depth") && has(&shown, "Changed (1)") && !has(&shown, "Opacity"), "{shown:?}");
}

#[test]
fn a_place_shows_only_what_its_brush_uses() {
    let mut host = Plain { only: Some(vec![key::SIZE, key::SIZE_DYN]), locked: vec![] };
    let shown = words(&mut Brush::default(), &mut State::default(), &mut host);
    assert!(has(&shown, "Everyday") && has(&shown, PEN), "{shown:?}");
    assert!(!has(&shown, GRAIN) && !has(&shown, "Opacity"), "{shown:?}");
}

#[test]
fn a_dynamic_that_is_not_shown_gives_way_to_one_that_is() {
    let mut brush = Brush::default();
    super::super::set_source(&mut brush.vals, key::FLOW_DYN, PRESS, true, 0.1);
    let mut host = Plain { only: Some(vec![key::FLOW_DYN]), locked: vec![] };
    let mut state = State::default();
    words(&mut brush, &mut state, &mut host);
    assert_eq!(state.follows, key::FLOW_DYN);
}
