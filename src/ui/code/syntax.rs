use super::highlight::{CODE_COLOURS, CODE_THEME};
use crate::ui::theme;
use eframe::egui::{Color32, FontId, text::LayoutJob, text::TextFormat};
use std::path::Path;

pub struct Syntax {
    pub name: &'static str,
    pub line: &'static [&'static str],
    pub block: Option<(&'static str, &'static str)>,
    pub strings: &'static str,
    pub triple: bool,
    pub keywords: &'static [&'static str],
    pub fold_case: bool,
    pub tags: bool,
    pub keys: &'static str,
    pub sections: bool,
    pub markdown: bool,
    pub vars: bool,
    pub types: bool,
}

const NONE: Syntax = Syntax {
    name: "",
    line: &[],
    block: None,
    strings: "",
    triple: false,
    keywords: &[],
    fold_case: false,
    tags: false,
    keys: "",
    sections: false,
    markdown: false,
    vars: false,
    types: false,
};

const SLASH: Option<(&str, &str)> = Some(("/*", "*/"));

static RUST: Syntax = Syntax {
    name: "Rust",
    line: &["//"],
    block: SLASH,
    strings: "\"",
    types: true,
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl",
        "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait",
        "true", "type", "unsafe", "use", "where", "while",
    ],
    ..NONE
};
/// Only until Ember's server has answered with the real colours.
static EMBER: Syntax = Syntax {
    name: "Ember",
    line: &["//"],
    block: SLASH,
    strings: "\"'",
    vars: true,
    types: true,
    keywords: ember_lang::parser::RESERVED,
    ..NONE
};
static PYTHON: Syntax = Syntax {
    name: "Python",
    line: &["#"],
    strings: "\"'",
    triple: true,
    types: true,
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "False", "finally",
        "for", "from", "global", "if", "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "True",
        "try", "while", "with", "yield", "self", "match", "case",
    ],
    ..NONE
};
static JS: Syntax = Syntax {
    name: "JavaScript",
    line: &["//"],
    block: SLASH,
    strings: "\"'`",
    types: true,
    keywords: &[
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "from",
        "function",
        "if",
        "implements",
        "import",
        "in",
        "instanceof",
        "interface",
        "let",
        "new",
        "null",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "return",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "type",
        "typeof",
        "undefined",
        "var",
        "void",
        "while",
        "yield",
    ],
    ..NONE
};
static GO: Syntax = Syntax {
    name: "Go",
    line: &["//"],
    block: SLASH,
    strings: "\"'`",
    types: true,
    keywords: &[
        "break",
        "case",
        "chan",
        "const",
        "continue",
        "default",
        "defer",
        "else",
        "fallthrough",
        "false",
        "for",
        "func",
        "go",
        "goto",
        "if",
        "import",
        "interface",
        "map",
        "nil",
        "package",
        "range",
        "return",
        "select",
        "struct",
        "switch",
        "true",
        "type",
        "var",
    ],
    ..NONE
};
static C: Syntax = Syntax {
    name: "C/C++",
    line: &["//"],
    block: SLASH,
    strings: "\"'",
    types: true,
    keywords: &[
        "auto",
        "bool",
        "break",
        "case",
        "catch",
        "char",
        "class",
        "const",
        "constexpr",
        "continue",
        "default",
        "delete",
        "do",
        "double",
        "else",
        "enum",
        "explicit",
        "extern",
        "false",
        "float",
        "for",
        "friend",
        "goto",
        "if",
        "inline",
        "int",
        "long",
        "namespace",
        "new",
        "noexcept",
        "nullptr",
        "operator",
        "private",
        "protected",
        "public",
        "register",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "struct",
        "switch",
        "template",
        "this",
        "throw",
        "true",
        "try",
        "typedef",
        "typename",
        "union",
        "unsigned",
        "using",
        "virtual",
        "void",
        "volatile",
        "while",
        "#include",
        "#define",
        "#ifdef",
        "#ifndef",
        "#endif",
        "#if",
        "#else",
        "#pragma",
    ],
    ..NONE
};
static JAVA: Syntax = Syntax {
    name: "Java/Kotlin",
    line: &["//"],
    block: SLASH,
    strings: "\"'",
    types: true,
    keywords: &[
        "abstract",
        "boolean",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "data",
        "default",
        "do",
        "else",
        "enum",
        "extends",
        "false",
        "final",
        "finally",
        "for",
        "fun",
        "if",
        "implements",
        "import",
        "in",
        "interface",
        "is",
        "new",
        "null",
        "object",
        "override",
        "package",
        "private",
        "protected",
        "public",
        "return",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "throws",
        "true",
        "try",
        "val",
        "var",
        "void",
        "when",
        "while",
    ],
    ..NONE
};
static SQL: Syntax = Syntax {
    name: "SQL",
    line: &["--"],
    block: SLASH,
    strings: "'\"",
    fold_case: true,
    keywords: &[
        "select",
        "from",
        "where",
        "and",
        "or",
        "not",
        "insert",
        "into",
        "values",
        "update",
        "set",
        "delete",
        "create",
        "table",
        "alter",
        "drop",
        "index",
        "join",
        "left",
        "right",
        "inner",
        "outer",
        "on",
        "group",
        "by",
        "order",
        "having",
        "limit",
        "offset",
        "as",
        "distinct",
        "union",
        "null",
        "primary",
        "key",
        "foreign",
        "references",
        "default",
        "constraint",
        "in",
        "like",
        "between",
        "is",
        "case",
        "when",
        "then",
        "else",
        "end",
        "begin",
        "commit",
        "rollback",
        "view",
    ],
    ..NONE
};
static SHELL: Syntax = Syntax {
    name: "Shell",
    line: &["#"],
    strings: "\"'`",
    vars: true,
    keywords: &[
        "if",
        "then",
        "else",
        "elif",
        "fi",
        "for",
        "while",
        "until",
        "do",
        "done",
        "case",
        "esac",
        "function",
        "in",
        "return",
        "exit",
        "export",
        "local",
        "echo",
        "cd",
        "set",
        "unset",
        "source",
        "alias",
        "true",
        "false",
        "Write-Host",
        "param",
    ],
    ..NONE
};
static JSON: Syntax =
    Syntax { name: "JSON", line: &["//"], block: SLASH, strings: "\"", keys: ":", keywords: &["true", "false", "null"], ..NONE };
static YAML: Syntax = Syntax {
    name: "YAML",
    line: &["#"],
    strings: "\"'",
    keys: ":",
    keywords: &["true", "false", "null", "yes", "no", "on", "off"],
    ..NONE
};
static TOML: Syntax =
    Syntax { name: "Config", line: &["#", ";"], strings: "\"'", keys: "=", sections: true, keywords: &["true", "false"], ..NONE };
static XML: Syntax = Syntax { name: "XML", block: Some(("<!--", "-->")), strings: "\"'", tags: true, ..NONE };
static CSS: Syntax = Syntax { name: "CSS", block: SLASH, strings: "\"'", keys: ":", ..NONE };
static MARKDOWN: Syntax = Syntax { name: "Markdown", markdown: true, ..NONE };
static DOCKER: Syntax = Syntax {
    name: "Dockerfile",
    line: &["#"],
    strings: "\"'",
    vars: true,
    fold_case: false,
    keywords: &[
        "FROM",
        "RUN",
        "CMD",
        "LABEL",
        "MAINTAINER",
        "EXPOSE",
        "ENV",
        "ADD",
        "COPY",
        "ENTRYPOINT",
        "VOLUME",
        "USER",
        "WORKDIR",
        "ARG",
        "ONBUILD",
        "STOPSIGNAL",
        "HEALTHCHECK",
        "SHELL",
        "AS",
    ],
    ..NONE
};
static IGNORE: Syntax = Syntax { name: "Ignore list", line: &["#"], ..NONE };
static CSHARP_PLAIN: Syntax = Syntax {
    name: "C#",
    line: &["//"],
    block: SLASH,
    strings: "\"'",
    types: true,
    keywords: &[
        "abstract",
        "as",
        "async",
        "await",
        "base",
        "bool",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "default",
        "delegate",
        "do",
        "else",
        "enum",
        "event",
        "false",
        "finally",
        "for",
        "foreach",
        "if",
        "in",
        "interface",
        "internal",
        "is",
        "namespace",
        "new",
        "null",
        "out",
        "override",
        "private",
        "protected",
        "public",
        "readonly",
        "record",
        "ref",
        "return",
        "sealed",
        "static",
        "struct",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "using",
        "var",
        "virtual",
        "void",
        "while",
    ],
    ..NONE
};

pub fn syntax_for(path: &Path) -> Option<&'static Syntax> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    match name.as_str() {
        "dockerfile" | ".dockerignore" => return Some(if name == "dockerfile" { &DOCKER } else { &IGNORE }),
        ".gitignore" | ".gitattributes" | ".npmignore" | ".gitmodules" => return Some(&IGNORE),
        "makefile" | "cmakelists.txt" => return Some(&SHELL),
        ".editorconfig" | "cargo.lock" => return Some(&TOML),
        "license" | "readme" => return None,
        _ => {}
    }
    if name.starts_with("dockerfile.") {
        return Some(&DOCKER);
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    Some(match ext {
        "rs" => &RUST,
        "py" | "pyw" | "pyi" => &PYTHON,
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" => &JS,
        "go" => &GO,
        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "hh" => &C,
        "java" | "kt" | "kts" => &JAVA,
        "sql" => &SQL,
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" | "mk" => &SHELL,
        "json" | "jsonc" | "json5" | "gltf" | "asmdef" => &JSON,
        "yml" | "yaml" => &YAML,
        "toml" | "ini" | "cfg" | "conf" | "env" | "properties" | "gitconfig" => &TOML,
        "xml" | "xaml" | "axaml" | "csproj" | "fsproj" | "vbproj" | "props" | "targets" | "sln" | "slnx" | "resx" | "config" | "html"
        | "htm" | "svg" | "razor" | "cshtml" | "plist" | "nuspec" | "manifest" => &XML,
        "css" | "scss" | "sass" | "less" => &CSS,
        "md" | "markdown" | "mdx" => &MARKDOWN,
        "cs" | "csx" => &CSHARP_PLAIN,
        crate::lang::dot_ember::EXT => &EMBER,
        _ => return None,
    })
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' && false
}

fn starts(cs: &[char], i: usize, pat: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    i + p.len() <= cs.len() && cs[i..i + p.len()] == p[..]
}

fn next_is(cs: &[char], mut j: usize, marks: &str) -> bool {
    while j < cs.len() && (cs[j] == ' ' || cs[j] == '\t') {
        j += 1;
    }
    j < cs.len() && marks.contains(cs[j]) && !(cs[j] == ':' && j + 1 < cs.len() && cs[j + 1] == ':')
}

fn line_start(cs: &[char], i: usize) -> bool {
    cs[..i].iter().rev().take_while(|c| **c != '\n').all(|c| *c == ' ' || *c == '\t')
}

pub fn highlight_syntax(text: &str, font: FontId, syn: &Syntax) -> LayoutJob {
    let mut job = LayoutJob::default();
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let [col_kw, col_ty, col_str, col_num, col_cm, col_fn, col_an] =
        CODE_COLOURS[(CODE_THEME.load(std::sync::atomic::Ordering::Relaxed) as usize).min(CODE_COLOURS.len() - 1)];
    let mut push = |s: &[char], c: Color32| {
        let text: String = s.iter().collect();
        job.append(&text, 0.0, TextFormat { font_id: font.clone(), color: c, ..Default::default() });
    };
    if syn.markdown {
        let mut fenced = false;
        let mut i = 0;
        while i < n {
            let end = cs[i..].iter().position(|c| *c == '\n').map(|p| i + p + 1).unwrap_or(n);
            let line = &cs[i..end];
            let trimmed: String = line.iter().collect::<String>().trim_start().to_string();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
                push(line, col_cm);
            } else if fenced {
                push(line, col_str);
            } else if trimmed.starts_with('#') {
                push(line, col_kw);
            } else if trimmed.starts_with('>') {
                push(line, col_cm);
            } else {
                let mut k = 0;
                let lead = line.iter().take_while(|c| **c == ' ').count();
                if lead < line.len() && matches!(line[lead], '-' | '*' | '+') && line.get(lead + 1) == Some(&' ') {
                    push(&line[..lead + 1], col_num);
                    k = lead + 1;
                }
                let mut j = k;
                while j < line.len() {
                    if line[j] == '`' {
                        if let Some(close) = line[j + 1..].iter().position(|c| *c == '`') {
                            push(&line[k..j], theme::TEXT);
                            push(&line[j..j + close + 2], col_str);
                            j += close + 2;
                            k = j;
                            continue;
                        }
                    }
                    j += 1;
                }
                push(&line[k..], theme::TEXT);
            }
            i = end;
        }
        return job;
    }
    let mut i = 0;
    while i < n {
        let c = cs[i];
        let s0 = i;
        if syn.tags && c == '<' {
            if starts(&cs, i, "<!--") {
                let close = (i + 4..n).find(|k| starts(&cs, *k, "-->")).map(|k| k + 3).unwrap_or(n);
                push(&cs[i..close], col_cm);
                i = close;
                continue;
            }
            i += 1;
            while i < n && matches!(cs[i], '/' | '?' | '!') {
                i += 1;
            }
            push(&cs[s0..i], theme::TEXT_MUTED);
            let name0 = i;
            while i < n && (cs[i].is_alphanumeric() || matches!(cs[i], '_' | '-' | ':' | '.')) {
                i += 1;
            }
            push(&cs[name0..i], col_kw);
            while i < n && cs[i] != '>' {
                let a0 = i;
                if cs[i] == '"' || cs[i] == '\'' {
                    let q = cs[i];
                    i += 1;
                    while i < n && cs[i] != q {
                        i += 1;
                    }
                    i = (i + 1).min(n);
                    push(&cs[a0..i], col_str);
                } else if cs[i].is_alphanumeric() || matches!(cs[i], '_' | '-' | ':' | '.') {
                    while i < n && (cs[i].is_alphanumeric() || matches!(cs[i], '_' | '-' | ':' | '.')) {
                        i += 1;
                    }
                    push(&cs[a0..i], col_fn);
                } else {
                    i += 1;
                    push(&cs[a0..i], theme::TEXT_MUTED);
                }
            }
            if i < n {
                let g = i;
                i += 1;
                push(&cs[g..i], theme::TEXT_MUTED);
            }
            continue;
        }
        let line_c = syn.line.iter().find(|p| starts(&cs, i, p));
        if let Some(p) = line_c.filter(|p| **p != "#" || !syn.tags) {
            let _ = p;
            while i < n && cs[i] != '\n' {
                i += 1;
            }
            push(&cs[s0..i], col_cm);
        } else if syn.block.is_some_and(|(open, _)| starts(&cs, i, open)) {
            let (open, close) = syn.block.unwrap_or(("", ""));
            let mut k = i + open.chars().count();
            while k < n && !starts(&cs, k, close) {
                k += 1;
            }
            i = (k + close.chars().count()).min(n);
            push(&cs[s0..i], col_cm);
        } else if syn.sections && c == '[' && line_start(&cs, i) {
            while i < n && cs[i] != '\n' {
                i += 1;
            }
            push(&cs[s0..i], col_kw);
        } else if syn.strings.contains(c) {
            let q = c;
            if syn.triple && starts(&cs, i, &q.to_string().repeat(3)) {
                let tri = q.to_string().repeat(3);
                let mut k = i + 3;
                while k < n && !starts(&cs, k, &tri) {
                    k += 1;
                }
                i = (k + 3).min(n);
                push(&cs[s0..i], col_str);
                continue;
            }
            i += 1;
            while i < n && cs[i] != q && (cs[i] != '\n' || q == '`') {
                if cs[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(n);
            let key = !syn.keys.is_empty() && next_is(&cs, i, syn.keys);
            push(&cs[s0..i.min(n)], if key { col_ty } else { col_str });
        } else if c.is_ascii_digit() {
            while i < n && (cs[i].is_ascii_alphanumeric() || cs[i] == '.' || cs[i] == '_') {
                i += 1;
            }
            push(&cs[s0..i], col_num);
        } else if syn.vars && (c == '$' || c == '%') && i + 1 < n && (cs[i + 1].is_alphanumeric() || matches!(cs[i + 1], '{' | '(' | '_')) {
            i += 1;
            if cs[i] == '{' || cs[i] == '(' {
                while i < n && !matches!(cs[i], '}' | ')' | '\n') {
                    i += 1;
                }
                i = (i + 1).min(n);
            } else {
                while i < n && (cs[i].is_alphanumeric() || cs[i] == '_') {
                    i += 1;
                }
            }
            push(&cs[s0..i], col_an);
        } else if c == '#' && syn.keywords.iter().any(|k| k.starts_with('#')) {
            i += 1;
            while i < n && cs[i].is_alphanumeric() {
                i += 1;
            }
            let w: String = cs[s0..i].iter().collect();
            push(&cs[s0..i], if syn.keywords.contains(&w.as_str()) { col_kw } else { theme::TEXT_SECONDARY });
        } else if c.is_alphabetic() || c == '_' || c == '@' {
            i += 1;
            while i < n && (word_char(cs[i]) || (syn.keys == ":" && cs[i] == '-')) {
                i += 1;
            }
            let w: String = cs[s0..i].iter().collect();
            let probe = if syn.fold_case { w.to_lowercase() } else { w.clone() };
            let call = next_is(&cs, i, "(");
            let key = !syn.keys.is_empty() && next_is(&cs, i, syn.keys) && c != '@';
            let colour = if c == '@' {
                col_an
            } else if syn.keywords.contains(&probe.as_str()) {
                col_kw
            } else if key {
                col_ty
            } else if syn.types && w.chars().next().is_some_and(|f| f.is_uppercase()) && w.chars().count() > 1 {
                col_ty
            } else if call {
                col_fn
            } else {
                theme::TEXT
            };
            push(&cs[s0..i], colour);
        } else {
            i += 1;
            while i < n
                && !(cs[i].is_alphanumeric()
                    || matches!(cs[i], '_' | '"' | '\'' | '`' | '@' | '$' | '/' | '#' | '[' | '<' | '-' | ';' | '%'))
                && cs[i] != '\n'
            {
                i += 1;
            }
            push(&cs[s0..i], theme::TEXT_SECONDARY);
        }
    }
    job
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/syntax/tests.rs"]
mod tests;
