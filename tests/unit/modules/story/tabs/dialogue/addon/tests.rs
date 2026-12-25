use super::*;
#[test]
fn files_layout() {
    let mut d = Dialogue::default();
    let mut n = 0;
    make_sample(&mut d, &mut |_, _| {
        n += 1;
        n
    });
    let files = build_files(&d, "story", &|t| Some(vec![t as u8])).unwrap();
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert!(
        names.contains(&"dialogue/story.inkjson")
            && names.contains(&"dialogue/portraits/brom_angry.png")
            && names.contains(&"dialogue/portraits/mira_surprised.png")
    );
    assert!(names.contains(&"addons/kiln_narration/narration.gd") && names.contains(&"addons/kiln_dialogue/kiln_dialogue_box.gd"));
    assert!(names.contains(&"addons/kiln_base/window.gd"), "Narration needs it");
    let packages: usize = crate::project::packages::with_required(&["dialogue"]).iter().map(|p| p.files.len() + 1).sum();
    assert_eq!(files.len(), packages + 7, "{names:?}"); // the story file and the sample's 6 portraits
    let rb = files.iter().find(|f| f.0 == "addons/kiln_dialogue/README.md").unwrap();
    assert!(std::str::from_utf8(&rb.1).unwrap().contains("`res://addons/kiln_dialogue/`"));
    assert!(
        include_str!("../../../../../../../godot/addons/kiln_dialogue/kiln_dialogue_runner.gd")
            .starts_with("class_name KilnDialogue\nextends Node")
    );
}
#[test]
fn the_game_file_is_ink_with_the_story_beside_it() {
    let mut d = Dialogue::default();
    make_sample(&mut d, &mut |_, _| 1);
    d.functions.push(Func { name: "Give item".into(), ..Default::default() });
    let file = game_file(&d, "story", &|_| true).unwrap();
    assert!(file.starts_with(b"{\n  \"kiln\": \"story/ink\",\n  \"format\": 1,\n"));
    let v: Value = serde_json::from_slice(&file).unwrap();
    assert_eq!(v["inkVersion"], 21);
    assert_eq!(v["story"]["graphs"][0]["knot"], "sample_the_gatekeeper");
    assert_eq!(v["story"]["ink_functions"]["give_item_2"], "Give item", "a name of its own beside give_item");
    let line = d.graphs[0].nodes.iter().find(|n| n.ty == Ty::Line).unwrap();
    let ink = v["root"].to_string();
    assert!(ink.contains(&format!("node:{}", line.id)) && ink.contains(&format!("speaker:{}", line.speaker)), "{ink}");
}
#[test]
fn a_line_of_the_ink_tells_its_conversation() {
    let mut d = Dialogue::default();
    make_sample(&mut d, &mut |_, _| 1);
    let ink = ink::game_ink(&d, "story");
    for g in &d.graphs {
        let at = 1 + ink.source.lines().position(|l| l == format!("=== {} ===", ink.knots[&g.id])).unwrap();
        assert_eq!(ink.conversation_at(&d, at + 1).unwrap().id, g.id);
    }
    assert!(ink.conversation_at(&d, 1).is_none(), "the head of the file is no conversation");
}
