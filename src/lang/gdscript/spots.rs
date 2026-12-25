//! Places in a line where completion stays quiet. `before` is the line up to the caret, `braces` is true for C#-like Ember.

/// The caret is at a new name (a variable, function or parameter being written): nothing to suggest.
pub fn naming_spot(before: &str, braces: bool) -> bool {
    let trimmed: &str = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    if trimmed.len() == before.len() || trimmed.ends_with('.') {
        return false;
    }
    let mut toks: Vec<String> = vec![];
    let mut word = String::new();
    for c in trimmed.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            toks.push(std::mem::take(&mut word));
        }
        if !c.is_whitespace() {
            toks.push(c.to_string());
        }
    }
    if !word.is_empty() {
        toks.push(word);
    }
    let is_word = |t: &str| t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
    let Some(last) = toks.last().map(String::as_str) else { return false };
    if !braces {
        if matches!(last, "var" | "const" | "func" | "class" | "signal" | "enum" | "class_name" | "for") {
            return true;
        }
        let in_params =
            toks.iter().any(|t| t == "func") && toks.iter().filter(|t| *t == "(").count() > toks.iter().filter(|t| *t == ")").count();
        return in_params && matches!(last, "(" | ",");
    }
    const NOT_TYPES: [&str; 18] = [
        "return", "new", "case", "in", "is", "as", "else", "await", "throw", "yield", "using", "goto", "out", "ref", "typeof", "nameof",
        "sizeof", "default",
    ];
    if matches!(last, "class" | "struct" | "interface" | "enum" | "namespace" | "signal" | "delegate") {
        return true;
    }
    let type_end = if last == ">" || last == "]" { toks.len() >= 2 } else { is_word(last) && !NOT_TYPES.contains(&last) };
    if !type_end {
        return false;
    }
    let mut i: usize = toks.len() - 1;
    if last == ">" || last == "]" {
        let (open, close) = if last == ">" { ("<", ">") } else { ("[", "]") };
        let mut depth: i32 = 0;
        loop {
            if toks[i] == close {
                depth += 1;
            } else if toks[i] == open {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            if i == 0 {
                return false;
            }
            i -= 1;
        }
        if i == 0 || !is_word(&toks[i - 1]) {
            return false;
        }
        i -= 1;
    }
    while i >= 2 && toks[i - 1] == "." && is_word(&toks[i - 2]) {
        i -= 2;
    }
    match i.checked_sub(1).map(|k| toks[k].as_str()) {
        None => true,
        Some(prev) => {
            matches!(
                prev,
                "(" | ","
                    | "{"
                    | ";"
                    | "]"
                    | "public"
                    | "private"
                    | "protected"
                    | "internal"
                    | "static"
                    | "const"
                    | "readonly"
                    | "override"
                    | "virtual"
                    | "partial"
                    | "async"
                    | "abstract"
                    | "sealed"
                    | "params"
                    | "this"
            )
        }
    }
}

/// The caret is inside text or a comment.
pub fn quiet_spot(before: &str, braces: bool) -> bool {
    let mut quote: Option<char> = None;
    let mut chars = before.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' => quote = Some(c),
                '#' if !braces => return true,
                '/' if braces && chars.peek() == Some(&'/') => return true,
                _ => {}
            },
        }
    }
    quote.is_some()
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/spots/tests.rs"]
mod tests;
