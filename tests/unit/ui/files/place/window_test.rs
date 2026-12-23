use super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_save_window_puts_files_in_the_project() {
    let project = std::env::temp_dir().join(format!("kiln-savewin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(&project).unwrap();
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            crate::workspace::announce(&Default::default());
        }
    }
    let _reset = Reset;
    crate::workspace::announce(&crate::workspace::Workspace { current: Some(project.clone()), ..Default::default() });
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 600.0)).build_ui(|ui| window(ui.ctx()));
    let ask = || {
        std::thread::spawn(|| {
            crate::ui::files::Dialog::new().set_title("Export the picture").set_file_name("art.png").add_filter("PNG", &["png"]).save_file()
        })
    };
    let shown = |h: &mut Harness| {
        for _ in 0..200 {
            h.run_steps(2);
            if h.query_all_by_label("Export to computer…").next().is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the window did not open");
    };
    let first = ask();
    shown(&mut h);
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("/assets/").next().is_some(), "the full place is shown");
    h.get_by_label("Save").click();
    h.run_steps(4);
    let path = first.join().unwrap().expect("saved");
    assert!(path == project.join("assets/sprites/art.png"), "{}", path.display());
    assert!(path.parent().unwrap().is_dir());
    std::fs::write(&path, "first").unwrap();
    let second = ask();
    shown(&mut h);
    h.run_steps(3);
    assert!(h.query_all_by_label("Save").next().is_none(), "a plain Save is not offered over a file");
    h.get_by_label("Keep both").click();
    h.run_steps(4);
    assert_eq!(second.join().unwrap().unwrap(), path.with_file_name("art_2.png"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
    let third = ask();
    shown(&mut h);
    h.run_steps(3);
    h.get_by_label("Replace").click();
    h.run_steps(4);
    assert_eq!(third.join().unwrap(), Some(path.clone()));
    let fourth = ask();
    shown(&mut h);
    h.run_steps(3);
    h.get_by_label("Cancel  Esc").click();
    h.run_steps(4);
    assert_eq!(fourth.join().unwrap(), None);
    let folder = std::thread::spawn(|| crate::ui::files::Dialog::new().set_title("Folder for the sheet").export_folder());
    shown(&mut h);
    h.run_steps(3);
    h.get_by_label("Project folder").click();
    h.run_steps(3);
    h.get_by_label("Save here").click();
    h.run_steps(4);
    assert_eq!(folder.join().unwrap(), Some(project.clone()));
    assert!(pending().is_none());
    let _ = std::fs::remove_dir_all(project);
}
