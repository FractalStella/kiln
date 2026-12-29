//! What the program does around its window: arguments, the place of the window, crash reports, the picture.
use egui::{Vec2, pos2, vec2};
use kiln_program::arguments::Arguments;
use kiln_program::crash;
use kiln_program::icon::icon;
use kiln_program::place::Place;
use std::ffi::OsString;
use std::path::PathBuf;

fn place(json: &str) -> (Vec2, Option<egui::Pos2>) {
    serde_json::from_str::<Place>(json).unwrap().fitted()
}

#[test]
fn arguments_name_files_a_module_and_a_folder() {
    let read = |words: &[&str]| Arguments::read(words.iter().map(OsString::from));
    let all = read(&["a b.kdraw", "--module", "gallery", "--from-the-future", "--folder", "/tmp/k", "c.png"]);
    let files = vec![PathBuf::from("a b.kdraw"), "c.png".into()];
    assert_eq!(all, Arguments { files, module: Some("gallery".into()), folder: Some("/tmp/k".into()) });
    assert_eq!(read(&["--module"]), Arguments::default(), "with nothing after it");
}

#[test]
fn the_window_opens_where_it_was_and_always_on_the_screen() {
    assert_eq!(place("{}"), (vec2(1600.0, 900.0), None));
    let screen = r#""screen": [1920, 1080]"#;
    let same = place(&format!(r#"{{"size": [1000, 700], "at": [-900, 40], {screen}}}"#));
    assert_eq!(same, (vec2(1000.0, 700.0), Some(pos2(-840.0, 40.0))), "160 points of the title stay in reach");
    let small = place(r#"{"size": [3000, 2000], "at": [50, 1500], "screen": [1366, 768]}"#);
    assert_eq!(small, (vec2(1366.0, 768.0), Some(pos2(50.0, 688.0))), "it was on a larger screen");
    assert_eq!(place(r#"{"size": [10, 10], "at": [0, -300]}"#), (vec2(640.0, 400.0), Some(pos2(0.0, 0.0))));
}

#[test]
fn only_the_newest_crash_reports_stay() {
    let folder = tempfile::tempdir().unwrap();
    let old = folder.path().join("crash-1000-00.txt");
    std::fs::write(&old, "old").unwrap();
    let last = (0..25).fold(old.clone(), |_, n| crash::write(folder.path(), &format!("report {n}")).unwrap());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 20);
    assert!(!old.exists());
    assert_eq!(std::fs::read_to_string(last).unwrap(), "report 24");
}

#[test]
fn a_beta_has_a_blue_picture() {
    let sum = |is_beta: bool| {
        let icon = icon(is_beta).unwrap();
        assert_eq!((icon.width, icon.height, icon.rgba.len()), (256, 256, 256 * 256 * 4));
        icon.rgba.chunks(4).fold([0u64; 2], |[red, blue], pixel| [red + u64::from(pixel[0]), blue + u64::from(pixel[2])])
    };
    let (kiln, beta) = (sum(false), sum(true));
    assert!(kiln[0] > kiln[1] && beta[1] > beta[0], "{kiln:?} {beta:?}");
}
