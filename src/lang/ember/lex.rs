use super::ast::*;

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Id(String),
    Num(String),
    Str(String),
    Op(String),
    Nl,
    Indent,
    Dedent,
    Comment(String),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub t: T,
    pub line: u32,
    pub col: u32,
    pub end: u32,
    pub own: bool,
}

const OPS: &[&str] = &[
    "**=", "<<=", ">>=", "...", "**", "<<", ">>", "==", "!=", "<=", ">=", "&&", "||", "->", "=>", "+=", "-=", "*=", "/=", "%=", "&=", "|=",
    "^=", ":=", "++", "--", "??",
];

fn lambda_header_ends_here(toks: &[Tok]) -> bool {
    let toks = match toks.last() {
        Some(t) if matches!(t.t, T::Comment(_)) && !t.own => &toks[..toks.len() - 1],
        _ => toks,
    };
    if !matches!(toks.last().map(|t| &t.t), Some(T::Op(o)) if o == ":") {
        return false;
    }
    let mut b = 0i32;
    for k in (0..toks.len() - 1).rev() {
        match &toks[k].t {
            T::Op(o) if o == ")" => b += 1,
            T::Op(o) if o == "(" => {
                b -= 1;
                if b == 0 {
                    return match toks.get(k.wrapping_sub(1)).map(|t| &t.t) {
                        Some(T::Id(w)) if w == "func" => true,
                        Some(T::Id(_)) => matches!(toks.get(k.wrapping_sub(2)).map(|t| &t.t), Some(T::Id(w)) if w == "func"),
                        _ => false,
                    };
                }
                if b < 0 {
                    return false;
                }
            }
            T::Id(_) | T::Op(_) if b == 0 => {
                if let T::Op(o) = &toks[k].t {
                    if !matches!(o.as_str(), "->" | "[" | "]" | "." | ",") {
                        return false;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

pub fn lex(src: &str, style: Style) -> Result<Vec<Tok>, Diag> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut toks: Vec<Tok> = vec![];
    let (mut i, mut line, mut col) = (0usize, 0u32, 0u32);
    let mut depth = 0i32;
    let mut indents: Vec<u32> = vec![0];
    let mut line_start = true;
    let mut lam: Vec<(i32, u32)> = vec![];
    macro_rules! push {
        ($t:expr, $l:expr, $c:expr, $e:expr, $o:expr) => {
            toks.push(Tok { t: $t, line: $l, col: $c, end: $e, own: $o })
        };
    }
    while i < n {
        if line_start && style == Style::Gd && (depth == 0 || lam.last().is_some_and(|l| l.0 == depth)) {
            let mut w = 0u32;
            let mut j = i;
            while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                w += if chars[j] == '\t' { 4 } else { 1 };
                j += 1;
            }
            if j >= n {
                break;
            }
            if chars[j] == '\n' || chars[j] == '\r' {
                i = j;
                line_start = false;
                continue;
            }
            if chars[j] == '\\' && j + 1 < n && (chars[j + 1] == '\n' || chars[j + 1] == '\r') {
                i = j + 1;
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
                i += 1;
                line += 1;
                col = 0;
                continue;
            }
            if chars[j] == '#' {
                col = (j - i) as u32 + col;
                i = j;
                line_start = false;
                let start = i;
                let c0 = col;
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
                let text: String = chars[start + 1..i].iter().collect();
                push!(T::Comment(text.trim_end().to_string()), line, c0, c0 + (i - start) as u32, true);
                col += (i - start) as u32;
                continue;
            }
            if depth > 0 {
                if let Some(&(_, base)) = lam.last() {
                    if w <= base || (w < *indents.last().unwrap_or(&0) && !indents.contains(&w)) {
                        lam.pop();
                        while *indents.last().unwrap_or(&0) > base {
                            indents.pop();
                            push!(T::Dedent, line, 0, 0, false);
                        }
                        col += (j - i) as u32;
                        i = j;
                        line_start = false;
                        continue;
                    }
                }
            }
            if w > *indents.last().unwrap_or(&0) {
                indents.push(w);
                push!(T::Indent, line, 0, 0, false);
            } else {
                while w < *indents.last().unwrap_or(&0) {
                    indents.pop();
                    push!(T::Dedent, line, 0, 0, false);
                }
                if w != *indents.last().unwrap_or(&0) {
                    return Err(Diag::err(line, 0, "Inconsistent indentation"));
                }
            }
            col += (j - i) as u32;
            i = j;
            line_start = false;
            continue;
        }
        let c = chars[i];
        if !matches!(c, '\n' | '\r' | ' ' | '\t') {
            line_start = false;
        }
        if c == '\n' && style == Style::Gd && depth > 0 && lam.last().is_none_or(|l| l.0 != depth) && lambda_header_ends_here(&toks) {
            lam.push((depth, *indents.last().unwrap_or(&0)));
            push!(T::Nl, line, col, col + 1, false);
            i += 1;
            line += 1;
            col = 0;
            line_start = true;
            continue;
        }
        if c == '\n' {
            if style == Style::Gd && (depth == 0 || lam.last().is_some_and(|l| l.0 == depth)) {
                if !matches!(toks.last().map(|t| &t.t), Some(T::Nl) | None) {
                    push!(T::Nl, line, col, col + 1, false);
                }
            }
            i += 1;
            line += 1;
            col = 0;
            line_start = true;
            continue;
        }
        if c == '\r' {
            i += 1;
            continue;
        }
        if c == ' ' || c == '\t' {
            i += 1;
            col += 1;
            continue;
        }
        if c == '\\' && i + 1 < n && (chars[i + 1] == '\n' || chars[i + 1] == '\r') {
            i += 1;
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            i += 1;
            line += 1;
            col = 0;
            loop {
                let mut j = i;
                while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                    j += 1;
                }
                if j >= n || chars[j] != '#' {
                    break;
                }
                while j < n && chars[j] != '\n' {
                    j += 1;
                }
                i = (j + 1).min(n);
                line += 1;
            }
            continue;
        }
        let (l0, c0) = (line, col);
        let own_line = toks.last().is_none_or(|t| t.line != line || matches!(t.t, T::Indent | T::Dedent));
        if (style == Style::Gd && c == '#') || (style == Style::Cs && c == '/' && i + 1 < n && chars[i + 1] == '/') {
            let start = i + if c == '#' { 1 } else { 2 };
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            let w = (i - start) as u32;
            push!(T::Comment(text.trim_end().to_string()), l0, c0, c0 + w + 1, own_line);
            col += w + 1;
            continue;
        }
        if style == Style::Cs && c == '/' && i + 1 < n && chars[i + 1] == '*' {
            let start = i + 2;
            i += 2;
            while i + 1 < n && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    line += 1;
                    col = 0;
                }
                i += 1;
            }
            let text: String = chars[start..i.min(n)].iter().collect();
            i = (i + 2).min(n);
            push!(T::Comment(text.trim().to_string()), l0, c0, c0 + 2, own_line);
            continue;
        }
        if (c.is_alphabetic() || c == '_' || (!c.is_ascii() && !c.is_whitespace()))
            && !(c == 'r' && i + 1 < n && (chars[i + 1] == '"' || chars[i + 1] == '\''))
        {
            let start = i;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_' || (!chars[i].is_ascii() && !chars[i].is_whitespace())) {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            let w = (i - start) as u32;
            push!(T::Id(s), l0, c0, c0 + w, false);
            col += w;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < n && chars[i + 1].is_ascii_digit()) {
            let start = i;
            if c == '0' && i + 1 < n && matches!(chars[i + 1], 'x' | 'X' | 'b' | 'B') {
                i += 2;
                while i < n && (chars[i].is_ascii_hexdigit() || chars[i] == '_') {
                    i += 1;
                }
            } else {
                while i < n && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
                if i < n && chars[i] == '.' && i + 1 < n && chars[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < n && (chars[i].is_ascii_digit() || chars[i] == '_') {
                        i += 1;
                    }
                } else if i + 2 < n
                    && chars[i] == '.'
                    && matches!(chars[i + 1], 'e' | 'E')
                    && (chars[i + 2].is_ascii_digit() || (matches!(chars[i + 2], '+' | '-') && i + 3 < n && chars[i + 3].is_ascii_digit()))
                {
                    i += 1;
                } else if i < n
                    && chars[i] == '.'
                    && !(i + 1 < n && (chars[i + 1].is_alphabetic() || chars[i + 1] == '_' || chars[i + 1] == '.'))
                {
                    i += 1;
                }
                if i < n
                    && (chars[i] == 'e' || chars[i] == 'E')
                    && i + 1 < n
                    && (chars[i + 1].is_ascii_digit()
                        || ((chars[i + 1] == '-' || chars[i + 1] == '+') && i + 2 < n && chars[i + 2].is_ascii_digit()))
                {
                    i += 2;
                    while i < n && (chars[i].is_ascii_digit() || chars[i] == '_') {
                        i += 1;
                    }
                }
            }
            let mut s: String = chars[start..i].iter().collect();
            let w = (i - start) as u32;
            if style == Style::Cs
                && i < n
                && matches!(chars[i], 'f' | 'F' | 'd' | 'D' | 'L' | 'l' | 'u' | 'U' | 'm' | 'M')
                && !(i + 1 < n && (chars[i + 1].is_alphanumeric() || chars[i + 1] == '_'))
            {
                if matches!(chars[i], 'f' | 'F') && !s.contains('.') && !s.contains(['e', 'E']) {
                    s.push_str(".0");
                }
                i += 1;
                col += 1;
            }
            push!(T::Num(s), l0, c0, c0 + w, false);
            col += w;
            continue;
        }
        let quote_at = |k: usize| k < n && (chars[k] == '"' || chars[k] == '\'');
        let mut pre = 0;
        if (c == 'r' || c == '&' || c == '^' || (style == Style::Cs && (c == '@' || c == '$'))) && quote_at(i + 1) {
            pre = 1;
        }
        if c == '"' || c == '\'' || pre == 1 {
            let start = i;
            i += pre;
            let q = chars[i];
            let triple = i + 2 < n && chars[i + 1] == q && chars[i + 2] == q;
            if triple {
                i += 3;
                while i + 2 < n && !(chars[i] == q && chars[i + 1] == q && chars[i + 2] == q) {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i = (i + 3).min(n);
            } else {
                i += 1;
                while i < n && chars[i] != q {
                    if chars[i] == '\\' {
                        i += 1;
                    }
                    if i < n && chars[i] == '\n' {
                        if style != Style::Gd && pre == 0 {
                            return Err(Diag::err(line, c0, "Unterminated string"));
                        }
                        line += 1;
                    }
                    i += 1;
                }
                if i >= n {
                    return Err(Diag::err(l0, c0, "Unterminated string"));
                }
                i += 1;
            }
            let s: String = chars[start..i.min(n)].iter().collect();
            let w = (i - start) as u32;
            let spans_lines: bool = triple || s.contains('\n');
            push!(T::Str(s), l0, c0, c0 + w, false);
            col += w;
            if spans_lines {
                col = 0;
            }
            continue;
        }
        if c == '$' {
            let start = i;
            i += 1;
            if i + 1 < n && chars[i] == '%' && (chars[i + 1] == '"' || chars[i + 1] == '\'') {
                i += 1;
            }
            if quote_at(i) {
                let q = chars[i];
                i += 1;
                while i < n && chars[i] != q {
                    i += 1;
                }
                i += 1;
            } else {
                while i < n && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '/' | '.' | '%' | ':')) {
                    if chars[i] == '.' && !(i + 1 < n && chars[i + 1].is_alphabetic()) {
                        break;
                    }
                    i += 1;
                }
            }
            let s: String = chars[start..i.min(n)].iter().collect();
            let w = (i - start) as u32;
            push!(T::Op(s), l0, c0, c0 + w, false);
            col += w;
            continue;
        }
        let mut found = None;
        for op in OPS {
            if style == Style::Gd && (*op == "++" || *op == "--") {
                continue;
            }
            let o: Vec<char> = op.chars().collect();
            if i + o.len() <= n && chars[i..i + o.len()] == o[..] {
                found = Some(*op);
                break;
            }
        }
        let s = match found {
            Some(o) => o.to_string(),
            None => c.to_string(),
        };
        let w = s.chars().count() as u32;
        if c == ',' && lam.last().is_some_and(|l| l.0 == depth) {
            let mut j = i + 1;
            while j < n && (chars[j] == ' ' || chars[j] == '\t' || chars[j] == '\r') {
                j += 1;
            }
            if j >= n || chars[j] == '\n' || chars[j] == '#' {
                let base = lam.pop().map(|l| l.1).unwrap_or(0);
                if !matches!(toks.last().map(|t| &t.t), Some(T::Nl) | None) {
                    push!(T::Nl, line, col, col, false);
                }
                while *indents.last().unwrap_or(&0) > base {
                    indents.pop();
                    push!(T::Dedent, line, 0, 0, false);
                }
            }
        }
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = (depth - 1).max(0);
                while lam.last().is_some_and(|l| l.0 > depth) {
                    let base = lam.pop().map(|l| l.1).unwrap_or(0);
                    if !matches!(toks.last().map(|t| &t.t), Some(T::Nl) | None) {
                        push!(T::Nl, line, col, col, false);
                    }
                    while *indents.last().unwrap_or(&0) > base {
                        indents.pop();
                        push!(T::Dedent, line, 0, 0, false);
                    }
                }
            }
            _ => {}
        }
        if !"()[]{}.,:;+-*/%=<>!&|^~?@#".contains(c) && found.is_none() {
            return Err(Diag::err(line, col, format!("Unexpected character '{c}'")));
        }
        push!(T::Op(s), l0, c0, c0 + w, false);
        i += w as usize;
        col += w;
    }
    if style == Style::Gd {
        if !matches!(toks.last().map(|t| &t.t), Some(T::Nl) | None) {
            toks.push(Tok { t: T::Nl, line, col, end: col, own: false });
        }
        while indents.len() > 1 {
            indents.pop();
            toks.push(Tok { t: T::Dedent, line, col: 0, end: 0, own: false });
        }
    }
    toks.push(Tok { t: T::Eof, line, col, end: col, own: false });
    Ok(toks)
}
