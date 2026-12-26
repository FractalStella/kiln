use super::*;
use std::sync::Mutex;

#[cfg(unix)]
fn told(script: &str) -> (Vec<String>, anyhow::Result<()>) {
    let lines = Mutex::new(vec![]);
    let result = run(Command::new("sh").args(["-c", script]), &|line| lines.lock().unwrap().push(line));
    (lines.into_inner().unwrap(), result)
}

#[cfg(unix)]
#[test]
fn a_run_passes_on_every_line_and_how_it_ended() {
    let (lines, result) = told("printf 'one\\n\\377two\\r\\nthree'");
    assert!(result.is_ok());
    assert_eq!(lines, ["one", "\u{fffd}two", "three"]);
    assert!(told("exit 3").1.is_err());
}

#[cfg(unix)]
#[test]
fn a_run_ends_with_its_program_and_not_with_what_that_left_behind() {
    let start = std::time::Instant::now();
    let (lines, result) = told("sleep 20 & echo done");
    assert!(result.is_ok() && lines == ["done"]);
    let (lines, _) = told("(for i in $(seq 200); do echo more; sleep 0.05; done) & echo done");
    assert!(lines.contains(&"done".to_string()));
    assert!(start.elapsed().as_secs() < 8);
}
