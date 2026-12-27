use super::*;

/// Draws the file's place and gives back the room it took.
fn taken(width: f32, words: &FileWords) -> f32 {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut out = 0.0;
    for _ in 0..2 {
        let _ = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
            out = ui.horizontal(|ui| quiet_place(ui, width, words).map_or(0.0, |r| r.rect.width())).inner;
        });
    }
    out
}

#[test]
fn the_file_takes_no_more_room_than_its_words() {
    let long = PathBuf::from("/games/a very long name of a picture that nobody would type.kpaint");
    let short = PathBuf::from("/games/a.kpaint");
    for window in [1024.0, 1920.0] {
        let most = file_width(window);
        for dirty in [false, true] {
            assert_eq!(taken(most, &file_words(None, false, dirty)), 0.0, "nothing to name leaves no hole");
            let (cut, whole) = (taken(most, &file_words(Some(&long), true, dirty)), taken(most, &file_words(Some(&short), true, dirty)));
            assert!(cut <= most && cut > most * 0.8, "a long name is cut at {most}: {cut}");
            assert!(whole > 0.0 && whole < cut, "a short one takes only what it needs: {whole}");
        }
    }
}

#[test]
fn a_file_says_its_name_then_whether_it_is_saved() {
    let file = PathBuf::from("/games/lamp.kmodel");
    let said = |path: Option<&Path>, has_file, dirty| {
        let words = file_words(path, has_file, dirty);
        (words.name, words.state)
    };
    assert_eq!(said(Some(&file), true, false), ("lamp.kmodel".to_string(), "Saved"));
    assert_eq!(said(Some(&file), true, true), ("lamp.kmodel".to_string(), "Unsaved"));
    assert_eq!(said(None, true, false), (String::new(), ""));
    assert_eq!(said(None, true, true), (String::new(), ""));
    assert_eq!(said(None, false, true), (String::new(), ""));
}

#[test]
fn undo_names_its_step() {
    assert_eq!(UndoNext::Step("cut".to_string()).label(false), "Undo cut");
    assert_eq!(UndoNext::Step(String::new()).label(true), "Redo");
    assert_eq!(UndoNext::Unknown.label(false), "Undo");
}

#[test]
fn the_window_names_the_project_in_a_module_without_a_file() {
    use crate::app::shell::windows::window_words;
    let file = PathBuf::from("/games/fox.kpaint");
    let project = || Some("Fox game".to_string());
    assert_eq!(window_words(Some(&file), true, project(), true, "Kiln Paint"), "fox.kpaint \u{2022} \u{2014} Kiln Paint");
    assert_eq!(window_words(None, true, project(), false, "Kiln Paint"), "Untitled \u{2014} Kiln Paint");
    assert_eq!(window_words(None, false, project(), false, "Kiln Forge"), "Fox game \u{2014} Kiln Forge");
    assert_eq!(window_words(None, false, None, false, "Kiln Code"), "Kiln Code");
}
