// Ink import (formats/dialogue/ink_read) checked against Dialogue's own Ink writer and runner.
use super::{
    ink::to_ink,
    runner::{Event, Runner},
};
use crate::formats::dialogue::{ink_read::*, model::*};
use super::*;
fn sample() -> Dialogue {
    let mut d = Dialogue::default();
    let mut n = 0;
    make_sample(&mut d, &mut |_, _| {
        n += 1;
        n
    });
    d
}
fn play(d: &Dialogue, picks: &[usize]) -> Vec<String> {
    let mut r = Runner::new(d, 5);
    r.start(d, &d.graphs[0].id.clone(), "");
    let mut seen = vec![];
    let mut picks = picks.iter();
    let mut options = 0;
    for _ in 0..60 {
        for e in r.events.drain(..) {
            match e {
                Event::Line { text, speaker, .. } => seen.push(format!("{}: {text}", speaker.map_or(String::new(), |c| c.name))),
                Event::Choices(c) => {
                    options = c.len();
                    seen.push(c.join(" | "))
                }
                _ => {}
            }
        }
        match r.state {
            super::runner::State::Choice => {
                let k = *picks.next().unwrap_or(&0);
                r.choose(d, k.min(options - 1));
            }
            super::runner::State::Idle => break,
            _ => r.advance(d),
        }
    }
    seen
}
#[test]
fn the_sample_story_survives_a_trip_through_ink() {
    let d = sample();
    let ink = to_ink(&d, "story", "");
    let back = from_ink(&ink, &d).unwrap_or_else(|e| panic!("{e:?}\n{ink}"));
    assert_eq!(
        back.graphs.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(),
        d.graphs.iter().map(|g| g.name.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(back.variables.len(), d.variables.len());
    assert_eq!(back.characters.len(), d.characters.len(), "speakers are matched by name");
    for picks in [vec![0, 0], vec![1, 0], vec![2, 0]] {
        assert_eq!(play(&back, &picks), play(&d, &picks), "picks {picks:?}\n{ink}");
    }
}
#[test]
fn hand_written_ink_with_weave_once_choices_and_gathers() {
    let ink = "-> intro\n=== intro ===\nMira: Evening. #expression:happy\n* [Ask about the ferry] \n    Mira: Last one left at eight.\n    ** [Ask why]\n        Mira: Storm.\n    ** [Let it go]\n+ \"I'll have a drink.\"\n    ~ drinks++\n- Mira: Anything else?\n* [Leave] -> END\n+ [Stay] -> intro\nVAR drinks = 0\n";
    let d = from_ink(ink, &Dialogue::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        play(&d, &[0, 0, 0]),
        [
            "Mira: Evening.",
            "Ask about the ferry | \"I'll have a drink.\"",
            "Mira: Last one left at eight.",
            "Ask why | Let it go",
            "Mira: Storm.",
            "Mira: Anything else?",
            "Leave | Stay"
        ]
    );
    assert_eq!(
        play(&d, &[1, 1, 1])[..6],
        [
            "Mira: Evening.".to_string(),
            "Ask about the ferry | \"I'll have a drink.\"".into(),
            ": \"I'll have a drink.\"".into(),
            "Mira: Anything else?".into(),
            "Leave | Stay".into(),
            "Mira: Evening.".into()
        ]
    );
    let choice = d.graphs[0].nodes.iter().find(|n| n.ty == Ty::Choice && n.options[0].text == "Ask about the ferry").unwrap();
    assert!(choice.options[0].once && !choice.options[1].once);
}
#[test]
fn unsupported_ink_is_reported_with_its_line_not_dropped() {
    let errors = from_ink("=== a ===\nHello {&one|two}.\n-> nowhere\nLIST x = a\n", &Dialogue::default()).unwrap_err();
    assert!(
        errors.iter().any(|e| e.starts_with("Line 2:"))
            && errors.iter().any(|e| e.contains("nowhere"))
            && errors.iter().any(|e| e.starts_with("Line 4:")),
        "{errors:?}"
    );
}
#[test]
fn unchanged_nodes_keep_their_place() {
    let d = sample();
    let ink = to_ink(&d, "s", "").replace("Move along, then.", "Off you go.");
    let mut back = from_ink(&ink, &d).unwrap();
    let old = &d.graphs[0];
    assert!(!keep_places(&mut back.graphs[0], old));
    let halt = |g: &Graph| g.nodes.iter().find(|n| n.text.starts_with("Halt")).map(|n| (n.x, n.y));
    assert_eq!(halt(&back.graphs[0]), halt(old));
}
