// Ink import (formats/dialogue/ink_read) checked against Dialogue's own Ink writer and runner.
use super::*;
use super::{
    ink::{game_ink, to_ink},
    runner::{Event, Runner},
};
use crate::formats::dialogue::ink_read::*;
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
#[test]
fn a_game_can_play_the_ink_of_every_kind_of_node() {
    let mut d = sample();
    let odd = "- \"quoted\" {braces} #tag [x] | // no /* comment \\ * -> <> é 50%";
    d.variables.push(Var { name: "motto".into(), ty: "string".into(), default: odd.into() });
    let mut g = Graph::new(odd);
    let mut last = g.start.clone();
    let mut add = |ty: Ty, fill: &dyn Fn(&mut Node)| {
        let mut n = Node::new(ty, 0.0, 0.0);
        fill(&mut n);
        let id = n.id.clone();
        g.nodes.push(n);
        let before = g.node_mut(&last).unwrap();
        before.next = id.clone();
        for o in &mut before.options {
            o.next = id.clone();
        }
        for o in &mut before.outs {
            o.next = id.clone();
        }
        (before.t, before.f) = (id.clone(), id.clone());
        last = id;
    };
    add(Ty::Line, &|n| (n.text, n.tags) = (format!("{odd}\n\n* {odd}"), "mood=odd,#x".into()));
    add(Ty::Set, &|n| (n.variable, n.op, n.value) = ("motto".into(), "=".into(), "\"a \\\"b\\\" {c} // d\"".into()));
    add(Ty::Set, &|n| (n.variable, n.op, n.value) = ("été".into(), "+=".into(), "round(gold * 1.5) - -2".into()));
    add(Ty::Set, &|_| ());
    add(Ty::Condition, &|n| n.expr = "not (gold % 2 == 0) and motto != \"x\" or str(gold) == \"5\"".into());
    add(Ty::Call, &|n| (n.func, n.args) = ("Give item".into(), vec!["\"pass\"".into(), "gold + 1".into()]));
    add(Ty::Call, &|_| ());
    add(Ty::Wait, &|n| n.seconds = 1.5);
    add(Ty::Random, &|n| {
        n.outs = vec![Out { weight: 0.5, ..Default::default() }, Out::default(), Out { weight: 0.0, ..Default::default() }]
    });
    add(Ty::Choice, &|n| {
        n.options[0] = Opt { text: odd.into(), cond: "gold > 1 && has_pass".into(), once: true, ..Default::default() };
        n.options[1].text.clear();
    });
    add(Ty::Jump, &|_| ());
    d.graphs.push(g);
    for ink in [to_ink(&d, "story", ""), game_ink(&d, "story").source] {
        if let Err(e) = crate::formats::dialogue::ink_compile::compile(&ink) {
            panic!("{e}\n{ink}");
        }
    }
}

fn read(ink: &str) -> Dialogue {
    from_ink(ink, &Dialogue::default()).unwrap_or_else(|e| panic!("{e:?}\n{ink}"))
}

/// Who says each line of the first conversation, and what.
fn said(d: &Dialogue) -> Vec<(String, String)> {
    let who = |n: &Node| d.character(&n.speaker).map_or(String::new(), |c| c.name.clone());
    d.graphs[0].nodes.iter().filter(|n| n.ty == Ty::Line).map(|n| (who(n), n.text.clone())).collect()
}

fn says(who: &str, text: &str) -> (String, String) {
    (who.into(), text.into())
}

#[test]
fn a_speaker_tag_says_who_speaks() {
    let d = read(
        "=== a ===\nEvening. #speaker: Mira\nOne thing: hurry. # Speaker:Mira #expression:angry\nBrom: Halt! #speaker:Brom\nNight falls. #speaker:\n",
    );
    assert_eq!(said(&d), [says("Mira", "Evening."), says("Mira", "One thing: hurry."), says("Brom", "Halt!"), says("", "Night falls.")]);
    assert_eq!(d.characters.len(), 2);
    assert!(d.graphs[0].nodes.iter().all(|n| n.tags.is_empty()), "a speaker is not also a tag");
    assert!(d.graphs[0].nodes.iter().any(|n| n.expression == "angry"));
}

#[test]
fn tags_on_a_row_of_their_own_belong_to_the_next_line() {
    let d = read("# title: Ferry\n# author: me\n-> a\n=== a ===\n#speaker:Mira\n#loud\nEvening.\nMorning.\n");
    assert_eq!(said(&d), [says("Mira", "Evening."), says("", "Morning.")]);
    assert_eq!(d.graphs.len(), 1, "tags about the file are not a conversation");
    let first = d.graphs[0].nodes.iter().find(|n| n.text == "Evening.").unwrap();
    assert_eq!(first.tags, "loud");
}

#[test]
fn the_tags_of_a_choice_are_not_in_its_words() {
    let d = read("=== a ===\n+ Go home #speaker:Mira\n+ Stay [a while] here #slow\n- Done.\n");
    let choice = d.graphs[0].nodes.iter().find(|n| n.ty == Ty::Choice).unwrap();
    assert_eq!(choice.options.iter().map(|o| o.text.as_str()).collect::<Vec<_>>(), ["Go home", "Stay a while"]);
    assert!(said(&d).contains(&says("Mira", "Go home")));
}

#[test]
fn a_speaker_with_an_unusual_name_survives_a_trip_through_ink() {
    for name in ["The very old man (tired)", "Guard #2", "A -> B", "Boss // phase 2", "{Echo} \\ Bo", "Mr: Smith"] {
        let mut d = Dialogue::default();
        let mut g = Graph::new("Talk");
        let c = Character::new(name, "#ffffff");
        let mut n = Node::new(Ty::Line, 0.0, 0.0);
        n.speaker = c.id.clone();
        n.text = "Listen: go.".into();
        g.nodes[0].next = n.id.clone();
        g.nodes.push(n);
        d.characters.push(c);
        d.graphs.push(g);
        let ink = to_ink(&d, "s", "");
        assert_eq!(said(&read(&ink)), [says(name, "Listen: go.")]);
        let again = from_ink(&ink, &d).unwrap();
        assert_eq!(again.characters.len(), 1, "{name} is found again, not added");
    }
}

#[test]
fn a_tag_after_a_choice_says_nothing() {
    let d = read("=== a ===\nHello.\n+ [Leave] #slow\n-> END\n");
    assert_eq!(d.graphs[0].nodes.iter().filter(|n| n.ty == Ty::Line).count(), 1);
}

#[test]
fn a_named_gather_can_be_gone_back_to() {
    let d = read("=== a ===\nHello.\n- (again)\nWhat now?\n+ [Ask] -> again\n+ [Leave] -> END\n");
    let g = &d.graphs[0];
    let ask = g.nodes.iter().find(|n| n.ty == Ty::Choice).unwrap();
    assert_eq!(g.node(&ask.options[0].next).unwrap().text, "What now?");
}

#[test]
fn a_knot_without_words_begins_at_its_first_stitch() {
    let d = read("=== a ===\n= one\nFirst.\n-> END\n= two\nSecond.\n-> END\nVAR quote = \"say \\\"hi\\\"\"\n");
    let g = &d.graphs[0];
    assert_eq!(g.node(&g.nodes[0].next).unwrap().text, "First.");
    assert_eq!(d.variables[0].default, "say \"hi\"");
}
