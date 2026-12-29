//! What the program does around its window: arguments, the place of the window, crash reports, the picture.
use egui::{Rect, Vec2, pos2, vec2};
use kiln_program::arguments::Arguments;
use kiln_program::crash;
use kiln_program::icon::icon;
use kiln_program::place::{Follow, Place, onto_a_screen};
use kiln_program::version;
use std::ffi::OsString;
use std::path::PathBuf;

fn place(json: &str) -> (Vec2, Option<egui::Pos2>) {
    serde_json::from_str::<Place>(json).unwrap().fitted()
}

#[test]
fn arguments_name_files_a_module_and_a_folder() {
    let read = |words: &[&str]| Arguments::read(words.iter().map(OsString::from)).unwrap();
    let all = read(&["a b.kdraw", "--module", "gallery", "--from-the-future", "--folder", "/tmp/k", "c.png"]);
    let files = vec![PathBuf::from("a b.kdraw"), "c.png".into()];
    assert_eq!(all, Arguments { files, module: Some("gallery".into()), folder: Some("/tmp/k".into()) });
    assert_eq!(read(&["--module"]), Arguments::default(), "with nothing after it");
    for wrong in [&["--folder"][..], &["--folder=/tmp/k"]] {
        assert!(Arguments::read(wrong.iter().map(OsString::from)).is_err(), "it would open the user's own folders");
    }
}

#[test]
fn the_window_opens_where_it_was_on_any_screen() {
    assert_eq!(place("{}"), (vec2(1600.0, 900.0), None));
    let left = place(r#"{"size": [1000, 700], "at": [-1900, -200], "screen": [1920, 1080]}"#);
    assert_eq!(left, (vec2(1000.0, 700.0), Some(pos2(-1900.0, -200.0))));
    let small = place(r#"{"size": [3000, 2000], "at": [50, 1500], "screen": [1366, 768]}"#);
    assert_eq!(small.0, vec2(1366.0, 768.0), "no larger than its screen");
    assert_eq!(place(r#"{"size": [10, 10]}"#).0, vec2(640.0, 400.0));
}

#[test]
fn a_window_beside_all_screens_comes_back() {
    let rect = |x: f32, y: f32, wide: f32, high: f32| Rect::from_min_size(pos2(x, y), vec2(wide, high));
    let screens = [rect(0.0, 0.0, 1920.0, 1080.0), rect(-1280.0, 0.0, 1280.0, 1024.0)];
    assert_eq!(onto_a_screen(rect(-1200.0, 50.0, 1000.0, 700.0), &screens), None, "it is on the left screen");
    assert_eq!(onto_a_screen(rect(1700.0, 50.0, 1000.0, 700.0), &screens), None, "enough of it can be seen");
    let back = Some(rect(460.0, 190.0, 1000.0, 700.0));
    assert_eq!(onto_a_screen(rect(2000.0, 50.0, 1000.0, 700.0), &screens), back, "the screen at the right is gone");
    assert_eq!(onto_a_screen(rect(100.0, -400.0, 1000.0, 700.0), &screens), back, "its title is above the screen");
    assert_eq!(onto_a_screen(rect(5000.0, 0.0, 3000.0, 2000.0), &screens), Some(screens[0]), "no larger than the screen");
    assert_eq!(onto_a_screen(rect(5000.0, 0.0, 3000.0, 2000.0), &[]), None);
}

/// What the system says of the window, with the interface at this size.
fn look(follow: &mut Follow, zoom: f32, size: Vec2, maximized: bool) {
    let ctx = egui::Context::default();
    ctx.set_zoom_factor(zoom);
    let view = egui::ViewportInfo {
        inner_rect: Some(Rect::from_min_size(pos2(80.0, 40.0) / zoom, size / zoom)),
        outer_rect: Some(Rect::from_min_size(pos2(80.0, 40.0) / zoom, size / zoom)),
        monitor_size: Some(vec2(1920.0, 1080.0) / zoom),
        maximized: Some(maximized),
        ..Default::default()
    };
    let input = egui::RawInput { viewports: [(egui::ViewportId::ROOT, view)].into_iter().collect(), ..Default::default() };
    ctx.run_ui(input, |ui| follow.look(ui.ctx())).textures_delta.clear();
}

#[test]
fn the_place_is_the_same_at_every_size_of_the_interface() {
    let state = tempfile::tempdir().unwrap();
    for zoom in [1.0, 1.25, 1.5] {
        look(&mut Follow::open(state.path()).unwrap(), zoom, vec2(1500.0, 750.0), false);
        let place = Follow::open(state.path()).unwrap().place();
        assert_eq!(place.fitted(), (vec2(1500.0, 750.0), Some(pos2(80.0, 40.0))), "at {zoom}");
    }
    look(&mut Follow::open(state.path()).unwrap(), 1.0, vec2(1920.0, 1080.0), true);
    let place = Follow::open(state.path()).unwrap().place();
    assert_eq!(place.fitted().0, vec2(1500.0, 750.0), "it goes back to that when it no longer fills the screen");
    std::fs::write(state.path().join("window/place.json"), "{ha").unwrap();
    assert_eq!(Follow::open(state.path()).unwrap().place(), Place::default());
}

#[test]
fn a_version_that_cannot_be_read_counts_as_a_beta() {
    assert!(version::version().major > 0 || version::version().minor > 0, "that of this build can be read");
    assert!(version::read("0.34.0").pre.is_empty() && !version::read("0.34.0-beta.1").pre.is_empty());
    for wrong in ["", "v0.34.0", "0.34"] {
        assert!(!version::read(wrong).pre.is_empty(), "{wrong}");
    }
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
