#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_which_syntax_errors_the_lint_sees() {
    for src in [
        "extends Node\nfunc _ready():\n\tvar a = [1, 2\n",
        "extends Node\nfunc _ready(:\n\tpass\n",
        "extends Node\nfunc _ready():\n\tif true\n\t\tpass\n",
        "extends Node\nfunc _ready():\n\tvar x = (1 + \n",
    ] {
        let (_, d) = super::parse_lenient(src, super::Style::Gd);
        println!("LINTPROBE {:?} -> {:?}", src.lines().nth(2), d.iter().map(|x| (x.warn, x.msg.clone())).collect::<Vec<_>>());
    }
}

#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn probe_false_alarms_on_valid_scripts() {
    let Ok(dirs) = std::env::var("KILN_LINT_DIRS") else { return };
    let db = super::ide::Db::new();
    let (mut files, mut errs, mut warns) = (0, 0, 0);
    let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
    for d in dirs.split(':') {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "gd") {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            files += 1;
            for x in super::ide::lint(&src, super::Style::Gd, &db, &[]) {
                if x.warn {
                    warns += 1;
                } else {
                    errs += 1;
                    println!("FALSEALARM {}:{} {}", p.file_name().unwrap().to_string_lossy(), x.line + 1, x.msg);
                }
                let key: String = x.msg.split('"').enumerate().map(|(i, s)| if i % 2 == 1 { "_" } else { s }).collect();
                *seen.entry(format!("{} {key}", if x.warn { "W" } else { "E" })).or_default() += 1;
            }
        }
    }
    println!("LINTSUM files {files} errors {errs} warnings {warns}");
    for (k, n) in seen {
        println!("LINTKIND {n:4} {k}");
    }
}
