use super::*;

#[test]
fn a_stock_godot_header_is_replaced_by_kilns() {
    let godot = "; Engine configuration file.\n; It's best edited using the editor UI and not directly,\n;\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"Game\"\n";
    assert!(!is_kiln(godot));
    let k = marked(godot);
    assert!(is_kiln(&k));
    assert!(k.starts_with(&format!("{HEADER}\n\nconfig_version=5\n")));
    assert_eq!(string(&k, "application", "config/name").as_deref(), Some("Game"));
}

#[test]
fn values_are_read_and_set_by_section_and_key() {
    let t = format!("{HEADER}\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"A\"\n");
    let t = set(&t, "application/config/name", "\"B\"");
    let t = set(&t, "display/window/size/viewport_width", "640");
    assert_eq!(string(&t, "application", "config/name").as_deref(), Some("B"));
    assert_eq!(value(&t, "display", "window/size/viewport_width").as_deref(), Some("640"));
    assert!(is_kiln(&t));
}
