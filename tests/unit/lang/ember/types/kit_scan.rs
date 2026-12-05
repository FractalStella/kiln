use super::*;
#[test]
fn real_scripts_have_no_type_errors() {
    let mut bad = vec![];
    for e in std::fs::read_dir("engine/kit").unwrap().flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("gd") {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        let (s, _) = crate::ember::parse_lenient(&src, Style::Gd);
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
