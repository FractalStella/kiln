//! Places in a line where completion stays quiet. `before` is the line up to the caret.

/// The caret is at a new name (a variable, function or parameter being written): nothing to suggest.
pub fn naming_spot(before: &str) -> bool {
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
    let Some(last) = toks.last().map(String::as_str) else { return false };
    if matches!(last, "var" | "const" | "func" | "class" | "signal" | "enum" | "class_name" | "for") {
        return true;
    }
    let in_params =
        toks.iter().any(|t| t == "func") && toks.iter().filter(|t| *t == "(").count() > toks.iter().filter(|t| *t == ")").count();
    in_params && matches!(last, "(" | ",")
}

/// The caret is inside text or a comment.
pub fn quiet_spot(before: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut chars = before.chars();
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
                '#' => return true,
                _ => {}
            },
        }
    }
    quote.is_some()
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/spots/tests.rs"]
mod tests;
