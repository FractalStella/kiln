//! Tests of putting in the game what the user makes in Kiln.

use std::fs;
use std::path::{Path, PathBuf};

use kiln_game::Game;
use kiln_game::game::FILE;
use kiln_game::send::{GameFile, LIST};
use kiln_project::project::Project;
use tempfile::TempDir;

struct At {
    _folder: TempDir,
    project: Project,
}

impl At {
    /// A project in git with its game in `game/`, and a drawing.
    fn new() -> At {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::create(folder.path(), "Moss").unwrap();
        let at = At { _folder: folder, project };
        kiln_git::folder::track(&at.project.folder).unwrap();
        at.write(&format!("game/{FILE}"), "");
        at.write("art/hero.kpaint", "v1");
        at
    }
    fn game(&self) -> Game<'_> {
        Game::of(&self.project).unwrap()
    }
    fn path(&self, file: &str) -> PathBuf {
        self.project.folder.join(file)
    }
    fn write(&self, file: &str, text: &str) {
        fs::create_dir_all(self.path(file).parent().unwrap()).unwrap();
        fs::write(self.path(file), text).unwrap();
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).unwrap()
    }
    fn send(&self, files: &[(&str, &str, &str)]) -> kiln_game::send::Sent {
        self.send_from("art/hero.kpaint", files)
    }
    fn send_from(&self, document: &str, files: &[(&str, &str, &str)]) -> kiln_game::send::Sent {
        let file = |(kind, name, text): &(&str, &str, &str)| GameFile {
            kind: kind.to_string(),
            name: name.to_string(),
            bytes: text.as_bytes().into(),
        };
        let files: Vec<GameFile> = files.iter().map(file).collect();
        self.game().send(&self.path(document), &files).unwrap()
    }
    /// What another computer has after a clone: no private notes, and no files that git leaves out.
    fn clone_away(&self, files: &[&str]) {
        fs::remove_dir_all(self.path(".kiln")).unwrap();
        files.iter().for_each(|file| fs::remove_file(self.path(file)).unwrap());
    }
}

const HERO: &str = "game/assets/sprites/hero.png";
const IMPORT: &str = "game/assets/sprites/hero.png.import";

#[test]
fn a_save_reaches_the_game_and_git_leaves_it_out() {
    let at = At::new();
    let sent = at.send(&[("sprites", "hero.png", "one"), ("", "notes/a.txt", "x"), ("no such kind", "b.bin", "y")]);
    assert_eq!(sent.written, [HERO, "game/notes/a.txt", "game/assets/b.bin"]);
    let ignored = at.read(".gitignore");
    assert!(ignored.contains(&format!("\n/{HERO}\n")) && ignored.contains("/.kiln/") && !ignored.contains(".import"), "{ignored}");
    assert!(at.read(".gitattributes").contains("/kiln/game-files.jsonl merge=union"));
    assert_eq!(at.read(LIST).lines().count(), 3);
    let (list, attributes) = (at.read(LIST), at.read(".gitattributes"));
    assert_eq!(at.send(&[("sprites", "hero.png", "one"), ("", "notes/a.txt", "x"), ("no such kind", "b.bin", "y")]).written, [""; 0]);
    assert_eq!((at.read(LIST), at.read(".gitattributes"), at.read(".gitignore")), (list, attributes, ignored));
    assert!(at.game().outdated().unwrap().is_empty());
    at.write("art/hero.kpaint", "v2");
    assert_eq!(at.game().outdated().unwrap(), [at.path("art/hero.kpaint")]);
}

#[test]
fn a_file_changed_by_hand_stays() {
    let at = At::new();
    at.write("game/assets/sprites/mine.png", "mine");
    let sent = at.send(&[("sprites", "hero.png", "one"), ("sprites", "mine.png", "theirs")]);
    assert_eq!((sent.written, sent.kept), (vec![HERO.into()], vec!["game/assets/sprites/mine.png".into()]));
    assert!(!at.read(".gitignore").contains("mine.png"), "git keeps what the user made");
    at.write(HERO, "by hand");
    for text in ["two", "three"] {
        let sent = at.send(&[("sprites", "hero.png", text)]);
        assert_eq!((sent.written.len(), sent.kept, at.read(HERO).as_str()), (0, vec![HERO.into()], "by hand"));
    }
}

#[test]
fn without_its_notes_kiln_makes_a_safety_copy_first() {
    let at = At::new();
    at.send(&[("sprites", "hero.png", "one")]);
    at.write(HERO, "by hand");
    at.clone_away(&[]);
    let sent = at.send(&[("sprites", "hero.png", "two")]);
    assert_eq!((sent.written, sent.backed_up), (vec![HERO.to_string()], vec![HERO.to_string()]));
    let copies = kiln_base::files::files_in(&at.path(".kiln/backups"), |_| false, |_| true);
    assert_eq!(copies.iter().map(|file| fs::read_to_string(file).unwrap()).collect::<Vec<_>>(), ["by hand"]);
    assert!(at.send(&[("sprites", "hero.png", "three")]).backed_up.is_empty(), "from now on it knows");
}

#[test]
fn what_was_written_before_a_failure_is_still_kilns() {
    let at = At::new();
    let files = [("sprites", "hero.png", "one"), ("sprites", "b.png", "one")].map(|(kind, name, text)| GameFile {
        kind: kind.into(),
        name: name.into(),
        bytes: text.into(),
    });
    // A folder is where the second file should go.
    fs::create_dir_all(at.path("game/assets/sprites/b.png")).unwrap();
    assert!(at.game().send(&at.path("art/hero.kpaint"), &files).is_err());
    assert_eq!(at.game().outdated().unwrap(), [at.path("art/hero.kpaint")]);
    let sent = at.send(&[("sprites", "hero.png", "two")]);
    assert_eq!((sent.written, sent.kept.len(), sent.backed_up.len()), (vec![HERO.into()], 0, 0));
}

#[test]
fn ids_and_import_settings_come_back() {
    let at = At::new();
    let files = [("sprites", "hero.png", "one"), ("levels", "m.tscn", "[gd_scene format=3]\n\n[node name=\"M\" type=\"Node\"]\n")];
    let scene = "game/assets/levels/m.tscn";
    at.send(&files);
    at.write(IMPORT, "[remap]\nuid=\"uid://first\"\n[params]\nfilter=false\n");
    at.write(scene, &at.read(scene).replace("format=3", "format=3 uid=\"uid://level\""));
    assert!(at.game().keep_ids().unwrap().is_empty());
    assert!(at.send(&files).kept.is_empty(), "an id from the engine is no change by hand");

    at.write(IMPORT, "[remap]\nuid=\"uid://second\"\n");
    assert_eq!(at.game().keep_ids().unwrap(), [IMPORT]);
    at.write(IMPORT, &at.read(IMPORT).replace("false", "true"));
    assert!(at.game().keep_ids().unwrap().is_empty(), "a setting that the user changed is noted");

    at.clone_away(&[IMPORT, scene, HERO]);
    let sent = at.send(&files);
    assert!(sent.kept.is_empty() && sent.backed_up.is_empty() && sent.written.len() == 2, "{sent:?}");
    assert!(at.read(scene).starts_with("[gd_scene format=3 uid=\"uid://level\"]\n"));
    assert_eq!(at.read(IMPORT), "[remap]\nuid=\"uid://first\"\n[params]\nfilter=true\n");
}

#[test]
fn import_settings_of_a_teammate_arrive() {
    let at = At::new();
    at.send(&[("sprites", "hero.png", "one")]);
    at.write(IMPORT, "uid=\"uid://a\"\nfilter=false\n");
    at.game().keep_ids().unwrap();
    // A pull brings another list, and nobody touched the file here.
    at.write(LIST, &at.read(LIST).replace("filter=false", "filter=true"));
    assert_eq!(at.game().keep_ids().unwrap(), [IMPORT]);
    assert!(at.read(IMPORT).contains("filter=true"));
}

#[test]
fn the_engines_files_from_a_module_are_only_a_start() {
    let at = At::new();
    at.send(&[("sprites", "hero.png.import", "from Kiln"), ("sprites", "hero.png", "one")]);
    assert_eq!(at.read(IMPORT), "from Kiln");
    at.write(IMPORT, "from the user");
    at.send(&[("sprites", "hero.png.import", "from Kiln"), ("sprites", "hero.png", "two")]);
    assert_eq!(at.read(IMPORT), "from the user");
}

#[test]
fn a_clash_in_the_list_loses_no_line() {
    let at = At::new();
    at.write("art/tree.kpaint", "v1");
    at.send(&[("sprites", "hero.png", "one")]);
    let mine = at.read(LIST);
    fs::remove_file(at.path(LIST)).unwrap();
    at.send_from("art/tree.kpaint", &[("sprites", "tree.png", "one")]);
    at.write(LIST, &format!("<<<<<<< ours\n{mine}=======\n{}>>>>>>> theirs\n", at.read(LIST)));
    at.send(&[("sprites", "hero.png", "two")]);
    let list = at.read(LIST);
    assert!(list.lines().count() == 2 && list.contains("hero.png") && list.contains("tree.png"), "{list}");
}

#[test]
fn git_puts_two_lists_together() {
    let at = At::new();
    let git = |args: &[&str]| {
        let all = ["-c", "user.name=a", "-c", "user.email=a@b.c", "-c", "commit.gpgsign=false"].iter().chain(args);
        kiln_git::run::Git::at(&at.project.folder, all).bytes().unwrap();
    };
    at.write("art/tree.kpaint", "v1");
    at.send(&[("sprites", "hero.png", "one")]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "a"]);
    git(&["branch", "other"]);
    at.send_from("art/tree.kpaint", &[("sprites", "mine.png", "one")]);
    git(&["commit", "-qm", "b", "--", LIST]);
    git(&["stash", "-q"]);
    git(&["checkout", "-q", "other"]);
    fs::remove_dir_all(at.path(".kiln")).unwrap();
    at.send_from("art/tree.kpaint", &[("sprites", "their.png", "one")]);
    git(&["commit", "-qm", "c", "--", LIST]);
    git(&["checkout", "-q", "--", "."]);
    git(&["merge", "-q", "-m", "d", "@{-1}"]);
    let list = at.read(LIST);
    assert!(["hero", "mine", "their"].iter().all(|name| list.contains(&format!("{name}.png"))) && !list.contains("<<<"), "{list}");
}

#[test]
fn a_picture_that_one_save_leaves_out_is_still_kilns() {
    let at = At::new();
    at.send(&[("sprites", "hero.png", "one"), ("sprites", "hero sword.png", "one")]);
    at.send(&[("sprites", "hero.png", "two")]);
    let ignored = at.read(".gitignore");
    assert!(ignored.contains("hero.png") && !ignored.contains("sword"), "Kiln could not make it again, so git keeps it");
    let sent = at.send(&[("sprites", "hero.png", "two"), ("sprites", "hero sword.png", "three")]);
    assert_eq!((sent.written.len(), sent.kept.len(), sent.backed_up.len()), (1, 0, 0));
}

#[test]
fn files_of_a_deleted_document_go_back_to_git() {
    let at = At::new();
    at.write(".gitignore", "# mine\n*.tmp\n");
    at.send(&[("sprites", "hero.png", "one")]);
    fs::remove_file(at.path("art/hero.kpaint")).unwrap();
    assert!(at.game().forget_deleted().unwrap() && !at.game().forget_deleted().unwrap());
    assert!(at.path(HERO).is_file() && at.read(LIST).is_empty());
    let ignored = at.read(".gitignore");
    assert!(ignored.starts_with("# mine\n*.tmp\n") && !ignored.contains("hero"), "{ignored}");
}

#[test]
fn a_renamed_document_takes_its_files_along() {
    let at = At::new();
    at.send(&[("sprites", "hero.png", "one"), ("sprites", "hero sword.png", "one"), ("sprites", "heroes.png", "one")]);
    at.write(IMPORT, "uid=\"uid://a\"\nsource_file=\"res://assets/sprites/hero.png\"\n");
    fs::rename(at.path("art/hero.kpaint"), at.path("art/fox.kpaint")).unwrap();
    let moved = at.game().document_moved(&at.path("art/hero.kpaint"), &at.path("art/fox.kpaint")).unwrap();
    let names = |from: &str, to: &str| (at.path(&format!("game/assets/sprites/{from}")), at.path(&format!("game/assets/sprites/{to}")));
    assert_eq!(moved, [names("hero sword.png", "fox sword.png"), names("hero.png", "fox.png")]);
    assert_eq!(at.read("game/assets/sprites/fox.png.import"), "uid=\"uid://a\"\nsource_file=\"res://assets/sprites/fox.png\"\n");
    assert!(!at.path(HERO).exists() && !at.path(IMPORT).exists() && at.path("game/assets/sprites/heroes.png").is_file());
    let sent = at.send_from("art/fox.kpaint", &[("sprites", "fox.png", "two"), ("sprites", "heroes.png", "two")]);
    assert_eq!((sent.written.len(), sent.kept.len(), sent.backed_up.len()), (2, 0, 0));
    assert!(at.read(".gitignore").contains("/game/assets/sprites/fox.png"));
}

#[test]
fn the_user_chooses_folders_and_files_in_git() {
    let mut at = At::new();
    at.send(&[("sprites", "hero.png", "one")]);
    at.project
        .change(|about| {
            about.folders.insert("sprites".into(), "game/pictures/".into());
            about.folders.insert("sfx".into(), "../out".into());
            about.folders.insert("docs".into(), "papers".into());
            about.own_kinds.push(("Maps".into(), "game/maps".into()));
            about.game_files_in_git = true;
        })
        .unwrap();
    let sent = at.send(&[("sprites", "hero.png", "one"), ("Maps", "a.png", "x"), ("sfx", "a.wav", "x")]);
    assert_eq!(sent.written, ["game/pictures/hero.png", "game/maps/a.png", "game/assets/audio/sfx/a.wav"]);
    assert!(!at.read(".gitignore").contains("hero.png"));
    let folder = |kind| at.game().res_folder(kind);
    assert_eq!(
        [folder("sprites"), folder("textures"), folder(""), folder("docs")],
        [Some("res://pictures".into()), Some("res://assets/textures".into()), Some("res:/".into()), None]
    );
}

#[test]
fn nothing_is_written_outside_the_project() {
    let at = At::new();
    for name in ["../out", "/out", "a/../../b", "", ".", "C:\\out"] {
        let file = GameFile { kind: String::new(), name: name.into(), bytes: vec![] };
        assert!(at.game().send(&at.path("art/hero.kpaint"), &[file]).is_err(), "{name}");
    }
    let file = GameFile { kind: String::new(), name: "a".into(), bytes: vec![] };
    assert!(at.game().send(Path::new("/elsewhere/a.kpaint"), &[file]).is_err());
}

#[test]
fn every_kind_of_file_has_a_folder_of_its_own() {
    use kiln_game::folders::{KINDS, kind};
    for (at, one) in KINDS.iter().enumerate() {
        assert!(KINDS[..at].iter().all(|other| other.key != one.key && other.folder != one.folder), "{}", one.key);
        assert!(!one.folder.starts_with('/') && !one.label.is_empty() && kind(one.key).is_some_and(|kind| kind.key == one.key));
    }
}
