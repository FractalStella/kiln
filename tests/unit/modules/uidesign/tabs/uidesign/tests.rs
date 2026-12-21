use super::*;
#[test]
fn template_exports_wired_screens() {
    let mut u = UiDesign::fresh();
    u.template("title");
    u.template("options");
    let files = u.godot_files("res://ui");
    let main = String::from_utf8(files.iter().find(|f| f.0 == "main_menu.tscn").unwrap().1.clone()).unwrap();
    assert!(main.contains("type=\"VBoxContainer\"") && main.contains("custom_minimum_size") && main.contains("res://ui/main_menu.gd"));
    let gd = String::from_utf8(files.iter().find(|f| f.0 == "main_menu.gd").unwrap().1.clone()).unwrap();
    assert!(gd.contains("get_tree().quit()") && gd.contains("res://ui/options.tscn"), "{gd}");
    let r = layout(&u.doc.screens[0], 1920.0, 1080.0);
    assert!(r.values().all(|r| r.width() > 0.0));
}
#[test]
fn stretch_anchors_export_and_layout() {
    let mut u = UiDesign::fresh();
    u.add_screen("HUD");
    let top = u.add(K::Panel);
    if let Some(n) = u.node(top) {
        n.name = "TopBar".into();
        n.anchor = 10;
        n.pos = [0.0, 0.0];
        n.size = [1920.0, 100.0];
    }
    u.sel = None;
    let mid = u.add(K::Panel);
    if let Some(n) = u.node(mid) {
        n.name = "Band".into();
        n.anchor = 14;
        n.pos = [860.0, 40.0];
        n.size = [200.0, 1000.0];
    }
    u.sel = None;
    let br = u.add(K::Panel);
    if let Some(n) = u.node(br) {
        n.name = "Badge".into();
        n.anchor = 8;
        n.pos = [1800.0, 1000.0];
        n.size = [100.0, 60.0];
    }
    let files = u.godot_files("res://ui");
    let t = String::from_utf8(files.iter().find(|f| f.0 == "hud.tscn").unwrap().1.clone()).unwrap();
    let block = |name: &str| {
        let i = t.find(&format!("[node name=\"{name}\"")).unwrap();
        let rest = &t[i + 1..];
        rest[..rest.find("\n[").unwrap_or(rest.len())].to_string()
    };
    let tb = block("TopBar");
    for want in [
        "anchors_preset = 10",
        "anchor_left = 0.0",
        "anchor_right = 1.0",
        "anchor_top = 0.0",
        "anchor_bottom = 0.0",
        "offset_right = 0.0",
        "offset_bottom = 100.0",
        "grow_horizontal = 2",
    ] {
        assert!(tb.contains(want), "{want} in {tb}");
    }
    let bd = block("Band");
    for want in [
        "anchors_preset = 13",
        "anchor_left = 0.5",
        "anchor_right = 0.5",
        "anchor_bottom = 1.0",
        "offset_left = -100.0",
        "offset_right = 100.0",
        "offset_top = 40.0",
        "offset_bottom = -40.0",
    ] {
        assert!(bd.contains(want), "{want} in {bd}");
    }
    let bb = block("Badge");
    for want in ["anchors_preset = 3", "anchor_left = 1.0", "offset_left = -120.0", "offset_bottom = -20.0", "grow_horizontal = 0"] {
        assert!(bb.contains(want), "{want} in {bb}");
    }
    assert_eq!([godot_preset(11), godot_preset(12), godot_preset(13), godot_preset(15), godot_preset(9)], [14, 12, 9, 11, 15]);
    assert_eq!(anchor_pairs(4), ([0.5, 0.5], [0.5, 0.5]));
    assert_eq!(anchor_pairs(9), ([0.0, 1.0], [0.0, 1.0]));
    let s = &u.doc.screens[0];
    let r = layout_at(s, [1920.0, 1080.0], 2560.0, 1080.0);
    assert_eq!((r[&top].min.x, r[&top].max.x), (0.0, 2560.0));
    assert_eq!((r[&mid].min.x, r[&mid].max.x), (1180.0, 1380.0));
    assert_eq!((r[&br].min.x, r[&br].max.x), (2440.0, 2540.0));
    let d = layout(s, 1920.0, 1080.0);
    let same = layout_at(s, [1920.0, 1080.0], 1920.0, 1080.0);
    for (k, v) in &d {
        assert_eq!(*v, same[k]);
    }
    let phone = layout_at(s, [1920.0, 1080.0], 1080.0, 1920.0);
    assert_eq!((phone[&mid].min.y, phone[&mid].max.y), (40.0, 1880.0));
}
