use crate::ember::{
    Style,
    ide::{self, LintOptions, lint_with},
    warnings::{Code, Level, Levels},
};

const CLASS_TABLE: &str = include_str!("../data/fx_script_classes.json");

// Kiln lints the generated kiln_fx.gd against real Godot 4.7 member lists of every class it names. Regenerate tests/data/fx_script_classes.json after a Godot upgrade or when the script names new classes: FX_SCRIPT=<kiln_fx.gd> FX_OUT=tests/data/fx_script_classes.json kiln-godot --headless --path <empty project> -s tools/dump_class_members.gd
fn class_db() -> ide::Db {
    crate::ember::class_table::db_from_json(CLASS_TABLE)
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
fn the_generated_fx_script_has_no_unsafe_member_access_even_with_those_warnings_on() {
    let findings: Vec<String> = unsafe_access_findings(crate::export::KILN_FX_SCRIPT);
    assert!(findings.is_empty(), "{findings:#?}");
    let errors: Vec<String> = ide::lint(crate::export::KILN_FX_SCRIPT, Style::Gd, &class_db(), &[])
        .into_iter()
        .filter(|diagnostic| !diagnostic.warn)
        .map(|diagnostic| format!("{}: {}", diagnostic.line, diagnostic.msg))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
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
#[ignore]
fn e2e_every_generated_script_compiles_in_the_engine() {
    let engine: String = std::env::var("KILN_GODOT").expect("KILN_GODOT");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = std::env::temp_dir().join(format!("kiln_script_check_{}", std::process::id()));
    let addon = project.join("addons/kiln_dialogue");
    std::fs::create_dir_all(addon.join("example")).unwrap();
    std::fs::write(project.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"check\"\n").unwrap();
    let mut scripts: Vec<String> = vec![];
    for (from, to) in [("engine/export", project.clone()), ("src/modules/dialogue/addon", addon.clone())] {
        for entry in std::fs::read_dir(root.join(from)).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".gd") {
                continue;
            }
            let target = to.join(name.replace("__", "/"));
            std::fs::copy(entry.path(), &target).unwrap();
            scripts.push(format!("res://{}", target.strip_prefix(&project).unwrap().display()));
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
    assert!(scripts.len() >= 12, "{scripts:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
