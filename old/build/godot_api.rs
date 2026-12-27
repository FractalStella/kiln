// Forge's API lists and class reference, from Godot's doc XML.
use crate::godot::{Class, child, doc_text, kids, last};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

pub fn lists(main: &[Class], plat: &[Class], out: &Path) {
    let all = || main.iter().chain(plat.iter());
    let mut classes = BTreeSet::new();
    let mut constants_global = String::new();
    let mut constants = vec![];
    let mut enums = BTreeSet::new();
    for c in all() {
        let doc = roxmltree::Document::parse(&c.text).unwrap();
        let r = doc.root_element();
        let parent = r.attribute("inherits").unwrap_or("");
        if !parent.is_empty() || c.name == "Object" {
            classes.insert(format!("{}:{}", c.name, parent));
        }
        let consts = kids(r, "constants", "constant");
        for k in &consts {
            if let Some(e) = k.attribute("enum") {
                enums.insert(last(e));
            }
        }
        if !consts.is_empty() {
            let names: Vec<&str> = consts.iter().filter_map(|k| k.attribute("name")).collect();
            if c.name == "@GlobalScope" {
                constants_global = format!("@Global:{}", names.join(" "));
            } else {
                constants.push(format!("{}:{}", c.name, names.join(" ")));
            }
        }
    }
    let mut members = BTreeMap::new();
    let mut readonly = BTreeSet::new();
    let mut packed = BTreeSet::new();
    let mut functions = BTreeSet::new();
    for c in main {
        let doc = roxmltree::Document::parse(&c.text).unwrap();
        let r = doc.root_element();
        let mut names = BTreeSet::new();
        for (g, i) in [("methods", "method"), ("members", "member"), ("constants", "constant"), ("signals", "signal")] {
            for n in kids(r, g, i) {
                if let Some(v) = n.attribute("name") {
                    names.insert(v.to_string());
                }
            }
        }
        for (g, i) in [("constants", "constant"), ("members", "member")] {
            for n in kids(r, g, i) {
                if let Some(e) = n.attribute("enum") {
                    names.insert(last(e));
                }
            }
        }
        members.insert(c.name.clone(), names.into_iter().collect::<Vec<_>>().join(" "));
        for m in kids(r, "members", "member") {
            let name = m.attribute("name").unwrap_or("");
            if m.attribute("setter").unwrap_or("").is_empty() {
                readonly.insert(format!("{} {name}", c.name));
            }
            if m.attribute("type").unwrap_or("").starts_with("Packed") {
                packed.insert(format!("{} {name}", c.name));
            }
        }
        if c.name == "@GlobalScope" || c.name == "@GDScript" {
            for m in kids(r, "methods", "method") {
                if let Some(v) = m.attribute("name") {
                    functions.insert(v.to_string());
                }
            }
        }
    }
    let mut enums: Vec<String> = enums.into_iter().collect();
    enums.sort_by_key(|e| e.to_lowercase());
    let mut constants_all = vec![constants_global];
    constants_all.extend(constants);
    let write = |name: &str, lines: Vec<String>| {
        let mut text = lines.join("\n");
        text.push('\n');
        std::fs::write(out.join(name), text).unwrap();
    };
    write("classes.txt", classes.into_iter().collect());
    write("members.txt", members.into_iter().map(|(k, v)| format!("{k}:{v}")).collect());
    write("constants.txt", constants_all);
    write("enums.txt", enums);
    write("functions.txt", functions.into_iter().collect());
    write("readonly_props.txt", readonly.into_iter().collect());
    write("packed_props.txt", packed.into_iter().collect());
}

pub fn docs_json(files: &[Class], out: &Path) {
    use serde_json::{Map, Value, json};
    let args = |n: roxmltree::Node, defaults: bool| -> Value {
        Value::Array(
            n.children()
                .filter(|p| p.has_tag_name("param"))
                .map(|p| {
                    let d = if defaults { p.attribute("default").unwrap_or("") } else { "" };
                    json!([p.attribute("name").unwrap_or(""), p.attribute("type").unwrap_or(""), d])
                })
                .collect(),
        )
    };
    let mut classes = Map::new();
    for c in files {
        let doc = roxmltree::Document::parse(&c.text).unwrap();
        let r = doc.root_element();
        let mut o = Map::new();
        o.insert("i".into(), json!(r.attribute("inherits").unwrap_or("")));
        o.insert("b".into(), json!(doc_text(child(r, "brief_description"))));
        o.insert("d".into(), json!(doc_text(child(r, "description"))));
        let mut methods = vec![];
        for m in kids(r, "methods", "method") {
            let mut e = Map::new();
            e.insert("n".into(), json!(m.attribute("name").unwrap_or("")));
            e.insert("r".into(), json!(child(m, "return").and_then(|x| x.attribute("type")).unwrap_or("")));
            e.insert("a".into(), args(m, true));
            e.insert("q".into(), json!(m.attribute("qualifiers").unwrap_or("")));
            e.insert("d".into(), json!(doc_text(child(m, "description"))));
            if let Some(x) = m.attribute("deprecated") {
                e.insert("x".into(), json!(if x.is_empty() { "Deprecated." } else { x }));
            }
            methods.push(Value::Object(e));
        }
        let mut props = vec![];
        for p in kids(r, "members", "member") {
            let mut e = Map::new();
            e.insert("n".into(), json!(p.attribute("name").unwrap_or("")));
            e.insert("t".into(), json!(p.attribute("type").unwrap_or("")));
            e.insert("v".into(), json!(p.attribute("default").unwrap_or("")));
            e.insert("e".into(), json!(p.attribute("enum").unwrap_or("")));
            e.insert("d".into(), json!(doc_text(Some(p))));
            if let Some(x) = p.attribute("deprecated") {
                e.insert("x".into(), json!(if x.is_empty() { "Deprecated." } else { x }));
            }
            props.push(Value::Object(e));
        }
        let signals: Vec<Value> = kids(r, "signals", "signal")
            .into_iter()
            .map(|s| json!({"n": s.attribute("name").unwrap_or(""), "a": args(s, false), "d": doc_text(child(s, "description"))}))
            .collect();
        let consts: Vec<Value> = kids(r, "constants", "constant")
            .into_iter()
            .map(|k| json!({"n": k.attribute("name").unwrap_or(""), "v": k.attribute("value").unwrap_or(""), "e": k.attribute("enum").unwrap_or(""), "d": doc_text(Some(k))}))
            .collect();
        let ctors: Vec<Value> = kids(r, "constructors", "constructor")
            .into_iter()
            .map(|m| json!({"n": m.attribute("name").unwrap_or(""), "r": c.name, "a": args(m, true), "q": "", "d": doc_text(child(m, "description"))}))
            .collect();
        let ops: Vec<Value> = kids(r, "operators", "operator")
            .into_iter()
            .map(|m| json!({"n": m.attribute("name").unwrap_or(""), "r": child(m, "return").and_then(|x| x.attribute("type")).unwrap_or(""), "a": args(m, false), "q": "", "d": doc_text(child(m, "description"))}))
            .collect();
        for (k, v) in [("m", methods), ("p", props), ("s", signals), ("k", consts), ("c", ctors), ("o", ops)] {
            o.insert(k.into(), Value::Array(v));
        }
        let tutorials: Vec<Value> = kids(r, "tutorials", "link")
            .into_iter()
            .map(|l| json!([l.attribute("title").unwrap_or(""), l.text().unwrap_or("").trim()]))
            .collect();
        if !tutorials.is_empty() {
            o.insert("t".into(), Value::Array(tutorials));
        }
        o.retain(|_, v| !(v.as_str() == Some("") || v.as_array().is_some_and(|a| a.is_empty())));
        classes.insert(c.name.clone(), Value::Object(o));
    }
    let bytes = serde_json::to_vec(&Value::Object(classes)).unwrap();
    let file = std::fs::File::create(out.join("godot_docs.json.gz")).unwrap();
    let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::best());
    gz.write_all(&bytes).unwrap();
    gz.finish().unwrap();
}
