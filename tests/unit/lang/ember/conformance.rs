use super::{
    Style,
    class_table::db_from_json,
    ide::Db,
    lint::{LintOptions, lint_with},
    warnings::{Code, Level, Levels},
};
use std::path::{Path, PathBuf};

const CLASS_TABLE: &str = include_str!("../../../data/godot_lint/classes.json");

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    line: u32,
    code: String,
    message: String,
}

fn expected_findings(expected_output: &str) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    for line in expected_output.lines() {
        let Some(rest) = line.strip_prefix("~~ WARNING at line ") else { continue };
        let Some((number, tail)) = rest.split_once(": (") else { continue };
        let Some((code, message)) = tail.split_once(") ") else { continue };
        if Code::from_name(code).is_none() {
            continue;
        }
        let Ok(line_number) = number.parse::<u32>() else { continue };
        findings.push(Finding { line: line_number, code: code.to_string(), message: message.to_string() });
    }
    findings.sort();
    findings.dedup();
    findings
}

fn kiln_findings(source: &str, db: &Db, file: &str) -> Vec<Finding> {
    let options: LintOptions = LintOptions { levels: Levels::all(Level::Warn), resource_path: Some(format!("res://{file}")), style_hints: false };
    let mut findings: Vec<Finding> = lint_with(source, Style::Gd, db, &[], &options)
        .into_iter()
        .filter(|diagnostic| !matches!(diagnostic.code, Some(Code::UntypedDeclaration | Code::InferredDeclaration)))
        .filter_map(|diagnostic| {
            diagnostic.code.map(|code| Finding { line: diagnostic.line + 1, code: code.name().to_string(), message: diagnostic.msg })
        })
        .collect();
    findings.sort();
    findings.dedup();
    findings
}

fn describe(finding: &Finding) -> String {
    format!("line {} {} {}", finding.line, finding.code, finding.message)
}

fn differences(expected: &[Finding], actual: &[Finding]) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    for want in expected {
        match actual.iter().find(|have| have.line == want.line && have.code == want.code) {
            None => problems.push(format!("missing: {}", describe(want))),
            Some(have) if have.message != want.message => {
                problems.push(format!("wording: expected [{}] got [{}]", describe(want), describe(have)))
            }
            Some(_) => {}
        }
    }
    for have in actual {
        if !expected.iter().any(|want| want.line == have.line && want.code == have.code) {
            problems.push(format!("extra: {}", describe(have)));
        }
    }
    problems
}

fn fixture_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/godot_lint")
}

fn compare_folder(folder: &Path, db: &Db) -> Vec<(String, Vec<String>)> {
    let mut scripts: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "gd"))
        .collect();
    scripts.sort();
    let mut results: Vec<(String, Vec<String>)> = Vec::new();
    for script in scripts {
        let expected_path: PathBuf = script.with_extension("out");
        let Ok(expected_output) = std::fs::read_to_string(&expected_path) else { continue };
        let source: String = std::fs::read_to_string(&script).unwrap();
        let problems: Vec<String> = differences(&expected_findings(&expected_output), &kiln_findings(&source, db, "script.gd"));
        results.push((script.file_name().unwrap().to_string_lossy().into_owned(), problems));
    }
    results
}

const KNOWN_DIFFERENCES: [(&str, &str); 0] = [];

#[test]
fn kiln_reports_what_godot_reports_on_godots_own_warning_scripts() {
    let db: Db = db_from_json(CLASS_TABLE);
    let results: Vec<(String, Vec<String>)> = compare_folder(&fixture_folder(), &db);
    assert!(results.len() >= 15, "only {} fixtures found", results.len());
    let mut unexpected: Vec<String> = Vec::new();
    for (script, problems) in &results {
        let allowed: bool = KNOWN_DIFFERENCES.iter().any(|(name, _)| name == script);
        if !problems.is_empty() && !allowed {
            unexpected.push(format!("{script}:\n    {}", problems.join("\n    ")));
        }
        if problems.is_empty() && allowed {
            unexpected.push(format!("{script}: now matches Godot, remove it from KNOWN_DIFFERENCES"));
        }
    }
    assert!(unexpected.is_empty(), "\n{}", unexpected.join("\n"));
}

#[test]
fn the_comparison_notices_missing_extra_and_reworded_findings() {
    let expected: Vec<Finding> = vec![
        Finding { line: 2, code: "UNUSED_VARIABLE".into(), message: "a".into() },
        Finding { line: 4, code: "UNREACHABLE_CODE".into(), message: "b".into() },
    ];
    let actual: Vec<Finding> = vec![
        Finding { line: 2, code: "UNUSED_VARIABLE".into(), message: "changed".into() },
        Finding { line: 9, code: "UNUSED_VARIABLE".into(), message: "c".into() },
    ];
    let problems: Vec<String> = differences(&expected, &actual);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(
        problems.iter().any(|problem| problem.starts_with("wording"))
            && problems.iter().any(|problem| problem.starts_with("missing"))
            && problems.iter().any(|problem| problem.starts_with("extra"))
    );
    assert!(differences(&expected, &expected).is_empty());
}

#[test]
fn expected_output_parsing_keeps_only_implemented_codes() {
    let output: &str = "GDTEST_OK\n~~ WARNING at line 2: (UNUSED_VARIABLE) The local variable \"a\" is declared but never used in the block. If this is intended, prefix it with an underscore: \"_a\".\n~~ WARNING at line 3: (CONFUSABLE_IDENTIFIER) something else\n>> ERROR at line 4: ignored\n";
    let findings: Vec<Finding> = expected_findings(output);
    assert_eq!(findings.len(), 1);
    assert_eq!((findings[0].line, findings[0].code.as_str()), (2, "UNUSED_VARIABLE"));
}

fn collect_scripts(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            collect_scripts(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "gd") && !path.to_string_lossy().contains(".notest.") {
            found.push(path);
        }
    }
}

fn error_lines(source: &str, db: &Db) -> Vec<(u32, String)> {
    let options: LintOptions = LintOptions { levels: Levels::all(Level::Warn), resource_path: None, style_hints: false };
    lint_with(source, Style::Gd, db, &[], &options)
        .into_iter()
        .filter(|diagnostic| !diagnostic.warn && diagnostic.code.is_none())
        .map(|diagnostic| (diagnostic.line + 1, diagnostic.msg))
        .collect()
}

fn expected_error_lines(expected_output: &str) -> Vec<u32> {
    expected_output
        .lines()
        .filter_map(|line| {
            line.strip_prefix(">> ERROR at line ")
                .or_else(|| line.strip_prefix("~~ ERROR at line "))
                .and_then(|rest| rest.split(':').next())
                .and_then(|number| number.parse::<u32>().ok())
        })
        .collect()
}

#[test]
#[ignore]
fn kiln_against_the_whole_godot_gdscript_test_suite() {
    let root: PathBuf = std::env::var("KILN_GODOT_SRC")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Projects/kiln-godot-src"));
    let db: Db = db_from_json(CLASS_TABLE);
    let mut scripts: Vec<PathBuf> = Vec::new();
    collect_scripts(&root.join("modules/gdscript/tests/scripts"), &mut scripts);
    scripts.sort();
    let (mut valid_scripts, mut false_error_scripts, mut warning_scripts, mut warning_differences): (usize, usize, usize, usize) =
        (0, 0, 0, 0);
    let (mut error_scripts, mut errors_found): (usize, usize) = (0, 0);
    let mut false_errors: Vec<String> = Vec::new();
    let mut warning_problems: Vec<String> = Vec::new();
    for script in &scripts {
        let Ok(expected_output) = std::fs::read_to_string(script.with_extension("out")) else { continue };
        let Ok(source) = std::fs::read_to_string(script) else { continue };
        let name: String = script.strip_prefix(&root).unwrap_or(script).to_string_lossy().into_owned();
        let expects_ok: bool = expected_output.lines().next().is_some_and(|first| first.starts_with("GDTEST_OK"));
        let mut kiln_errors: Vec<(u32, String)> = error_lines(&source, &db);
        kiln_errors.sort();
        if expects_ok {
            valid_scripts += 1;
            if !kiln_errors.is_empty() {
                false_error_scripts += 1;
                false_errors.push(format!("{name}: line {} {}", kiln_errors[0].0, kiln_errors[0].1));
            }
            let expected: Vec<Finding> = expected_findings(&expected_output);
            let problems: Vec<String> = differences(&expected, &kiln_findings(&source, &db, &script.file_name().unwrap_or_default().to_string_lossy()));
            if !expected.is_empty() || !problems.is_empty() {
                warning_scripts += 1;
            }
            if !problems.is_empty() {
                warning_differences += 1;
                warning_problems.push(format!("{name}:\n    {}", problems.join("\n    ")));
            }
        } else {
            let wanted: Vec<u32> = expected_error_lines(&expected_output);
            if !wanted.is_empty() {
                error_scripts += 1;
                if wanted.iter().any(|line| kiln_errors.iter().any(|(found, _)| found == line)) {
                    errors_found += 1;
                } else {
                    let first = expected_output
                        .lines()
                        .find(|l| l.contains("ERROR at line"))
                        .unwrap_or_default();
                    println!("MISSED {} {first}", name.rsplit('/').next().unwrap_or(""));
                }
            }
        }
    }
    println!("--- valid scripts: {valid_scripts}, with an error from Kiln: {false_error_scripts}");
    for line in false_errors.iter().take(60) {
        println!("FALSE ERROR {line}");
    }
    println!("--- scripts with warnings expected or reported: {warning_scripts}, differing: {warning_differences}");
    for problem in warning_problems.iter().take(40) {
        println!("WARNING DIFF {problem}");
    }
    println!("--- scripts where Godot reports an error: {error_scripts}, Kiln reports one on the same line: {errors_found}");
}

#[test]
#[ignore]
fn probe_first_parse_error() {
    let Ok(root) = std::env::var("KILN_GODOT_SRC") else { return };
    let base = PathBuf::from(root).join("modules/gdscript/tests/scripts");
    for name in [
        "analyzer/features/lambda_cyclic_ref_body",
        "parser/features/annotations",
        "parser/features/continuation_lines_comments.bin",
        "parser/features/if_after_lambda",
        "parser/features/match",
        "parser/features/match_array",
        "parser/features/match_dictionary",
        "parser/features/multiline_if",
        "parser/features/super",
    ] {
        let Ok(source) = std::fs::read_to_string(base.join(format!("{name}.gd"))) else { continue };
        match crate::ember::parse(&source, Style::Gd) {
            Ok(_) => println!("PROBE ok {name}"),
            Err(d) => {
                let tokens = crate::ember::lex::lex(&source, Style::Gd).unwrap_or_default();
                let near: Vec<String> = tokens
                    .iter()
                    .filter(|t| t.line + 3 >= d.line && t.line <= d.line)
                    .map(|t| format!("{:?}", t.t))
                    .collect();
                println!("PROBE {name} line {} col {} {} :: {}", d.line + 1, d.col, d.msg, near.join(" "));
            }
        }
    }
}
