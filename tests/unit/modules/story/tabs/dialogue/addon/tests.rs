use super::*;
#[test]
fn files_layout() {
    let mut d = Dialogue::default();
    let mut n = 0;
    make_sample(&mut d, &mut |_, _| {
        n += 1;
        n
    });
    let files = build_files(&d, "story", &|t| Some(vec![t as u8]));
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert!(
        names.contains(&"addons/kiln_dialogue/plugin.cfg")
            && names.contains(&"dialogue/story.kdlg")
            && names.contains(&"dialogue/portraits/brom_angry.png")
            && names.contains(&"dialogue/portraits/mira_surprised.png")
    );
    assert!(names.contains(&"addons/kiln_narration/narration.gd") && names.contains(&"addons/kiln_dialogue/kiln_dialogue_box.gd"));
    let package_files = |id: &str| crate::project::packages::package(id).map_or(0, |p| p.files.len() + 1);
    assert_eq!(files.len(), package_files("dialogue") + package_files("narration") + 7, "{names:?}"); // the story file and the sample's 6 portraits
    let rb = files.iter().find(|f| f.0 == "addons/kiln_dialogue/README.md").unwrap();
    assert!(std::str::from_utf8(&rb.1).unwrap().contains("`res://addons/kiln_dialogue/`"));
    assert!(
        include_str!("../../../../../../../godot/addons/kiln_dialogue/kiln_dialogue_runner.gd")
            .starts_with("class_name KilnDialogue\nextends Node")
    );
}
