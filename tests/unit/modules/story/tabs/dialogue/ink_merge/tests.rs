use super::*;

fn merge(base: &Dialogue, now: &Dialogue, source: &str) -> Result<Dialogue, Vec<String>> {
    Ok(bring_over(base, now, &mut read_edit(base, source)?))
}

fn sample() -> Dialogue {
    let mut d = Dialogue::default();
    let mut n = 0;
    make_sample(&mut d, &mut |_, _| {
        n += 1;
        n
    });
    d
}

fn node(ty: Ty, id: &str, next: &str) -> Node {
    Node { id: id.into(), next: next.into(), ..Node::new(ty, 0.0, 0.0) }
}

/// One conversation: a line of two rows, a call with a name in capitals, a condition, and an end.
fn talk() -> Dialogue {
    let mut g = Graph::new("Talk");
    let start = g.start.clone();
    g.node_mut(&start).unwrap().next = "line".into();
    let line = Node { text: "One.\nTwo.".into(), speaker: "mira".into(), expression: "happy".into(), ..node(Ty::Line, "line", "call") };
    let call = Node { func: "PlaySound".into(), args: vec!["round(gold)".into()], ..node(Ty::Call, "call", "if") };
    let test = Node { expr: "clamp(gold, 0, 5) > 2".into(), t: "end".into(), f: "warn".into(), ..node(Ty::Condition, "if", "") };
    let warn = Node { text: "Warning: no gold.".into(), ..node(Ty::Line, "warn", "end") };
    let note = Node { text: "Ask June".into(), ..node(Ty::Comment, "note", "") };
    g.nodes.extend([line, call, test, warn, node(Ty::End, "end", ""), note]);
    g.node_mut("line").unwrap().bends.insert("next".into(), vec![[5.0, 6.0]]);
    let portraits = ["neutral", "happy"].map(|name| Portrait { name: name.into(), tex: None }).to_vec();
    Dialogue {
        characters: vec![Character { id: "mira".into(), name: "Mira".into(), color: "#e8400c".into(), portraits }],
        functions: vec![Func { name: "PlaySound".into(), args: vec!["name".into()], ..Default::default() }],
        variables: vec![Var { name: "gold".into(), ..Default::default() }],
        graphs: vec![g],
    }
}

#[test]
fn text_that_says_the_same_changes_nothing() {
    for d in [sample(), talk()] {
        assert_eq!(merge(&d, &d, &to_ink(&d, "story", "")).unwrap(), d);
    }
}

#[test]
fn an_edit_keeps_what_the_text_cannot_say() {
    let d = talk();
    let ink = to_ink(&d, "story", "").replace("no gold", "you are poor");
    let new = merge(&d, &d, &ink).unwrap();
    let mut wanted = d.clone();
    wanted.graphs[0].node_mut("warn").unwrap().text = "Warning: you are poor.".into();
    assert_eq!(new, wanted, "{ink}");
}

#[test]
fn a_row_of_a_long_line_can_be_edited() {
    let d = talk();
    let new = merge(&d, &d, &to_ink(&d, "story", "").replace("Two.", "Three.")).unwrap();
    let line = new.graphs[0].node("line").unwrap();
    assert_eq!((line.text.as_str(), line.speaker.as_str(), line.next.as_str()), ("One.\nThree.", "mira", "call"));
}

#[test]
fn a_new_line_is_put_beside_the_one_before_it() {
    let d = talk();
    let ink = to_ink(&d, "story", "").replace("Warning\\: no gold.", "Warning\\: no gold.\nMira: Ah well.");
    let new = merge(&d, &d, &ink).unwrap();
    let g = &new.graphs[0];
    let added = g.nodes.iter().find(|n| n.text == "Ah well.").expect("the new line");
    assert_eq!(g.node("warn").unwrap().next, added.id);
    assert_eq!(g.nodes.len(), d.graphs[0].nodes.len() + 1);
    assert!(g.node("note").is_some());
}

#[test]
fn the_canvas_keeps_what_changed_there_since_the_text_was_written() {
    let base = sample();
    let mut now = base.clone();
    let line = now.graphs[1].nodes.iter_mut().find(|n| n.ty == Ty::Line).unwrap();
    line.text = "Edited on the canvas".into();
    now.graphs.push(Graph::new("Added since"));
    let ink = to_ink(&base, "story", "").replace("Move along, then.", "Off you go.");
    let new = merge(&base, &now, &ink).unwrap();
    assert_eq!(new.graphs[1..], now.graphs[1..]);
    assert!(new.graphs[0].nodes.iter().any(|n| n.text == "Off you go."));
}

#[test]
fn the_canvas_and_the_text_can_change_one_conversation() {
    let base = talk();
    let mut now = base.clone();
    let g = &mut now.graphs[0];
    g.node_mut("line").unwrap().text = "Edited on the canvas".into();
    let warn = g.node_mut("warn").unwrap();
    (warn.expression, warn.next) = ("sad".into(), "added".into());
    g.nodes.push(Node { text: "Added on the canvas".into(), ..node(Ty::Line, "added", "end") });
    let ink = to_ink(&base, "story", "").replace("no gold", "you are poor");
    let mut wanted = now.clone();
    wanted.graphs[0].node_mut("warn").unwrap().text = "Warning: you are poor.".into();
    let mut edited = read_edit(&base, &ink).unwrap();
    let new = bring_over(&base, &now, &mut edited);
    assert_eq!(new, wanted);
    // The text still lacks what the canvas added: its next edit does not take that out.
    let mut next = read_edit(&edited, &ink.replace("poor", "broke")).unwrap();
    wanted.graphs[0].node_mut("warn").unwrap().text = "Warning: you are broke.".into();
    assert_eq!(bring_over(&edited, &new, &mut next), wanted);
}

#[test]
fn options_are_told_apart_by_what_they_say() {
    let rows = |all: &[&str]| all.iter().map(|text| Opt { text: text.to_string(), ..Default::default() }).collect::<Vec<_>>();
    let merge = |base: &[&str], now: &[&str], edited: &[&str]| {
        merged_rows(&rows(base), &rows(now), &rows(edited), |a, b| a.text == b.text, merge_option)
    };
    assert_eq!(merge(&["A", "B"], &["B"], &["A", "B, edited"]), rows(&["B, edited"]));
    assert_eq!(merge(&["A", "B"], &["A, edited", "B"], &["New", "A", "B"]), rows(&["New", "A, edited", "B"]));
    assert_eq!(merge(&["A", "B"], &["A", "B", "Added"], &["B"]), rows(&["B", "Added"]));
    assert_eq!(merge(&["A", "B"], &["B", "A"], &["A", "B"]), rows(&["B", "A"]));
}

#[test]
fn a_character_that_came_on_both_sides_is_one() {
    let base = talk();
    let mut now = base.clone();
    now.characters.push(Character::new("Bob", "#ffffff"));
    let bob = now.characters[1].id.clone();
    let ink = to_ink(&base, "story", "").replace("Warning\\: no gold.", "Bob: Hello.");
    let mut edited = read_edit(&base, &ink).unwrap();
    let new = bring_over(&base, &now, &mut edited);
    let mut next = read_edit(&edited, &ink.replace("Bob: Hello.", "Bob: Hello.\nBob: Bye.")).unwrap();
    let new = bring_over(&edited, &new, &mut next);
    assert_eq!(new.characters.iter().filter(|c| c.name == "Bob").count(), 1);
    let said = |text: &str| new.graphs[0].nodes.iter().find(|n| n.text == text).map(|n| n.speaker.clone());
    assert_eq!((said("Hello."), said("Bye.")), (Some(bob.clone()), Some(bob)));
}

#[test]
fn a_conversation_taken_out_of_the_text_goes_and_a_renamed_one_stays() {
    let d = sample();
    let ink = to_ink(&d, "story", "");
    let renamed = merge(&d, &d, &ink.replace(&format!("// Conversation: {}", d.graphs[1].name), "// Conversation: Bazaar")).unwrap();
    assert_eq!((renamed.graphs[1].id.as_str(), renamed.graphs[1].name.as_str()), (d.graphs[1].id.as_str(), "Bazaar"));
    let gone = merge(&d, &d, "=== a ===\n// Conversation: Other\nHi.\n-> END\n").unwrap();
    assert_eq!(gone.graphs.len(), 1);
}

#[test]
fn functions_typed_in_ink_get_kilns_names() {
    assert_eq!(own_calls("MAX(gold, 2) > FLOOR(\"MAX(\")"), "max(gold, 2) > floor(\"MAX(\")");
}
