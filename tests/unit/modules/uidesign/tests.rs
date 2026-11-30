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
#[test]
fn unity_export_files_and_wiring() {
    let mut u = UiDesign::fresh();
    u.template("title");
    u.template("options");
    u.template("pause");
    let png = crate::project::png(2, 2, &[255u8; 16], image::ExtendedColorType::Rgba8).unwrap();
    u.imgs.insert(900, Img { png, w: 2, h: 2, rgba: vec![255; 16], tex: None });
    u.scr = 0;
    u.sel = None;
    let im = u.add(K::Image);
    if let Some(n) = u.node(im) {
        n.image = Some(900);
        n.anchor = 2;
    }
    let files = u.unity_files();
    let get = |p: &str| {
        String::from_utf8(
            files
                .iter()
                .find(|f| f.0 == p)
                .unwrap_or_else(|| panic!("no {p}: {:?}", files.iter().map(|f| &f.0).collect::<Vec<_>>()))
                .1
                .clone(),
        )
        .unwrap()
    };
    for p in [
        "Resources/KilnUI/main_menu.uxml",
        "Resources/KilnUI/options.uxml",
        "Resources/KilnUI/pause.uxml",
        "Resources/KilnUI/KilnTheme.tss",
        "README.txt",
    ] {
        get(p);
    }
    assert!(files.iter().any(|f| f.0 == "Resources/KilnUI/Images/900.png"));
    let ux = get("Resources/KilnUI/main_menu.uxml");
    assert!(
        ux.contains("<Style src=\"KilnUI.uss\" />") && ux.contains("<ui:Button name=\"Quit\"") && ux.contains("text=\"My Game\""),
        "{ux}"
    );
    assert_eq!(ux.matches("<ui:").count(), ux.matches("</ui:").count() + ux.matches("/>").count() - 1, "balanced tags in {ux}");
    let uss = get("Resources/KilnUI/KilnUI.uss");
    assert_eq!(uss.matches('{').count(), uss.matches('}').count());
    assert!(
        uss.contains("flex-direction: column")
            && uss.contains(":hover")
            && uss.contains("url(\"Images/900.png\")")
            && uss.contains("translate: -50% -50%")
            && uss.contains("right: "),
        "{uss}"
    );
    let opts = get("Resources/KilnUI/options.uxml");
    assert!(opts.contains("<ui:Slider") && opts.contains("<ui:Toggle") && opts.contains("high-value=\"100\""));
    let cs = get("KilnUI.cs");
    for want in [
        "public class KilnUI : MonoBehaviour",
        "ScriptableObject.CreateInstance<PanelSettings>()",
        "PanelScaleMode.ScaleWithScreenSize",
        "new Vector2Int(1920, 1080)",
        "\"main_menu\", \"options\", \"pause\"",
        "case \"main_menu\":",
        "Click(root, \"Quit\", () => Quit());",
        "Click(root, \"Play\", () => SceneManager.LoadScene(\"main\"));",
        "Click(root, \"Options\", () => Show(\"options\"));",
        "UiAction?.Invoke(\"resume\")",
        "Click(root, \"Back\", () => Show(\"main_menu\"));",
        "Application.Quit()",
        "RegisterValueChangedCallback",
    ] {
        assert!(cs.contains(want), "{want} missing in KilnUI.cs");
    }
    assert_eq!(cs.matches('{').count(), cs.matches('}').count());
    assert!(!cs.contains('%'), "unfilled placeholder");
    assert_eq!(unity::scene_name("res://levels/one.tscn"), "one");
    assert_eq!(unity::scene_name("Assets/Scenes/A.unity"), "Assets/Scenes/A.unity");
    if let Ok(dir) = std::env::var("KILN_UI_UNITY_DUMP") {
        for (p, b) in &files {
            let f = std::path::Path::new(&dir).join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b).unwrap();
        }
    }
}
