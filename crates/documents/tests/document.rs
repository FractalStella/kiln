//! Tests of saving and opening documents.

use std::fs;
use std::path::Path;

use image::ExtendedColorType;
use kiln_documents::document::{Document, Form, Missing, identify, open, open_texts, save, save_single};
use kiln_documents::entries::Entries;
use kiln_pictures::save::png;
use kiln_project::project::{FILE, Project};
use serde_json::{Value, json};

/// Pixels that differ from square to square.
fn pixels(w: u32, h: u32) -> Vec<u8> {
    (0..w * h).flat_map(|n| [(n % w / 256) as u8 * 50, (n / w / 256) as u8 * 50, (n % 251) as u8, 200]).collect()
}

fn drawing() -> Document {
    let mut entries = Entries::default();
    entries.add_json("doc.json", &json!({"name": "Hero", "z": 0.1, "a": 1.0e-7})).unwrap();
    entries.add_picture("layer/1.png", 600, 300, &pixels(600, 300)).unwrap();
    entries.add("note.txt", b"Hello\n".to_vec());
    entries.add("sound.wav", (0..999u32).map(|n| (n * 7) as u8).collect());
    Document { kind: "paint".into(), kiln_version: "0.33.0-beta.9".parse().unwrap(), entries }
}

fn project() -> (tempfile::TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    (at, project)
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

/// Opens a document that must be whole.
fn whole(path: &Path) -> Document {
    let opened = open(path).unwrap();
    assert_eq!(opened.missing, []);
    opened.document
}

#[test]
fn a_document_in_a_project_is_text() {
    let (_at, project) = project();
    let path = project.folder.join("art/hero.kpaint");
    save(&path, &drawing()).unwrap();
    let first = text(&path);
    assert!(first.starts_with("{\n  \"kiln\": \"paint\",\n  \"format\": 3,\n  \"version\": \"0.33.0-beta.9\",\n"), "{first}");
    assert!(first.contains("\"name\": \"Hero\"") && first.contains("\"text\": \"Hello\\n\""));
    let squares = first.lines().filter(|line| line.trim_start().starts_with("[") && line.contains(", \"")).count();
    assert_eq!(squares, 6, "one line for each square");
    let opened = whole(&path);
    assert_eq!(opened, drawing());
    save(&path, &opened).unwrap();
    assert_eq!(text(&path), first, "saving again changes nothing");
}

#[test]
fn a_document_elsewhere_is_one_file() {
    let (at, project) = project();
    for (path, save) in [(at.path().join("hero.kpaint"), save as fn(&_, &_) -> _), (project.folder.join("copy.kpaint"), save_single)] {
        save(&path, &drawing()).unwrap();
        assert_eq!(whole(&path), drawing());
        assert_eq!(identify(&fs::read(&path).unwrap()), Some((Form::Single, "paint".into())));
    }
    assert!(!project.folder.join("project-data").exists());
}

#[test]
fn drawings_of_kiln_0_33_open() {
    // Made with the code of that version. Its folder `kiln-store/` has the new name.
    let at = tempfile::tempdir().unwrap();
    let old = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kiln-0.33");
    kiln_base::files::copy_folder(&old, &at.path().join("game"), |_| false).unwrap();
    let old = at.path().join("game");
    let drawn = |n: u32| {
        let (x, y) = (n % 300, n / 300);
        if x < 256 { [200, (x / 64) as u8 * 60, 90, 255] } else { [10, 20, y as u8, 128] }
    };
    for name in ["hero.kpaint", "single.kpaint"] {
        let entries = whole(&old.join(name)).entries;
        assert_eq!(entries.picture("layer/1.png").unwrap(), (300, 40, (0..12000).flat_map(drawn).collect()));
        assert_eq!(entries.bytes("doc.json").unwrap(), br#"{"name":"Hero","layers":[{"z":1,"a":0.1}]}"#);
        assert_eq!((entries.bytes("note.txt").unwrap(), entries.bytes("sound.wav").unwrap().len()), (b"Hello".as_slice(), 999));
    }
    let packs = || kiln_base::files::files_in(&old.join("project-data"), |_| false, |_| true).len();
    let before = packs();
    save(&old.join("again.kpaint"), &whole(&old.join("hero.kpaint"))).unwrap();
    assert_eq!(packs(), before, "the squares have the same names, so nothing is stored twice");
}

#[test]
fn other_files_are_refused() {
    let (at, project) = project();
    let path = project.folder.join("hero.kpaint");
    let refused = |path: &Path| open(path).unwrap_err().to_string();
    for bytes in [b"".as_slice(), b"PK\x03\x04", b"{\"name\": \"kiln\"}", b"\x89KILN\r\n\x1a"] {
        fs::write(&path, bytes).unwrap();
        assert_eq!(refused(&path), "this is not a file of Kiln");
    }
    fs::write(&path, "{\"kiln\": \"paint\", \"format\": 3}").unwrap();
    assert_eq!(refused(&path), "it has no entries");
    fs::write(&path, "{\"kiln\": \"paint\", \"format\": 4, \"entries\": {}}").unwrap();
    assert!(refused(&path).starts_with("a newer Kiln saved it"));
    save(&path, &drawing()).unwrap();
    fs::copy(&path, at.path().join("hero.kpaint")).unwrap();
    assert!(refused(&at.path().join("hero.kpaint")).contains("in its project"));
}

#[test]
fn a_picture_with_more_than_pixels_is_kept_byte_for_byte() {
    let (_at, project) = project();
    let mut tagged = png(2, 2, &pixels(2, 2), ExtendedColorType::Rgba8).unwrap();
    tagged.splice(33..33, *b"\0\0\0\x01sRGB\0\xae\xce\x1c\xe9");
    let grey = png(2, 2, &[1, 2, 3, 4], ExtendedColorType::L8).unwrap();
    let mut document = drawing();
    document.entries.add("tagged.png", tagged);
    document.entries.add("grey.png", grey);
    document.entries.add("cut.png", b"\x89PNG\r\n\x1a\n\0\0".to_vec());
    let path = project.folder.join("a.kpaint");
    save(&path, &document).unwrap();
    assert_eq!(whole(&path), document);
}

#[test]
fn equal_squares_are_stored_once_and_empty_ones_not_at_all() {
    let (_at, project) = project();
    let mut document = drawing();
    document.entries = Entries::default();
    document.entries.add_picture("empty.png", 512, 512, &[0; 512 * 512 * 4]).unwrap();
    document.entries.add_picture("same.png", 512, 256, &[7; 512 * 256 * 4]).unwrap();
    save(&project.folder.join("a.kpaint"), &document).unwrap();
    let text: Value = serde_json::from_str(&text(&project.folder.join("a.kpaint"))).unwrap();
    assert_eq!(text["entries"]["empty.png"]["picture"]["tiles"], json!([]));
    let same = &text["entries"]["same.png"]["picture"]["tiles"];
    assert!(same[0][2] == same[1][2] && same[1][0] == 256);
    assert_eq!(whole(&project.folder.join("a.kpaint")), document);
}

#[test]
fn a_damaged_size_does_not_end_kiln() {
    let (_at, project) = project();
    let path = project.folder.join("a.kpaint");
    save(&path, &drawing()).unwrap();
    fs::write(&path, text(&path).replace("\"w\": 600", "\"w\": 4294967295").replace("\"h\": 300", "\"h\": 4294967295")).unwrap();
    assert_eq!(open(&path).unwrap().missing, [Missing { entry: "layer/1.png".into(), pieces: 0 }]);
}

#[test]
fn a_square_without_a_name_is_told() {
    let (_at, project) = project();
    let path = project.folder.join("a.kpaint");
    save(&path, &drawing()).unwrap();
    fs::write(&path, text(&path).replacen("[256, 0, \"", "[256, 0, \"x", 1)).unwrap();
    assert_eq!(open(&path).unwrap().missing, [Missing { entry: "layer/1.png".into(), pieces: 1 }]);
}

#[test]
fn data_opens_again_however_deep_it_is() {
    let (_at, project) = project();
    let path = project.folder.join("a.kpaint");
    let mut document = drawing();
    for depth in 95..130 {
        document.entries.add("deep.json", ["[".repeat(depth), "]".repeat(depth)].concat().into());
        save(&path, &document).unwrap();
        assert_eq!(whole(&path), document, "{depth}");
    }
}

#[test]
fn a_document_opens_when_what_git_has_cannot_be_stored() {
    let (_at, project) = project();
    let path = project.folder.join("a.kpaint");
    save(&path, &drawing()).unwrap();
    let git = |arguments: &[&str]| {
        let who = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
        let done = std::process::Command::new("git").arg("-C").arg(&project.folder).args(who).args(arguments).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "one"]);
    fs::remove_dir_all(project.folder.join("project-data")).unwrap();
    fs::write(project.folder.join("project-data"), "").unwrap();
    let opened = open(&path).unwrap();
    assert!(!opened.missing.is_empty() && opened.document.entries.bytes("doc.json").is_some());
}

#[test]
fn a_document_is_saved_also_when_the_project_file_is_damaged() {
    let (_at, project) = project();
    fs::write(project.folder.join(FILE), "<<<<<<< HEAD").unwrap();
    let path = project.folder.join("a.kpaint");
    save(&path, &drawing()).unwrap();
    assert_eq!(whole(&path), drawing());
}

#[test]
fn what_a_save_replaces_is_kept() {
    let (at, project) = project();
    let mut newer = drawing();
    newer.entries.add("note.txt", b"Newer".to_vec());
    let copies = || {
        let kept = kiln_base::files::files_in(&project.folder.join(".kiln/backups"), |_| false, |_| true);
        kept.into_iter().map(|copy| (copy.ends_with("art/hero.kpaint"), fs::read(copy).unwrap())).collect::<Vec<_>>()
    };
    let path = project.folder.join("art/hero.kpaint");
    save(&path, &drawing()).unwrap();
    assert_eq!(copies(), []);
    let first = fs::read(&path).unwrap();
    save(&path, &newer).unwrap();
    save(&path, &drawing()).unwrap();
    assert_eq!(copies(), [(true, first)], "one in ten minutes");
    // Its own time has passed.
    let copy = fs::read_dir(project.backups("project").unwrap()).unwrap().next().unwrap().unwrap().path();
    fs::rename(&copy, copy.with_file_name("copy-1000")).unwrap();
    save(&path, &newer).unwrap();
    assert_eq!(copies().len(), 2);

    let outside = at.path().join("hero.kpaint");
    let copy = at.path().join("hero.kpaint.bak");
    save(&outside, &drawing()).unwrap();
    assert!(!copy.exists());
    save(&outside, &newer).unwrap();
    assert_eq!((whole(&copy), whole(&outside)), (drawing(), newer));

    #[cfg(unix)]
    {
        let link = at.path().join("link.kpaint");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        save(&link, &drawing()).unwrap();
        assert_eq!(whole(&at.path().join("link.kpaint.bak")).entries.bytes("note.txt").unwrap(), b"Newer");
    }
}

#[test]
fn the_texts_of_a_document_open_without_its_data() {
    let (_at, project) = project();
    let mut entries = Entries::default();
    entries.add("board.json", br#"{"canvases":[]}"#.to_vec());
    entries.add("sound.wav", (0..200_000_u32).map(|n| (n * 7 % 251) as u8).collect());
    let file = project.folder.join("One.kdraw");
    save(&file, &Document { kind: "draw".into(), kiln_version: "1.0.0".parse().unwrap(), entries }).unwrap();
    fs::remove_dir_all(project.folder.join(kiln_documents::data::FOLDER)).unwrap();
    let texts = open_texts(&file).unwrap();
    assert_eq!((texts.kind.as_str(), texts.entries.0.keys().map(String::as_str).collect::<Vec<_>>()), ("draw", vec!["board.json"]));
}
