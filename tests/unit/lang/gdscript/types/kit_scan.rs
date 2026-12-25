use super::*;
#[test]
fn real_scripts_have_no_type_errors() {
    let mut bad = vec![];
    // Every script of every game package (godot/addons/<package>/, subfolders included).
    let mut all = vec![];
    let mut todo = vec![std::path::PathBuf::from("godot/addons")];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                todo.push(e.path());
            } else {
                all.push(e.path());
            }
        }
    }
    for p in all {
        if p.extension().and_then(|x| x.to_str()) != Some("gd") {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        let (s, _) = crate::gdscript::parse_lenient(&src, Style::Gd);
        let syms = symbols(&s);
        let db = Db::new();
        for d in check(&s, Style::Gd, &syms, &db) {
            if !d.warn {
                bad.push(format!("{}:{} {}", p.file_name().unwrap().to_string_lossy(), d.line + 1, d.msg));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
