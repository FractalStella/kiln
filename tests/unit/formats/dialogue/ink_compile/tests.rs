use super::*;

#[test]
fn escaped_characters_reach_the_game_as_they_are() {
    let json = compile("VAR a = \"say \\\"hi\\\" \\{x\\} \\\\ /\\/\"\n\\* star \\# \\: {a} // \\*/\n+ [\\* pick] -> END\n").unwrap();
    let story: serde_json::Value = serde_json::from_str(&json).unwrap();
    let text = story.to_string();
    for want in [r#"^say \"hi\" {x} \\ //"#, "^* star # : ", "^* pick"] {
        assert!(text.contains(want), "{want} is not in {text}");
    }
}

#[test]
fn mistakes_name_their_line() {
    let line = |source: &str| compile(source).unwrap_err();
    assert!(line("One\n{ a:\ntwo\n").starts_with("Line 2: "));
    let nowhere = line("One\n\nTwo\n-> nowhere\n");
    assert!(nowhere.starts_with("Line 4: ") && nowhere.contains("nowhere"), "{nowhere}");
}
