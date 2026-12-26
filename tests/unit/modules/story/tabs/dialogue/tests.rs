use super::*;
#[test]
fn base64_roundtrip() {
    for n in 0..20 {
        let d: Vec<u8> = (0..n as u8).map(|x| x.wrapping_mul(37)).collect();
        assert_eq!(unb64(&b64(&d)), d);
    }
    assert_eq!(b64(b"Man"), "TWFu");
    assert_eq!(b64(b"Ma"), "TWE=");
}
#[test]
fn json_import_export_roundtrip() {
    let mut t = DialogueTab::new();
    let mut d = Dialogue::default();
    let mut imgs = Images::default();
    make_sample(&mut d, &mut |n, px| imgs.add(n, 32, 32, px));
    t.d = d;
    t.images = imgs;
    t.gid = t.d.graphs[0].id.clone();
    let doc = serde_json::to_vec(&t.json_doc()).unwrap();
    let mut u = DialogueTab::new();
    u.import_json(&doc).unwrap();
    assert_eq!(u.d.graphs, t.d.graphs);
    assert_eq!(u.d.characters.len(), 2);
    assert_eq!(u.images.list.len(), 6);
    let tex = u.d.characters[0].portraits[0].tex.unwrap();
    assert!(u.images.png(tex).is_some());
    assert!(u.import_json(b"{\"format\":\"nope\"}").is_err());
}
#[test]
fn game_file_roundtrip() {
    let mut t = DialogueTab::new();
    let mut d = Dialogue::default();
    let mut imgs = Images::default();
    make_sample(&mut d, &mut |n, px| imgs.add(n, 32, 32, px));
    t.d = d;
    t.images = imgs;
    let files = t.files("story").unwrap();
    let dir = std::env::temp_dir().join(format!("inkjson_rt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    addon::write_dir(&dir, &files).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("dialogue/story.inkjson")).unwrap()).unwrap();
    assert_eq!(v["kiln"], "story/ink");
    let mut u = DialogueTab::new();
    let mut sh = Shared::default();
    let r = u.import_story_data(v, &dir.join("dialogue"), "story", &mut sh);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(u.d.graphs.len(), 2);
    assert_eq!(u.d.characters.len(), 2);
    assert_eq!(
        u.d.graphs[0].nodes.iter().filter(|n| n.ty != Ty::Comment).count(),
        t.d.graphs[0].nodes.iter().filter(|n| n.ty != Ty::Comment).count()
    );
    assert_eq!(u.d.characters[0].portraits.iter().filter(|p| p.tex.is_some()).count(), 3);
    assert_eq!(u.d.variables.len(), 3);
    for g in &u.d.graphs {
        for n in &g.nodes {
            for (_, tgt) in n.targets() {
                assert!(g.node(tgt).is_some(), "dangling {tgt}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn stories_from_before_ink_still_come_in() {
    let old = serde_json::json!({"kiln": "story/dialogue", "format": 1, "characters": [{"id": "c", "name": "Ann"}],
        "graphs": [{"id": "g", "name": "Gate", "start": "s", "nodes": {"s": {"type": "start", "next": "l"}, "l": {"type": "line", "speaker": "c", "text": "Hi"}}}]});
    let (mut u, mut sh) = (DialogueTab::new(), Shared::default());
    u.import_story_data(old, Path::new(""), "old", &mut sh).unwrap();
    assert_eq!((u.d.graphs[0].name.as_str(), u.d.characters[0].name.as_str()), ("Gate", "Ann"));
    let other = u.import_story_data(serde_json::json!({"inkVersion": 21, "root": []}), Path::new(""), "x", &mut sh);
    assert!(other.unwrap_err().to_string().contains(".ink"));
}
#[test]
fn undo_redo() {
    let mut t = DialogueTab::new();
    t.d.graphs.push(Graph::new("a"));
    t.fix_refs();
    t.mark_struct();
    t.commit_now();
    t.d.graphs.push(Graph::new("b"));
    t.mark_struct();
    t.commit_now();
    t.step_story(false);
    assert_eq!(t.d.graphs.len(), 1);
    t.step_story(true);
    assert_eq!(t.d.graphs.len(), 2);
}
#[test]
fn an_edit_counts_before_it_is_a_step_and_undo_takes_back_only_that() {
    let mut t = DialogueTab::new();
    t.d.graphs.push(Graph::new("a"));
    t.fix_refs();
    t.mark_struct();
    t.commit_now();
    let saved = t.undo.changes();
    t.d.graphs[0].name = "typed".into();
    t.mark_struct();
    assert_ne!(t.undo.changes(), saved, "closing now has to ask");
    t.step_story(false);
    assert_eq!(t.d.graphs[0].name, "a");
    t.step_story(true);
    assert_eq!(t.d.graphs[0].name, "typed");
}
#[test]
fn what_drawing_moves_does_not_stand_in_the_way_of_undo() {
    let mut t = DialogueTab::new();
    t.d.graphs.push(Graph::new("a"));
    t.fix_refs();
    for name in ["b", "c"] {
        t.mark_struct();
        t.commit_now();
        t.d.graphs[0].name = name.into();
    }
    t.mark_struct();
    for name in ["b", "a"] {
        // A docked node goes back under its parent each time the canvas is drawn.
        t.d.graphs[0].nodes[0].x += 40.0;
        t.step_story(false);
        assert_eq!(t.d.graphs[0].name, name);
    }
    t.d.graphs[0].nodes[0].x += 40.0;
    t.step_story(true);
    assert_eq!(t.d.graphs[0].name, "b");
}
#[test]
fn a_taken_name_gets_the_next_number() {
    assert_eq!(next_name("Talk", ["Other"].into_iter()), "Talk");
    assert_eq!(next_name("Talk", ["Talk", "Talk 2"].into_iter()), "Talk 3");
    assert_eq!(next_name("Conversation 1", ["Conversation 1", "Conversation 3"].into_iter()), "Conversation 2");
}
