#[test]
fn common_csharp_methods_work_in_ember() {
    let source = "public partial class A : Node\n{\n    public override void _Ready()\n    {\n        var n = 5;\n        var items = new Array();\n        Console.WriteLine(n.ToString());\n        if (items.Contains(n))\n        {\n            Console.WriteLine(\"hi\".ToUpper());\n        }\n    }\n}\n";
    let out = crate::gdscript::compile(source, crate::gdscript::Style::Cs).unwrap().0;
    assert!(out.contains("print(str(n))"), "{out}");
    assert!(out.contains("n in items"), "{out}");
    assert!(out.contains(".to_upper()"), "{out}");
}
#[test]
fn todo_comments_are_found() {
    use crate::overview::todo_in;
    assert_eq!(todo_in("\t# TODO: fix jump", true), Some(("fix jump".into(), String::new())));
    assert_eq!(todo_in("x(); // TODO(Dee) tidy", false), Some(("tidy".into(), "Dee".into())));
    assert_eq!(todo_in("var TODOS = 1", true), None);
    assert_eq!(todo_in("print(\"TODO\")", true), None);
}
#[test]
#[ignore = "needs KILN_GODOT"]
fn e2e_every_plugin_sample_loads_in_the_engine() {
    let Some(bin) = std::env::var_os("KILN_GODOT") else { return };
    let project = std::env::temp_dir().join(format!("kiln-samples-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("game.kgame"), "config_version=5\n\n[application]\n\nconfig/name=\"samples\"\n").unwrap();
    let all = super::hub::KITS.iter().map(|k| k.0).collect();
    super::hub::install_kits(&project, &all).unwrap();
    let mut script =
        "extends SceneTree\n\nfunc _initialize() -> void:\n\t_run()\n\nfunc _run() -> void:\n\tawait process_frame\n".to_string();
    for kit in super::hub::KITS.iter() {
        script += &format!(
            "\tvar s_{0}: PackedScene = load(\"res://kiln_samples/{0}/sample.tscn\")\n\tvar n_{0} := s_{0}.instantiate()\n\troot.add_child(n_{0})\n\tif n_{0}.get_script() == null or not n_{0}.get_script().can_instantiate():\n\t\tprint(\"SAMPLEFAIL {0}\")\n",
            kit.0
        );
        if matches!(
            kit.0,
            "save"
                | "time"
                | "relations"
                | "achievements"
                | "gacha"
                | "mods"
                | "gallery"
                | "battle"
                | "online"
                | "vn"
                | "maps"
                | "cutscene"
        ) {
            script += &format!("\tn_{0}._try()\n\tawait process_frame\n\tprint(\"SAMPLERAN {0}: \", n_{0}._result.text)\n", kit.0);
        }
        script += &format!("\tn_{0}.queue_free()\n", kit.0);
    }
    script += "\tprint(\"SAMPLEDONE\")\n\tquit()\n";
    std::fs::write(project.join("check.gd"), script).unwrap();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(&bin).arg("--headless").arg("--path").arg(&project).args(args).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    };
    run(&["--import"]);
    let out = run(&["--script", "res://check.gd"]);
    assert!(
        out.contains("SAMPLEDONE") && !out.contains("SAMPLEFAIL") && !out.contains("SCRIPT ERROR") && !out.contains("Parse Error"),
        "{out}"
    );
    println!("{}", out.lines().filter(|l| l.starts_with("SAMPLERAN")).collect::<Vec<_>>().join("\n"));
    let _ = std::fs::remove_dir_all(project);
}
#[test]
fn a_crash_message_names_the_error_not_the_end_of_the_dump() {
    let log: Vec<String> = [
        "ERROR: Vulkan device lost.",
        "================================================================",
        "CrashHandlerException: Program crashed with signal 11",
        "[17] 1234 (ntdll.dll+1) - no debug info in PE/COFF executable",
        "-- END OF C++ BACKTRACE --",
        "================================================================",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(super::play::crash_reason(&log), "ERROR: Vulkan device lost.");
    assert_eq!(super::play::crash_reason(&[]), "It gave no reason.");
}
#[test]
fn a_crashing_engine_has_simpler_graphics_to_fall_back_to() {
    let used: Vec<&str> = super::host::graphics_steps("forward_plus").iter().map(|s| s.1).collect();
    assert_eq!(used, ["vulkan", "vulkan", "opengl3"]);
    assert_eq!(super::host::graphics_steps("gl_compatibility")[0].1, "opengl3");
}
#[test]
fn sample_code_shows_plugin_names_without_eating_quotes() {
    let shown = super::kit_samples::unwrap_plugins("var save := _plugin(\"KilnSave\")\nsave.set_switch(\"a\", save.get_switch(\"b\"))");
    assert_eq!(shown, "var save := KilnSave\nsave.set_switch(\"a\", save.get_switch(\"b\"))");
}

#[test]
fn a_host_script_that_did_not_load_is_not_blamed_on_graphics() {
    let log: Vec<String> = vec![
        "OpenGL API 3.3.0 NVIDIA".into(),
        "ERROR: Failed to load script \"/home/x/engine/kiln_host.gd\" with error \"Parse error\".".into(),
    ];
    assert!(super::play::host_script_failed(&log));
    assert!(super::play::host_script_failed(&[
        "ERROR: Failed to load script \"C:\\Users\\x\\engine\\select.gd\" with error \"Parse error\".".to_string()
    ]));
    assert!(!super::play::host_script_failed(&[
        "ERROR: Failed to load script \"res://game/select_menu.gd\" with error \"Parse error\".".to_string()
    ]));
    assert!(!super::play::host_script_failed(&["ERROR: Vulkan device lost.".to_string()]));
}

#[test]
fn the_crash_detail_keeps_the_reason_and_only_the_end_of_the_log() {
    let log: Vec<String> = (0..1000).map(|i| format!("line {i}")).collect();
    let detail = super::play::crash_detail(&log, "the reason");
    assert!(detail.starts_with("the reason\n\n"));
    assert!(detail.ends_with("line 999"));
    assert!(!detail.contains("line 10\n"));
}

#[test]
fn the_host_scripts_use_kilns_palette() {
    use crate::theme;
    let core = super::HOST_FILES.iter().find(|(name, _)| *name == "core.gd").unwrap().1;
    for (name, color) in [
        ("KILN_BACKGROUND", theme::BACKGROUND),
        ("KILN_BAR", theme::BAR),
        ("KILN_GRID", theme::TEXT_MUTED),
        ("KILN_ACCENT", theme::ACCENT),
        ("KILN_AXIS_X", theme::AXIS_X),
        ("KILN_AXIS_Y", theme::AXIS_Y),
        ("KILN_AXIS_Z", theme::AXIS_Z),
        ("KILN_LIGHT", theme::Thing::Light.colour()),
        ("KILN_FILM", theme::Thing::Film.colour()),
        ("KILN_ZONE", theme::Thing::Zone.colour()),
        ("KILN_SOUND", theme::Thing::Sound.colour()),
        ("KILN_EFFECT", theme::Thing::Effect.colour()),
        ("KILN_NEUTRAL", theme::Thing::Scene.colour()),
    ] {
        let line = format!("const {name} := Color(\"#{:02x}{:02x}{:02x}\")", color.r(), color.g(), color.b());
        assert!(core.contains(&line), "core.gd should say: {line}");
    }
}
