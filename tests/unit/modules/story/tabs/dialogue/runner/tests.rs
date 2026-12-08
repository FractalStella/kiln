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
fn line_text(r: &mut Runner) -> String {
    let mut t = String::new();
    for e in r.events.drain(..) {
        if let Event::Line { text, .. } = e {
            t = text;
        }
    }
    t
}
#[test]
fn once_only_options_disappear_after_being_picked() {
    let mut d = Dialogue::default();
    let mut g = Graph::new("g");
    let mut line = Node::new(Ty::Line, 0.0, 0.0);
    line.text = "Well?".into();
    let mut c = Node::new(Ty::Choice, 0.0, 0.0);
    c.options[0].once = true;
    c.options[0].next = line.id.clone();
    c.options[1].next = line.id.clone();
    line.next = c.id.clone();
    g.nodes[0].next = line.id.clone();
    g.nodes.push(line);
    g.nodes.push(c);
    d.graphs.push(g);
    let mut r = Runner::new(&d, 3);
    r.start(&d, "g", "");
    assert!(r.choice_follows(&d));
    r.advance(&d);
    let shown = |r: &mut Runner| r.events.drain(..).rev().find_map(|e| if let Event::Choices(c) = e { Some(c) } else { None }).unwrap();
    assert_eq!(shown(&mut r), ["Option 1", "Option 2"]);
    r.choose(&d, 0);
    r.advance(&d);
    assert_eq!(shown(&mut r), ["Option 2"]);
    r.choose(&d, 0);
    r.advance(&d);
    assert_eq!(shown(&mut r), ["Option 2"]);
    r.reset(&d);
    r.start(&d, "g", "");
    r.advance(&d);
    assert_eq!(shown(&mut r).len(), 2);
}
#[test]
fn interpolation() {
    let v = Vars(vec![("gold".into(), V::Int(7)), ("f".into(), V::Float(2.0))]);
    assert_eq!(interpolate("You have {gold} gold, {f}{nope}!", &v), "You have 7 gold, 2.0!");
    assert_eq!(interpolate("{ gold } {1x}", &v), "{ gold } {1x}");
}
#[test]
fn tags() {
    let (t, tags) = parse_tags("Hi [b]there[/b] [mood=sad]friend[shake]", "x=1, flag");
    assert_eq!(t, "Hi [b]there[/b] friend[shake]");
    assert!(tags.contains(&("mood".into(), TagVal::Val("sad".into()))));
    assert!(tags.contains(&("x".into(), TagVal::Val("1".into()))));
    assert!(tags.contains(&("flag".into(), TagVal::Flag)));
    assert!(tags.contains(&("b".into(), TagVal::Flag)));
    assert_eq!(parse_tags("a [ b] [1x] [x", "").0, "a [ b] [1x] [x");
}
#[test]
fn typewriter() {
    let s = "[b]Hi[/b] you";
    assert_eq!(visible_len(s), 6);
    assert_eq!(type_prefix(s, 1), "[b]H");
    assert_eq!(type_prefix(s, 2), "[b]Hi");
    assert_eq!(type_prefix(s, 3), "[b]Hi[/b] ");
    assert_eq!(type_prefix(s, 99), s);
    assert_eq!(tokens("a[b"), vec!["a", "[", "b"]);
}
#[test]
fn bbcode_spans() {
    let sp = spans("a[b]b[i]c[/i][/b][color=red]d[/color][wave]e");
    assert_eq!(sp.len(), 5);
    assert!(
        !sp[0].bold
            && sp[1].bold
            && !sp[1].italic
            && sp[2].bold
            && sp[2].italic
            && sp[3].color.as_deref() == Some("red")
            && sp[4].color.is_none()
            && sp[4].text == "e"
    );
}
#[test]
fn sample_playthrough_bribe() {
    let d = sample();
    let mut r = Runner::new(&d, 7);
    r.start(&d, "Sample: The Gatekeeper", "");
    assert_eq!(r.state, State::Line);
    assert!(line_text(&mut r).contains("Halt!"));
    r.advance(&d);
    assert_eq!(r.state, State::Choice);
    let ev = r.events.drain(..).find_map(|e| if let Event::Choices(c) = e { Some(c) } else { None }).unwrap();
    assert_eq!(ev, vec!["Bribe him (10 gold)", "Sweet-talk him", "Leave"], "has_pass is false so the first option is hidden");
    r.choose(&d, 0);
    assert_eq!(r.state, State::Line);
    assert_eq!(line_text(&mut r), "I saw nothing. You have 5 gold left. Go on.");
    assert_eq!(r.vars.get("gold"), Some(&V::Int(5)));
    r.advance(&d);
    assert_eq!(line_text(&mut r), "Move along, then.");
    r.advance(&d);
    assert_eq!(r.state, State::Idle);
    assert!(r.log.iter().any(|l| l.contains("f play_sound(\"coins\")")));
}
#[test]
fn sample_playthrough_pass_and_jump() {
    let d = sample();
    let mut r = Runner::new(&d, 1);
    r.vars.set("has_pass", V::Bool(true));
    r.start(&d, &d.graphs[0].id.clone(), "");
    r.advance(&d);
    r.choose(&d, 0);
    assert!(line_text(&mut r).contains("proper pass"));
    r.advance(&d);
    assert_eq!(line_text(&mut r), "Oh! A traveller from beyond the gate. You have 10 gold, yes?");
    r.advance(&d);
    r.advance(&d);
    assert_eq!(r.state, State::Idle);
}
#[test]
fn random_respects_weights() {
    let d = sample();
    let mut charm = 0;
    for seed in 1..400u64 {
        let mut r = Runner::new(&d, seed * 7919);
        r.start(&d, "Sample: The Gatekeeper", "");
        r.advance(&d);
        r.choose(&d, 1);
        if line_text_any(&mut r).contains("silver tongue") {
            charm += 1;
        }
    }
    assert!((80..190).contains(&charm), "weight 1:2 should give about a third, got {charm}/399");
}
fn line_text_any(r: &mut Runner) -> String {
    line_text(r)
}
#[test]
fn loops_are_stopped() {
    let mut d = Dialogue::default();
    let mut g = Graph::new("loop");
    let mut c = Node::new(Ty::Condition, 0.0, 0.0);
    c.t = c.id.clone();
    c.f = c.id.clone();
    g.nodes[0].next = c.id.clone();
    g.nodes.push(c);
    d.graphs.push(g);
    let mut r = Runner::new(&d, 1);
    r.start(&d, "loop", "");
    assert_eq!(r.state, State::Idle);
    assert!(r.log.iter().any(|l| l.contains("too many steps")));
}
#[test]
fn bad_expression_is_logged_not_fatal() {
    let mut d = Dialogue::default();
    let mut g = Graph::new("g");
    let mut c = Node::new(Ty::Condition, 0.0, 0.0);
    c.expr = "nope >".into();
    let id = c.id.clone();
    g.nodes[0].next = id;
    g.nodes.push(c);
    d.graphs.push(g);
    let mut r = Runner::new(&d, 1);
    r.start(&d, "g", "");
    assert!(r.log.iter().any(|l| l.contains("expression")));
    assert_eq!(r.state, State::Idle);
}
#[test]
fn wait_and_set_ops() {
    let mut d = Dialogue::default();
    d.variables.push(Var { name: "n".into(), ty: "int".into(), default: "3".into() });
    let mut g = Graph::new("g");
    let mut s = Node::new(Ty::Set, 0.0, 0.0);
    s.variable = "n".into();
    s.op = "+=".into();
    s.value = "7 / 2".into();
    let mut w = Node::new(Ty::Wait, 0.0, 0.0);
    w.seconds = 2.0;
    s.next = w.id.clone();
    g.nodes[0].next = s.id.clone();
    g.nodes.push(s);
    g.nodes.push(w);
    d.graphs.push(g);
    let mut r = Runner::new(&d, 1);
    r.start(&d, "g", "");
    assert_eq!(r.state, State::Wait);
    assert_eq!(r.vars.get("n"), Some(&V::Int(6)), "7/2 is integer division like Godot");
    r.advance(&d);
    assert_eq!(r.state, State::Idle);
}
