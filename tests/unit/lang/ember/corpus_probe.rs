use super::*;
fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == ".godot" || n == "addons") {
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
fn probe_corpus_parse_and_round_trip() {
    let Ok(dirs) = std::env::var("KILN_CORPUS") else { return };
    let mut all = vec![];
    for d in dirs.split(':') {
        files(std::path::Path::new(d), &mut all);
    }
    all.sort();
    let (mut ok, mut bad) = (0, 0);
    for p in all {
        let out = p.with_extension("out");
        if out.exists() {
            let o = std::fs::read_to_string(&out).unwrap_or_default();
            if !o.starts_with("GDTEST_OK") {
                continue;
            }
        }
        let Ok(src) = std::fs::read_to_string(&p) else { continue };
        let (_, errs) = parse_lenient(&src, Style::Gd);
        let errs: Vec<_> = errs.into_iter().filter(|e| !e.warn).collect();
        if !errs.is_empty() {
            bad += 1;
            println!("CORPUS PARSE {} :{} {}", p.display(), errs[0].line + 1, errs[0].msg);
            continue;
        }
        let cs = match convert(&src, Style::Gd, "X") {
            Ok(c) => c,
            Err(d) => {
                bad += 1;
                println!("CORPUS TOCS {} :{} {}", p.display(), d.line + 1, d.msg);
                continue;
            }
        };
        let back = match convert(&cs, Style::Cs, "X") {
            Ok(c) => c,
            Err(d) => {
                bad += 1;
                println!("CORPUS TOGD {} :{} {}", p.display(), d.line + 1, d.msg);
                continue;
            }
        };
        let norm = |s: &str| -> String {
            s.lines()
                .map(|l| {
                    l.split('#').next().unwrap_or("").chars().filter(|c| !c.is_whitespace() && *c != '(' && *c != ')').collect::<String>()
                })
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let (a, b) = (norm(&src), norm(&back));
        if a != b {
            bad += 1;
            let la: Vec<&str> = a.lines().collect();
            let lb: Vec<&str> = b.lines().collect();
            let i = la.iter().zip(lb.iter()).position(|(x, y)| x != y).unwrap_or(la.len().min(lb.len()));
            println!("CORPUS DIFF {} orig `{}` back `{}`", p.display(), la.get(i).unwrap_or(&""), lb.get(i).unwrap_or(&""));
        } else {
            ok += 1;
        }
    }
    println!("CORPUS DONE ok {ok} bad {bad}");
}
