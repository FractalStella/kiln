use super::*;

#[test]
fn a_story_file_names_only_pictures_beside_it() {
    let dir = Path::new("/stories");
    assert_eq!(beside(dir, "portraits/mira.png"), Some(dir.join("portraits/mira.png")));
    for named in ["/etc/face.png", "../face.png", "portraits/../../face.png", "\\\\host\\share\\face.png", "C:face.png"] {
        assert_eq!(beside(dir, named), None, "{named}");
    }
}

#[test]
fn an_ink_file_is_added_to_the_story() {
    let mut story = DialogueTab::new();
    make_sample(&mut story.d, &mut |_, _| 1);
    story.fix_refs();
    let before = story.d.clone();
    story.add_ink("=== Hello ===\nMira: Evening.\n-> END\n").unwrap();
    assert_eq!(story.d.graphs.len(), before.graphs.len() + 1);
    assert_eq!(story.d.graphs[..before.graphs.len()], before.graphs);
    assert_eq!(story.d.variables, before.variables);
    story.add_ink("=== Hello ===\nMira: Again.\n-> END\n").unwrap();
    assert_eq!(story.d.graphs.last().unwrap().name, "Hello 2");
}
