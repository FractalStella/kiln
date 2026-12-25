use super::*;
fn until(server: &mut Server, seconds: u64, mut found: impl FnMut(&mut Server, Vec<Reply>) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        let replies = server.poll();
        if found(server, replies) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

#[test]
#[ignore = "needs .NET"]
fn the_real_checker_completes_lints_and_fixes() {
    let setup = super::super::setup().expect("setup");
    assert!(setup.can_edit(), "set KILN_CSHARP_DATA to a folder with dotnet and the checker");
    let root = std::env::temp_dir().join(format!("kiln-cs-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let project = root.join("Live.csproj");
    std::fs::write(
        &project,
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>\n</Project>\n",
    )
    .unwrap();
    let file = root.join("Player.cs");
    let text = "namespace Game;\n\npublic class Player\n{\n    private int _speed = 3;\n    public int Move(int step) => step * _speed;\n    public void Tick()\n    {\n        var sb = new StringBuilder();\n        Mo\n        Move(\n    }\n}\n";
    std::fs::write(&file, text).unwrap();
    let mut server = Server::start(setup, root.clone(), project, || {});
    server.sync(&file, text);
    assert!(until(&mut server, 90, |s, _| s.marks(&file).iter().any(|m| m.code == "CS0246")), "no errors arrived: {}", server.status());
    server.complete(&file, 9, 10, 0, None);
    let mut items = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Completion { items: i, .. } = x {
                items = i;
            }
        }
        !items.is_empty()
    }));
    assert!(narrow(&items, "Mo", 10).iter().any(|s| s.label == "Move"));
    server.hover(&file, 5, 17, (1, 2));
    let mut hover = None;
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Hover { tip: Some(Tip::Plain(text)), .. } = x {
                let text = Some(text);
                hover = text;
            }
        }
        hover.is_some()
    }));
    assert!(hover.unwrap().contains("Player.Move(int step)"));
    server.signature(&file, 10, 13);
    let mut sig = None;
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Signature { text, .. } = x {
                sig = text;
            }
        }
        sig.is_some()
    }));
    assert!(sig.unwrap().contains("int step"));
    server.definition(&file, 10, 9, true);
    let mut spots = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Definition { spots: s, .. } = x {
                spots = s;
            }
        }
        !spots.is_empty()
    }));
    assert_eq!(spots[0].line, 5);
    server.references(&file, 5, 17, "Move");
    let mut refs = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::References { spots: s, .. } = x {
                refs = s;
            }
        }
        !refs.is_empty()
    }));
    assert!(refs.len() >= 2, "{refs:?}");
    server.rename(&file, 5, 17, "Walk");
    let mut renamed: FileEdits = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Renamed { edits, .. } = x {
                renamed = edits;
            }
        }
        !renamed.is_empty()
    }));
    assert!(apply(text, &renamed[0].1).contains("int Walk(int step)"));
    server.actions(&file, 8, 21);
    let mut actions = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Actions { actions: a, .. } = x {
                actions = a;
            }
        }
        !actions.is_empty()
    }));
    let using = actions
        .iter()
        .find(|a| a["title"] == "using System.Text;")
        .unwrap_or_else(|| panic!("{:?}", actions.iter().map(|a| a["title"].clone()).collect::<Vec<_>>()))
        .clone();
    server.run_action(&using, Asked::default());
    let mut applied: FileEdits = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for x in r {
            if let Reply::Applied { edits, .. } = x {
                applied = edits;
            }
        }
        !applied.is_empty()
    }));
    let fixed = apply(text, &applied[0].1);
    assert!(fixed.contains("using System.Text;"), "{fixed}");
    server.sync(&file, &fixed);
    let cleared =
        until(&mut server, 30, |s, _| !s.marks(&file).is_empty() && !s.marks(&file).iter().any(|m| m.message.contains("StringBuilder")));
    assert!(
        cleared,
        "the fix did not clear the error: {:?}\n{fixed}",
        server.marks(&file).iter().map(|m| (m.line, m.code.clone())).collect::<Vec<_>>()
    );
    let new_type = fixed.replace("        Mo\n", "        var map = new Dictionar\n");
    server.sync(&file, &new_type);
    let line = new_type.split('\n').position(|l| l.contains("new Dictionar")).unwrap();
    let col = new_type.split('\n').nth(line).unwrap().len();
    std::thread::sleep(Duration::from_millis(600));
    server.complete(&file, line, col, 0, None);
    let mut types = vec![];
    assert!(until(&mut server, 40, |_, r| {
        for x in r {
            if let Reply::Completion { items: i, .. } = x {
                types = i;
            }
        }
        !types.is_empty()
    }));
    let found = narrow(&types, "Dictionar", 20);
    assert!(found.iter().any(|s| s.label.starts_with("Dictionary")), "{:?}", found.iter().map(|s| &s.label).collect::<Vec<_>>());
    drop(server);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn addresses_survive_the_round_trip() {
    let p = Path::new("/home/a b/My Game #1/Player.cs");
    let u = of_path(p);
    assert_eq!(u, "file:///home/a%20b/My%20Game%20%231/Player.cs");
    assert_eq!(to_path(&u).unwrap(), p);
    assert!(to_path("untitled:x").is_none());
}
#[test]
fn columns_count_the_way_the_server_counts() {
    let t = "a\nvar s = \"🔥x\";\n";
    assert_eq!(to_utf16(t, 1, 10), 11);
    assert_eq!(from_utf16(t, 1, 11), 10);
    assert_eq!(&t[offset(t, 1, 11)..offset(t, 1, 12)], "x");
}
#[test]
fn edits_apply_in_any_order() {
    let t = "class A\n{\n    int x;\n}\n";
    let edits = [
        Edit { from: (2, 8), to: (2, 9), text: "speed".into(), ticked: None },
        Edit { from: (0, 0), to: (0, 0), text: "using Godot;\n\n".into(), ticked: None },
        Edit { from: (0, 6), to: (0, 7), text: "B".into(), ticked: None },
    ];
    assert_eq!(apply(t, &edits), "using Godot;\n\nclass B\n{\n    int speed;\n}\n");
    assert_eq!(
        apply(
            "ab",
            &[
                Edit { from: (0, 1), to: (0, 1), text: "1".into(), ticked: None },
                Edit { from: (0, 1), to: (0, 1), text: "2".into(), ticked: None }
            ]
        ),
        "a12b"
    );
}
#[test]
fn typing_narrows_the_list_like_an_ide() {
    let make = |l: &str| Suggestion {
        label: l.into(),
        insert: l.into(),
        detail: String::new(),
        kind: 'm',
        sort: l.into(),
        filter: l.into(),
        raw: Value::Null,
    };
    let all: Vec<Suggestion> = ["MoveAndSlide", "MoveAndCollide", "Modulate", "GetNode", "IsOnFloor"].iter().map(|l| make(l)).collect();
    let names = |typed: &str| narrow(&all, typed, 10).into_iter().map(|s| s.label).collect::<Vec<_>>();
    assert_eq!(names("Mov"), ["MoveAndCollide", "MoveAndSlide"]);
    assert_eq!(names("mas"), ["MoveAndSlide"]);
    assert_eq!(names("iof"), ["IsOnFloor"]);
    assert_eq!(names("floor"), ["IsOnFloor"]);
    assert!(names("zzz").is_empty());
    assert_eq!(names("").len(), 5);
}
#[test]
fn both_shapes_of_workspace_edit_are_read() {
    let one = json!({"documentChanges": [{"textDocument": {"uri": "file:///a.cs"}, "edits": [{"range": {"start": {"line": 1, "character": 2}, "end": {"line": 1, "character": 3}}, "newText": "q"}]}]});
    let two = json!({"changes": {"file:///a.cs": [{"range": {"start": {"line": 1, "character": 2}, "end": {"line": 1, "character": 3}}, "newText": "q"}]}});
    assert_eq!(workspace_edits(&one), workspace_edits(&two));
    assert_eq!(workspace_edits(&one)[0].1[0].from, (1, 2));
}

#[test]
fn hierarchy_and_symbol_results_become_spots() {
    let file = if cfg!(windows) { "file:///C:/p/A.cs" } else { "file:///p/A.cs" };
    let calls = json!([{ "from": { "name": "Main", "uri": file, "range": { "start": { "line": 1, "character": 0 } }, "selectionRange": { "start": { "line": 3, "character": 4 } } }, "fromRanges": [] }]);
    let spots = hierarchy_spots(&calls);
    assert_eq!(spots.len(), 1);
    assert_eq!((spots[0].line, spots[0].col), (3, 4));
    let syms = json!([{ "name": "Player", "kind": 5, "containerName": "Game", "location": { "uri": file, "range": { "start": { "line": 9, "character": 2 }, "end": { "line": 9, "character": 8 } } } }]);
    let found = symbols_of(&syms);
    assert_eq!(found[0].0, "Player");
    assert_eq!(found[0].1, "Game");
    assert_eq!(found[0].2.line, 9);
}

#[test]
fn semantic_tokens_decode_relative_positions() {
    let legend: Vec<String> = vec!["class".into(), "method".into()];
    let text = "class A {\n  void Go() {}\n}";
    let spans = decode_tokens(&[0, 6, 1, 0, 0, 1, 7, 2, 1, 0], &legend, text);
    assert_eq!(spans, vec![(0, 6, 7, "class".to_string()), (1, 7, 9, "method".to_string())]);
}

#[test]
fn ember_help_keeps_the_colours_of_the_code() {
    let answer = json!({"blocks": [
        {"kind": "error", "parts": [{"text": "Flam", "colour": "nodePath"}, {"text": " is not there"}]},
        {"kind": "code", "parts": [{"text": "int", "colour": "keyword"}]},
    ]});
    let Some(Tip::Blocks(blocks)) = blocks_of(&answer) else { panic!("no blocks") };
    assert_eq!((blocks[0].kind, blocks[1].kind), (BlockKind::Error, BlockKind::Code));
    assert_eq!(blocks[0].parts, vec![("Flam".into(), token_colour("nodePath")), (" is not there".into(), None)]);
    assert!(token_colour("nodePath").is_some());
    assert_eq!(blocks_of(&json!({"blocks": []})), None);
    assert_eq!(blocks_of(&Value::Null), None);
}

#[test]
fn a_definition_can_be_a_page() {
    assert_eq!(page_of(&json!([{"uri": "godot:Node2D.position"}])).as_deref(), Some("godot:Node2D.position"));
    assert_eq!(page_of(&json!({"uri": "ember:tween"})).as_deref(), Some("ember:tween"));
    assert_eq!(page_of(&json!([{"uri": "file:///a.ember"}])), None);
    assert_eq!(page_of(&json!([])), None);
}

#[test]
fn hints_and_unused_code_are_kept_apart() {
    let range = json!({"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}});
    let items = json!([
        {"range": range, "severity": 4, "code": "", "message": "could be shorter"},
        {"range": range, "severity": 2, "tags": [1], "code": "", "message": "nobody uses it"},
    ]);
    let marks = marks_of(&items, "int a;", true);
    assert_eq!(marks.iter().map(|m| (m.severity, m.faded)).collect::<Vec<_>>(), [(2, true), (4, false)]);
    let others = marks_of(&items, "int a;", false);
    assert_eq!(others.iter().map(|m| (m.severity, m.faded)).collect::<Vec<_>>(), [(2, false)], "other languages stay as they were");
}

/// Not a test: the program that `ember_through_the_same_client` talks to, which is this one with only this running.
#[test]
#[ignore = "started by another test"]
fn ember_program() {
    crate::lang::dot_ember::serve().unwrap();
}

#[test]
fn ember_through_the_same_client() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(root.join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    let (enemy, door) = (root.join("enemy.ember"), root.join("door.ember"));
    let text = "class Enemy : Node2D\n\nint health = 100;\n\nvoid hit(int power) {\n    health -= powr;\n}\n";
    std::fs::write(&enemy, text).unwrap();
    std::fs::write(&door, "class Door : Node\n\nvoid open(Enemy guard) {\n    guard.healt = 0;\n}\n").unwrap();
    let args = ["services::csharp::server::tests::ember_program", "--exact", "--ignored", "--nocapture", "--quiet"];
    let program = std::env::current_exe().unwrap();
    let mut server = Server::start_generic(program, args.map(String::from).to_vec(), root, "ember", "Ember", || {});
    server.whole_project = true;
    server.sync(&enemy, text);
    assert!(
        until(&mut server, 60, |s, _| s.marks(&enemy).iter().any(|m| m.message.contains("powr")) && s.marks_elsewhere().next().is_some()),
        "no mistakes arrived: {}",
        server.status()
    );
    assert!(server.marks(&enemy).iter().any(|m| m.faded && m.message.contains("power")), "nobody uses power");
    assert_eq!(server.marks_elsewhere().next().unwrap().0, &door);

    // A mistake is told in coloured pieces, with the mark of its kind.
    server.hover(&enemy, 5, 16, (1, 2));
    let mut tip = None;
    assert!(until(&mut server, 30, |_, r| {
        tip = r.into_iter().find_map(|r| if let Reply::Hover { tip, .. } = r { tip } else { None });
        tip.is_some()
    }));
    let Some(Tip::Blocks(blocks)) = tip else { panic!("a plain tip") };
    assert!(blocks.iter().any(|b| b.kind == BlockKind::Error));

    let fixed = text.replace("powr", "power");
    server.sync(&enemy, &fixed);
    assert!(until(&mut server, 30, |s, _| s.marks(&enemy).is_empty()));

    // The name in the closed file is misspelt, so only the two places here change.
    server.rename(&enemy, 2, 5, "life");
    let mut edits = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for reply in r {
            if let Reply::Renamed { edits: found, .. } = reply {
                edits = found;
            }
        }
        !edits.is_empty()
    }));
    let here = edits.iter().find(|(file, _)| *file == enemy).unwrap();
    assert_eq!(here.1.iter().filter(|e| e.ticked.is_none()).count(), 2);

    let typing = fixed.replace("power;", "power;\n    this.");
    server.sync(&enemy, &typing);
    server.complete(&enemy, 6, 9, 0, Some('.'));
    let mut names: Vec<String> = vec![];
    assert!(until(&mut server, 30, |_, r| {
        for reply in r {
            if let Reply::Completion { items, .. } = reply {
                names = items.into_iter().map(|i| i.label).collect();
            }
        }
        !names.is_empty()
    }));
    assert!(names.iter().any(|n| n == "health") && names.iter().any(|n| n == "position"), "{names:?}");
}
