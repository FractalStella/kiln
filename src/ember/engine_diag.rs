use super::{names::to_snake, Diag};
use serde_json::{Value};
#[cfg(test)] use serde_json::json;

fn line_length(text: &str) -> u32 {
    text.chars().count() as u32
}

fn whole_line(lines: &[&str], line: u32) -> (u32, u32) {
    let text: &str = lines.get(line as usize).copied().unwrap_or("");
    let indent: u32 = text.chars().take_while(|character| character.is_whitespace()).count() as u32;
    let length: u32 = line_length(text);
    (indent.min(length), length.max(indent + 1))
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn word_span(text: &str, start: u32) -> (u32, u32) {
    let characters: Vec<char> = text.chars().collect();
    let begin: usize = start as usize;
    let mut finish: usize = begin;
    while finish < characters.len() && is_word_character(characters[finish]) {
        finish += 1;
    }
    (start, (finish.max(begin + 1)) as u32)
}

fn word_spans(text: &str) -> Vec<(u32, u32, String)> {
    let characters: Vec<char> = text.chars().collect();
    let mut spans: Vec<(u32, u32, String)> = Vec::new();
    let mut index: usize = 0;
    while index < characters.len() {
        if is_word_character(characters[index]) {
            let start: usize = index;
            while index < characters.len() && is_word_character(characters[index]) {
                index += 1;
            }
            spans.push((start as u32, index as u32, characters[start..index].iter().collect()));
        } else {
            index += 1;
        }
    }
    spans
}

fn find_word(text: &str, word: &str) -> Option<u32> {
    word_spans(text).into_iter().find(|(_, _, found)| found == word).map(|(start, _, _)| start)
}

fn find_mapped_name(text: &str, name: &str) -> Option<(u32, u32)> {
    word_spans(text).into_iter().find(|(_, _, found)| found == name || to_snake(found) == name).map(|(start, end, _)| (start, end))
}

fn quoted_name(message: &str) -> Option<&str> {
    message.split('"').nth(1).filter(|name| !name.is_empty() && name.chars().all(is_word_character))
}

fn mapped_span(lines: &[&str], line: u32, message: &str) -> (u32, u32) {
    let text: &str = lines.get(line as usize).copied().unwrap_or("");
    match quoted_name(message).and_then(|name| find_mapped_name(text, name)) {
        Some(span) => span,
        None => whole_line(lines, line),
    }
}

fn exact_span(entry: &Value, lines: &[&str], line: u32, message: &str, is_error: bool) -> (u32, u32) {
    let text: &str = lines.get(line as usize).copied().unwrap_or("");
    let column: Option<i64> = entry["column"].as_i64().filter(|column| *column > 0);
    let end_column: Option<i64> = entry["end_column"].as_i64().filter(|column| *column > 0);
    let end_line: Option<i64> = entry["end_line"].as_i64();
    match column {
        Some(column) => {
            let start: u32 = (column - 1) as u32;
            let end: u32 = match (end_line, end_column) {
                (Some(last), Some(finish)) if last == line as i64 + 1 => (finish - 1) as u32,
                (Some(_), Some(_)) => line_length(text),
                _ => word_span(text, start).1,
            };
            (start, end.max(start + 1))
        }
        None if is_error => whole_line(lines, line),
        None => match quoted_name(message).and_then(|name| find_word(text, name).map(|start| (start, start + name.chars().count() as u32))) {
            Some(span) => span,
            None => whole_line(lines, line),
        },
    }
}

pub fn diagnostics_from_engine(entries: &Value, display_text: &str, own_res: &str, line_map: Option<&[u32]>) -> Vec<Diag> {
    let lines: Vec<&str> = display_text.lines().collect();
    let mut diagnostics: Vec<Diag> = Vec::new();
    for entry in entries.as_array().map(|items| items.as_slice()).unwrap_or(&[]) {
        let message: &str = entry["message"].as_str().unwrap_or("");
        let kind: &str = entry["kind"].as_str().unwrap_or("");
        if kind == "dependency_error" {
            continue;
        }
        let is_error: bool = kind == "error";
        if is_error {
            let path: &str = entry["path"].as_str().unwrap_or("");
            if !path.is_empty() && path != own_res {
                continue;
            }
        }
        let generated_line: u32 = (entry["line"].as_i64().unwrap_or(1).max(1) - 1) as u32;
        let line: u32 = match line_map {
            Some(map) => map.get(generated_line as usize).copied().unwrap_or(generated_line),
            None => generated_line,
        };
        let (col, end): (u32, u32) = if line_map.is_some() { mapped_span(&lines, line, message) } else { exact_span(entry, &lines, generated_line, message, is_error) };
        let diagnostic: Diag = if is_error {
            Diag { line, col, end, msg: message.to_string(), warn: false, code: None }
        } else {
            let code: &str = entry["code"].as_str().unwrap_or("");
            let text: String = if code.is_empty() { message.to_string() } else { format!("{message} ({code})") };
            Diag { line, col, end, msg: text, warn: true, code: None }
        };
        if !diagnostics.iter().any(|existing| existing.line == diagnostic.line && existing.col == diagnostic.col && existing.msg == diagnostic.msg) {
            diagnostics.push(diagnostic);
        }
    }
    diagnostics.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.col));
    diagnostics
}

pub fn word_at(text: &str, index: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    let is_word = |character: char| character.is_alphanumeric() || character == '_';
    let mut start: usize = index.min(characters.len());
    let mut end: usize = start;
    while start > 0 && is_word(characters[start - 1]) {
        start -= 1;
    }
    while end < characters.len() && is_word(characters[end]) {
        end += 1;
    }
    characters[start..end].iter().collect()
}

pub fn lookup_summary(result: &Value) -> Option<String> {
    let class: &str = result["class_name"].as_str().unwrap_or("");
    let member: &str = result["class_member"].as_str().unwrap_or("");
    let described: String = match result["type"].as_i64()? {
        1 => format!("class {class}"),
        2 => format!("constant {class}.{member}"),
        3 => format!("property {class}.{member}"),
        4 => format!("method {class}.{member}()"),
        5 => format!("signal {class}.{member}"),
        6 => format!("enum {class}.{member}"),
        8 => format!("annotation {member}"),
        9 | 10 => {
            let kind: &str = if result["type"].as_i64() == Some(9) { "constant" } else { "variable" };
            let doc_type: &str = result["doc_type"].as_str().unwrap_or("");
            let value: &str = result["value"].as_str().unwrap_or("");
            let mut text: String = if doc_type.is_empty() { format!("local {kind}") } else { format!("local {kind}: {doc_type}") };
            if !value.is_empty() {
                text.push_str(&format!(" = {value}"));
            }
            text
        }
        _ => {
            let path: &str = result["path"].as_str().unwrap_or("");
            if path.is_empty() { return None; }
            format!("defined in {path}:{}", result["location"].as_i64().unwrap_or(0))
        }
    };
    let description: &str = result["description"].as_str().unwrap_or("");
    let deprecated: &str = if result["is_deprecated"].as_bool().unwrap_or(false) { "\n\u{1}\nDeprecated" } else { "" };
    Some(if description.is_empty() { format!("{described}{deprecated}") } else { format!("{described}\n\u{1}\n{description}{deprecated}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_reply() -> Value {
        json!([
            {"kind": "error", "path": "res://a.gd", "line": 3, "column": 19, "end_line": 3, "end_column": 22, "message": "Cannot assign a value of type String to variable \"wrong\" with specified type int."},
            {"kind": "error", "path": "res://other.gd", "line": 1, "column": 1, "message": "Error in another script."},
            {"kind": "dependency_error", "path": "res://a.gd", "line": 1, "column": 1, "message": "Error in a dependency."},
            {"kind": "warning", "line": 2, "column": 2, "end_line": 2, "end_column": 17, "code": "UNUSED_VARIABLE", "message": "The local variable \"unused\" is declared but never used in the block. If this is intended, prefix it with an underscore: \"_unused\"."},
            {"kind": "warning", "line": 4, "column": 2, "end_line": 4, "end_column": 10, "code": "UNREACHABLE_CODE", "message": "Unreachable code (statement after return) in function \"f()\"."}
        ])
    }

    const SOURCE: &str = "func f():\n\tvar unused = 1\n\tvar wrong: int = \"x\"\n\tprint(1)\n";

    #[test]
    fn engine_positions_are_used_exactly() {
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&engine_reply(), SOURCE, "res://a.gd", None);
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
        let unused: &Diag = &diagnostics[0];
        assert_eq!((unused.line, unused.col, unused.end, unused.warn), (1, 1, 16, true));
        assert!(unused.msg.ends_with("(UNUSED_VARIABLE)"), "{}", unused.msg);
        let wrong: &Diag = &diagnostics[1];
        assert_eq!((wrong.line, wrong.col, wrong.end, wrong.warn), (2, 18, 21, false));
        let unreachable: &Diag = &diagnostics[2];
        assert_eq!((unreachable.line, unreachable.col, unreachable.end), (3, 1, 9));
    }

    #[test]
    fn a_multi_line_range_is_cut_at_the_end_of_its_first_line() {
        let reply: Value = json!([{"kind": "warning", "line": 2, "column": 2, "end_line": 5, "end_column": 3, "code": "X", "message": "m"}]);
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, "func f():\n\tvar x = [\n\t\t1\n\t]\n", "res://a.gd", None);
        assert_eq!((diagnostics[0].col, diagnostics[0].end), (1, 10));
    }

    #[test]
    fn older_engines_without_columns_still_get_a_sensible_mark() {
        let reply: Value = json!([
            {"kind": "warning", "line": 2, "code": "UNUSED_VARIABLE", "message": "The local variable \"unused\" is declared but never used in the block."},
            {"kind": "error", "path": "", "line": 3, "column": 9, "message": "late"}
        ]);
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, SOURCE, "res://a.gd", None);
        assert_eq!((diagnostics[0].col, diagnostics[0].end), (5, 11));
        assert_eq!(diagnostics[1].col, 8);
    }

    #[test]
    fn errors_that_belong_to_another_script_are_left_out() {
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&engine_reply(), SOURCE, "res://a.gd", None);
        assert!(!diagnostics.iter().any(|diagnostic| diagnostic.msg.contains("dependency") || diagnostic.msg.contains("another script")));
    }

    #[test]
    fn ember_lines_come_back_through_the_source_map_and_names_are_found() {
        let reply: Value = json!([{"kind": "warning", "line": 3, "column": 2, "end_line": 3, "end_column": 12, "code": "UNUSED_VARIABLE", "message": "The local variable \"max_hp\" is declared but never used in the block."}]);
        let source: &str = "class A\n{\n    int MaxHp;\n    void Run() { }\n}\n";
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, source, "res://a.gd", Some(&[0, 1, 2, 3, 4]));
        assert_eq!(diagnostics.len(), 1);
        assert_eq!((diagnostics[0].line, diagnostics[0].col, diagnostics[0].end), (2, 8, 13));
        let shifted: Vec<Diag> = diagnostics_from_engine(&reply, source, "res://a.gd", Some(&[0, 0, 3]));
        assert_eq!(shifted[0].line, 3);
        let unnamed: Value = json!([{"kind": "error", "path": "", "line": 1, "column": 1, "message": "Something without a name."}]);
        let whole: Vec<Diag> = diagnostics_from_engine(&unnamed, source, "res://a.gd", Some(&[3]));
        assert_eq!((whole[0].line, whole[0].col, whole[0].end), (3, 4, 18));
    }

    #[test]
    fn duplicates_and_odd_replies_are_harmless() {
        let twice: Value = json!([{"kind": "warning", "line": 1, "code": "A", "message": "m"}, {"kind": "warning", "line": 1, "code": "A", "message": "m"}]);
        assert_eq!(diagnostics_from_engine(&twice, "x\n", "res://a.gd", None).len(), 1);
        assert!(diagnostics_from_engine(&json!(null), "", "res://a.gd", None).is_empty());
        assert!(diagnostics_from_engine(&json!([]), "", "res://a.gd", None).is_empty());
        let beyond: Value = json!([{"kind": "error", "path": "", "line": 99, "column": 5, "message": "late"}]);
        assert_eq!(diagnostics_from_engine(&beyond, "one line\n", "res://a.gd", None).len(), 1);
    }

    #[test]
    fn the_word_under_the_pointer_is_found() {
        assert_eq!(word_at("var speed = 1", 6), "speed");
        assert_eq!(word_at("var speed = 1", 4), "speed");
        assert_eq!(word_at("var speed = 1", 9), "speed");
        assert_eq!(word_at("a  b", 2), "");
        assert_eq!(word_at("", 0), "");
        assert_eq!(word_at("x", 99), "x");
    }

    #[test]
    fn lookup_results_are_described_the_way_godot_names_them() {
        assert_eq!(lookup_summary(&json!({"type": 4, "class_name": "Node", "class_member": "add_child"})).as_deref(), Some("method Node.add_child()"));
        assert_eq!(lookup_summary(&json!({"type": 1, "class_name": "Sprite2D"})).as_deref(), Some("class Sprite2D"));
        assert_eq!(lookup_summary(&json!({"type": 10, "doc_type": "int", "value": "3"})).as_deref(), Some("local variable: int = 3"));
        assert_eq!(lookup_summary(&json!({"type": 0, "path": "res://a.gd", "location": 7})).as_deref(), Some("defined in res://a.gd:7"));
        assert_eq!(lookup_summary(&json!({"type": 0, "path": ""})), None);
        assert!(lookup_summary(&json!({"type": 3, "class_name": "Node2D", "class_member": "position", "is_deprecated": true})).unwrap().ends_with("Deprecated"));
    }
}
