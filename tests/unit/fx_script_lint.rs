use crate::gdscript::{
    Style,
    ide::{self, LintOptions, lint_with},
    warnings::{Code, Level, Levels},
};

const CLASS_TABLE: &str = include_str!("../data/fx_script_classes.json");

// The class table holds real Godot 4.8 member lists (stock 4.8, dumped with the command below), for linting the GDScript Kiln writes into games. Regenerate tests/data/fx_script_classes.json after a Godot upgrade or when the script names new classes: FX_SCRIPT=<kiln_fx.gd> FX_OUT=tests/data/fx_script_classes.json kiln-godot --headless --path <empty project> -s tools/dump_class_members.gd
fn class_db() -> ide::Db {
    crate::gdscript::class_table::db_from_json(CLASS_TABLE)
}

#[test]
fn the_class_table_knows_where_members_live() {
    let db: ide::Db = class_db();
    assert!(db.loaded("Node") && db.loaded("MeshInstance3D") && db.loaded("AudioStreamPlayer3D"));
    assert!(db.has_member("Node", "get_children") && db.has_member("Node", "name"));
    assert!(
        db.has_member("VisualInstance3D", "layers") && db.has_member("MeshInstance3D", "mesh") && db.has_member("AnimationMixer", "active")
    );
    assert!(!db.has_member("Node", "layers") && !db.has_member("Node", "transform") && !db.has_member("Node", "bus"));
}

fn unsafe_access_findings(source: &str) -> Vec<String> {
    let options: LintOptions = LintOptions { levels: Levels::all(Level::Warn), resource_path: None, style_hints: false };
    lint_with(source, Style::Gd, &class_db(), &[], &options)
        .into_iter()
        .filter(|diagnostic| matches!(diagnostic.code, Some(Code::UnsafePropertyAccess | Code::UnsafeMethodAccess)))
        .map(|diagnostic| format!("{}: {}", diagnostic.line, diagnostic.msg))
        .collect()
}

#[test]
fn unsafe_access_is_hidden_by_default_and_shown_when_enabled() {
    let source: &str = "extends Node\nfunc f(n: Node):\n\tn.layers = 1\n\tn.get_instance()\n";
    let enabled: Vec<String> = unsafe_access_findings(source);
    assert_eq!(enabled.len(), 2, "{enabled:?}");
    assert!(enabled[0].contains("The property \"layers\" is not present on the inferred type \"Node\""), "{enabled:?}");
    assert!(enabled[1].contains("The method \"get_instance()\" is not present on the inferred type \"Node\""), "{enabled:?}");
    assert!(ide::lint(source, Style::Gd, &class_db(), &[]).iter().all(|diagnostic| diagnostic.code.is_none()));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_every_generated_script_compiles_in_the_engine() {
    let engine: String = std::env::var("KILN_GODOT").expect("KILN_GODOT");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = std::env::temp_dir().join(format!("kiln_script_check_{}", std::process::id()));
    std::fs::create_dir_all(project.join("addons")).unwrap();
    std::fs::write(project.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"check\"\n").unwrap();
    // Every game package Kiln installs (godot/addons/<name>/, subfolders included) at res://addons/<name>/.
    let mut scripts: Vec<String> = vec![];
    let mut todo = vec![root.join("godot/addons")];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let target = project.join("addons").join(path.strip_prefix(root.join("godot/addons")).unwrap());
            if path.is_dir() {
                std::fs::create_dir_all(&target).unwrap();
                todo.push(path);
            } else {
                std::fs::copy(&path, &target).unwrap();
                if target.extension().is_some_and(|e| e == "gd") {
                    scripts.push(format!("res://{}", target.strip_prefix(&project).unwrap().display()).replace('\\', "/"));
                }
            }
        }
    }
    std::fs::write(project.join("broken.gd"), "extends Node\nfunc f():\n\tnot_a_thing()\n").unwrap();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(&engine).arg("--headless").arg("--path").arg(&project).args(args).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    };
    run(&["--import"]);
    let failed = |text: &str| text.contains("SCRIPT ERROR") || text.contains("Parse Error") || text.contains("Compile Error");
    assert!(failed(&run(&["--check-only", "--script", "res://broken.gd"])), "the engine check does not notice a broken script");
    let bad: Vec<String> = scripts
        .iter()
        .filter_map(|script| {
            let text = run(&["--check-only", "--script", script]);
            failed(&text).then(|| format!("{script}: {text}"))
        })
        .collect();
    let _ = std::fs::remove_dir_all(&project);
    assert!(scripts.len() >= 10, "{scripts:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
