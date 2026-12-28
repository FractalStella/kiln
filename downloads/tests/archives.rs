//! Tests of unpacking, and of putting something new in the place of something old.

mod common;

use std::fs;
use std::io::Write;

use common::{gzip, names, tar, zip};
use kiln_downloads::get::{Error, Progress};
use kiln_downloads::place::{delete_old, put_in_place};
use kiln_downloads::unpack::unpack;

#[test]
fn every_kind_of_archive_is_unpacked() {
    let folder = tempfile::tempdir().unwrap();
    let mut xz = lzma_rust2::XzWriter::new(vec![], lzma_rust2::XzOptions::with_preset(1)).unwrap();
    xz.write_all(&tar("bin/tool", "hi")).unwrap();
    let archives = [zip(&[("bin/tool", "hi")]), gzip(&tar("bin/tool", "hi")), xz.finish().unwrap()];
    for (n, bytes) in archives.iter().enumerate() {
        let (archive, into) = (folder.path().join(format!("{n}")), folder.path().join(format!("{n}-out")));
        fs::write(&archive, bytes).unwrap();
        unpack(&archive, &into, &Progress::default()).unwrap_or_else(|e| panic!("archive {n}: {e}"));
        assert_eq!(fs::read_to_string(into.join("bin/tool")).unwrap(), "hi");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(into.join("bin/tool")).unwrap().permissions().mode() & 0o111, 0o111, "archive {n} can run");
        }
    }
}

#[test]
fn an_archive_never_writes_outside_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let archives = [zip(&[("../out.txt", "hi")]), gzip(&tar("../out.txt", "hi")), b"not an archive".to_vec(), vec![]];
    for (n, bytes) in archives.iter().enumerate() {
        let archive = folder.path().join("archive");
        fs::write(&archive, bytes).unwrap();
        assert!(unpack(&archive, &folder.path().join("into"), &Progress::default()).is_err(), "archive {n}");
        assert!(!folder.path().join("out.txt").exists());
    }
}

#[test]
fn unpacking_can_be_stopped() {
    let folder = tempfile::tempdir().unwrap();
    let progress = Progress::default();
    progress.stop();
    for bytes in [zip(&[("a", "hi")]), gzip(&tar("a", "hi"))] {
        let archive = folder.path().join("archive");
        fs::write(&archive, bytes).unwrap();
        assert_eq!(unpack(&archive, &folder.path().join("into"), &progress), Err(Error::Stopped));
    }
}

#[test]
fn a_new_file_or_folder_takes_the_place_of_the_old_one() {
    let at = tempfile::tempdir().unwrap();
    let [new, target] = ["new", "target"].map(|name| at.path().join(name));
    for text in ["first", "second"] {
        fs::write(&new, text).unwrap();
        put_in_place(&new, &target).unwrap();
        assert_eq!((fs::read_to_string(&target).unwrap().as_str(), names(at.path())), (text, vec!["target".into()]));
    }
    let [new, target] = ["new folder", "folder"].map(|name| at.path().join(name));
    for file in ["a", "b"] {
        fs::create_dir(&new).unwrap();
        fs::write(new.join(file), "").unwrap();
        put_in_place(&new, &target).unwrap();
        assert_eq!(names(&target), [file]);
    }
    assert!(put_in_place(&new, &target).is_err(), "there is no new one");
    assert_eq!(names(&target), ["b"], "so the old one stays");
    delete_old(&target);
    assert_eq!(names(at.path()), ["folder", "target"]);
}

#[test]
fn a_program_that_runs_can_be_replaced() {
    let at = tempfile::tempdir().unwrap();
    let [new, target] = ["new.exe", "target.exe"].map(|name| at.path().join(name));
    let (sleep, args): (&str, &[&str]) =
        if cfg!(windows) { (r"C:\Windows\System32\PING.EXE", &["-n", "30", "127.0.0.1"]) } else { ("/bin/sleep", &["30"]) };
    fs::copy(sleep, &target).unwrap();
    fs::write(&new, "the new one").unwrap();
    let mut running = std::process::Command::new(&target).args(args).stdout(std::process::Stdio::null()).spawn().unwrap();
    let placed = put_in_place(&new, &target);
    running.kill().unwrap();
    running.wait().unwrap();
    placed.unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "the new one");
    delete_old(&target);
    assert_eq!(names(at.path()), ["target.exe"]);
}
