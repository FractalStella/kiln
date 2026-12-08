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
    assert_eq!(files.len(), 8 + 1 + 6);
    let rb = files.iter().find(|f| f.0.ends_with("README.md")).unwrap();
    assert!(std::str::from_utf8(&rb.1).unwrap().contains("`res://addons/kiln_dialogue/`"));
    assert!(
        include_str!("../../../../../../../src/modules/story/tabs/dialogue/addon/kiln_dialogue_runner.gd")
            .starts_with("class_name KilnDialogue\nextends Node")
    );
}
