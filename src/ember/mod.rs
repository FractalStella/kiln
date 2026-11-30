pub mod ast;
pub mod conversions;
pub mod docs;
pub mod emit;
pub mod engine_diag;
pub mod ide;
pub mod lex;
pub mod lint;
pub mod names;
pub mod parse;
pub mod types;
pub mod warning_ignore_edit;
pub mod warnings;

pub use ast::{Diag, Script, Style};

pub fn detect(src: &str) -> Style {
    let mut cs = 0; let mut gd = 0;
    for l in src.lines().take(80) { let t = l.trim(); if t.is_empty() { continue; } if t.ends_with(';') || t.ends_with('{') || t.starts_with("using ") || t.starts_with("public ") || t.starts_with("private ") || t.starts_with("//") { cs += 1; } if t.ends_with(':') || t.starts_with("func ") || t.starts_with("extends ") || t.starts_with("var ") || t.starts_with('#') || t.starts_with("class_name ") || t.starts_with('@') { gd += 1; } }
    if cs > gd { Style::Cs } else { Style::Gd }
}

pub fn parse(src: &str, style: Style) -> Result<Script, Diag> { parse::parse(src, style) }

/// Parses as much as possible: every syntax error is collected and its line blanked, so completion, hover and lint keep working while the code is half typed.
pub fn parse_lenient(src: &str, style: Style) -> (Script, Vec<Diag>) {
    let mut lines: Vec<String> = src.lines().map(String::from).collect(); let mut errs: Vec<Diag> = vec![];
    for _ in 0..14 {
        let text = lines.join("\n");
        match parse::parse(&text, style) { Ok(s) => return (s, errs), Err(d) => { let mut l = d.line as usize; if errs.iter().any(|e| e.line == d.line) && l > 0 && !errs.iter().any(|e| e.line as usize == l - 1) && d.msg.contains("Expected ')'") { l -= 1; } if (errs.iter().any(|e| e.line as usize == l) && l == d.line as usize) || l >= lines.len() { errs.push(d); return (Script::default(), errs); } let keep = lines[l].chars().take_while(|c| c.is_whitespace()).count(); lines[l] = if style == Style::Gd && keep > 0 { format!("{}pass", lines[l].chars().take(keep).collect::<String>()) } else { String::new() }; errs.push(Diag { line: l as u32, ..d }); } }
    }
    (Script::default(), errs)
}

pub fn compile(src: &str, style: Style) -> Result<(String, Vec<u32>), Diag> {
    match style {
        Style::Gd => { parse::parse(src, Style::Gd)?; let n = src.lines().count() as u32; Ok((src.to_string(), (0..n).collect())) }
        Style::Cs => { let mut s = parse::parse(src, Style::Cs)?; names::cs_to_gd(&mut s); Ok(emit::gd(&s)) }
    }
}

pub fn convert(src: &str, from: Style, class_hint: &str) -> Result<String, Diag> {
    let mut s = parse::parse(src, from)?;
    match from { Style::Gd => { names::gd_to_cs(&mut s); Ok(emit::cs(&s, class_hint).0) } Style::Cs => { names::cs_to_gd(&mut s); Ok(emit::gd(&s).0) } }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod class_table;
#[cfg(test)]
mod conformance;
#[cfg(test)]
mod csharp_check;

pub fn format(src: &str, style: Style, class_hint: &str) -> Result<String, Diag> {
    let s = parse::parse(src, style)?;
    Ok(match style { Style::Gd => emit::gd(&s).0, Style::Cs => emit::cs(&s, class_hint).0 })
}

/// (class name, file name, source) of the Kiln plugin scripts, for the API reference.
pub fn docs_sources() -> Vec<(String, String, &'static str)> {
    #[cfg_attr(not(feature = "m-engine"), allow(unused_mut))] let mut out = vec![];
    #[cfg(feature = "m-engine")]
    for f in crate::tabs::engine::kit_sources() { let auto = crate::tabs::engine::kit_autoload_for(f.name); out.push((auto.unwrap_or_default(), f.name.to_string(), f.text)); }
    out
}

/// Reference entries made from the project's own tables (event commands).
pub fn docs_generated_entries() -> Vec<docs::Entry> {
    #[cfg(feature = "m-engine")]
    return crate::tabs::engine::event_command_docs();
    #[cfg(not(feature = "m-engine"))]
    Vec::new()
}

#[cfg(test)]
mod convert_probe {
    #[test] #[ignore]
    fn probe_convert_a_real_script_both_ways() {
        let Ok(path) = std::env::var("KILN_CONVERT_FILE") else { return };
        let out = std::env::var("KILN_CONVERT_OUT").unwrap_or_else(|_| "/tmp".into());
        if let Ok(g) = std::env::var("KILN_GLOBALS") { super::names::set_globals(g.split(',').map(String::from).collect()); }
        let text = std::fs::read_to_string(&path).unwrap();
        let style = super::detect(&text);
        let (gd_a, _) = super::compile(&text, style).expect("original does not compile");
        std::fs::write(format!("{out}/a.gd"), &gd_a).unwrap();
        let cs = super::convert(&text, style, "Alec").expect("convert to C#-like failed");
        std::fs::write(format!("{out}/cs.kn"), &cs).unwrap();
        let st2 = super::detect(&cs);
        match super::compile(&cs, st2) { Ok((gd_b, _)) => { std::fs::write(format!("{out}/b.gd"), &gd_b).unwrap(); println!("CONVERT same generated script: {}", gd_a == gd_b); } Err(d) => println!("CONVERT second compile failed at line {}: {}", d.line + 1, d.msg) }
    }
}

#[cfg(test)]
mod convert_probe2 {
    #[test] #[ignore]
    fn probe_gd_to_kn_keeps_autoload_names() {
        let src = "extends Node\nfunc f():\n\tSounds.play_reverb_at(\"x\", Vector3.ZERO, 1.0)\n\tvar s = Sounds.volume\n";
        let kn = super::convert(src, super::Style::Gd, "Probe").expect("convert");
        println!("CONVERTED:\n{kn}");
    }
}

#[cfg(test)]
mod lint_probe {
    #[test] #[ignore]
    fn probe_which_syntax_errors_the_lint_sees() {
        for src in ["extends Node\nfunc _ready():\n\tvar a = [1, 2\n", "extends Node\nfunc _ready(:\n\tpass\n", "extends Node\nfunc _ready():\n\tif true\n\t\tpass\n", "extends Node\nfunc _ready():\n\tvar x = (1 + \n"] {
            let (_, d) = super::parse_lenient(src, super::Style::Gd);
            println!("LINTPROBE {:?} -> {:?}", src.lines().nth(2), d.iter().map(|x| (x.warn, x.msg.clone())).collect::<Vec<_>>());
        }
    }
}

#[cfg(test)]
mod corpus_probe {
    use super::*;
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { if p.file_name().is_some_and(|n| n == ".godot" || n == "addons") { continue; } files(&p, out); } else if p.extension().is_some_and(|x| x == "gd") { out.push(p); } } }
    #[test] #[ignore]
    fn probe_corpus_parse_and_round_trip() {
        let Ok(dirs) = std::env::var("KILN_CORPUS") else { return };
        let mut all = vec![]; for d in dirs.split(':') { files(std::path::Path::new(d), &mut all); } all.sort();
        let (mut ok, mut bad) = (0, 0);
        for p in all {
            let out = p.with_extension("out"); if out.exists() { let o = std::fs::read_to_string(&out).unwrap_or_default(); if !o.starts_with("GDTEST_OK") { continue; } }
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            let (_, errs) = parse_lenient(&src, Style::Gd); let errs: Vec<_> = errs.into_iter().filter(|e| !e.warn).collect();
            if !errs.is_empty() { bad += 1; println!("CORPUS PARSE {} :{} {}", p.display(), errs[0].line + 1, errs[0].msg); continue; }
            let cs = match convert(&src, Style::Gd, "X") { Ok(c) => c, Err(d) => { bad += 1; println!("CORPUS TOCS {} :{} {}", p.display(), d.line + 1, d.msg); continue } };
            let back = match convert(&cs, Style::Cs, "X") { Ok(c) => c, Err(d) => { bad += 1; println!("CORPUS TOGD {} :{} {}", p.display(), d.line + 1, d.msg); continue } };
            let norm = |s: &str| -> String { s.lines().map(|l| l.split('#').next().unwrap_or("").chars().filter(|c| !c.is_whitespace() && *c != '(' && *c != ')').collect::<String>()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n") };
            let (a, b) = (norm(&src), norm(&back));
            if a != b { bad += 1; let la: Vec<&str> = a.lines().collect(); let lb: Vec<&str> = b.lines().collect(); let i = la.iter().zip(lb.iter()).position(|(x, y)| x != y).unwrap_or(la.len().min(lb.len())); println!("CORPUS DIFF {} orig `{}` back `{}`", p.display(), la.get(i).unwrap_or(&""), lb.get(i).unwrap_or(&"")); } else { ok += 1; }
        }
        println!("CORPUS DONE ok {ok} bad {bad}");
    }
}

#[cfg(test)]
mod snippet_probe {
    use super::*;
    #[test] #[ignore]
    fn probe_snippet_round_trip() {
        let Ok(p) = std::env::var("KILN_SNIPPET") else { return };
        let src = std::fs::read_to_string(p).unwrap();
        let cs = convert(&src, Style::Gd, "X"); println!("=== CS\n{}", match &cs { Ok(c) => c.clone(), Err(d) => format!("ERR {}:{}", d.line + 1, d.msg) });
        if let Ok(c) = cs { let back = convert(&c, Style::Cs, "X"); println!("=== BACK\n{}", match back { Ok(c) => c, Err(d) => format!("ERR {}:{}", d.line + 1, d.msg) }); }
    }
}

#[cfg(test)]
mod rewrite_probe {
    use super::*;
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "addons") { continue; } files(&p, out); } else if p.extension().is_some_and(|x| x == "gd") { out.push(p); } } }
    #[test] #[ignore]
    fn probe_rewrite_every_script_through_csharp_like() {
        let Ok(root) = std::env::var("KILN_REWRITE") else { return };
        let root = std::path::PathBuf::from(root); let mut all = vec![]; files(&root, &mut all); all.sort();
        let mut globals = vec![];
        if let Ok(t) = std::fs::read_to_string(root.join("project.godot")) { let mut inside = false; for l in t.lines() { if l.starts_with('[') { inside = l.trim() == "[autoload]"; continue; } if inside { if let Some((n, _)) = l.split_once('=') { globals.push(n.trim().to_string()); } } } }
        for p in &all { if let Ok(t) = std::fs::read_to_string(p) { for l in t.lines() { if let Some(r) = l.trim().strip_prefix("class_name ") { globals.push(r.split_whitespace().next().unwrap_or("").to_string()); } } } }
        names::set_globals(globals); let mut pascal = vec![]; for p in &all { if let Ok(t) = std::fs::read_to_string(p) { pascal.extend(names::scan_pascal_members(&t)); } } names::set_pascal_members(pascal);
        let (mut ok, mut failed) = (0, 0);
        for p in all {
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            let cs = match convert(&src, Style::Gd, "X") { Ok(c) => c, Err(d) => { failed += 1; println!("REWRITE TOCS {} :{} {}", p.display(), d.line + 1, d.msg); continue } };
            match compile(&cs, Style::Cs) { Ok((gd, _)) => { std::fs::write(&p, gd).unwrap(); ok += 1; } Err(d) => { failed += 1; println!("REWRITE TOGD {} :{} {}", p.display(), d.line + 1, d.msg); } }
        }
        println!("REWRITE DONE ok {ok} failed {failed}");
    }
}
