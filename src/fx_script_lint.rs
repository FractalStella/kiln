use crate::ember::{ide, Style};
use serde_json::Value;

const CLASS_TABLE: &str = include_str!("../tests/data/fx_script_classes.json");

fn names_of(entry: &Value, key: &str) -> Vec<String> {
    entry[key].as_array().map(|items| items.iter().filter_map(|item| item.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn pairs_of(entry: &Value, key: &str) -> Vec<(String, String)> {
    entry[key].as_array().map(|items| items.iter().filter_map(|item| Some((item[0].as_str()?.to_string(), item[1].as_str()?.to_string()))).collect()).unwrap_or_default()
}

fn class_db() -> ide::Db {
    let table: Value = serde_json::from_str(CLASS_TABLE).unwrap();
    let mut db: ide::Db = ide::Db::new();
    for (name, entry) in table.as_object().unwrap() {
        let methods: Vec<ide::Method> = pairs_of(entry, "methods").into_iter().map(|(method_name, return_type)| ide::Method { n: method_name, r: return_type, ..Default::default() }).collect();
        let signals: Vec<(String, Vec<String>)> = names_of(entry, "signals").into_iter().map(|signal_name| (signal_name, Vec::new())).collect();
        db.info.insert(name.clone(), ide::ClassInfo { parent: entry["parent"].as_str().unwrap_or("").to_string(), methods, props: pairs_of(entry, "props"), signals, consts: names_of(entry, "consts") });
    }
    db
}

#[test]
fn the_class_table_knows_where_members_live() {
    let db: ide::Db = class_db();
    assert!(db.loaded("Node") && db.loaded("MeshInstance3D") && db.loaded("AudioStreamPlayer3D"));
    assert!(db.has_member("Node", "get_children") && db.has_member("Node", "name"));
    assert!(db.has_member("VisualInstance3D", "layers") && db.has_member("MeshInstance3D", "mesh") && db.has_member("AnimationMixer", "active"));
    assert!(!db.has_member("Node", "layers") && !db.has_member("Node", "transform") && !db.has_member("Node", "bus"));
}

#[test]
fn the_generated_fx_script_uses_only_members_its_types_have() {
    let diagnostics: Vec<crate::ember::Diag> = ide::lint(crate::export::KILN_FX_SCRIPT, Style::Gd, &class_db(), &[]);
    let member_warnings: Vec<String> = diagnostics.iter().filter(|diagnostic| diagnostic.msg.contains("has no member")).map(|diagnostic| format!("{}: {}", diagnostic.line, diagnostic.msg)).collect();
    assert!(member_warnings.is_empty(), "{member_warnings:#?}");
    let errors: Vec<String> = diagnostics.iter().filter(|diagnostic| !diagnostic.warn).map(|diagnostic| format!("{}: {}", diagnostic.line, diagnostic.msg)).collect();
    assert!(errors.is_empty(), "{errors:#?}");
}
