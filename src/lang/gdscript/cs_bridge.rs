use super::{Style, compile, names};

const MARK: &str = "kiln_cursor_mark";

pub struct Point {
    pub source: String,
    pub line: usize,
    pub column: usize,
}

fn offset_of(text: &str, line: usize, column: usize) -> usize {
    let mut at = 0;
    for (k, part) in text.split('\n').enumerate() {
        let length = part.chars().count();
        if k == line {
            return at + column.min(length);
        }
        at += length + 1;
    }
    text.chars().count()
}

fn closers(text: &str) -> String {
    let mut open: Vec<char> = vec![];
    let mut quote = None;
    let mut previous = ' ';
    for c in text.chars() {
        if let Some(q) = quote {
            if c == q && previous != '\\' {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '(' => open.push(')'),
                '[' => open.push(']'),
                '{' => open.push('}'),
                ')' | ']' | '}' => {
                    open.pop();
                }
                _ => {}
            }
        }
        previous = c;
    }
    open.into_iter().rev().collect()
}

pub fn cursor_in_gdscript(source: &str, line: usize, column: usize) -> Option<Point> {
    let chars: Vec<char> = source.chars().collect();
    let cursor = offset_of(source, line, column);
    let before: String = chars[..cursor].iter().collect();
    let after: String = chars[cursor..].iter().collect();
    let rest_of_line: String = after.chars().take_while(|c| *c != '\n').collect();
    let below: String = after.chars().skip(rest_of_line.chars().count()).collect();
    let head = format!("{before}{MARK}");
    let inner = closers(&head);
    let only_parens: String = inner.chars().take_while(|c| *c != '}').collect();
    let braces: String = inner.chars().skip(only_parens.len()).collect();
    let attempts = [
        format!("{head}{after}"),
        format!("{head};{after}"),
        format!("{head}{only_parens};{rest_of_line}{below}"),
        format!("{head}{only_parens};{below}"),
        format!("{head}{only_parens};\n{braces}"),
    ];
    for attempt in attempts {
        let Ok((made, _)) = compile(&attempt, Style::Cs) else { continue };
        let Some(at) = made.find(MARK) else { continue };
        let upto = &made[..at];
        let gd_line = upto.matches('\n').count();
        let gd_column = upto.rsplit('\n').next().unwrap_or("").chars().count();
        let mut clean = made.clone();
        clean.replace_range(at..at + MARK.len(), "");
        return Some(Point { source: clean, line: gd_line, column: gd_column });
    }
    None
}

fn words(text: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let mut at = 0;
    while at < chars.len() {
        if chars[at].is_alphanumeric() || chars[at] == '_' {
            let from = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            out.push((from, at, chars[from..at].iter().collect()));
        } else {
            at += 1;
        }
    }
    out
}

fn same_name(one: &str, other: &str) -> bool {
    one == other || names::to_snake(one) == other || names::to_snake(other) == one
}

pub fn matching_word(from_line: &str, from_column: usize, to_line: &str) -> Option<(usize, usize)> {
    let from = words(from_line);
    let at = from.iter().position(|w| w.0 <= from_column && from_column <= w.1)?;
    let name = &from[at].2;
    let nth = from[..at].iter().filter(|w| same_name(&w.2, name)).count();
    let found: Vec<(usize, usize, String)> = words(to_line).into_iter().filter(|w| same_name(&w.2, name)).collect();
    found.get(nth).or_else(|| found.last()).map(|w| (w.0, w.1))
}

pub fn index_of_visual_column(line: &str, visual: usize, tab: usize) -> usize {
    let mut seen = 0;
    for (k, c) in line.chars().enumerate() {
        if seen >= visual {
            return k;
        }
        seen += if c == '\t' { tab } else { 1 };
    }
    line.chars().count()
}

pub fn symbol_in_gdscript(source: &str, line: usize, column: usize) -> Option<(Point, String)> {
    let (made, map) = compile(source, Style::Cs).ok()?;
    let own = source.split('\n').nth(line)?;
    for (gd_line, text) in made.split('\n').enumerate() {
        if map.get(gd_line).copied() != Some(line as u32) {
            continue;
        }
        if let Some((from, to)) = matching_word(own, column, text) {
            let symbol: String = text.chars().skip(from).take(to - from).collect();
            return Some((Point { source: made.clone(), line: gd_line, column: to }, symbol));
        }
    }
    None
}

pub fn source_line_of(source: &str, gd_line: usize) -> Option<usize> {
    let (_, map) = compile(source, Style::Cs).ok()?;
    map.get(gd_line).map(|l| *l as usize)
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/cs_bridge/tests.rs"]
mod tests;
