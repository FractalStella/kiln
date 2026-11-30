use crate::ember::{
    Style,
    ide::{self, LintOptions, lint_with},
    warnings::{Code, Level, Levels},
};

const CLASS_TABLE: &str = include_str!("../data/fx_script_classes.json");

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
