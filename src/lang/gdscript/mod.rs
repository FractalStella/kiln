pub mod ast;
pub mod conversions;
pub mod cs_bridge;
pub mod docs;
pub mod emit;
pub mod engine_answers;
pub mod engine_diag;
pub mod ide;
pub mod lex;
pub mod lint;
pub mod lint_settings;
pub mod lower;
pub mod names;
pub mod parse;
pub mod project;
pub mod script_checks;
pub mod spots;
pub mod strict;
pub mod types;
pub mod warning_ignore_edit;
pub mod warnings;

pub use ast::{Diag, Script, Style};

pub fn detect(src: &str) -> Style {
    let mut cs = 0;
    let mut gd = 0;
    for l in src.lines().take(80) {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        if t.ends_with(';')
            || t.ends_with('{')
            || t.starts_with("using ")
            || t.starts_with("public ")
            || t.starts_with("private ")
            || t.starts_with("//")
        {
            cs += 1;
        }
        if t.ends_with(':')
            || t.starts_with("func ")
            || t.starts_with("extends ")
            || t.starts_with("var ")
            || t.starts_with('#')
            || t.starts_with("class_name ")
            || t.starts_with('@')
        {
            gd += 1;
        }
    }
    if cs > gd { Style::Cs } else { Style::Gd }
}

pub fn parse(src: &str, style: Style) -> Result<Script, Diag> {
    parse::parse(src, style)
}

/// Parses as much as possible: every syntax error is collected and its line blanked, so completion, hover and lint keep working while the code is half typed.
pub fn parse_lenient(src: &str, style: Style) -> (Script, Vec<Diag>) {
    let mut lines: Vec<String> = src.lines().map(String::from).collect();
    let mut errs: Vec<Diag> = vec![];
    for _ in 0..14 {
        let text = lines.join("\n");
        match parse::parse(&text, style) {
            Ok(s) => return (s, errs),
            Err(d) => {
                let mut l = d.line as usize;
                if errs.iter().any(|e| e.line == d.line)
                    && l > 0
                    && !errs.iter().any(|e| e.line as usize == l - 1)
                    && d.msg.contains("Expected ')'")
                {
                    l -= 1;
                }
                if (errs.iter().any(|e| e.line as usize == l) && l == d.line as usize) || l >= lines.len() {
                    errs.push(d);
                    return (Script::default(), errs);
                }
                let keep = lines[l].chars().take_while(|c| c.is_whitespace()).count();
                lines[l] = if style == Style::Gd && keep > 0 {
                    format!("{}pass", lines[l].chars().take(keep).collect::<String>())
                } else {
                    String::new()
                };
                errs.push(Diag { line: l as u32, ..d });
            }
        }
    }
    (Script::default(), errs)
}

pub fn compile(src: &str, style: Style) -> Result<(String, Vec<u32>), Diag> {
    match style {
        Style::Gd => {
            parse::parse(src, Style::Gd)?;
            let n = src.lines().count() as u32;
            Ok((src.to_string(), (0..n).collect()))
        }
        Style::Cs => {
            let mut s = parse::parse(src, Style::Cs)?;
            lower::lower(&mut s);
            names::cs_to_gd(&mut s);
            Ok(emit::gd(&s))
        }
    }
}

pub fn convert(src: &str, from: Style, class_hint: &str) -> Result<String, Diag> {
    let mut s = parse::parse_keeping_layout(src, from)?;
    match from {
        Style::Gd => {
            names::gd_to_cs(&mut s);
            Ok(emit::cs(&s, class_hint).0)
        }
        Style::Cs => {
            lower::lower(&mut s);
            names::cs_to_gd(&mut s);
            Ok(emit::gd(&s).0)
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/class_table.rs"]
pub(crate) mod class_table;
#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/conformance.rs"]
mod conformance;
#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/csharp_check.rs"]
mod csharp_check;
#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/tests.rs"]
mod tests;

pub fn format(src: &str, style: Style, class_hint: &str) -> Result<String, Diag> {
    let s = parse::parse_keeping_layout(src, style)?;
    let out = match style {
        Style::Gd => emit::gd(&s).0,
        Style::Cs => emit::cs(&s, class_hint).0,
    };
    let same = match style {
        Style::Cs => compile(src, style).ok().map(|c| c.0) == compile(&out, style).ok().map(|c| c.0),
        Style::Gd => same_tokens(src, &out),
    };
    if !same {
        return Err(Diag::err(0, 0, "Formatting would change what this code does, so the file was left as it is"));
    }
    Ok(out)
}

/// (class name, file name, source) of the Kiln plugin scripts, for the API reference.
pub fn docs_sources() -> Vec<(String, String, &'static str)> {
    #[cfg_attr(not(feature = "m-engine"), allow(unused_mut))]
    let mut out = vec![];
    #[cfg(feature = "m-engine")]
    for f in crate::modules::forge::tabs::forge::kit_sources() {
        let auto = crate::modules::forge::tabs::forge::kit_autoload_for(f.name);
        out.push((auto.unwrap_or_default(), f.name.to_string(), f.text));
    }
    out
}

/// Reference entries made from the project's own tables (event commands).
pub fn docs_generated_entries() -> Vec<docs::Entry> {
    #[cfg(feature = "m-engine")]
    return crate::modules::forge::tabs::forge::event_command_docs();
    #[cfg(not(feature = "m-engine"))]
    Vec::new()
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/convert_probe.rs"]
mod convert_probe;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/convert_probe2.rs"]
mod convert_probe2;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/lint_probe.rs"]
mod lint_probe;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/corpus_probe.rs"]
mod corpus_probe;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/snippet_probe.rs"]
mod snippet_probe;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/rewrite_probe.rs"]
mod rewrite_probe;

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/engine_types.rs"]
mod engine_types;

/// True when two GDScript texts have the same tokens, ignoring comments, line breaks and how numbers are written.
fn same_tokens(a: &str, b: &str) -> bool {
    use lex::T;
    let norm = |text: &str| -> Option<Vec<T>> {
        let toks = lex::lex(text, Style::Gd).ok()?;
        Some(
            toks.into_iter()
                .map(|t| t.t)
                .filter(|t| !matches!(t, T::Comment(_) | T::Nl | T::Eof))
                .map(|t| match t {
                    T::Num(n) => T::Num(n.replace('_', "").parse::<f64>().map(|v| v.to_string()).unwrap_or(n)),
                    other => other,
                })
                .collect(),
        )
    };
    match (norm(a), norm(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}
