use crate::gdscript::ide::{Sym, SymKind, Syms};

#[derive(Clone, Debug, PartialEq)]
struct Token {
    text: String,
    line: u32,
    col: u32,
}

fn skip_quoted(chars: &[char], at: usize) -> usize {
    let mut start = at;
    let mut verbatim = false;
    while start < chars.len() && matches!(chars[start], '@' | '$') {
        verbatim |= chars[start] == '@';
        start += 1;
    }
    let quote = chars[start];
    let run = chars[start..].iter().take_while(|c| **c == quote).count();
    if quote == '"' && run >= 3 {
        let mut i = start + run;
        let mut seen = 0;
        while i < chars.len() {
            if chars[i] == '"' {
                seen += 1;
                if seen == run {
                    return i + 1;
                }
            } else {
                seen = 0;
            }
            i += 1;
        }
        return chars.len();
    }
    let mut i = start + 1;
    while i < chars.len() {
        if verbatim && chars[i] == quote {
            if chars.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            return i + 1;
        }
        if !verbatim && chars[i] == '\\' {
            i += 2;
            continue;
        }
        if !verbatim && (chars[i] == quote || chars[i] == '\n') {
            return i + 1;
        }
        i += 1;
    }
    chars.len()
}

fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let (mut i, mut line, mut line_from) = (0usize, 0u32, 0usize);
    let mut line_has_code = false;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let end = if c == '\n' {
            line += 1;
            line_from = i + 1;
            line_has_code = false;
            i += 1;
            continue;
        } else if c.is_whitespace() {
            i += 1;
            continue;
        } else if (c == '#' && !line_has_code) || (c == '/' && next == Some('/')) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                if chars[i] == '\n' {
                    line += 1;
                    line_from = i + 1;
                }
                i += 1;
            }
            i += 2;
            continue;
        } else if c == '"' || c == '\'' || (matches!(c, '@' | '$') && chars[i..].iter().find(|x| !matches!(x, '@' | '$')) == Some(&'"')) {
            skip_quoted(&chars, i)
        } else if c.is_alphanumeric() || c == '_' || c == '@' {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            j
        } else if c == '=' && matches!(next, Some('>' | '=')) {
            i + 2
        } else {
            i + 1
        };
        line_has_code = true;
        let quoted = c == '"' || c == '\'' || c == '$' || (c == '@' && next == Some('"'));
        out.push(Token {
            text: if quoted { "\"\"".to_string() } else { chars[i..end].iter().collect() },
            line,
            col: (i - line_from) as u32,
        });
        for (k, inner) in chars.iter().enumerate().take(end.min(chars.len())).skip(i) {
            if *inner == '\n' {
                line += 1;
                line_from = k + 1;
            }
        }
        i = end;
    }
    out
}

fn closing(all: &[Token], open: usize) -> usize {
    let mut depth = 0i32;
    for (k, t) in all.iter().enumerate().skip(open) {
        match t.text.as_str() {
            "{" | "(" | "[" => depth += 1,
            "}" | ")" | "]" => {
                depth -= 1;
                if depth <= 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    all.len().saturating_sub(1)
}

fn statement_end(all: &[Token], from: usize) -> usize {
    let mut i = from;
    while i < all.len() {
        match all[i].text.as_str() {
            "{" | "(" | "[" => i = closing(all, i) + 1,
            ";" => return i,
            "}" => return i.saturating_sub(1),
            _ => i += 1,
        }
    }
    all.len().saturating_sub(1)
}

fn is_name(text: &str) -> bool {
    text.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '@')
}

fn without_attributes(mut header: &[Token]) -> (&[Token], bool) {
    let mut signal = false;
    while header.first().is_some_and(|t| t.text == "[") {
        let end = closing(header, 0);
        signal |= header[..=end].iter().any(|t| t.text == "Signal");
        header = &header[end + 1..];
    }
    (header, signal)
}

fn top_level(header: &[Token]) -> Vec<(usize, &Token)> {
    let (mut round, mut angle) = (0i32, 0i32);
    let mut out = vec![];
    for (k, t) in header.iter().enumerate() {
        match t.text.as_str() {
            "(" | "[" => {
                if round == 0 && angle == 0 {
                    out.push((k, t));
                }
                round += 1;
            }
            ")" | "]" => round -= 1,
            "<" => angle += 1,
            ">" => angle = (angle - 1).max(0),
            _ => {
                if round == 0 && angle == 0 {
                    out.push((k, t));
                }
            }
        }
    }
    out
}

fn name_before(header: &[Token], at: usize) -> Option<&Token> {
    let mut k = at;
    if k > 0 && header[k - 1].text == ">" {
        let mut depth = 0;
        while k > 0 {
            k -= 1;
            if header[k].text == ">" {
                depth += 1;
            } else if header[k].text == "<" {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
    }
    header.get(k.checked_sub(1)?).filter(|t| is_name(&t.text))
}

fn detail_of(header: &[Token]) -> String {
    let mut out = String::new();
    for t in header {
        let tight = matches!(t.text.as_str(), "(" | ")" | "," | "<" | ">" | "[" | "]" | "." | "?");
        if !out.is_empty() && !tight && !out.ends_with(['(', '<', '[', '.']) {
            out.push(' ');
        }
        out.push_str(&t.text);
    }
    out
}

fn add(found: &mut Syms, name: &Token, kind: SymKind, detail: String) {
    found.members.push(Sym { name: name.text.clone(), kind, ty: None, line: name.line, col: name.col, detail });
}

fn enum_values(all: &[Token], open: usize, close: usize, found: &mut Syms) {
    let mut expect = true;
    let mut i = open + 1;
    while i < close {
        match all[i].text.as_str() {
            "[" | "(" => {
                i = closing(all, i) + 1;
                continue;
            }
            "," => expect = true,
            text => {
                if expect && is_name(text) {
                    add(found, &all[i], SymKind::EnumVal, format!("enum value {text}"));
                    expect = false;
                }
            }
        }
        i += 1;
    }
}

fn later_names(all: &[Token], from: usize, to: usize, kind: SymKind, header: &[Token], found: &mut Syms) {
    let mut k = from;
    while k < to {
        match all[k].text.as_str() {
            "{" | "(" | "[" => k = closing(all, k),
            "," => {
                if let (Some(name), Some(after)) = (all.get(k + 1), all.get(k + 2))
                    && is_name(&name.text)
                    && matches!(after.text.as_str(), "=" | ";")
                {
                    add(found, name, kind, detail_of(header));
                }
            }
            _ => {}
        }
        k += 1;
    }
}

/// Words that start something done, never something declared.
const STATEMENT: [&str; 21] = [
    "if",
    "else",
    "for",
    "foreach",
    "while",
    "do",
    "switch",
    "lock",
    "fixed",
    "try",
    "catch",
    "finally",
    "checked",
    "unchecked",
    "return",
    "throw",
    "await",
    "yield",
    "goto",
    "case",
    "new",
];

/// Whether the name `header[at]` is being declared: a type or a modifier stands before it (before "IFoo." too), so it
/// is not a call or an assignment such as `Console.WriteLine(x)`. `opens` says a body follows, as after a constructor
/// written without a modifier.
fn declared(header: &[Token], mut at: usize, opens: bool) -> bool {
    if header.first().is_some_and(|t| STATEMENT.contains(&t.text.as_str()) && t.text != "new") {
        return false;
    }
    let dotted = at > 0 && header[at - 1].text == ".";
    while at >= 2 && header[at - 1].text == "." {
        at -= 2;
    }
    match at.checked_sub(1) {
        Some(before) => header[before].text != "new",
        None => opens && !dotted,
    }
}

/// Where in `header` the name a field or property declares stands: its last word, when that is a name.
fn declared_field(header: &[Token]) -> bool {
    let first = top_level(header).iter().find(|(_, t)| t.text == ",").map_or(header.len(), |(k, _)| *k);
    first > 0 && is_name(&header[first - 1].text) && declared(header, first - 1, false)
}

fn members(all: &[Token], from: usize, to: usize, found: &mut Syms) {
    let mut start = from;
    let mut i = from;
    let mut depth = 0i32;
    while i < to {
        let text = all[i].text.as_str();
        match text {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            _ => {}
        }
        if depth > 0 || !matches!(text, "{" | ";" | "=>" | "=" | "}") {
            i += 1;
            continue;
        }
        let (header, signal) = without_attributes(&all[start..i]);
        let flat = top_level(header);
        let has = |word: &str| flat.iter().any(|(_, t)| t.text == word);
        let kind_word = flat
            .iter()
            .find(|(_, t)| matches!(t.text.as_str(), "class" | "struct" | "interface" | "record" | "enum"))
            .map(|(k, t)| (*k, t.text.clone()));
        if header.first().is_some_and(|t| t.text == "namespace") {
            if text == "{" {
                let end = closing(all, i);
                members(all, i + 1, end, found);
                i = end;
            }
            i += 1;
            start = i;
            continue;
        }
        if header.first().is_some_and(|t| t.text == "using") {
            i = statement_end(all, i) + 1;
            start = i;
            continue;
        }
        if let Some((at, word)) = kind_word.filter(|_| !has("delegate") && matches!(text, "{" | ";")) {
            let named = header.iter().skip(at + 1).find(|t| is_name(&t.text) && !matches!(t.text.as_str(), "class" | "struct"));
            if let Some(name) = named {
                add(found, name, if word == "enum" { SymKind::Enum } else { SymKind::Class }, detail_of(header));
            }
            if text == "{" {
                let end = closing(all, i);
                if word == "enum" {
                    enum_values(all, i, end, found);
                } else {
                    members(all, i + 1, end, found);
                }
                i = end;
            }
            i += 1;
            start = i;
            continue;
        }
        let call = flat.iter().find(|(k, t)| t.text == "(" && name_before(header, *k).is_some()).map(|(k, _)| *k);
        let operator = flat.iter().find(|(_, t)| t.text == "operator").map(|(k, _)| *k);
        let indexer = flat.iter().find(|(k, t)| t.text == "[" && *k > 0 && header[k - 1].text == "this").map(|(k, _)| k - 1);
        let last_name = || header.iter().rev().find(|t| is_name(&t.text));
        let mut end = i;
        if let Some(at) = operator {
            if let Some(sign) = header.get(at + 1) {
                let mut name = header[at].clone();
                name.text = format!("operator {}", sign.text);
                add(found, &name, SymKind::Func, detail_of(header));
            }
        } else if let Some(at) = indexer {
            add(found, &header[at], SymKind::Var, detail_of(header));
        } else if let Some(at) = call {
            let opens = matches!(text, "{" | "=>");
            let at_name = name_before(header, at).filter(|name| {
                let k = header[..at].iter().rposition(|t| t == *name);
                k.is_some_and(|k| declared(header, k, opens))
            });
            if let Some(name) = at_name {
                let kind = if signal {
                    SymKind::Signal
                } else if has("delegate") {
                    SymKind::Class
                } else {
                    SymKind::Func
                };
                add(found, name, kind, detail_of(header));
                if kind == SymKind::Func {
                    let last = if text == "{" {
                        closing(all, i)
                    } else if text == "=>" {
                        statement_end(all, i)
                    } else {
                        i
                    };
                    found.funcs.push((name.text.clone(), name.line, all.get(last).map_or(name.line, |t| t.line)));
                }
            }
        } else if header.len() >= 2 && (has("event") || declared_field(header)) {
            let kind = if has("event") {
                SymKind::Signal
            } else if has("const") {
                SymKind::Const
            } else {
                SymKind::Var
            };
            let mut piece = 0;
            let mut split = vec![];
            for (k, t) in &flat {
                if t.text == "," {
                    split.push((piece, *k));
                    piece = k + 1;
                }
            }
            split.push((piece, header.len()));
            for (a, b) in split {
                if let Some(name) = header[a..b].iter().rev().find(|t| is_name(&t.text)).or_else(last_name) {
                    add(found, name, kind, detail_of(&header[..b]));
                }
            }
        }
        match text {
            "{" => {
                end = closing(all, i);
                if call.is_none() && operator.is_none() && all.get(end + 1).is_some_and(|t| t.text == "=") {
                    end = statement_end(all, end + 1);
                }
            }
            "=" => {
                end = statement_end(all, i);
                if call.is_none() && header.len() >= 2 && declared_field(header) {
                    later_names(all, i + 1, end, if has("const") { SymKind::Const } else { SymKind::Var }, header, found);
                }
            }
            "=>" => end = statement_end(all, i),
            _ => {}
        }
        i = end.max(i) + 1;
        start = i;
        depth = 0;
    }
}

pub fn symbols(text: &str) -> Syms {
    let all = tokens(text);
    let mut found = Syms { extends: String::new(), ..Default::default() };
    members(&all, 0, all.len(), &mut found);
    found.class_name = found.members.iter().find(|m| m.kind == SymKind::Class).map(|m| m.name.clone());
    found
}

#[cfg(test)]
#[path = "../../../tests/unit/services/csharp/outline/tests.rs"]
mod tests;
