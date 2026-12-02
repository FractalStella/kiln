use std::hash::{Hash, Hasher};

pub fn hash_of(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}
pub fn char_idx(text: &str, line: usize, col: usize) -> usize {
    let mut idx = 0;
    for (i, l) in text.split('\n').enumerate() {
        if i == line {
            return idx + col.min(l.chars().count());
        }
        idx += l.chars().count() + 1;
    }
    text.chars().count()
}
pub fn line_col(text: &str, idx: usize) -> (usize, usize) {
    let (mut line, mut col) = (0, 0);
    for (i, c) in text.chars().enumerate() {
        if i == idx {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}
pub fn splice(text: &mut String, a: usize, b: usize, ins: &str) {
    let bi = |i: usize| text.char_indices().nth(i).map(|x| x.0).unwrap_or(text.len());
    let (x, y) = (bi(a), bi(b));
    text.replace_range(x..y, ins);
}
pub fn line_range(text: &str, line: usize) -> (usize, usize) {
    let mut idx = 0;
    for (i, l) in text.split('\n').enumerate() {
        let n = l.chars().count();
        if i == line {
            return (idx, idx + n);
        }
        idx += n + 1;
    }
    (idx, idx)
}
pub fn completed(insert: &str, next: Option<char>) -> (String, usize) {
    let n = insert.chars().count();
    match insert.strip_suffix('(') {
        Some(name) if next == Some('(') => (name.to_string(), n - 1),
        Some(_) if next.is_none_or(|c| c.is_whitespace() || matches!(c, ')' | ']' | '}' | ',' | ';' | ':' | '.')) => {
            (format!("{insert})"), n)
        }
        _ => (insert.to_string(), n),
    }
}
pub fn empty_pair(text: &str, at: usize) -> bool {
    if at == 0 {
        return false;
    }
    let mut around = text.chars().skip(at - 1);
    matches!(
        (around.next(), around.next()),
        (Some('('), Some(')')) | (Some('['), Some(']')) | (Some('{'), Some('}')) | (Some('"'), Some('"')) | (Some('\''), Some('\''))
    )
}

pub fn convert_indent(text: &str, to_tabs: bool, width: usize) -> String {
    let width: usize = width.max(1);
    text.split('\n')
        .map(|line| {
            let lead: usize = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
            let columns: usize = line.chars().take(lead).map(|c| if c == '\t' { width } else { 1 }).sum();
            let indent: String =
                if to_tabs { format!("{}{}", "\t".repeat(columns / width), " ".repeat(columns % width)) } else { " ".repeat(columns) };
            format!("{indent}{}", &line[lead..])
        })
        .collect::<Vec<String>>()
        .join("\n")
}

pub fn trim_lines(text: &str) -> String {
    text.split('\n').map(|line| line.trim_end_matches([' ', '\t', '\r'])).collect::<Vec<&str>>().join("\n")
}

pub fn ide_word(text: &str, cursor: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut a: usize = cursor.min(chars.len());
    let mut b: usize = a;
    while a > 0 && is_word(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is_word(chars[b]) {
        b += 1;
    }
    chars[a..b].iter().collect()
}

pub fn word_start(text: &str, cursor: usize) -> usize {
    let chars: Vec<char> = text.chars().take(cursor).collect();
    let mut at = chars.len();
    while at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_') {
        at -= 1;
    }
    at
}

pub fn in_string_or_comment(line: &str) -> bool {
    let mut quote = None;
    let mut previous = ' ';
    for c in line.chars() {
        match quote {
            Some(q) => {
                if c == q && previous != '\\' {
                    quote = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c == '/' && previous == '/' {
                    return true;
                }
            }
        }
        previous = if previous == '\\' && c == '\\' { ' ' } else { c };
    }
    quote.is_some()
}
