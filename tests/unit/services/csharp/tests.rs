use super::*;
#[test]
#[ignore = "needs .NET and the patched engine"]
fn e2e_a_csharp_game_builds_runs_and_gets_engine_completion() {
    let setup = super::setup().expect("setup");
    assert!(setup.ready(), "{:?}", setup.parts());
    let root = std::env::temp_dir().join(format!("kiln-cs-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(
        root.join("game.kgame"),
        "config_version=5\n\n[application]\n\nconfig/name=\"Spark Test\"\nrun/main_scene=\"res://main.tscn\"\n",
    )
    .unwrap();
    let project = ensure_project(&root).unwrap();
    let script = root.join("scripts/Main.cs");
    let mut text = script_text("Main", "Node", 0).replace("    public override void _Ready()\n    {\n    }", "    [Export] public int Sparks = 41;\n\n    public override void _Ready()\n    {\n        GD.Print($\"csharp says {Sparks + 1}\");\n        GetTree().Quit();\n    }");
    std::fs::write(&script, &text).unwrap();
    std::fs::write(root.join("main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scripts/Main.cs\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
    let first = build(&setup, &root);
    assert!(first.ok, "{}", first.log);
    let engine = setup.write_launcher().unwrap();
    let run = std::process::Command::new(&engine)
        .args(["--headless", "--rendering-driver", "dummy", "--path"])
        .arg(&root)
        .args(["--quit-after", "600"])
        .env_remove("DOTNET_ROOT")
        .output()
        .unwrap();
    let printed = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(printed.contains("csharp says 42"), "{printed}");
    let broken = text.replace("GetTree().Quit();", "GetTree().Qui();");
    std::fs::write(&script, &broken).unwrap();
    let second = build(&setup, &root);
    assert!(!second.ok);
    let problem = second.problems.iter().find(|p| p.code == "CS1061").unwrap_or_else(|| panic!("{}", second.log));
    assert!(problem.file.ends_with("scripts/Main.cs") && !problem.warn);
    text = text.replace("GetTree().Quit();", "GetTree().\n");
    std::fs::write(&script, &text).unwrap();
    let mut live = server::Server::start(setup, root.clone(), project, || {});
    live.sync(&script, &text);
    let line = text.split('\n').position(|l| l.trim() == "GetTree().").unwrap();
    let col = text.split('\n').nth(line).unwrap().chars().count();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    let mut asked = false;
    let mut names: Vec<String> = vec![];
    let mut hint = None;
    while std::time::Instant::now() < end && (names.is_empty() || hint.is_none()) {
        for reply in live.poll() {
            match reply {
                server::Reply::Completion { items, .. } => names = items.into_iter().map(|i| i.label).collect(),
                server::Reply::Hover { tip, .. } => {
                    hint = tip.map(|t| if let crate::ui::tip::Tip::Plain(text) = t { text } else { String::new() });
                }
                _ => {}
            }
        }
        if live.ready() && !asked && !live.marks(&script).is_empty() {
            asked = true;
            live.complete(&script, line, col, 0, Some('.'));
            live.hover(&script, line, col - 4, (0, 0));
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(names.iter().any(|n| n == "ReloadCurrentScene") && names.iter().any(|n| n == "CreateTimer"), "{} {names:?}", live.status());
    assert!(hint.as_deref().is_some_and(|h| h.contains("GetTree")), "{hint:?}");
    drop(live);
    let _ = std::fs::remove_dir_all(root);
}
#[test]
fn csharp_exports_say_why_they_cannot_be_made() {
    assert!(export_block("Web", false, true).unwrap().contains("web"));
    assert!(export_block("macOS", false, true).is_some());
    assert!(export_block("Linux", true, false).unwrap().contains("debug template"));
    assert_eq!(export_block("Linux", true, true), None);
    assert!(export_block("Windows Desktop", false, false).is_some());
    assert_eq!(export_block("Linux", false, true), None);
    assert_eq!(export_block("Windows Desktop", false, true), None);
    assert_eq!((template_file("Windows Desktop", false), template_file("Web", false)), (Some("windows_release_x86_64.exe"), None));
    assert_eq!(
        (template_file("Windows Desktop", true), template_file("Linux", true)),
        (Some("windows_debug_x86_64.exe"), Some("linux_debug.x86_64"))
    );
}
#[test]
fn export_fields_are_read_without_comments_or_bodies() {
    let text = "public partial class A : Node\n{\n    // [Export] public int Old;\n    /* [Export] public int Gone; */\n    [Export] public int Speed = 3;\n    [Export(PropertyHint.Range, \"0,10;1\")]\n    public float Power { get; set; }\n    public void F() { GD.Print(\"x\"); }\n}\n";
    assert_eq!(
        export_declarations(text),
        vec!["[Export] public int Speed = 3".to_string(), "[Export(PropertyHint.Range, \"0,10;1\")] public float Power".to_string()]
    );
    let changed_body = text.replace("GD.Print(\"x\")", "GD.Print(\"y\")");
    assert_eq!(export_declarations(&changed_body), export_declarations(text));
}
#[test]
fn build_output_becomes_problems() {
    let p =
        parse_build_line("/g/scripts/Player.cs(12,9): error CS0103: The name 'Mo' does not exist in the current context [/g/Game.csproj]")
            .unwrap();
    assert_eq!((p.file.to_str(), p.line, p.col, p.warn, p.code.as_str()), (Some("/g/scripts/Player.cs"), 11, 8, false, "CS0103"));
    assert_eq!(p.message, "The name 'Mo' does not exist in the current context");
    assert!(parse_build_line("  C:\\g (x)\\A.cs(1,1): warning IDE0051: Private member 'A.b' is unused [C:\\g\\G.csproj]").unwrap().warn);
    assert!(parse_build_line("Build succeeded.").is_none());
}
#[test]
fn names_become_class_names_and_projects_are_created_once() {
    assert_eq!(identifier("my cool game!"), "MyCoolGame");
    assert_eq!(identifier("3d demo"), "G3dDemo");
    assert_eq!(identifier("???"), "Game");
    let d = std::env::temp_dir().join(format!("kiln-csproj-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert!(ensure_project(&d).is_err());
    assert!(!is_csharp_project(&d));
    std::fs::write(d.join("game.kgame"), "config_version=5\n\n[application]\n\nconfig/name=\"Sky Keep\"\n").unwrap();
    let made = ensure_project(&d).unwrap();
    assert_eq!(made.file_name().unwrap(), "SkyKeep.csproj");
    assert!(is_csharp_project(&d));
    let settings = std::fs::read_to_string(d.join("game.kgame")).unwrap();
    assert!(std::fs::read_to_string(d.join("SkyKeep.sln")).unwrap().contains("ExportRelease|Any CPU"));
    assert!(
        settings.contains("[dotnet]")
            && settings.contains("project/assembly_name=\"SkyKeep\"")
            && settings.contains("config/name=\"Sky Keep\"")
    );
    std::fs::write(d.join(".editorconfig"), "mine").unwrap();
    assert_eq!(ensure_project(&d).unwrap(), made);
    assert_eq!(std::fs::read_to_string(d.join(".editorconfig")).unwrap(), "mine");
    assert_eq!(with_dotnet_section(&settings, "SkyKeep"), settings);
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn new_scripts_match_their_class() {
    let s = script_text("Player", "CharacterBody2D", 2);
    assert!(s.contains("public partial class Player : CharacterBody2D") && s.contains("MoveAndSlide"));
    assert!(script_text("A", "CharacterBody3D", 2).contains("Vector3 velocity"));
    assert!(script_text("A", "", 0).contains(": Node\n") && script_text("A", "", 0).contains("_Ready"));
    assert_eq!(script_text("A", "Node", 1), "using Godot;\n\npublic partial class A : Node\n{\n}\n");
    for t in 0..3 {
        let s = script_text("X", "Node2D", t);
        assert_eq!(s.matches('{').count(), s.matches('}').count());
    }
}

#[test]
fn the_sdk_version_always_has_three_numbers() {
    assert_eq!(sdk_version_of("4.8"), "4.8.0");
    assert_eq!(sdk_version_of("4.8.1"), "4.8.1");
}
