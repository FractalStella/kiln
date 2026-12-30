//! Files of what is dropped or pasted.
use kiln_saving::brought::{Link, files, link, tidy};
use kiln_system::drops::Dropped;
use std::fs;
use std::time::Duration;

/// The smallest PNG file.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

fn png() -> Vec<u8> {
    let Some(Link::Picture(bytes)) = link(&format!("data:image/png;base64,{PNG}")) else { panic!("no picture") };
    bytes
}

fn picture(name: &str) -> Dropped {
    Dropped::Picture { bytes: png(), name: name.into() }
}

#[test]
fn a_picture_becomes_a_file_with_its_name() {
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("dropped");
    let name_of = |name: &str| files(picture(name), &to).unwrap()[0].file_name().unwrap().to_owned();
    assert_eq!(name_of("my cat.jpeg"), "my cat.png", "the ending says what it is");
    assert_eq!(name_of(""), "Dropped picture.png");
    assert_eq!(name_of(&format!("{}.png", "é".repeat(400))), format!("{}.png", "é".repeat(60)).as_str(), "too long for a file");
    let (one, two) = (files(picture("cat"), &to).unwrap(), files(picture("cat"), &to).unwrap());
    assert!(one != two && fs::read(&one[0]).unwrap() == png() && two[0].exists());
}

#[test]
fn a_name_from_the_web_stays_in_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["../../cat.png", "..", "a/b\\c:d.png"] {
        let file = files(picture(name), folder.path()).unwrap().remove(0);
        assert_eq!(file.parent().unwrap().parent(), Some(folder.path()), "{name}");
    }
}

#[test]
fn a_piece_of_a_web_page_gives_its_picture() {
    let folder = tempfile::tempdir().unwrap();
    let page = format!("<meta><img alt=\"a\" src=\"data:image/png;base64,{PNG}\">");
    assert_eq!(fs::read(&files(Dropped::Text(page), folder.path()).unwrap()[0]).unwrap(), png());
    assert_eq!(link("<img src=\"https://a.test/y.jpg?w=1&amp;h=2\">"), Some(Link::Web("https://a.test/y.jpg?w=1&h=2".into())));
}

#[test]
fn a_link_is_told_from_words() {
    assert_eq!(link(" https://a.test/x.png \n"), Some(Link::Web("https://a.test/x.png".into())));
    assert_eq!(link("https://a.test has the rules"), None);
    assert_eq!(link("just a thought"), None);
    assert_eq!(link(""), None);
}

#[test]
fn a_path_or_a_list_of_files_gives_the_files_themselves() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("my cat.png");
    let path = file.display().to_string();
    let list = format!("# files\r\nfile://{}{}\r\n", if cfg!(windows) { "/" } else { "" }, path.replace('\\', "/").replace(' ', "%20"));
    assert_eq!(link(&path), None, "there is no such file");
    assert_eq!(link(&folder.path().display().to_string()), None, "a folder is no picture");
    fs::write(&file, png()).unwrap();
    for text in [path.clone(), format!("\"{path}\""), list] {
        assert_eq!(files(Dropped::Text(text.clone()), folder.path()), Ok(vec![file.clone()]), "{text}");
    }
}

#[test]
fn what_is_no_picture_is_refused_in_words() {
    let folder = tempfile::tempdir().unwrap();
    assert!(files(Dropped::Text("just words".into()), folder.path()).unwrap_err().words.contains("Drop a picture"));
    let page = Dropped::Picture { bytes: b"<html>".to_vec(), name: String::new() };
    assert!(files(page, folder.path()).unwrap_err().words.contains("not a picture"));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0, "nothing is left");
}

#[test]
fn only_old_ones_are_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let file = files(picture("cat"), folder.path()).unwrap().remove(0);
    tidy(folder.path(), Duration::from_secs(3600));
    assert!(file.exists());
    std::thread::sleep(Duration::from_millis(20));
    tidy(folder.path(), Duration::from_millis(1));
    assert!(!file.exists());
    tidy(&folder.path().join("missing"), Duration::ZERO);
}
