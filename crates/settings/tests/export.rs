//! Tests of taking settings to another computer.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use kiln_base::files::{files_in, save_file, slashed};
use kiln_settings::favourites::{Favourites, Group};
use kiln_settings::folders::Folders;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// All files of a Kiln with what is in them, but not its locks.
fn all(folders: &Folders) -> Vec<(String, String)> {
    let root = folders.settings.parent().unwrap();
    let files = files_in(root, |name| name == ".lock", |_| true);
    files.iter().map(|file| (slashed(file.strip_prefix(root).unwrap()), fs::read_to_string(file).unwrap())).collect()
}

/// Makes a zip file with these files.
fn zip_of(path: &Path, files: &[(&str, &str)]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, text) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn settings_go_to_another_computer_and_can_go_back() {
    let at = tempfile::tempdir().unwrap();
    let (mine, theirs) = (Folders::inside(&at.path().join("mine")), Folders::inside(&at.path().join("theirs")));
    let zip = at.path().join("my settings.zip");
    assert!(mine.export(&zip, true).is_err() && !zip.exists(), "there is nothing yet");
    save_file(mine.settings.join("paint.json"), "{\"a\": 1}").unwrap();
    save_file(mine.settings.join("paint (damaged 1).json"), "{").unwrap();
    save_file(mine.settings.join("code.json"), "{}").unwrap();
    save_file(mine.library.join("brushes/ink é.kbrush"), "ink").unwrap();
    save_file(mine.state.join("me.json"), "{\"email\": \"a@x\"}").unwrap();
    let file = |project| Group { kind: "file", project };
    let forge = |folders| Favourites::open(folders, "forge").unwrap().value;
    forge(&mine).set(file(Some(Path::new("/mine"))), "a", true).unwrap();
    forge(&mine).set(file(None), "everywhere", true).unwrap();
    save_file(theirs.settings.join("paint.json"), "{\"a\": 2}").unwrap();
    save_file(theirs.settings.join("own.json"), "{}").unwrap();
    forge(&theirs).set(file(Some(Path::new("/theirs"))), "b", true).unwrap();
    let before = all(&theirs);

    mine.export(&zip, true).unwrap();
    let mut coming = theirs.look_into(&zip).unwrap();
    coming.sort_by(|a, b| a.path.cmp(&b.path));
    let coming: Vec<_> = coming.iter().map(|file| (slashed(&file.path), file.is_there)).collect();
    let expected = [
        ("library/brushes/ink é.kbrush", false),
        ("settings/code.json", false),
        ("settings/favourites/forge.json", true),
        ("settings/paint.json", true),
    ];
    assert_eq!(coming, expected.map(|(path, is_there)| (path.to_string(), is_there)), "nothing private and nothing damaged");

    for with_library in [false, true] {
        assert!(!theirs.can_undo_import());
        theirs.import(&zip, with_library).unwrap();
        assert_eq!(fs::read_to_string(theirs.settings.join("paint.json")).unwrap(), "{\"a\": 1}");
        assert!(theirs.settings.join("own.json").exists() && theirs.settings.join("code.json").exists());
        assert_eq!(theirs.library.join("brushes/ink é.kbrush").exists(), with_library);
        let now = forge(&theirs);
        assert!(now.has(file(None), "everywhere"));
        assert!(now.has(file(Some(Path::new("/theirs"))), "b") && !now.has(file(Some(Path::new("/mine"))), "a"));
        assert!(theirs.can_undo_import());
        theirs.undo_import().unwrap();
        assert_eq!(all(&theirs), before);
    }
    assert!(theirs.undo_import().is_err());

    // A bad file does not take away the way back.
    theirs.import(&zip, true).unwrap();
    let bad = at.path().join("bad.zip");
    zip_of(&bad, &[("settings/paint.json", "{")]);
    assert!(theirs.import(&bad, true).is_err());
    theirs.undo_import().unwrap();
    assert_eq!(all(&theirs), before);
}

#[test]
fn a_bad_file_changes_nothing() {
    let at = tempfile::tempdir().unwrap();
    let folders = Folders::inside(&at.path().join("kiln"));
    save_file(folders.settings.join("a.json"), "{\"own\": 1}").unwrap();
    let zip = at.path().join("a.zip");
    let bad: [&[(&str, &str)]; 6] = [
        &[("other/a.json", "{}")],
        &[("library/a", "")],
        &[("settings/a.json", "{}"), ("settings/../../b", "")],
        &[("settings/a.json", "{}"), ("/settings/b", "")],
        &[("settings/a.json", "{}"), ("settings/b.json", "{")],
        &[("settings", "")],
    ];
    for files in bad {
        zip_of(&zip, files);
        assert!(folders.import(&zip, true).is_err(), "{files:?}");
        assert_eq!(fs::read_to_string(folders.settings.join("a.json")).unwrap(), "{\"own\": 1}");
        assert!(!at.path().join("b").exists() && !folders.can_undo_import());
    }
    fs::write(&zip, "no zip").unwrap();
    assert!(folders.look_into(&zip).is_err());

    // It fails halfway: a file is where a folder must come.
    save_file(folders.library.join("brushes"), "").unwrap();
    let before = all(&folders);
    zip_of(&zip, &[("settings/a.json", "{}"), ("settings/new.json", "{}"), ("library/brushes/ink", "")]);
    assert!(folders.import(&zip, true).is_err());
    assert_eq!(all(&folders), before);
}
