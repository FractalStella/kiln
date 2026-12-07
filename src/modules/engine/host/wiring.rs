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
    let head: String = format!("func {method}(");
    text.lines().position(|line| line.trim_start().trim_start_matches("static ").starts_with(&head)).map(|at| at as u32)
}

/// The text with an empty `func method(args) -> void:` added at the end, or None when it is already there.
pub(super) fn with_method(text: &str, method: &str, args: &str) -> Result<Option<String>, String> {
    let head: String = format!("func {method}(");
    if text.lines().any(|line| line.trim_start().trim_start_matches("static ").starts_with(&head)) {
        return Ok(None);
    }
    let valid: bool =
        !method.is_empty() && method.chars().all(|c| c.is_alphanumeric() || c == '_') && !method.starts_with(|c: char| c.is_ascii_digit());
    if !valid {
        return Err(format!("{method} is not a method name"));
    }
    Ok(Some(format!("{}\n\n\nfunc {method}({args}) -> void:\n\tpass\n", text.trim_end())))
}

pub(super) fn add_method(file: &Path, method: &str, args: &str) -> Result<bool, String> {
    let text: String = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    if text.contains("# kiln-generated-from:") || method_line(file, method).is_some() {
        return Ok(false);
    }
    let valid: bool =
        !method.is_empty() && method.chars().all(|c| c.is_alphanumeric() || c == '_') && !method.starts_with(|c: char| c.is_ascii_digit());
    if !valid {
        return Err(format!("{method} is not a method name"));
    }
    let next: String = format!("{}\n\n\nfunc {method}({args}) -> void:\n\tpass\n", text.trim_end());
    crate::util::files::save_file(file, next).map_err(|error| error.to_string())?;
    Ok(true)
}
