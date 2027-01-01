//! Tests of `project-data/`: nothing that a document uses gets lost.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use kiln_base::files::files_in;
use kiln_documents::data::{self, FOLDER};
use kiln_documents::document::{Document, open, read, save, write_in};
use kiln_documents::entries::Entries;
use kiln_project::project::Project;

/// A document with one piece of data, which is made from a number.
fn document(seed: u32, size: usize) -> Document {
    let mut entries = Entries::default();
    let mut next = u64::from(seed) + 1;
    let random = || {
        next = next.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (next >> 56) as u8
    };
    entries.add("sound.wav", std::iter::repeat_with(random).take(size).collect());
    Document { kind: "music".into(), kiln_version: "1.0.0".parse().unwrap(), entries }
}

fn project() -> (tempfile::TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    (at, project)
}

fn packs(project: &Project) -> Vec<PathBuf> {
    files_in(&project.folder.join(FOLDER), |_| false, |file| file.extension().is_some_and(|extension| extension == "kblob"))
}

/// What Kiln does before a commit.
fn trim(project: &Project) {
    data::with(project, |data| data.trim_and_seal(&data.used()?)).unwrap();
}

fn is_whole(path: &Path, document: &Document) -> bool {
    open(path).is_ok_and(|opened| opened.missing.is_empty() && opened.document == *document)
}

#[test]
fn damage_in_a_pack_does_not_hide_the_other_pieces() {
    let (_at, project) = project();
    let [one, two, three] = [1, 2, 3].map(|n| (project.folder.join(format!("{n}.kmusic")), document(n, 5000)));
    save(&one.0, &one.1).unwrap();
    let pack = packs(&project).remove(0);
    let good = fs::read(&pack).unwrap();
    // What a power cut can leave: zeros, or half a piece.
    for end in [vec![0; 700], good[48..1000].to_vec()] {
        fs::write(&pack, [good.clone(), end].concat()).unwrap();
        assert!(is_whole(&one.0, &one.1));
        save(&two.0, &two.1).unwrap();
        assert!(is_whole(&one.0, &one.1) && is_whole(&two.0, &two.1));
    }
    assert_eq!(packs(&project), std::slice::from_ref(&pack));
    // One changed bit, in the first piece or in what comes before it.
    save(&three.0, &three.1).unwrap();
    let good = fs::read(&pack).unwrap();
    for at in [48, 60, 72, 2000] {
        let mut bytes = good.clone();
        bytes[at] ^= 1;
        fs::write(&pack, bytes).unwrap();
        assert!(!is_whole(&one.0, &one.1) && is_whole(&two.0, &two.1) && is_whole(&three.0, &three.1), "{at}");
    }
    trim(&project);
    assert!(is_whole(&two.0, &two.1) && is_whole(&three.0, &three.1));
    assert_eq!(fs::metadata(&pack).unwrap().len(), 48 + 2 * 5027, "a commit takes what is damaged out");
}

#[cfg(unix)]
#[test]
fn a_commit_keeps_what_documents_behind_a_link_use() {
    let (at, project) = project();
    fs::create_dir(at.path().join("art")).unwrap();
    std::os::unix::fs::symlink(at.path().join("art"), project.folder.join("art")).unwrap();
    std::os::unix::fs::symlink(&project.folder, project.folder.join("loop")).unwrap();
    std::os::unix::fs::symlink("nowhere", project.folder.join("broken")).unwrap();
    let path = project.folder.join("art/a.kmusic");
    save(&path, &document(1, 5000)).unwrap();
    trim(&project);
    assert!(is_whole(&path, &document(1, 5000)));
}

#[test]
fn a_pack_that_is_gone_does_not_count_as_there() {
    let (_at, project) = project();
    let (path, document) = (project.folder.join("a.kmusic"), document(1, 5000));
    save(&path, &document).unwrap();
    // As after switching to a branch without it.
    fs::remove_file(packs(&project).remove(0)).unwrap();
    save(&path, &document).unwrap();
    assert!(is_whole(&path, &document));
}

#[test]
fn a_damaged_piece_is_noticed_and_stored_again() {
    let (_at, project) = project();
    let (path, document) = (project.folder.join("a.kmusic"), document(1, 5000));
    save(&path, &document).unwrap();
    data::with(&project, |data| data.seal()).unwrap();
    let pack = packs(&project).remove(0);
    let mut bytes = fs::read(&pack).unwrap();
    bytes[2000] ^= 1;
    fs::write(&pack, bytes).unwrap();
    assert_eq!(open(&path).unwrap().missing.len(), 1);
    save(&path, &document).unwrap();
    assert!(is_whole(&path, &document));
}

#[test]
fn a_commit_takes_only_what_is_used() {
    let (_at, project) = project();
    let path = |name: &str| project.folder.join(name);
    for n in 1..=5 {
        save(&path("a.kmusic"), &document(n, 5000)).unwrap();
    }
    save(&path("clash.kmusic"), &document(6, 5000)).unwrap();
    let text = fs::read_to_string(path("clash.kmusic")).unwrap();
    fs::write(path("clash.kmusic"), format!("<<<<<<< HEAD\n{text}=======\n{{}}\n>>>>>>> other\n")).unwrap();
    trim(&project);
    // The first one is in the safety copy.
    let pack = packs(&project).remove(0);
    let size = fs::metadata(&pack).unwrap().len();
    assert!((15_000..15_300).contains(&size), "{size}");
    assert!(is_whole(&path("a.kmusic"), &document(5, 5000)));
    fs::write(path("clash.kmusic"), text).unwrap();
    assert!(is_whole(&path("clash.kmusic"), &document(6, 5000)));
    let copy = files_in(&project.folder.join(".kiln/backups"), |_| false, |_| true).remove(0);
    fs::copy(copy, path("back.kmusic")).unwrap();
    assert!(is_whole(&path("back.kmusic"), &document(1, 5000)));

    let sealed = fs::read(&pack).unwrap();
    save(&path("new.kmusic"), &document(7, 5000)).unwrap();
    assert_eq!((fs::read(&pack).unwrap(), packs(&project).len()), (sealed, 2), "it never changes again");
    fs::remove_file(path("new.kmusic")).unwrap();
    trim(&project);
    assert_eq!(packs(&project), [pack], "a pack without anything in it goes");
}

#[test]
fn a_commit_keeps_what_git_still_needs() {
    let (_at, project) = project();
    let path = project.folder.join("a.kmusic");
    save(&path, &document(1, 5000)).unwrap();
    let stash = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let also = kiln_documents::pieces::names_in(&stash).collect();
    data::with(&project, |data| data.trim_and_seal(&also)).unwrap();
    fs::write(&path, stash).unwrap();
    assert!(is_whole(&path, &document(1, 5000)));
}

#[test]
fn a_full_pack_is_followed_by_another() {
    let (_at, project) = project();
    let (path, document) = (project.folder.join("a.kmusic"), document(1, 56 << 20));
    save(&path, &document).unwrap();
    let sizes: Vec<_> = packs(&project).iter().map(|pack| fs::metadata(pack).unwrap().len()).collect();
    assert!(sizes.len() == 2 && sizes.iter().all(|size| *size <= 48 << 20), "{sizes:?}");
    assert!(is_whole(&path, &document));
}

#[test]
fn lost_pieces_come_back_from_git() {
    let (_at, project) = project();
    let git = |arguments: &[&str]| {
        let who = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
        let done = Command::new("git").arg("-C").arg(&project.folder).args(who).args(arguments).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    let (path, document) = (project.folder.join("a.kmusic"), document(1, 5000));
    save(&path, &document).unwrap();
    trim(&project);
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "one"]);
    git(&["rm", "-q", "-r", FOLDER]);
    git(&["commit", "-q", "-m", "two"]);
    assert_eq!(packs(&project).len(), 0);
    assert!(is_whole(&path, &document));
    assert_eq!(packs(&project).len(), 1);
}

#[test]
fn two_kilns_can_save_and_commit_at_once() {
    const FOLDER_OF_OTHER: &str = "KILN_TEST_PROJECT";
    let work = |project: &Project, first: u32| {
        for n in 0..25 {
            save(&project.folder.join(format!("{}.kmusic", first + n % 5)), &document(first + n, 3000)).unwrap();
            if n % 4 == 0 {
                trim(project);
            }
        }
    };
    // This test starts itself as the other Kiln.
    if let Some(folder) = std::env::var_os(FOLDER_OF_OTHER) {
        return work(&Project::open(Path::new(&folder)).unwrap(), 1000);
    }
    let (_at, project) = project();
    let mut other = Command::new(std::env::current_exe().unwrap());
    other.args(["--exact", "two_kilns_can_save_and_commit_at_once"]).env(FOLDER_OF_OTHER, &project.folder);
    let mut other = other.spawn().unwrap();
    work(&project, 0);
    assert!(other.wait().unwrap().success());
    for first in [0, 1000] {
        for n in 0..5 {
            assert!(is_whole(&project.folder.join(format!("{}.kmusic", first + n)), &document(first + n + 20, 3000)), "{first} {n}");
        }
    }
}

#[test]
fn a_document_reads_without_a_file_of_its_own() {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    let mut entries = Entries::default();
    entries.add_picture("a", 300, 20, &[7; 300 * 20 * 4]).unwrap();
    let whole = Document { kind: "paint".into(), kiln_version: semver::Version::new(1, 0, 0), entries };
    let text = write_in(&project, &whole).unwrap();
    let opened = read(text.as_bytes(), Some(&project)).unwrap();
    assert_eq!((opened.document.kind.as_str(), opened.missing.len()), ("paint", 0));
    assert_eq!(opened.document.entries.picture("a"), whole.entries.picture("a"));
    assert!(read(text.as_bytes(), None).is_err(), "its pictures are in the project");
    // One that is whole by itself needs no project.
    let alone = at.path().join("alone.kpaint");
    save(&alone, &whole).unwrap();
    assert_eq!(read(&fs::read(alone).unwrap(), None).unwrap().document, whole);
}

#[test]
fn only_what_is_in_a_list_is_the_name_of_a_piece() {
    let (piece, id) = ("0123456789abcdef0123456789abcdef", "fedcba9876543210fedcba9876543210");
    let text = format!("{{\"id\": \"{id}\", \"pieces\": [\"{piece}\", \"short\",\n\"{piece}\"], \"folder\" : \"{id}\"}}");
    let names: Vec<_> = kiln_documents::pieces::names_in(text.as_bytes()).collect();
    assert_eq!(names.len(), 2);
    assert!(names.iter().all(|name| name.as_ref() == [1, 35, 69, 103, 137, 171, 205, 239, 1, 35, 69, 103, 137, 171, 205, 239]));
}
