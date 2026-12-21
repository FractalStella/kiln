use super::Style;
use crate::lint_worker::LintWorker;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

fn scripts_in(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            scripts_in(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "gd")
            && !path.to_string_lossy().contains(".notest.")
            && path.with_extension("out").exists()
        {
            found.push(path);
        }
    }
}

fn all_scripts(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            all_scripts(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "gd") {
            found.push(path);
        }
    }
}

fn errors_of(worker: &mut LintWorker, source: &str, resource: &str) -> Vec<String> {
    let answer: Value = worker.call("validate", json!([source, resource]), Duration::from_secs(20)).unwrap_or(Value::Null);
    answer
        .as_array()
        .map(|entries| {
            entries
                .iter()
                .filter(|entry| entry["kind"] == "error" && (entry["path"] == resource || entry["path"] == ""))
                .map(|entry| format!("line {}: {}", entry["line"], entry["message"].as_str().unwrap_or("")))
                .collect()
        })
        .unwrap_or_default()
}

fn class_hint(path: &Path) -> String {
    let stem: String = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    super::names::to_pascal(&stem.replace(['.', '-'], "_"))
}

#[test]
#[ignore = "needs a Godot project to lint: set KILN_LINT_PROJECT"]
fn csharp_style_round_trips_godots_valid_scripts_without_new_errors() {
    let (Some(engine), Ok(project)) = (crate::platform::engine::binary(), std::env::var("KILN_LINT_PROJECT")) else { return };
    let project: PathBuf = PathBuf::from(project);
    let mut scripts: Vec<PathBuf> = Vec::new();
    scripts_in(&project, &mut scripts);
    scripts.sort();
    let mut worker: LintWorker = LintWorker::start(&engine, &project).expect("worker");
    let (mut classes, mut pascal): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut every_script: Vec<PathBuf> = Vec::new();
    all_scripts(&project, &mut every_script);
    for script in &every_script {
        let Ok(text) = std::fs::read_to_string(script) else { continue };
        pascal.extend(super::names::scan_pascal_members(&text));
        for line in text.lines().take(12) {
            if let Some(name) = line.trim().strip_prefix("class_name ") {
                classes.push(name.split_whitespace().next().unwrap_or("").trim_end_matches(',').to_string());
            }
        }
    }
    super::names::set_globals(classes);
    super::names::set_pascal_members(pascal);
    let (mut valid, mut not_converted, mut not_compiled, mut broken, mut fine) = (0, 0, 0, 0, 0);
    for script in &scripts {
        let expected: String = std::fs::read_to_string(script.with_extension("out")).unwrap_or_default();
        if !expected.starts_with("GDTEST_OK") {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(script) else { continue };
        let resource: String = format!("res://{}", script.strip_prefix(&project).unwrap().to_string_lossy());
        valid += 1;
        let name: String = script.strip_prefix(&project).unwrap().to_string_lossy().into_owned();
        let Ok(csharp) = super::convert(&source, Style::Gd, &class_hint(script)) else {
            not_converted += 1;
            println!("NOT CONVERTED {name}");
            continue;
        };
        let Ok((back, _)) = super::compile(&csharp, Style::Cs) else {
            not_compiled += 1;
            println!("NOT COMPILED {name}");
            continue;
        };
        let message = |e: &String| e.split_once(": ").map(|m| m.1.to_string()).unwrap_or_default();
        let before: Vec<String> = errors_of(&mut worker, &source, &resource).iter().map(message).collect();
        let new_errors: Vec<String> =
            errors_of(&mut worker, &back, &resource).into_iter().filter(|e| !before.contains(&message(e))).collect();
        if new_errors.is_empty() {
            fine += 1;
        } else {
            broken += 1;
            println!("BROKEN {name}: {}", new_errors[0]);
        }
    }
    println!(
        "--- valid scripts: {valid}, round trip fine: {fine}, could not convert: {not_converted}, could not compile back: {not_compiled}, engine reports an error afterwards: {broken}"
    );
    assert_eq!(fine, valid, "every valid script survives the C#-style round trip");
}

#[test]
fn a_call_on_a_project_class_survives_the_round_trip_when_another_script_declares_a_class_with_the_pascal_name() {
    let mut pascal: Vec<String> = super::names::pascal_members();
    pascal.push("ProbeCheckName".to_string());
    super::names::set_pascal_members(pascal);
    let mut globals: Vec<String> = super::names::globals();
    globals.push("ProbeUtils".to_string());
    super::names::set_globals(globals);
    let other = std::thread::spawn(|| {
        super::names::set_pascal_members(vec![]);
        super::names::set_globals(vec![]);
    });
    other.join().unwrap();
    let gd: &str = "func test():\n\tProbeUtils.probe_check_name(true)\n";
    let cs: String = super::convert(gd, Style::Gd, "Probe").unwrap();
    let back: (String, Vec<u32>) = super::compile(&cs, Style::Cs).unwrap();
    assert!(back.0.contains("ProbeUtils.probe_check_name(true)"), "{}", back.0);
}
