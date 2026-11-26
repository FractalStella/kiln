use super::*;
use serde_json::Value;
use eframe::egui::RichText;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct FlagRow { pub name: String, pub kind: &'static str, pub sets: Vec<String>, pub reads: Vec<String>, pub provided: bool }

const WORDS: [&str; 6] = ["true", "false", "and", "or", "not", "null"];
const PROVIDED: [&str; 3] = ["gold", "battle_result", "game_over"];
const PREFIXES: [&str; 3] = ["time.", "quest.", "rel."];

fn provided(name: &str) -> bool { PROVIDED.contains(&name) || PREFIXES.iter().any(|p| name.starts_with(p)) }

pub(super) fn identifiers(expr: &str) -> Vec<String> {
    let mut out = vec![]; let chars: Vec<char> = expr.chars().collect(); let mut i = 0; let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote { if c == q { quote = None; } i += 1; continue; }
        if c == '"' || c == '\'' { quote = Some(c); i += 1; continue; }
        if c.is_alphabetic() || c == '_' {
            let start = i; while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.') { i += 1; }
            let word: String = chars[start..i].iter().collect(); let word = word.trim_end_matches('.').to_string();
            let call = chars.get(i) == Some(&'(');
            if !call && !WORDS.contains(&word.as_str()) && !word.is_empty() { out.push(word); }
            continue;
        }
        if c.is_ascii_digit() { while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') { i += 1; } continue; }
        i += 1;
    }
    out
}

pub(super) fn template_reads(text: &str) -> Vec<String> {
    let mut out = vec![]; let mut rest = text;
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}') else { break };
        let tag = rest[a + 1..a + b].trim(); rest = &rest[a + b + 1..];
        if tag.starts_with('~') || tag.is_empty() { continue; }
        if let Some(c) = tag.strip_prefix("if ").or_else(|| tag.strip_prefix("elif ")) { out.extend(identifiers(c).into_iter().filter(|w| !w.starts_with("item:"))); continue; }
        if matches!(tag, "else" | "end") { continue; }
        if let Some(t) = tag.strip_prefix('#') { if let Some((v, _)) = t.split_once(':') { out.push(v.trim().to_string()); } continue; }
        if let Some((_, who)) = tag.split_once(':') { out.push(who.trim().to_string()); continue; }
        if tag.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') { out.push(tag.to_string()); }
    }
    out
}

struct Book { rows: BTreeMap<(String, &'static str), FlagRow> }
impl Book {
    fn note(&mut self, name: &str, kind: &'static str, place: &str, set: bool) {
        if name.is_empty() { return; }
        let row = self.rows.entry((name.to_string(), kind)).or_insert_with(|| FlagRow { name: name.to_string(), kind, provided: provided(name), ..Default::default() });
        let list = if set { &mut row.sets } else { &mut row.reads };
        if !list.iter().any(|p| p == place) { list.push(place.to_string()); }
    }
}

fn walk(v: &Value, place: &str, book: &mut Book) {
    match v {
        Value::Object(o) => {
            if let Some(n) = o.get("switch").and_then(|x| x.as_str()) { book.note(n, "switch", place, false); }
            if let Some(a) = o.get("var").and_then(|x| x.as_array()) { if let Some(n) = a.first().and_then(|x| x.as_str()) { book.note(n, "var", place, false); } }
            if let Some(a) = o.get("item").and_then(|x| x.as_array()) { if let Some(n) = a.first().and_then(|x| x.as_str()) { book.note(n, "item", place, false); } }
            match o.get("c").and_then(|x| x.as_str()) {
                Some("set_switch") | Some("toggle_switch") => if let Some(n) = o.get("name").and_then(|x| x.as_str()) { book.note(n, "switch", place, true); },
                Some("set_var") => if let Some(n) = o.get("name").and_then(|x| x.as_str()) { book.note(n, "var", place, true); if o.get("op").and_then(|x| x.as_str()).is_some_and(|op| op != "=") { book.note(n, "var", place, false); } },
                Some("give_item") | Some("take_item") => if let Some(n) = o.get("item").and_then(|x| x.as_str()) { book.note(n, "item", place, true); },
                Some("text") => if let Some(t) = o.get("text").and_then(|x| x.as_str()) { for n in template_reads(t) { book.note(&n, "var", place, false); } },
                _ => {}
            }
            if o.get("c").and_then(|x| x.as_str()) == Some("choice") { for opt in o.get("options").and_then(|x| x.as_array()).into_iter().flatten() { if let Some(t) = opt.get("text").and_then(|x| x.as_str()) { for n in template_reads(t) { book.note(&n, "var", place, false); } } } }
            for x in o.values() { walk(x, place, book); }
        }
        Value::Array(a) => for x in a { walk(x, place, book); },
        _ => {}
    }
}

fn walk_story(v: &Value, place: &str, book: &mut Book) {
    for var in v["variables"].as_array().into_iter().flatten() { if let Some(n) = var["name"].as_str() { book.note(n, "var", place, true); } }
    for g in v["graphs"].as_array().into_iter().flatten() {
        for n in g["nodes"].as_array().into_iter().flatten() {
            let ty = n["type"].as_str().unwrap_or("").to_lowercase();
            if ty == "set" { if let Some(name) = n["variable"].as_str() { book.note(name, "var", place, true); if n["op"].as_str().is_some_and(|op| op != "=") { book.note(name, "var", place, false); } for w in identifiers(n["value"].as_str().unwrap_or("")) { book.note(&w, "var", place, false); } } }
            if ty == "condition" { for w in identifiers(n["expr"].as_str().unwrap_or("")) { book.note(&w, "var", place, false); } }
            if ty == "line" { for w in template_reads(n["text"].as_str().unwrap_or("")) { book.note(&w, "var", place, false); } }
            for o in n["options"].as_array().into_iter().flatten() { for w in identifiers(o["cond"].as_str().unwrap_or("")) { book.note(&w, "var", place, false); } for w in template_reads(o["text"].as_str().unwrap_or("")) { book.note(&w, "var", place, false); } }
        }
    }
}

fn files_in(project: &Path, dir: &Path, exts: &[&str]) -> Vec<PathBuf> { let mut f = vec![]; super::hub::walk_files_pub(project, dir, &mut f, exts); f.sort(); f }

fn quests_provided(project: &Path, book: &mut Book) {
    let Some(v) = std::fs::read_to_string(project.join("kiln").join("quests.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    if let Some(o) = v.as_object() { for k in o.keys() { book.note(&format!("quest.{k}"), "var", "kiln/quests.json", true); book.note(&format!("quest.{k}.step"), "var", "kiln/quests.json", true); } }
}

pub(super) fn scan(project: &Path) -> Vec<FlagRow> {
    let mut book = Book { rows: BTreeMap::new() };
    for f in files_in(project, &project.join("events"), &["json"]) {
        let place = f.strip_prefix(project).unwrap_or(&f).to_string_lossy().into_owned();
        if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) { walk(&v, &place, &mut book); }
    }
    for f in files_in(project, project, &["kdlg"]) {
        let place = f.strip_prefix(project).unwrap_or(&f).to_string_lossy().into_owned();
        if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) { walk_story(&v, &place, &mut book); }
    }
    for name in ["achievements.json", "moments.json", "quests.json"] {
        if let Some(v) = std::fs::read_to_string(project.join("kiln").join(name)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            let place = format!("kiln/{name}");
            if name == "achievements.json" { for g in v.as_array().into_iter().flatten() { walk(&g["cond"], &place, &mut book); } }
            if name == "quests.json" { for q in v.as_object().into_iter().flat_map(|o| o.values()) { walk(&q["reward"], &place, &mut book); } }
        }
    }
    quests_provided(project, &mut book);
    book.rows.into_values().collect()
}

pub(super) fn problems(rows: &[FlagRow]) -> Vec<String> {
    let mut out = vec![];
    for r in rows {
        if r.sets.is_empty() && !r.reads.is_empty() && !r.provided { out.push(format!("{} {} is read in {} but nothing ever sets it", r.kind, r.name, r.reads[0])); }
        if r.reads.is_empty() && !r.sets.is_empty() && r.kind != "item" && !r.provided { out.push(format!("{} {} is set in {} but nothing reads it", r.kind, r.name, r.sets[0])); }
    }
    out
}

pub(super) fn find_text(project: &Path, query: &str) -> Vec<(String, String)> {
    let q = query.trim().to_lowercase(); let mut out = vec![]; if q.is_empty() { return out; }
    let mut texts: Vec<(String, String)> = vec![];
    for f in files_in(project, &project.join("events"), &["json"]) {
        let place = f.strip_prefix(project).unwrap_or(&f).to_string_lossy().into_owned();
        if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) { let mut m = BTreeMap::new(); collect(&v, &mut m); for t in m.into_values() { texts.push((place.clone(), t)); } }
    }
    for f in files_in(project, project, &["kdlg"]) {
        let place = f.strip_prefix(project).unwrap_or(&f).to_string_lossy().into_owned();
        if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) { let mut m = BTreeMap::new(); super::po::story_texts(&v, &mut m); for t in m.into_values() { texts.push((place.clone(), t)); } }
    }
    for (place, t) in texts { if t.to_lowercase().contains(&q) { out.push((place, t)); } }
    out
}

fn collect(v: &Value, out: &mut BTreeMap<String, String>) { super::studio::collect_texts_pub(v, out); }

pub(super) fn ui(ui: &mut egui::Ui, rows: &[FlagRow], probs: &[String], query: &mut String, hits: &mut Vec<(String, String)>, project: &Path) {
    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Every switch, variable and item the events and Story files set or read. Names the kits provide (time.*, quest.*, rel.*, gold, battle_result) are not flagged.");
    if !probs.is_empty() { theme::section(ui, &format!("{} problem{}", probs.len(), if probs.len() == 1 { "" } else { "s" })); for p in probs { ui.label(RichText::new(p).size(11.5).color(egui::Color32::from_rgb(230, 170, 90))); } }
    theme::row(ui, |ui| {
        let r = ui.add(egui::TextEdit::singleline(query).hint_text("find a line of text or a name").desired_width(260.0));
        if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || theme::quiet_button(ui, "Find", "Search dialogue lines in events and Story files").clicked() { *hits = find_text(project, query); }
    });
    let q = query.trim().to_lowercase();
    if !hits.is_empty() { theme::section(ui, &format!("{} line{} found", hits.len(), if hits.len() == 1 { "" } else { "s" })); egui::ScrollArea::vertical().id_salt("flag_hits").max_height(140.0).show(ui, |ui| { for (place, t) in hits.iter().take(80) { theme::row(ui, |ui| { ui.add_sized([200.0, theme::ROW_H], egui::Label::new(RichText::new(place).size(11.0).color(theme::BONE3)).truncate()); ui.label(RichText::new(t.replace('\n', " ")).size(12.0).color(theme::BONE)); }); } }); }
    theme::section(ui, "Names");
    egui::ScrollArea::vertical().id_salt("flag_rows").max_height(220.0).show(ui, |ui| {
        for r in rows.iter().filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q)) {
            theme::row(ui, |ui| {
                ui.add_sized([170.0, theme::ROW_H], egui::Label::new(RichText::new(&r.name).size(12.0).color(theme::BONE)).truncate());
                ui.add_sized([56.0, theme::ROW_H], egui::Label::new(RichText::new(r.kind).size(11.0).color(theme::BONE3)));
                ui.label(RichText::new(format!("set in {}   read in {}", r.sets.len(), r.reads.len())).size(11.5).color(theme::BONE2)).on_hover_text(format!("Set: {}\nRead: {}", r.sets.join(", "), r.reads.join(", ")));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-flags-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("events")).unwrap(); std::fs::create_dir_all(d.join("kiln")).unwrap(); d }
    #[test] fn identifiers_skip_words_calls_numbers_and_strings() { assert_eq!(identifiers("gold >= 5 and not has_pass or \"x y\" == name and f(a)"), vec!["gold", "has_pass", "name", "a"]); assert_eq!(identifiers("a.b + 2.5"), vec!["a.b"]); }
    #[test] fn template_reads_find_variables_and_conditions() { assert_eq!(template_reads("{They:hero} has {gold} {#coins:coin|coins} {if met and gold > 3}x{end}{~a|b}"), vec!["hero", "gold", "coins", "met", "gold"]); }
    #[test] fn scan_collects_sets_and_reads_across_events_and_stories() {
        let d = project("scan");
        std::fs::write(d.join("events/a.json"), r#"{"pages":[{"conditions":{"switch":"door"},"commands":[{"c":"set_var","name":"n","value":1},{"c":"if","cond":{"all":[{"var":["n",">=",1]},{"item":["key",1]}]},"then":[{"c":"text","text":"Hi {name}"}]},{"c":"set_switch","name":"lamp","value":true}]}]}"#).unwrap();
        std::fs::write(d.join("a.kdlg"), r#"{"variables":[{"name":"mood"}],"graphs":[{"nodes":[{"type":"set","variable":"n","op":"+=","value":"1"},{"type":"condition","expr":"mood == 1 and door"},{"type":"line","text":"x"}]}]}"#).unwrap();
        let rows = scan(&d); let get = |n: &str, k: &str| rows.iter().find(|r| r.name == n && r.kind == k).cloned();
        assert_eq!(get("door", "switch").unwrap().reads, vec!["events/a.json"]);
        assert!(get("n", "var").unwrap().sets.len() == 2 && get("n", "var").unwrap().reads.len() == 2);
        assert_eq!(get("key", "item").unwrap().sets.len(), 0);
        assert!(get("name", "var").unwrap().sets.is_empty());
        assert!(get("mood", "var").unwrap().reads.contains(&"a.kdlg".to_string()));
        assert_eq!(get("lamp", "switch").unwrap().sets.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn problems_name_dead_and_unused_flags_but_not_kit_ones() {
        let d = project("prob");
        std::fs::write(d.join("events/a.json"), r#"{"commands":[{"c":"set_switch","name":"lamp"},{"c":"if","cond":{"all":[{"switch":"never_set"},{"var":["time.hour",">",3]},{"var":["quest.cat","==","done"]}]},"then":[]}]}"#).unwrap();
        std::fs::write(d.join("kiln/quests.json"), r#"{"cat":{"title":"Cat"}}"#).unwrap();
        let p = problems(&scan(&d)).join("\n");
        assert!(p.contains("never_set") && p.contains("nothing ever sets"));
        assert!(p.contains("lamp") && p.contains("nothing reads"));
        assert!(!p.contains("time.hour") && !p.contains("quest.cat"));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn text_search_covers_events_and_stories() {
        let d = project("find");
        std::fs::write(d.join("events/a.json"), r#"[{"c":"text","text":"The Moon is out"},{"c":"choice","options":[{"text":"Look at the moon","then":[]}]}]"#).unwrap();
        std::fs::write(d.join("a.kdlg"), r#"{"graphs":[{"nodes":[{"type":"line","text":"Moonlight again"}]}]}"#).unwrap();
        let r = find_text(&d, "moon"); assert_eq!(r.len(), 3); assert!(find_text(&d, "").is_empty() && find_text(&d, "zzz").is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
