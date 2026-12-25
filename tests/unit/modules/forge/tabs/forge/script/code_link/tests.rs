use super::*;

fn point(line: u32, condition: &str) -> Breakpoint {
    Breakpoint { condition: condition.into(), ..Breakpoint::at(line) }
}

#[test]
fn breakpoints_become_engine_places_of_this_project_only() {
    let root = Path::new("/game");
    let all = HashMap::from([
        (root.join("a.gd"), vec![point(0, ""), point(4, " hp < 3 ")]),
        (root.join("notes.txt"), vec![point(1, "")]),
        (PathBuf::from("/other/b.gd"), vec![point(2, "")]),
    ]);
    let places = places_of(root, &all, |_| Some("extends Node\n".into()), None);
    assert_eq!(places, Places::from([(("res://a.gd".into(), 1), String::new()), (("res://a.gd".into(), 5), "hp < 3".into())]));
}

#[test]
fn an_ember_breakpoint_lands_on_the_line_kiln_wrote() {
    let root = Path::new("/game");
    let text = "extends Node\n\nfunc _ready():\n\tprint(1)\n";
    let all = HashMap::from([(root.join("a.kn"), vec![point(3, "")])]);
    let places = places_of(root, &all, |_| Some(text.into()), None);
    let ((res, line), _) = places.iter().next().unwrap();
    assert_eq!(res, "res://a.gd");
    let (made, _) = gdscript::compile(text, gdscript::detect(text)).unwrap();
    assert!(made.lines().nth(*line as usize - 1).unwrap().contains("print(1)"), "{made}");
}

#[test]
fn only_changed_places_are_sent_to_the_debugger() {
    let at = |line: i64| ("res://a.gd".to_string(), line);
    let before = Places::from([(at(1), String::new()), (at(2), String::new())]);
    let now = Places::from([(at(2), "x > 1".into()), (at(3), String::new())]);
    assert_eq!(place_changes(&before, &now), vec![(at(1), false), (at(3), true)]);
    assert!(place_changes(&now, &now).is_empty());
}
