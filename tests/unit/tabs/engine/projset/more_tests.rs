use super::*;
const T: &str = "config_version=5\n\n[autoload]\n\nA=\"*res://a.gd\"\nB=\"res://b.tscn\"\n\n[input]\n\nfire={\n\"deadzone\": 0.3,\n\"events\": [Object(InputEventMouseButton,\"button_index\":1,\"pressed\":true,\"script\":null)\n, Object(InputEventJoypadMotion,\"axis\":4,\"axis_value\":1.0,\"script\":null)\n, Object(InputEventJoypadButton,\"button_index\":2,\"pressed\":true,\"script\":null)]\n}\n";
#[test]
fn autoloads_keep_order_and_singleton() {
    let l = read_autoloads3(T);
    assert_eq!(l, vec![("A".into(), "res://a.gd".into(), true), ("B".into(), "res://b.tscn".into(), false)]);
    let mut n = l.clone();
    n.swap(0, 1);
    n[0].2 = true;
    let w = write_autoloads3(T, &n);
    assert_eq!(read_autoloads3(&w), vec![("B".into(), "res://b.tscn".into(), true), ("A".into(), "res://a.gd".into(), true)]);
    assert!(w.contains("[input]"));
}
#[test]
fn groups_and_lists_roundtrip() {
    let w = write_groups("a=1\n", &[("enemies".into(), "Foes".into())]);
    assert_eq!(read_groups(&w), vec![("enemies".into(), "Foes".into())]);
    let w = write_list(&w, TRANS_KEY, &["res://t.csv".into()]);
    assert_eq!(read_list(&w, TRANS_KEY), vec!["res://t.csv"]);
    let w = write_list(&w, TRANS_KEY, &[]);
    assert!(read_list(&w, TRANS_KEY).is_empty());
    assert!(read_groups(&w).len() == 1);
}
#[test]
fn pad_and_mouse_events_parse_edit_write() {
    let a = read_actions(T);
    assert_eq!(a[0].ev, vec![Ev::Mouse(1), Ev::JoyAxis(4, 1), Ev::JoyBtn(2)]);
    assert_eq!(a[0].deadzone, 0.3);
    let mut b = a.clone();
    b[0].ev.remove(0);
    b[0].ev.push(Ev::JoyAxis(0, -1));
    b[0].deadzone = 0.2;
    let w = write_actions(T, &b);
    let back = read_actions(&w);
    assert_eq!(back[0].ev, vec![Ev::JoyAxis(4, 1), Ev::JoyBtn(2), Ev::JoyAxis(0, -1)]);
    assert_eq!(back[0].deadzone, 0.2);
    let mut c = a.clone();
    c[0].deadzone = 0.9;
    assert_eq!(read_actions(&write_actions(T, &c))[0].deadzone, 0.9);
}
