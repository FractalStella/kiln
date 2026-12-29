//! What the system's window is asked, and what becomes of its answer. The window itself is only tried by hand.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use egui::Context;
use kiln_saving::choose::{What, answer_with};
use kiln_saving::{Asked, Choose};

/// Asks, and waits for the answer.
fn answer(choose: Choose, instead: impl Fn(&Choose) -> Vec<PathBuf> + Send + Sync + 'static) -> Vec<PathBuf> {
    let ctx = Context::default();
    answer_with(&ctx, instead);
    let mut asked = Some(choose.ask(&ctx));
    for _ in 0..5000 {
        if let Some(answer) = Asked::answer(&mut asked) {
            assert!(asked.is_none() && Asked::answer(&mut asked).is_none(), "only once");
            return answer;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no answer");
}

#[test]
fn the_window_gets_what_was_asked() {
    let choose = Choose::files("Choose pictures").types("Pictures", &["png", "jpg"]).types("Sound", &["wav"]).starts_in(Path::new("/art"));
    let (told, hears) = mpsc::channel();
    let files = vec![PathBuf::from("/art/a.png"), PathBuf::from("/art/b.txt")];
    let given = files.clone();
    let got = answer(choose, move |choose| {
        told.send(choose.clone()).unwrap();
        given.clone()
    });
    assert_eq!(got, files, "nothing is changed in what was chosen");
    let heard = hears.recv().unwrap();
    assert_eq!((heard.what, heard.title.as_str()), (What::Files, "Choose pictures"));
    assert_eq!(heard.types[0], ("Pictures".to_string(), vec!["png".to_string(), "jpg".to_string()]));
    assert_eq!((heard.types.len(), heard.folder.as_deref()), (2, Some(Path::new("/art"))));
}

#[test]
fn cancelling_gives_nothing() {
    for choose in [Choose::file("a"), Choose::folder("b"), Choose::save("c", "d")] {
        assert!(answer(choose, |_| vec![]).is_empty());
    }
}

#[test]
fn a_window_that_breaks_counts_as_cancelled() {
    assert!(answer(Choose::file("a"), |_| std::panic::resume_unwind(Box::new("on purpose"))).is_empty());
}

#[test]
fn a_name_without_an_ending_gets_one_and_never_replaces_a_file() {
    let at = tempfile::tempdir().unwrap();
    let save = |name: &str| {
        let path = at.path().join(name);
        let got = answer(Choose::save("Save", "x").types("Pictures", &["png", "jpg"]), move |_| vec![path.clone()]);
        got[0].file_name().unwrap().to_str().unwrap().to_string()
    };
    assert_eq!(save("hero"), "hero.png");
    assert_eq!(save("photo.JPG"), "photo.JPG");
    assert_eq!(save("v1.2"), "v1.2.png");
    fs::write(at.path().join("hero.png"), "").unwrap();
    assert_eq!(save("hero"), "hero_2.png", "the window did not ask about hero.png");
    assert_eq!(save("hero.png"), "hero.png", "it did here");
}
