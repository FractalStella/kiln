use super::ide_ui::hash_of;
use super::*;

#[derive(Clone, Debug)]
pub(super) struct LintTarget {
    pub path: PathBuf,
    pub hash: u64,
    pub text: String,
    pub own_res: String,
    pub map: Option<Vec<u32>>,
    pub project: bool,
}

fn whole_line(lines: &[&str], line: u32) -> (u32, u32) {
    let text: &str = lines.get(line as usize).copied().unwrap_or("");
    let indent: u32 = text.chars().take_while(|character| character.is_whitespace()).count() as u32;
    let length: u32 = text.chars().count() as u32;
    (indent.min(length), length.max(indent + 1))
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn word_span(text: &str, start: u32) -> (u32, u32) {
    let characters: Vec<char> = text.chars().collect();
    let begin: usize = start as usize;
    let mut finish: usize = begin;
    while finish < characters.len() && is_word_character(characters[finish]) {
        finish += 1;
    }
    (start, (finish.max(begin + 1)) as u32)
}

fn find_word(text: &str, word: &str) -> Option<u32> {
    let characters: Vec<char> = text.chars().collect();
    let wanted: Vec<char> = word.chars().collect();
    if wanted.is_empty() {
        return None;
    }
    let mut start: usize = 0;
    while start + wanted.len() <= characters.len() {
        let matches_here: bool = characters[start..start + wanted.len()] == wanted[..];
        let before_ok: bool = start == 0 || !is_word_character(characters[start - 1]);
        let after_ok: bool = start + wanted.len() == characters.len() || !is_word_character(characters[start + wanted.len()]);
        if matches_here && before_ok && after_ok {
            return Some(start as u32);
        }
        start += 1;
    }
    None
}

fn quoted_name(message: &str) -> Option<&str> {
    message.split('"').nth(1).filter(|name| !name.is_empty() && name.chars().all(is_word_character))
}

pub(super) fn diagnostics_from_engine(entries: &Value, display_text: &str, own_res: &str, line_map: Option<&[u32]>) -> Vec<Diag> {
    let lines: Vec<&str> = display_text.lines().collect();
    let mut diagnostics: Vec<Diag> = Vec::new();
    for entry in entries.as_array().map(|items| items.as_slice()).unwrap_or(&[]) {
        let message: &str = entry["message"].as_str().unwrap_or("");
        let is_error: bool = entry["kind"].as_str() == Some("error");
        if is_error {
            let path: &str = entry["path"].as_str().unwrap_or("");
            if !path.is_empty() && path != own_res {
                continue;
            }
        }
        let generated_line: u32 = (entry["line"].as_i64().unwrap_or(1).max(1) - 1) as u32;
        let line: u32 = match line_map {
            Some(map) => map.get(generated_line as usize).copied().unwrap_or(generated_line),
            None => generated_line,
        };
        let line_text: &str = lines.get(line as usize).copied().unwrap_or("");
        let (col, end): (u32, u32) = if line_map.is_some() {
            whole_line(&lines, line)
        } else if is_error {
            match entry["column"].as_i64().filter(|column| *column > 0) {
                Some(column) => word_span(line_text, (column - 1) as u32),
                None => whole_line(&lines, line),
            }
        } else {
            match quoted_name(message).and_then(|name| find_word(line_text, name).map(|start| (start, start + name.chars().count() as u32))) {
                Some(span) => span,
                None => whole_line(&lines, line),
            }
        };
        let diagnostic: Diag = if is_error {
            Diag { line, col, end, msg: message.to_string(), warn: false, code: None }
        } else {
            let code: &str = entry["code"].as_str().unwrap_or("");
            let text: String = if code.is_empty() { message.to_string() } else { format!("{message} ({code})") };
            Diag { line, col, end, msg: text, warn: true, code: None }
        };
        if !diagnostics.iter().any(|existing| existing.line == diagnostic.line && existing.col == diagnostic.col && existing.msg == diagnostic.msg) {
            diagnostics.push(diagnostic);
        }
    }
    diagnostics.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.col));
    diagnostics
}

fn kind_of_extension(path: &Path) -> FKind {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("gd") => FKind::Gd,
        Some("kn") => FKind::Kn,
        _ => FKind::Plain,
    }
}

impl Engine {
    pub(super) fn engine_lint_ready(&self) -> bool {
        self.host.as_ref().is_some_and(|host| host.is_ready())
    }

    pub(super) fn request_engine_lint(&mut self, file_path: &Path, kind: FKind, text: &str, project: bool) -> bool {
        if !self.engine_lint_ready() {
            return false;
        }
        let (source, own_res, map): (String, String, Option<Vec<u32>>) = match kind {
            FKind::Gd => (text.to_string(), self.res_of(file_path), None),
            FKind::Kn => match ember::compile(text, ember::detect(text)) {
                Ok((generated, map)) => (generated, self.res_of(&file_path.with_extension("gd")), Some(map)),
                Err(_) => return false,
            },
            FKind::Plain => return false,
        };
        let target: LintTarget = LintTarget { path: file_path.to_path_buf(), hash: hash_of(text), text: text.to_string(), own_res: own_res.clone(), map, project };
        self.call("lint", json!([source, own_res]), Rk::Lint(target));
        true
    }

    pub(super) fn request_project_lint(&mut self, file_path: &Path, text: &str) -> bool {
        let kind: FKind = kind_of_extension(file_path);
        let sent: bool = self.request_engine_lint(file_path, kind, text, true);
        if sent {
            self.project_lint_pending += 1;
        }
        sent
    }

    pub(super) fn apply_engine_lint(&mut self, target: LintTarget, reply: &Value) {
        let usable: bool = reply["ok"] == Value::Bool(true) && reply["diags"].is_array();
        let diagnostics: Vec<Diag> = if usable { diagnostics_from_engine(&reply["diags"], &target.text, &target.own_res, target.map.as_deref()) } else { Vec::new() };
        if target.project {
            if usable {
                self.project_diags.retain(|(path, _)| path != &target.path);
                for diagnostic in diagnostics {
                    self.project_diags.push((target.path.clone(), diagnostic));
                }
            }
            self.project_lint_pending = self.project_lint_pending.saturating_sub(1);
            if self.project_lint_pending == 0 && self.project_lint_notify {
                self.project_lint_notify = false;
                notify(Level::Info, format!("Checked: {} problems", self.project_diags.len()));
            }
        } else if usable {
            if let Some(file) = self.open_files.iter_mut().find(|file| file.path == target.path) {
                if hash_of(&file.text) == target.hash {
                    file.diags = diagnostics;
                    file.check_msg = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_reply() -> Value {
        json!([
            {"kind": "error", "path": "res://a.gd", "line": 3, "column": 9, "message": "Cannot assign a value of type String to variable \"wrong\" with specified type int."},
            {"kind": "error", "path": "res://other.gd", "line": 1, "column": 1, "message": "Error in a dependency."},
            {"kind": "warning", "line": 2, "end_line": 2, "code": "UNUSED_VARIABLE", "message": "The local variable \"unused\" is declared but never used in the block. If this is intended, prefix it with an underscore: \"_unused\"."},
            {"kind": "warning", "line": 4, "end_line": 4, "code": "UNREACHABLE_CODE", "message": "Unreachable code (statement after return) in function \"f()\"."}
        ])
    }

    const SOURCE: &str = "func f():\n\tvar unused = 1\n\tvar wrong: int = \"x\"\n\tprint(1)\n";

    #[test]
    fn errors_and_warnings_become_positioned_diagnostics() {
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&engine_reply(), SOURCE, "res://a.gd", None);
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
        let unused: &Diag = &diagnostics[0];
        assert_eq!((unused.line, unused.col, unused.end, unused.warn), (1, 5, 11, true));
        assert!(unused.msg.ends_with("(UNUSED_VARIABLE)"), "{}", unused.msg);
        let wrong: &Diag = &diagnostics[1];
        assert_eq!((wrong.line, wrong.col, wrong.warn), (2, 8, false));
        assert!(wrong.msg.starts_with("Cannot assign a value of type String"));
        let unreachable: &Diag = &diagnostics[2];
        assert_eq!((unreachable.line, unreachable.col, unreachable.end), (3, 1, 9));
    }

    #[test]
    fn errors_that_belong_to_another_script_are_left_out() {
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&engine_reply(), SOURCE, "res://a.gd", None);
        assert!(!diagnostics.iter().any(|diagnostic| diagnostic.msg.contains("dependency")));
    }

    #[test]
    fn ember_lines_come_back_through_the_source_map() {
        let reply: Value = json!([{"kind": "warning", "line": 3, "end_line": 3, "code": "UNUSED_VARIABLE", "message": "The local variable \"x\" is declared but never used in the block."}]);
        let source: &str = "class A\n{\n    int x;\n    void Run() { }\n}\n";
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, source, "res://a.gd", Some(&[0, 1, 2, 3, 4]));
        assert_eq!(diagnostics.len(), 1);
        assert_eq!((diagnostics[0].line, diagnostics[0].col), (2, 4));
        let shifted: Vec<Diag> = diagnostics_from_engine(&reply, source, "res://a.gd", Some(&[0, 0, 3]));
        assert_eq!(shifted[0].line, 3);
    }

    #[test]
    fn duplicates_and_odd_replies_are_harmless() {
        let twice: Value = json!([{"kind": "warning", "line": 1, "code": "A", "message": "m"}, {"kind": "warning", "line": 1, "code": "A", "message": "m"}]);
        assert_eq!(diagnostics_from_engine(&twice, "x\n", "res://a.gd", None).len(), 1);
        assert!(diagnostics_from_engine(&json!(null), "", "res://a.gd", None).is_empty());
        assert!(diagnostics_from_engine(&json!([]), "", "res://a.gd", None).is_empty());
        let beyond: Value = json!([{"kind": "error", "path": "", "line": 99, "column": 5, "message": "late"}]);
        assert_eq!(diagnostics_from_engine(&beyond, "one line\n", "res://a.gd", None).len(), 1);
    }

    #[test]
    fn extensions_choose_the_script_kind() {
        assert!(kind_of_extension(Path::new("a.gd")) == FKind::Gd && kind_of_extension(Path::new("a.kn")) == FKind::Kn && kind_of_extension(Path::new("a.txt")) == FKind::Plain);
    }
}
