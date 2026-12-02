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
