use super::highlight::{CODE_COLOURS, CODE_THEME};
use crate::ui::theme;
use eframe::egui::{Color32, FontId, text::LayoutJob, text::TextFormat};
use std::path::Path;

pub struct Syntax {
    pub name: &'static str,
    pub line: &'static [&'static str],
    pub block: Option<(&'static str, &'static str)>,
    pub strings: &'static str,
    pub keywords: &'static [&'static str],
    pub tags: bool,
    pub keys: &'static str,
    pub sections: bool,
    pub markdown: bool,
    pub types: bool,
}

const NONE: Syntax = Syntax {
    name: "",
    line: &[],
    block: None,
    strings: "",
    keywords: &[],
    tags: false,
    keys: "",
    sections: false,
    markdown: false,
    types: false,
};

const SLASH: Option<(&str, &str)> = Some(("/*", "*/"));

static JSON: Syntax =
    Syntax { name: "JSON", line: &["//"], block: SLASH, strings: "\"", keys: ":", keywords: &["true", "false", "null"], ..NONE };
static TOML: Syntax =
    Syntax { name: "Config", line: &["#", ";"], strings: "\"'", keys: "=", sections: true, keywords: &["true", "false"], ..NONE };
static XML: Syntax = Syntax { name: "XML", block: Some(("<!--", "-->")), strings: "\"'", tags: true, ..NONE };
static MARKDOWN: Syntax = Syntax { name: "Markdown", markdown: true, ..NONE };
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
        ".gitignore" | ".gitattributes" | ".gitmodules" => return Some(&IGNORE),
        ".editorconfig" => return Some(&TOML),
        "license" | "readme" => return None,
        _ => {}
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    Some(match ext {
        "json" | "jsonc" | "json5" | "gltf" | "asmdef" => &JSON,
        "toml" | "ini" | "cfg" | "conf" | "env" | "properties" | "gitconfig" => &TOML,
        "xml" | "xaml" | "axaml" | "csproj" | "fsproj" | "vbproj" | "props" | "targets" | "sln" | "slnx" | "resx" | "config" | "html"
        | "htm" | "svg" | "razor" | "cshtml" | "plist" | "nuspec" | "manifest" => &XML,
        "md" | "markdown" | "mdx" => &MARKDOWN,
        "cs" | "csx" => &CSHARP_PLAIN,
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
            i += 1;
            while i < n && cs[i] != q && cs[i] != '\n' {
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
        } else if c.is_alphabetic() || c == '_' || c == '@' {
            i += 1;
            while i < n && (word_char(cs[i]) || (syn.keys == ":" && cs[i] == '-')) {
                i += 1;
            }
            let w: String = cs[s0..i].iter().collect();
            let call = next_is(&cs, i, "(");
            let key = !syn.keys.is_empty() && next_is(&cs, i, syn.keys) && c != '@';
            let colour = if c == '@' {
                col_an
            } else if syn.keywords.contains(&w.as_str()) {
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
