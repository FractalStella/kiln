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
#[test]
fn sample_story_maps_every_node() {
    let d = sample();
    let s = to_ink(&d, "story", "");
    for want in [
        "VAR gold = 10",
        "VAR has_pass = false",
        "EXTERNAL play_sound(p_name)",
        "-> sample_the_gatekeeper\n",
        "=== sample_the_gatekeeper ===",
        "=== sample_market ===",
        "Brom: Halt! None pass the gate without a [b]pass[/b]. #expression:angry",
        "+ {has_pass} [Show the pass]",
        "+ {gold >= 5} [Bribe him ({gold} gold)]",
        "~ gold = gold - 5",
        "~ play_sound(\"coins\")",
        "RANDOM(1, 3)",
        "{ (trust >= 1) or (gold < 5):\n    -> sample_the_gatekeeper.call\n- else:\n    -> sample_the_gatekeeper.move_along_then\n}",
        "- else:",
        "-> sample_market\n",
        "-> END",
        "=== function play_sound(p_name) ===",
        "// Note: Branches",
        "Mira: Oh! A traveller from beyond the gate. You have {gold} gold, yes? #expression:surprised",
    ] {
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
    let mut labels: HashSet<String> = HashSet::new();
    let mut knot = String::new();
    for l in s.lines() {
        if let Some(k) = l.strip_prefix("=== ").and_then(|l| l.strip_suffix(" ===")) {
            knot = k.to_string();
            labels.insert(knot.clone());
        } else if let Some(st) = l.strip_prefix("= ") {
            labels.insert(format!("{knot}.{st}"));
        }
    }
    for l in s.lines() {
        if let Some(i) = l.find("-> ") {
            let t: String = l[i + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.').collect();
            if t != "END" && !t.is_empty() {
                assert!(labels.contains(&t), "dangling divert {t}\n{s}");
            }
        }
    }
}
#[test]
fn escapes_and_expressions() {
    let v: HashSet<String> = ["gold".to_string()].into_iter().collect();
    assert_eq!(text("# hi {gold} {nope} // x -> y", &v, false), "\\# hi {gold} \\{nope\\} /\\/ x -\\> y");
    assert_eq!(text("- [a]", &v, true), "\\- \\[a\\]");
    let mut n = vec![];
    assert_eq!(expr_ink("a && !b || clamp(x, 0, 5) > 2", &mut n), "(a and not b) or (MIN(MAX(x, 0), 5) > 2)");
    assert!(n.is_empty());
    assert_eq!(expr_ink("len(name)", &mut n), "0");
    assert_eq!(n.len(), 1);
}
#[test]
fn merges_and_loops_get_stitches() {
    let mut d = Dialogue::default();
    let mut g = Graph::new("Loop");
    let s = g.start.clone();
    let mut a = Node::new(Ty::Line, 0.0, 0.0);
    a.text = "Again?".into();
    let a_id = a.id.clone();
    let mut c = Node::new(Ty::Choice, 0.0, 0.0);
    let c_id = c.id.clone();
    c.options[0].next = a_id.clone();
    a.next = c_id.clone();
    g.nodes.push(a);
    g.nodes.push(c);
    g.node_mut(&s).unwrap().next = a_id;
    d.graphs.push(g);
    let o = to_ink(&d, "t", "");
    assert!(o.contains("-> loop.again\n\n= again\nAgain?\n+ [Option 1] -> loop.again\n"), "{o}");
    assert!(o.contains("+ [Option 2] -> END"), "{o}");
}

#[test]
fn a_game_gets_questions_its_player_can_answer() {
    let mut d = Dialogue::default();
    for (name, ty, default) in [("motto", "string", "\"\""), ("mood", "float", "1.5"), ("gold", "int", "5")] {
        d.variables.push(Var { name: name.into(), ty: ty.into(), default: default.into(), ..Default::default() });
    }
    let kinds = kinds(&d);
    let game = |src: &str| crate::formats::dialogue::expr::parse(src).map(|e| ex(&for_player(e, true, &kinds), 0)).unwrap();
    assert_eq!(game("motto"), "motto != \"\"");
    assert_eq!(game("not mood and gold"), "not (mood != 0.0) and gold");
}
