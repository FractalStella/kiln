use super::warnings::statement_start;

pub fn add_warning_ignore(text: &str, line: usize, code: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    if line >= lines.len() || code.is_empty() {
        return text.to_string();
    }
    let lowercase_code: String = code.to_lowercase();
    let quoted: String = format!("\"{lowercase_code}\"");
    let start: usize = statement_start(&lines, line);
    let indent: String = lines[start].chars().take_while(|character| character.is_whitespace()).collect();
    let mut output: Vec<String> = lines.iter().map(|text| text.to_string()).collect();
    if start > 0 {
        let previous: &str = lines[start - 1].trim();
        if previous.starts_with("@warning_ignore(") && previous.ends_with(')') {
            if previous.contains(&quoted) {
                return text.to_string();
            }
            let at: usize = output[start - 1].rfind(')').unwrap_or(output[start - 1].len());
            output[start - 1].insert_str(at, &format!(", {quoted}"));
            return output.join("\n");
        }
    }
    output.insert(start, format!("{indent}@warning_ignore({quoted})"));
    output.join("\n")
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/warning_ignore_edit/tests.rs"]
mod tests;
