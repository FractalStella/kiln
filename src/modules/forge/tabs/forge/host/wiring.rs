use crate::lang::dot_ember;
use std::path::Path;

pub(super) fn default_method(target: &str, signal: &str) -> String {
    let name: String = target
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_matches('.')
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    if name.is_empty() { format!("_on_{signal}") } else { format!("_on_{name}_{signal}") }
}

pub(super) fn method_line(file: &Path, method: &str) -> Option<u32> {
    let text: String = std::fs::read_to_string(file).ok()?;
    if dot_ember::is_ember(file) {
        return dot_ember::function_line(&text, method);
    }
    let head: String = format!("func {method}(");
    text.lines().position(|line| line.trim_start().trim_start_matches("static ").starts_with(&head)).map(|at| at as u32)
}

/// The text of a script with an empty method added at the end, or None when it is already there.
pub(super) fn with_method(file: &Path, text: &str, method: &str, args: &str) -> anyhow::Result<Option<String>> {
    let head: String = format!("func {method}(");
    let is_ember = dot_ember::is_ember(file);
    let has_it = if is_ember {
        dot_ember::function_line(text, method).is_some()
    } else {
        text.lines().any(|line| line.trim_start().trim_start_matches("static ").starts_with(&head))
    };
    if has_it {
        return Ok(None);
    }
    let valid: bool =
        !method.is_empty() && method.chars().all(|c| c.is_alphanumeric() || c == '_') && !method.starts_with(|c: char| c.is_ascii_digit());
    if !valid {
        return Err(anyhow::anyhow!("{method} is not a method name"));
    }
    if is_ember {
        return Ok(Some(dot_ember::with_function(text, method, args)));
    }
    Ok(Some(format!("{}\n\n\nfunc {method}({args}) -> void:\n\tpass\n", text.trim_end())))
}
