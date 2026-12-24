use super::*;

/// Draws a place of the bar and gives back the room it took.
fn taken(width: f32, words: &FileWords) -> f32 {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut out = 0.0;
    for _ in 0..2 {
        let _ = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
            out = ui.horizontal(|ui| quiet_place(ui, width, words).rect.width()).inner;
        });
    }
    out
}

#[test]
fn the_file_takes_the_same_room_whatever_it_says() {
    let long = PathBuf::from("/games/a very long name of a picture that nobody would type.kpaint");
    let all = [
        file_words(None, false, false),
        file_words(None, true, false),
        file_words(None, true, true),
        file_words(Some(&long), true, false),
        file_words(Some(&long), true, true),
    ];
    for window in [1024.0, 1920.0] {
        let width = file_width(window);
        for words in &all {
            assert_eq!(taken(width, words), width, "{words:?}");
        }
    }
}

#[test]
fn every_module_says_the_name_then_whether_it_is_saved() {
    let file = PathBuf::from("/games/lamp.kmodel");
    let said = |path: Option<&Path>, has_file, dirty| {
        let words = file_words(path, has_file, dirty);
        (words.name, words.state)
    };
    assert_eq!(said(Some(&file), true, false), ("lamp.kmodel".to_string(), "Saved"));
    assert_eq!(said(Some(&file), true, true), ("lamp.kmodel".to_string(), "Unsaved"));
    assert_eq!(said(None, true, false), ("Untitled".to_string(), ""));
    assert_eq!(said(None, true, true), ("Untitled".to_string(), "Unsaved"));
    assert_eq!(said(None, false, true), (String::new(), "Saved automatically"));
}

#[test]
fn undo_names_its_step() {
    assert_eq!(UndoNext::Step("cut".to_string()).label(false), "Undo cut");
    assert_eq!(UndoNext::Step(String::new()).label(true), "Redo");
    assert_eq!(UndoNext::Unknown.label(false), "Undo");
}
