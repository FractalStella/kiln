use super::*;

#[test]
fn extensions_choose_the_script_kind() {
    assert!(
        kind_of_extension(Path::new("a.gd")) == FKind::Gd
            && kind_of_extension(Path::new("a.kn")) == FKind::Kn
            && kind_of_extension(Path::new("a.txt")) == FKind::Plain
    );
}

#[test]
fn the_code_of_a_warning_can_be_read_back_from_its_text() {
    let warning: Diag = Diag { line: 0, col: 0, end: 1, msg: "Unused thing (UNUSED_VARIABLE)".into(), warn: true, code: None };
    assert_eq!(warning.code_name().as_deref(), Some("UNUSED_VARIABLE"));
    let error: Diag =
        Diag { line: 0, col: 0, end: 1, msg: "Too many arguments (3) (Warning treated as error.)".into(), warn: false, code: None };
    assert_eq!(error.code_name(), None);
}

#[test]
fn an_input_action_missing_from_the_input_map_is_warned_about() {
    let actions = vec!["jump".to_string(), "move_left".to_string(), "move_right".to_string()];
    let text = "func _process(_d):\n\tif Input.is_action_just_pressed(\"jump\"):\n\t\tpass\n\tvar x := Input.get_axis(\"move_left\", \"move_rigth\")\n\tif Input.is_action_pressed(\"ui_accept\") or event.is_action(&\"dash\"):\n\t\tpass\n\t# Input.is_action_pressed(\"ignored\")\n\tvar j := Input.get_joy_axis(0, 1)\n";
    let found = super::unknown_action_diags(text, &actions);
    let names: Vec<String> = found.iter().map(|d| d.msg.split('"').nth(1).unwrap_or("").to_string()).collect();
    assert_eq!(names, vec!["move_rigth".to_string(), "dash".to_string()], "{found:?}");
    assert_eq!(found[0].line, 3);
    assert_eq!(&text.lines().nth(3).unwrap()[found[0].col as usize..found[0].end as usize], "move_rigth");
    assert!(found.iter().all(|d| d.warn));
}
