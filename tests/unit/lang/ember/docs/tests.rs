use super::*;
#[test]
fn the_godot_reference_is_packed_and_has_text() {
    let d = blocking();
    assert!(d.classes.len() > 900, "{}", d.classes.len());
    let (c, m) = d.member("CharacterBody2D", "move_and_slide").unwrap();
    assert_eq!(c.name, "CharacterBody2D");
    assert!(m.doc.len() > 50 && m.signature().contains("move_and_slide() -> bool"), "{}", m.signature());
    let (c2, m2) = d.member("CharacterBody2D", "global_position").unwrap();
    assert_eq!(c2.name, "Node2D");
    assert!(m2.kind == Kind::Property && m2.ty == "Vector2");
    assert!(d.global("lerp").is_some() && d.global("print").is_some(), "global functions");
    assert!(d.class("Vector2").is_some_and(|v| v.members.iter().any(|m| m.kind == Kind::Constructor)));
    assert_eq!(
        d.chain("CharacterBody2D").iter().map(|c| c.name.as_str()).collect::<Vec<_>>()[..3],
        ["CharacterBody2D", "PhysicsBody2D", "CollisionObject2D"]
    );
}
#[test]
fn bbcode_becomes_spans_blocks_and_links() {
    let s = spans_bbcode(
        "Use [method move_and_slide] with [param delta] and [b]care[/b]. See [Node2D] and [member Node.name], [url=https://x.dev]site[/url].",
        "CharacterBody2D",
    );
    assert!(
        s.contains(&Span::Link("move_and_slide".into(), Target::Member("CharacterBody2D".into(), "move_and_slide".into())))
            && s.contains(&Span::Code("delta".into()))
            && s.contains(&Span::Bold("care".into()))
            && s.contains(&Span::Link("Node2D".into(), Target::Class("Node2D".into())))
            && s.contains(&Span::Link("Node.name".into(), Target::Member("Node".into(), "name".into())))
            && s.contains(&Span::Link("site".into(), Target::Url("https://x.dev".into()))),
        "{s:?}"
    );
    let b = blocks_bbcode(
        "First para.\n\n[codeblocks]\n[gdscript]\nvar a = 1\n[/gdscript]\n[csharp]\nint a = 1;\n[/csharp]\n[/codeblocks]\n\n- one\n- two",
        "Node",
    );
    assert!(
        matches!(&b[0], Block::Para(_)) && b[1] == Block::Code("var a = 1".into()) && matches!(&b[2], Block::List(l) if l.len() == 2),
        "{b:?}"
    );
    assert_eq!(tooltip("Hello [b]world[/b].\\n\\nMore.", "Node", false).starts_with("Hello world."), true);
}
#[test]
fn markdown_lite_blocks() {
    let b = blocks_md(
        "# Title\n\nSome `code` and **bold** and [[Node2D]] and [[Node.name]] and [[entry:kw:func]].\n\n- a\n- b\n\n```\nvar x = 1\n```\n",
    );
    assert_eq!(b[0], Block::Heading("Title".into()));
    assert!(
        matches!(&b[1], Block::Para(s) if s.contains(&Span::Code("code".into())) && s.contains(&Span::Link("kw:func".into(), Target::Entry("kw:func".into()))))
    );
    assert!(matches!(&b[2], Block::List(l) if l.len() == 2));
    assert_eq!(b[3], Block::Code("var x = 1".into()));
}
#[test]
fn script_docs_come_from_double_hash_comments() {
    let src = "extends Node\n## Keeps the score.\n## Second line.\nclass_name Score\n\n## Emitted when it changes.\nsignal changed(value: int)\n\n## Adds [param n] points.\nfunc add(n: int, bonus := 1) -> int:\n\treturn n\n\nfunc _private():\n\tpass\n\n## The total.\nvar total: int = 0\nconst MAX := 10\n";
    let c = from_script("", src, Origin::Project, "score.gd");
    assert_eq!((c.name.as_str(), c.inherits.as_str()), ("Score", "Node"));
    assert!(c.desc.starts_with("Keeps the score.\nSecond line."), "{:?}", c.desc);
    let names: Vec<&str> = c.members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["changed", "add", "total", "MAX"]);
    let add = &c.members[1];
    assert_eq!(add.signature(), "add(n: int, bonus = 1) -> int");
    assert_eq!(add.doc, "Adds [param n] points.");
    assert_eq!(c.members[0].signature(), "signal changed(value: int)");
    assert_eq!(c.members[2].ty, "int");
    assert_eq!(doc_above(src, 9), "Adds [param n] points.");
}
#[test]
fn a_plain_comment_header_becomes_the_description() {
    let c = from_script("K", "extends Node\n\n# Items and shops.\n#   {\"id\": 1}\n\nfunc buy(a):\n\tpass\n", Origin::Kiln, "k.gd");
    assert!(c.desc.starts_with("```\nItems and shops.\n  {\"id\": 1}"), "{:?}", c.desc);
}
#[test]
fn kiln_plugins_are_documented_from_their_own_comments() {
    let d = blocking();
    let b = d.class("KilnBattle").expect("KilnBattle");
    assert_eq!(b.origin, Origin::Kiln);
    let run = b.members.iter().find(|m| m.name == "run").unwrap();
    assert!(run.doc.contains("whole battle") && run.signature().starts_with("run(troop: String"), "{}", run.signature());
    let (_, m) = d.member("KilnSave", "save_game").unwrap();
    assert!(m.doc.contains("slot"));
    assert!(d.class("KilnJiggle").is_some() && d.class("KilnLipSync").is_some());
    assert!(d.entry("cmd:battle").is_some() && d.entry("guide:start").is_some() && d.entry("kw:func").is_some());
    let undocumented: Vec<String> = d
        .classes
        .values()
        .filter(|c| c.origin == Origin::Kiln && ["KilnBattle", "KilnItems", "KilnQuests", "KilnSave"].contains(&c.name.as_str()))
        .flat_map(|c| {
            c.members
                .iter()
                .filter(|m| m.doc.is_empty() && m.kind != Kind::Property && m.kind != Kind::Constant)
                .map(move |m| format!("{}.{}", c.name, m.name))
        })
        .collect();
    assert!(undocumented.is_empty(), "{undocumented:?}");
}
#[test]
fn entries_parse_and_search_finds_everything() {
    let es = parse_entries(
        "== kw:func | Language | func | function, def\nsig: func name(args) -> Type:\nsum: Defines a function.\n\nBody text.\n\n```\nfunc a():\n\tpass\n```\n== kw:var | Language | var\nA variable.\n",
    );
    assert_eq!(es.len(), 2);
    assert_eq!(
        (es[0].id.as_str(), es[0].group.as_str(), es[0].aliases.clone()),
        ("kw:func", "Language", vec!["function".to_string(), "def".to_string()])
    );
    assert_eq!(es[0].sig, "func name(args) -> Type:");
    assert!(es[0].body.starts_with("Body text.") && es[0].body.contains("```"));
    assert_eq!(es[1].summary, "A variable.");
    let d = blocking();
    let hits = d.search("move_and_sl", 10);
    assert!(hits.iter().any(|h| h.label == "CharacterBody2D.move_and_slide"), "{hits:?}");
    let h2 = d.search("node2d", 5);
    assert_eq!(h2[0].target, Target::Class("Node2D".into()));
    let h3 = d.search("CharacterBody2D.vel", 5);
    assert!(h3.iter().any(|h| h.label.ends_with(".velocity")), "{h3:?}");
}
