use super::{Diag, names::to_snake};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;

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
        None => match quoted_name(message).and_then(|name| find_word(text, name).map(|start| (start, start + name.chars().count() as u32)))
        {
            Some(span) => span,
            None => whole_line(lines, line),
        },
    }
}

pub fn diagnostics_from_engine(entries: &Value, display_text: &str, own_res: &str, line_map: Option<&[u32]>) -> Vec<Diag> {
    let lines: Vec<&str> = display_text.lines().collect();
    let mut diagnostics: Vec<Diag> = Vec::new();
    let generated: String =
        line_map.and_then(|_| super::compile(display_text, super::Style::Cs).ok()).map(|made| made.0).unwrap_or_default();
    let generated_lines: Vec<&str> = generated.split('\n').collect();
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
        let (col, end): (u32, u32) = if line_map.is_some() {
            let made: &str = generated_lines.get(generated_line as usize).copied().unwrap_or("");
            let own: &str = lines.get(line as usize).copied().unwrap_or("");
            quoted_name(message).and_then(|name| find_mapped_name(own, name)).unwrap_or_else(|| {
                entry["column"]
                    .as_i64()
                    .filter(|column| *column > 0)
                    .and_then(|column| {
                        let at = super::cs_bridge::index_of_visual_column(made, column as usize - 1, 4);
                        super::cs_bridge::matching_word(made, at, own)
                    })
                    .map(|(from, to)| (from as u32, to as u32))
                    .unwrap_or_else(|| mapped_span(&lines, line, message))
            })
        } else {
            exact_span(entry, &lines, generated_line, message, is_error)
        };
        let diagnostic: Diag = if is_error {
            Diag { line, col, end, msg: message.to_string(), warn: false, code: None, faded: false }
        } else {
            let code: &str = entry["code"].as_str().unwrap_or("");
            let text: String = if code.is_empty() { message.to_string() } else { format!("{message} ({code})") };
            Diag { line, col, end, msg: text, warn: true, code: None, faded: false }
        };
        if !diagnostics
            .iter()
            .any(|existing| existing.line == diagnostic.line && existing.col == diagnostic.col && existing.msg == diagnostic.msg)
        {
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
            if path.is_empty() {
                return None;
            }
            format!("defined in {path}:{}", result["location"].as_i64().unwrap_or(0))
        }
    };
    let description: &str = result["description"].as_str().unwrap_or("");
    let deprecated: &str = if result["is_deprecated"].as_bool().unwrap_or(false) { "\n\u{1}\nDeprecated" } else { "" };
    Some(if description.is_empty() { format!("{described}{deprecated}") } else { format!("{described}\n\u{1}\n{description}{deprecated}") })
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/engine_diag/tests.rs"]
mod tests;
