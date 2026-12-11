use super::*;
fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "addons") {
                continue;
            }
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "gd") {
            out.push(p);
        }
    }
}
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_rewrite_every_script_through_csharp_like() {
    let Ok(root) = std::env::var("KILN_REWRITE") else { return };
    let root = std::path::PathBuf::from(root);
    let mut all = vec![];
    files(&root, &mut all);
    all.sort();
    let mut globals = vec![];
    if let Ok(t) = std::fs::read_to_string(root.join("project.godot")) {
        let mut inside = false;
        for l in t.lines() {
            if l.starts_with('[') {
                inside = l.trim() == "[autoload]";
                continue;
            }
            if inside {
                if let Some((n, _)) = l.split_once('=') {
                    globals.push(n.trim().to_string());
                }
            }
        }
    }
    for p in &all {
        if let Ok(t) = std::fs::read_to_string(p) {
            for l in t.lines() {
                if let Some(r) = l.trim().strip_prefix("class_name ") {
                    globals.push(r.split_whitespace().next().unwrap_or("").to_string());
                }
            }
        }
    }
    names::set_globals(globals);
    let mut pascal = vec![];
    for p in &all {
        if let Ok(t) = std::fs::read_to_string(p) {
            pascal.extend(names::scan_pascal_members(&t));
        }
    }
    names::set_pascal_members(pascal);
    let (mut ok, mut failed) = (0, 0);
    for p in all {
        let Ok(src) = std::fs::read_to_string(&p) else { continue };
        let cs = match convert(&src, Style::Gd, "X") {
            Ok(c) => c,
            Err(d) => {
                failed += 1;
                println!("REWRITE TOCS {} :{} {}", p.display(), d.line + 1, d.msg);
                continue;
            }
        };
        match compile(&cs, Style::Cs) {
            Ok((gd, _)) => {
                std::fs::write(&p, gd).unwrap();
                ok += 1;
            }
            Err(d) => {
                failed += 1;
                println!("REWRITE TOGD {} :{} {}", p.display(), d.line + 1, d.msg);
            }
        }
    }
    println!("REWRITE DONE ok {ok} failed {failed}");
}
