use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use kiln_system::programs::*;

/// A command line, as `sh` runs it on Linux and `cmd` on Windows.
fn shell(linux: &str, windows: &str) -> Command {
    let mut command = quiet_command(if cfg!(windows) { "cmd" } else { "sh" });
    #[cfg(windows)] // `cmd` does not read quotes the way other programs do.
    std::os::windows::process::CommandExt::raw_arg(&mut command, format!("/C {windows}"));
    #[cfg(unix)]
    command.args(["-c", linux]);
    let _ = (linux, windows);
    command
}

/// Runs a command line: the lines it wrote, and whether it worked.
fn told(linux: &str, windows: &str) -> (Vec<String>, std::io::Result<()>) {
    let mut lines = vec![];
    let result = run(&mut shell(linux, windows), |line| lines.push(line));
    (lines, result)
}

#[test]
fn every_line_is_passed_on_from_both_outputs() {
    let (mut lines, result) = told("echo one; echo two >&2; echo three", "echo one& echo two>&2& echo three");
    result.unwrap();
    lines.sort();
    assert_eq!(lines, ["one", "three", "two"]);
}

#[cfg(unix)]
#[test]
fn lines_can_be_in_any_encoding_and_without_an_ending() {
    assert_eq!(told("printf 'one\\n\\377two\\r\\n\\nthree'", "").0, ["one", "\u{fffd}two", "", "three"]);
    assert_eq!(told("printf '1%%\\r50%%\\r100%%\\n'", "").0, ["1%", "50%", "100%"], "a line that is written over");
}

#[test]
fn a_program_that_fails_is_an_error_after_its_lines() {
    let (lines, result) = told("echo oops; exit 3", "echo oops& exit 3");
    assert_eq!(lines, ["oops"]);
    let error = result.unwrap_err().to_string();
    assert!(error.contains(if cfg!(windows) { "cmd" } else { "sh" }) && error.contains('3'), "{error}");
    let status = run_to_end(&mut shell("exit 3", "exit 3"), |_| {}).unwrap();
    assert_eq!(status.code(), Some(3));
}

#[test]
fn a_program_that_does_not_exist_is_an_error_that_names_it() {
    let error = run_to_end(&mut quiet_command("no-such-program"), |_| {}).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(error.to_string().contains("no-such-program"));
}

#[test]
fn a_program_that_reads_gets_nothing_instead_of_waiting() {
    let (lines, _) = told("read answer; echo end", "set /p answer=& echo end");
    assert_eq!(lines, ["end"]);
}

#[test]
fn a_run_does_not_wait_for_a_program_left_behind() {
    let start = Instant::now();
    let (lines, result) = told("sleep 20 & echo done", "start /b ping -n 20 127.0.0.1 & echo done");
    result.unwrap();
    assert!(lines.iter().any(|line| line.trim() == "done"), "{lines:?}");
    // One that goes on writing is not followed forever.
    #[cfg(unix)]
    assert!(told("(for i in $(seq 200); do echo more; sleep 0.05; done) & echo done", "").0.contains(&"done".into()));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_program_is_stopped_with_what_it_started() {
    let mut command = shell("echo on; sleep 30; echo end", "echo on& ping -n 30 127.0.0.1");
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut program = command.stdout(Stdio::piped()).spawn().unwrap();
    let mut output = program.stdout.take().unwrap();
    output.read_exact(&mut [0; 2]).unwrap(); // It runs now.
    let start = Instant::now();
    end_with_children(&mut program);
    // The output closes once every program that writes to it is gone.
    output.read_to_end(&mut vec![]).unwrap();
    assert!(start.elapsed() < Duration::from_secs(10));
    end_with_children(&mut program); // Nothing is left to stop.
}

/// The program and the arguments that open `my file.rs` at line 7.
fn editor(typed: &str) -> (String, Vec<String>) {
    let command = editor_command(typed, Path::new("my file.rs"), 7).unwrap();
    let text = |part: &std::ffi::OsStr| part.to_string_lossy().into_owned();
    (text(command.get_program()), command.get_args().map(text).collect())
}

#[test]
fn the_file_and_line_go_where_the_editor_wants_them() {
    for (typed, args) in [
        ("no-editor", &["my file.rs"][..]),
        ("  no-editor   --wait ", &["--wait", "my file.rs"]),
        ("no-editor --goto {file}:{line}", &["--goto", "my file.rs:7"]),
        ("no-editor --line {line} \"{file}\"", &["--line", "7", "my file.rs"]),
        ("no-editor --title \"two words\" {file}", &["--title", "two words", "my file.rs"]),
    ] {
        assert_eq!(editor(typed), ("no-editor".into(), args.iter().map(|arg| arg.to_string()).collect()), "{typed}");
    }
    assert!(editor_command("  ", Path::new("a"), 1).is_err());
}

#[test]
fn an_editor_with_spaces_in_its_path_stands_in_quotes_or_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("my editor.exe");
    fs::write(&path, "").unwrap();
    let path = path.to_str().unwrap();
    assert_eq!(editor(path), (path.into(), vec!["my file.rs".into()]));
    assert_eq!(editor(&format!("\"{path}\" -n")), (path.into(), vec!["-n".into(), "my file.rs".into()]));
    assert_eq!(editor(r#""C:\No Editor\e.exe" {file}"#).0, r"C:\No Editor\e.exe");
}

#[test]
fn an_editor_starts_on_its_file() {
    // A program that makes a folder stands in for the editor. On Windows it is a `.cmd` file, named without its ending.
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("made by it");
    fs::write(folder.path().join("my editor.cmd"), "@mkdir %1\r\n").unwrap();
    let editor = if cfg!(windows) { format!("\"{}\"", folder.path().join("my editor").display()) } else { "mkdir".into() };
    open_in_editor(&editor, &file, 1).unwrap();
    let start = Instant::now();
    while !file.exists() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(file.exists());
    assert!(open_in_editor("no-such-editor", &file, 1).unwrap_err().to_string().contains("no-such-editor"));
}
