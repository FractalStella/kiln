use super::studio::text_key;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn quoted(label: &str, text: &str) -> String {
    if !text.contains('\n') {
        return format!("{label} \"{}\"\n", escape(text));
    }
    let mut out = format!("{label} \"\"\n");
    let parts: Vec<&str> = text.split_inclusive('\n').collect();
    for p in parts {
        out.push_str(&format!("\"{}\"\n", escape(p)));
    }
    out
}

// Only the tests use this.
#[cfg(test)]
pub(super) fn to_po(lang: &str, source: &BTreeMap<String, String>, table: &BTreeMap<String, String>, template: bool) -> String {
    to_po_notes(lang, source, table, template, &BTreeMap::new())
}

pub(super) fn to_po_notes(
    lang: &str,
    source: &BTreeMap<String, String>,
    table: &BTreeMap<String, String>,
    template: bool,
    notes: &BTreeMap<String, String>,
) -> String {
    let mut out = String::from(
        "msgid \"\"\nmsgstr \"\"\n\"Project-Id-Version: Kiln\\n\"\n\"MIME-Version: 1.0\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\"Content-Transfer-Encoding: 8bit\\n\"\n",
    );
    if !template {
        out.push_str(&format!("\"Language: {lang}\\n\"\n"));
    }
    out.push('\n');
    for (key, text) in source {
        if let Some(n) = notes.get(key) {
            out.push_str(&format!("#. {n}\n"));
        }
        // No msgctxt: Godot's tr() finds a line by its text alone, and the key is that text's hash anyway.
        let _ = key;
        out.push_str(&quoted("msgid", text));
        out.push_str(&quoted("msgstr", if template { "" } else { table.get(key).map(String::as_str).unwrap_or("") }));
        out.push('\n');
    }
    out
}

pub(super) fn parse_po(text: &str) -> Vec<(String, String, String)> {
    let mut entries: Vec<(String, String, String)> = vec![];
    let mut ctx = String::new();
    let mut id = String::new();
    let mut msg = String::new();
    let mut part = 0u8;
    let mut started = false;
    let flush = |ctx: &mut String, id: &mut String, msg: &mut String, started: &mut bool, entries: &mut Vec<(String, String, String)>| {
        if *started && !id.is_empty() {
            entries.push((std::mem::take(ctx), std::mem::take(id), std::mem::take(msg)));
        }
        ctx.clear();
        id.clear();
        msg.clear();
        *started = false;
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries);
            part = 0;
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        // Plural entries (msgid_plural, msgstr[n]) are read by loc_extra::import_po_plurals.
        if line.starts_with("msgid_plural") || line.starts_with("msgstr[") {
            part = 0;
            continue;
        }
        let value = |l: &str| -> String {
            let start = l.find('"').map(|i| i + 1).unwrap_or(l.len());
            let end = l.rfind('"').filter(|e| *e >= start).unwrap_or(l.len());
            unescape(&l[start..end])
        };
        if let Some(rest) = line.strip_prefix("msgctxt") {
            if started && part >= 2 {
                flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries);
            }
            started = true;
            ctx = value(rest);
            part = 1;
        } else if let Some(rest) = line.strip_prefix("msgid") {
            if started && part >= 2 {
                flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries);
            }
            started = true;
            id = value(rest);
            part = 2;
        } else if let Some(rest) = line.strip_prefix("msgstr") {
            msg = value(rest);
            part = 3;
        } else if line.starts_with('"') {
            let v = value(line);
            match part {
                1 => ctx.push_str(&v),
                2 => id.push_str(&v),
                3 => msg.push_str(&v),
                _ => {}
            }
        }
    }
    flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries);
    entries
}

/// Reads a .po file's translations into `table` (keys are `text_key` of each line, or a
/// `msgctxt` key); with `source`, only lines the project still has. Returns how many were set.
pub(super) fn import_po(text: &str, source: Option<&BTreeMap<String, String>>, table: &mut BTreeMap<String, String>) -> usize {
    let mut n = 0;
    for (ctx, id, msg) in parse_po(text) {
        if msg.is_empty() {
            continue;
        }
        let key = if source.is_some_and(|s| s.contains_key(&ctx)) { ctx } else { text_key(&id) };
        if source.is_none_or(|s| s.contains_key(&key)) {
            table.insert(key, msg);
            n += 1;
        }
    }
    n
}

fn add_text(out: &mut BTreeMap<String, String>, text: Option<&str>) {
    if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
        out.insert(text_key(t), t.to_string());
    }
}

fn read_json(project: &Path, name: &str) -> Option<Value> {
    std::fs::read_to_string(project.join("kiln").join(name)).ok().and_then(|t| serde_json::from_str(&t).ok())
}

fn each_entry(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().collect(),
        _ => vec![],
    }
}

pub(super) fn extract_kit_texts(project: &Path, out: &mut BTreeMap<String, String>) {
    if let Some(v) = read_json(project, "items.json") {
        for e in each_entry(&v) {
            add_text(out, e["name"].as_str());
            add_text(out, e["desc"].as_str());
        }
    }
    if let Some(v) = read_json(project, "quests.json") {
        for e in each_entry(&v) {
            add_text(out, e["title"].as_str());
            add_text(out, e["desc"].as_str());
            for s in e["steps"].as_array().into_iter().flatten() {
                add_text(out, s["text"].as_str());
            }
        }
    }
    {
        let v = super::battle_data::read(project);
        for group in ["actors", "enemies", "skills", "states"] {
            for e in each_entry(&v[group]) {
                add_text(out, e["name"].as_str());
            }
        }
    }
    if let Some(Value::Array(a)) = read_json(project, "music.json") {
        for e in &a {
            add_text(out, e["title"].as_str());
            add_text(out, e["artist"].as_str());
        }
    }
    {
        let v = super::relations_data::read(project);
        for e in each_entry(&v) {
            add_text(out, e["name"].as_str());
            for l in e["levels"].as_array().into_iter().flatten() {
                add_text(out, l["name"].as_str());
            }
        }
    }
    {
        let v = super::time_data::read(project);
        for d in v["weekdays"].as_array().into_iter().flatten() {
            add_text(out, d.as_str());
        }
        for e in v["months"].as_array().into_iter().flatten() {
            add_text(out, e["name"].as_str());
        }
        for e in v["phases"].as_array().into_iter().flatten() {
            add_text(out, e["name"].as_str());
        }
        for e in v["holidays"].as_array().into_iter().flatten() {
            add_text(out, e["name"].as_str());
        }
    }
}

pub(super) fn story_texts(v: &Value, out: &mut BTreeMap<String, String>) {
    story_graph_texts(v, out)
}

fn story_graph_texts(v: &Value, out: &mut BTreeMap<String, String>) {
    for c in v["characters"].as_array().into_iter().flatten() {
        add_text(out, c["name"].as_str());
    }
    for g in v["graphs"].as_array().into_iter().flatten() {
        for n in g["nodes"].as_array().into_iter().flatten() {
            if matches!(n["type"].as_str(), Some("line") | Some("Line")) {
                add_text(out, n["text"].as_str());
            }
            for o in n["options"].as_array().into_iter().flatten() {
                add_text(out, o["text"].as_str());
            }
        }
    }
}

pub(super) fn extract_story_texts(project: &Path, out: &mut BTreeMap<String, String>) {
    let mut files = vec![];
    super::hub::walk_files_pub(project, project, &mut files, &["kdlg"]);
    for f in files {
        if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            story_graph_texts(&v, out);
        }
    }
}

pub(super) fn coverage(project: &Path, source: &BTreeMap<String, String>, langs: &[String]) -> Vec<(String, usize)> {
    langs
        .iter()
        .map(|l| {
            let t = super::studio::read_table(project, l);
            (l.clone(), source.keys().filter(|k| t.get(*k).is_some_and(|x| !x.is_empty())).count())
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/po/tests.rs"]
mod tests;
