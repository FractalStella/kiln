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
fn names_can_have_letters_of_any_language() {
    let json = compile("VAR été = 1\n-> café\n=== café ===\n{été > 0: Déjà} \\é\n-> 門\n=== 門 ===\nKq é\n-> END\n").unwrap();
    for want in ["\"VAR?\":\"été\"", "\"café\"", "^ Déjà", " é\"", "\"門\"", "^Kq é"] {
        assert!(json.contains(want), "{want} is not in {json}");
    }
}

#[test]
fn mistakes_name_their_line() {
    let line = |source: &str| compile(source).unwrap_err().to_string();
    assert!(line("One\n{ a:\ntwo\n").starts_with("Line 2: "));
    let nowhere = line("One\n\nTwo\n-> nowhere\n");
    assert!(nowhere.starts_with("Line 4: ") && nowhere.contains("nowhere"), "{nowhere}");
}

#[test]
fn a_chain_of_diverts_after_text_is_compiled_like_one_on_its_own_line() {
    let knots = "=== a ===\nin a\n->->\n=== hub ===\nat hub\n-> END\n";
    for (short, long) in [
        ("* Go -> a -> hub // on", "* Go\n-> a -> hub"),
        ("+ (go) {true} [Go] -> a ->\nafter\n-> END", "+ (go) {true} [Go]\n-> a ->\nafter\n-> END"),
        ("* {true} -> a -> hub", "* {true} ->\n-> a -> hub"),
        ("* Go ->->", "* Go\n->->"),
        ("Text -> a -> hub", "Text <>\n-> a -> hub"),
        ("- (x) -> a -> hub", "- (x)\n-> a -> hub"),
        ("- {Hello|Hi} -> a -> hub", "- {Hello|Hi} <>\n-> a -> hub"),
        ("She says: -> a -> hub", "She says: <>\n-> a -> hub"),
        ("- She says: -> a -> hub", "- She says: <>\n-> a -> hub"),
        ("{\n- true: -> a -> hub\n- else: -> hub\n}", "{\n- true:\n-> a -> hub\n- else: -> hub\n}"),
        ("- {2 * 3} Text #tag -> a -> hub", "- {2 * 3} Text <>#tag\n-> a -> hub"),
    ] {
        let story = |lines: &str| compile(&format!("Hi\n{lines}\n{knots}")).unwrap_or_else(|e| panic!("{lines}: {e}"));
        assert_eq!(story(short), story(long), "{short}");
    }
}

#[test]
fn a_mistake_after_a_chain_names_its_own_line() {
    let wrong = compile("* Go -> a -> hub\n* Stay -> a -> hub\n{ x:\ntwo\n=== a ===\n->->\n=== hub ===\n-> END\n").unwrap_err();
    assert_eq!(wrong.line, Some(3), "{wrong}");
}
