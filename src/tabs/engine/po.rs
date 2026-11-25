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
        if c != '\\' { out.push(c); continue; }
        match chars.next() { Some('n') => out.push('\n'), Some('t') => out.push('\t'), Some('"') => out.push('"'), Some('\\') => out.push('\\'), Some(o) => { out.push('\\'); out.push(o); } None => out.push('\\') }
    }
    out
}

fn quoted(label: &str, text: &str) -> String {
    if !text.contains('\n') { return format!("{label} \"{}\"\n", escape(text)); }
    let mut out = format!("{label} \"\"\n");
    let parts: Vec<&str> = text.split_inclusive('\n').collect();
    for p in parts { out.push_str(&format!("\"{}\"\n", escape(p))); }
    out
}

pub(super) fn to_po(lang: &str, source: &BTreeMap<String, String>, table: &BTreeMap<String, String>, template: bool) -> String {
    let mut out = String::from("msgid \"\"\nmsgstr \"\"\n\"Project-Id-Version: Kiln\\n\"\n\"MIME-Version: 1.0\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\"Content-Transfer-Encoding: 8bit\\n\"\n");
    if !template { out.push_str(&format!("\"Language: {lang}\\n\"\n")); }
    out.push('\n');
    for (key, text) in source {
        out.push_str(&format!("msgctxt \"{key}\"\n"));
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
    let mut flush = |ctx: &mut String, id: &mut String, msg: &mut String, started: &mut bool, entries: &mut Vec<(String, String, String)>| {
        if *started && !id.is_empty() { entries.push((std::mem::take(ctx), std::mem::take(id), std::mem::take(msg))); }
        ctx.clear(); id.clear(); msg.clear(); *started = false;
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() { flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries); part = 0; continue; }
        if line.starts_with('#') { continue; }
        let value = |l: &str| -> String { let start = l.find('"').map(|i| i + 1).unwrap_or(l.len()); let end = l.rfind('"').filter(|e| *e >= start).unwrap_or(l.len()); unescape(&l[start..end]) };
        if let Some(rest) = line.strip_prefix("msgctxt") { if started && part >= 2 { flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries); } started = true; ctx = value(rest); part = 1; }
        else if let Some(rest) = line.strip_prefix("msgid") { if started && part >= 2 { flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries); } started = true; id = value(rest); part = 2; }
        else if let Some(rest) = line.strip_prefix("msgstr") { msg = value(rest); part = 3; }
        else if line.starts_with('"') { let v = value(line); match part { 1 => ctx.push_str(&v), 2 => id.push_str(&v), 3 => msg.push_str(&v), _ => {} } }
    }
    flush(&mut ctx, &mut id, &mut msg, &mut started, &mut entries);
    entries
}

pub(super) fn import_po(text: &str, source: &BTreeMap<String, String>, table: &mut BTreeMap<String, String>) -> usize {
    let mut n = 0;
    for (ctx, id, msg) in parse_po(text) {
        if msg.is_empty() { continue; }
        let key = if source.contains_key(&ctx) { ctx } else { text_key(&id) };
        if source.contains_key(&key) { table.insert(key, msg); n += 1; }
    }
    n
}

fn add_text(out: &mut BTreeMap<String, String>, text: Option<&str>) {
    if let Some(t) = text.filter(|t| !t.trim().is_empty()) { out.insert(text_key(t), t.to_string()); }
}

fn read_json(project: &Path, name: &str) -> Option<Value> {
    std::fs::read_to_string(project.join("kiln").join(name)).ok().and_then(|t| serde_json::from_str(&t).ok())
}

fn each_entry(v: &Value) -> Vec<&Value> {
    match v { Value::Array(a) => a.iter().collect(), Value::Object(o) => o.values().collect(), _ => vec![] }
}

pub(super) fn extract_kit_texts(project: &Path, out: &mut BTreeMap<String, String>) {
    if let Some(v) = read_json(project, "items.json") { for e in each_entry(&v) { add_text(out, e["name"].as_str()); add_text(out, e["desc"].as_str()); } }
    if let Some(v) = read_json(project, "quests.json") {
        for e in each_entry(&v) { add_text(out, e["title"].as_str()); add_text(out, e["desc"].as_str()); for s in e["steps"].as_array().into_iter().flatten() { add_text(out, s["text"].as_str()); } }
    }
    if let Some(v) = read_json(project, "battle.json") {
        for group in ["actors", "enemies", "skills", "states"] { for e in each_entry(&v[group]) { add_text(out, e["name"].as_str()); } }
    }
    if let Some(Value::Array(a)) = read_json(project, "music.json") { for e in &a { add_text(out, e["title"].as_str()); add_text(out, e["artist"].as_str()); } }
    if let Some(v) = read_json(project, "relations.json") { for e in each_entry(&v) { add_text(out, e["name"].as_str()); for l in e["levels"].as_array().into_iter().flatten() { add_text(out, l["name"].as_str()); } } }
    if let Some(v) = read_json(project, "time.json") {
        for d in v["weekdays"].as_array().into_iter().flatten() { add_text(out, d.as_str()); }
        for e in v["months"].as_array().into_iter().flatten() { add_text(out, e["name"].as_str()); }
        for e in v["phases"].as_array().into_iter().flatten() { add_text(out, e["name"].as_str()); }
        for e in v["holidays"].as_array().into_iter().flatten() { add_text(out, e["name"].as_str()); }
    }
}

pub(super) fn story_texts(v: &Value, out: &mut BTreeMap<String, String>) { story_graph_texts(v, out) }

fn story_graph_texts(v: &Value, out: &mut BTreeMap<String, String>) {
    for c in v["characters"].as_array().into_iter().flatten() { add_text(out, c["name"].as_str()); }
    for g in v["graphs"].as_array().into_iter().flatten() {
        for n in g["nodes"].as_array().into_iter().flatten() {
            if matches!(n["type"].as_str(), Some("line") | Some("Line")) { add_text(out, n["text"].as_str()); }
            for o in n["options"].as_array().into_iter().flatten() { add_text(out, o["text"].as_str()); }
        }
    }
}

pub(super) fn extract_story_texts(project: &Path, out: &mut BTreeMap<String, String>) {
    let mut files = vec![];
    super::hub::walk_files_pub(project, project, &mut files, &["kdlg"]);
    for f in files { if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) { story_graph_texts(&v, out); } }
}

pub(super) fn coverage(project: &Path, source: &BTreeMap<String, String>, langs: &[String]) -> Vec<(String, usize)> {
    langs.iter().map(|l| { let t = super::studio::read_table(project, l); (l.clone(), source.keys().filter(|k| t.get(*k).is_some_and(|x| !x.is_empty())).count()) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> (BTreeMap<String, String>, BTreeMap<String, String>) {
        let mut source = BTreeMap::new();
        source.insert(text_key("Hello \"you\""), "Hello \"you\"".to_string());
        source.insert(text_key("Two\nlines"), "Two\nlines".to_string());
        source.insert(text_key("Bye"), "Bye".to_string());
        let mut table = BTreeMap::new();
        table.insert(text_key("Hello \"you\""), "Hola \"tú\"".to_string());
        table.insert(text_key("Two\nlines"), "Dos\nlíneas".to_string());
        (source, table)
    }
    #[test] fn po_roundtrips_quotes_and_line_breaks() {
        let (source, table) = sample();
        let po = to_po("es", &source, &table, false);
        assert!(po.contains("Language: es"));
        let mut back = BTreeMap::new();
        assert_eq!(import_po(&po, &source, &mut back), 2);
        assert_eq!(back, table);
    }
    #[test] fn template_has_no_translations() {
        let (source, table) = sample();
        let pot = to_po("es", &source, &table, true);
        assert!(!pot.contains("Language:"));
        let mut back = BTreeMap::new();
        assert_eq!(import_po(&pot, &source, &mut back), 0);
    }
    #[test] fn import_matches_by_text_when_the_context_is_missing() {
        let (source, _) = sample();
        let po = "msgid \"Bye\"\nmsgstr \"Adiós\"\n";
        let mut t = BTreeMap::new();
        assert_eq!(import_po(po, &source, &mut t), 1);
        assert_eq!(t[&text_key("Bye")], "Adiós");
    }
    #[test] fn import_skips_lines_that_are_not_in_the_project_and_empty_ones() {
        let (source, _) = sample();
        let po = "msgctxt \"t_nope\"\nmsgid \"Gone\"\nmsgstr \"X\"\n\nmsgctxt \"t_1\"\nmsgid \"Bye\"\nmsgstr \"\"\n";
        let mut t = BTreeMap::new();
        assert_eq!(import_po(po, &source, &mut t), 0);
    }
    #[test] fn parser_reads_wrapped_msgstr_and_comments() {
        let po = "# note\n#, fuzzy\nmsgid \"A\"\nmsgstr \"\"\n\"one \"\n\"two\"\n";
        let e = parse_po(po);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].2, "one two");
    }
    #[test] fn kit_data_and_stories_are_extracted() {
        let d = std::env::temp_dir().join(format!("kiln-po-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("kiln")).unwrap();
        std::fs::create_dir_all(d.join("dialogue")).unwrap();
        std::fs::write(d.join("kiln/items.json"), r#"[{"id":"p","name":"Potion","desc":"Heals"}]"#).unwrap();
        std::fs::write(d.join("kiln/quests.json"), r#"{"q":{"title":"Lost cat","steps":[{"id":"a","text":"Ask"}]}}"#).unwrap();
        std::fs::write(d.join("kiln/battle.json"), r#"{"actors":{"h":{"name":"Hero"}},"skills":{"f":{"name":"Fire"}},"states":{"s":{"name":"Asleep"}},"enemies":{"e":{"name":"Slime"}}}"#).unwrap();
        std::fs::write(d.join("kiln/music.json"), r#"[{"id":"t","title":"Opening","artist":"Mira"}]"#).unwrap();
        std::fs::write(d.join("kiln/relations.json"), r#"{"m":{"name":"Mira","levels":[{"name":"Friend","at":20}]}}"#).unwrap();
        std::fs::write(d.join("kiln/time.json"), r#"{"weekdays":["Mon"],"months":[{"name":"Spring","days":9}],"phases":[{"name":"Dawn","from":"05:00"}],"holidays":[{"name":"Fete"}]}"#).unwrap();
        std::fs::write(d.join("dialogue/a.kdlg"), r#"{"characters":[{"name":"Ann"}],"graphs":[{"nodes":[{"type":"line","text":"Hi there"},{"type":"choice","options":[{"text":"Yes"}]},{"type":"set","text":"ignored"}]}]}"#).unwrap();
        let mut o = BTreeMap::new();
        extract_kit_texts(&d, &mut o);
        extract_story_texts(&d, &mut o);
        for t in ["Potion", "Heals", "Lost cat", "Ask", "Hero", "Fire", "Asleep", "Slime", "Opening", "Mira", "Friend", "Mon", "Spring", "Dawn", "Fete", "Ann", "Hi there", "Yes"] { assert!(o.contains_key(&text_key(t)), "{t}"); }
        assert!(!o.contains_key(&text_key("ignored")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
