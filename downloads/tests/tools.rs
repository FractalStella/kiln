//! Tests of the programs that Kiln downloads, with a server on this computer.

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::{names, serve, sha256, zip};
use kiln_downloads::get::{Error, Progress, Source};
use kiln_downloads::tools::{BLENDER, Tool, blender, blender_version, butler, checksum, delete, ffmpeg, git, installed, steamcmd};

/// A tool that is a script. `lines` is what it does when Kiln tries it: for Windows, and for Linux.
fn tool(version: &str, lines: [&str; 2]) -> Tool {
    let (program, script) = if cfg!(windows) {
        ("bin/tool.bat", format!("@echo off\r\n{}\r\n", lines[0]))
    } else {
        ("bin/tool", format!("#!/bin/sh\n{}\n", lines[1]))
    };
    let bytes = zip(&[(program, &script), ("bin/big", "never used")]);
    Tool {
        name: "tool".into(),
        version: version.into(),
        source: Source { url: serve(bytes.clone(), false), sha256: Some(sha256(&bytes)), most: 1 << 20 },
        program: program.into(),
        unused: vec!["bin/big".into()],
        trial: Some("--version".into()),
    }
}

const WORKS: [&str; 2] = ["exit /b 0", "exit 0"];
const BROKEN: [&str; 2] = ["exit /b 1", "exit 1"];

fn versions(tools: &Path) -> Vec<String> {
    installed(tools, "tool").into_iter().map(|tool| tool.version).collect()
}

#[test]
fn a_tool_is_downloaded_once() {
    let at = tempfile::tempdir().unwrap();
    let one = tool("1", WORKS);
    assert_eq!((one.installed(at.path()), installed(at.path(), "tool")), (None, vec![]));
    let progress = Progress::default();
    let program = one.install(at.path(), &progress).unwrap();
    assert!(program.is_file() && program.starts_with(at.path().join("tool").join("1")) && progress.is_unpacking());
    assert_eq!(names(program.parent().unwrap()).len(), 1, "without what is never used");
    assert!(installed(at.path(), "tool")[0].size >= fs::metadata(&program).unwrap().len());

    let mut gone = one.clone();
    gone.source.url = "http://127.0.0.1:1/".into();
    assert_eq!(gone.install(at.path(), &Progress::default()), Ok(program), "it is there, so nothing is downloaded");
}

#[test]
fn versions_stand_side_by_side_until_the_new_one_works() {
    let at = tempfile::tempdir().unwrap();
    let progress = Progress::default();
    for version in ["1", "2", "3"] {
        tool(version, WORKS).install(at.path(), &progress).unwrap();
    }
    let broken = tool("4", BROKEN);
    let Err(Error::Failed(why)) = broken.install(at.path(), &progress) else { panic!("it does not work") };
    assert!(why.contains("tool 4 does not start"), "{why}");
    broken.delete_others(at.path(), &[]);
    assert_eq!((versions(at.path()), names(&at.path().join("tool"))), (vec!["1".into(), "2".into(), "3".into()], versions(at.path())));

    tool("3", WORKS).delete_others(at.path(), &["1".into()]);
    assert_eq!(versions(at.path()), ["1", "3"], "one is kept by the user");
    delete(at.path(), "tool", "1").unwrap();
    assert_eq!(names(&at.path().join("tool")), ["3"]);
}

#[test]
fn what_kiln_did_not_download_is_never_touched() {
    let at = tempfile::tempdir().unwrap();
    // The user chose a folder where they have a "tool" folder of their own.
    for theirs in ["my game", "2"] {
        fs::create_dir_all(at.path().join("tool").join(theirs)).unwrap();
        fs::write(at.path().join("tool").join(theirs).join("work.txt"), "theirs").unwrap();
    }
    let progress = Progress::default();
    let one = tool("1", WORKS);
    one.install(at.path(), &progress).unwrap();
    assert!(tool("2", WORKS).install(at.path(), &progress).is_err(), "the place is taken");
    one.delete_others(at.path(), &[]);
    for wrong in ["my game", "2", "..", ""] {
        assert!(delete(at.path(), "tool", wrong).is_err(), "{wrong:?}");
    }
    assert_eq!((versions(at.path()), names(&at.path().join("tool"))), (vec!["1".into()], vec!["1".into(), "2".into(), "my game".into()]));
    assert!(at.path().join("tool/my game/work.txt").exists() && at.path().join("tool/2/work.txt").exists());
}

#[test]
fn a_program_that_never_answers_can_be_stopped() {
    let at = tempfile::tempdir().unwrap();
    let progress = Arc::new(Progress::default());
    let window = progress.clone();
    thread::spawn(move || {
        while !window.is_unpacking() {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(500));
        window.stop();
    });
    let silent = tool("1", ["ping -n 60 127.0.0.1 >nul", "exec sleep 60"]);
    assert_eq!(silent.install(at.path(), &progress), Err(Error::Stopped));
    assert_eq!(versions(at.path()), Vec::<String>::new());
}

#[test]
fn a_version_of_blender_is_checked_before_it_is_an_address() {
    assert_eq!(blender_version(BLENDER), Ok(blender()));
    for wrong in ["", "5", "5.2", "5.2.5.1", "../..", "5.2.x", "5.2./", "5..2", "5.2.5\n"] {
        assert!(matches!(blender_version(wrong), Err(Error::Failed(why)) if why.contains("is not a version")), "{wrong:?}");
    }
    let list = "aa  blender-5.1.0-linux-x64.tar.xz\nbb *blender-5.1.0-windows-x64.zip\r\n";
    assert_eq!(checksum(list, "blender-5.1.0-linux-x64.tar.xz").as_deref(), Some("aa"));
    assert_eq!(checksum(list, "blender-5.1.0-windows-x64.zip").as_deref(), Some("bb"));
    assert_eq!(checksum(list, "blender-5.1.0-macos-x64.dmg"), None);
}

/// Takes the real files from their servers, so it only runs by hand: `cargo test -p kiln_downloads -- --ignored`.
#[test]
#[ignore = "downloads about 700 MB"]
fn every_real_tool_can_be_installed() {
    let at = tempfile::tempdir().unwrap();
    for tool in [git(), ffmpeg(), Some(butler()), Some(steamcmd()), Some(blender())].into_iter().flatten() {
        let program = tool.install(at.path(), &Progress::default()).unwrap_or_else(|e| panic!("{}: {e}", tool.name));
        assert!(program.is_file(), "{}", tool.name);
    }
    assert!(blender_version("4.2.0").unwrap().source.sha256.is_some_and(|sha256| sha256.len() == 64));
}
