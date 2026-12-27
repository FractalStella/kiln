use super::*;
const T: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\nconfig/features=PackedStringArray(\"4.7\",\n\"Forward Plus\")\n\n[input]\n\njump={\n\"deadzone\": 0.5\n}\n\n[rendering]\n\nx=1\n";
#[test]
fn parses_multiline_values() {
    let c = parse(T);
    assert_eq!(c.items.len(), 5);
    assert_eq!(get(T, "input/jump").unwrap(), "{\n\"deadzone\": 0.5\n}");
    assert_eq!(get(T, "config_version").unwrap(), "5");
    assert!(get(T, "application/config/features").unwrap().contains("Forward Plus"));
}
#[test]
fn set_replaces_inserts_and_creates() {
    let a = set(T, "application/config/name", "\"Y\"");
    assert_eq!(get(&a, "application/config/name").unwrap(), "\"Y\"");
    assert!(a.contains("Forward Plus"));
    let b = set(T, "application/run/main_scene", "\"res://a.tscn\"");
    assert_eq!(get(&b, "application/run/main_scene").unwrap(), "\"res://a.tscn\"");
    assert!(get(&b, "rendering/x").is_some() && get(&b, "input/jump").is_some());
    let c = set(T, "physics/common/physics_ticks_per_second", "120");
    assert!(c.contains("[physics]") && get(&c, "physics/common/physics_ticks_per_second").unwrap() == "120");
    let d = set("a=1\n", "display/window/size/mode", "3");
    assert!(d.contains("[display]") && d.starts_with("a=1"));
    let e = set(T, "top_level", "2");
    assert!(e.find("top_level").unwrap() < e.find("[application]").unwrap());
}
#[test]
fn remove_drops_whole_span() {
    let a = remove(T, "application/config/features");
    assert!(!a.contains("Forward Plus") && a.contains("config/name"));
    assert_eq!(remove(T, "nope/x"), T);
}
#[test]
fn section_replace() {
    let a = replace_section(T, "autoload", &["A=\"*res://a.gd\"".into()]);
    assert_eq!(section(&a, "autoload"), vec![("A".to_string(), "\"*res://a.gd\"".to_string())]);
    let b = replace_section(&a, "autoload", &["B=\"res://b.gd\"".into(), "A=\"*res://a.gd\"".into()]);
    assert_eq!(section(&b, "autoload")[0].0, "B");
    assert_eq!(section(&b, "autoload").len(), 2);
    assert!(get(&b, "rendering/x").is_some());
    let c = replace_section(&b, "autoload", &[]);
    assert!(section(&c, "autoload").is_empty());
}
#[test]
fn value_helpers() {
    assert_eq!(psa_parse("PackedStringArray(\"a\", \"b c\")"), vec!["a", "b c"]);
    assert_eq!(psa_parse(&psa_fmt(&["x\"y".into()])), vec!["x\"y"]);
    assert_eq!(unquote(&quote("a\"b\\c")), "a\"b\\c");
    assert_eq!(nums("Vector2i(3, -4)"), vec![3.0, -4.0]);
    assert_eq!(color_parse("Color(0.1, 0.2, 0.3, 1)"), [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(fnum(980.0), "980.0");
}
