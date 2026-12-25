// Every way a merge can go: what Kiln combines by itself, and every real clash it leaves for the user to decide
// (Keep mine, Use theirs, Fix by hand, Cancel). Each test merges two branches in a throwaway repository.
use super::*;
use serde_json::Value;
use std::path::PathBuf;

struct Repo(PathBuf);
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Repo {
    /// A repository on `main` with `files` committed as the common version, and a branch `teammate` from there.
    fn new(tag: &str, files: &[(&str, &[u8])]) -> Repo {
        let d = std::env::temp_dir().join(format!("kiln-merge-case-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        git::run_command(git::bare().args(["init", "-q", "-b", "main"]).arg(&d)).unwrap();
        for (k, v) in [("user.name", "T"), ("user.email", "t@example.com")] {
            git::run(&d, &["config", k, v]).unwrap();
        }
        let r = Repo(d);
        r.commit(files, "common version");
        git::run(&r.0, &["branch", "teammate"]).unwrap();
        r
    }
    /// Writes the files (None deletes one) and commits them on the current branch.
    fn change(&self, files: &[(&str, Option<&[u8]>)], msg: &str) {
        for (name, bytes) in files {
            match bytes {
                Some(b) => std::fs::write(self.0.join(name), b).unwrap(),
                None => {
                    let _ = std::fs::remove_file(self.0.join(name));
                }
            }
        }
        git::run(&self.0, &["add", "-A"]).unwrap();
        git::run(&self.0, &["commit", "-q", "-m", msg]).unwrap();
    }
    fn commit(&self, files: &[(&str, &[u8])], msg: &str) {
        self.change(&files.iter().map(|(n, b)| (*n, Some(*b))).collect::<Vec<_>>(), msg);
    }
    /// Mine on `main`, theirs on `teammate`, then merges `teammate` into `main` the way Git Tracker does.
    fn merge(&self, mine: &[(&str, Option<&[u8]>)], theirs: &[(&str, Option<&[u8]>)]) -> Merged {
        git::run(&self.0, &["switch", "-q", "teammate"]).unwrap();
        self.change(theirs, "theirs");
        git::run(&self.0, &["switch", "-q", "main"]).unwrap();
        self.change(mine, "mine");
        merge(&self.0, "teammate").unwrap()
    }
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }
    fn conflicted(&self) -> Vec<String> {
        git::conflicts(&self.0)
    }
}

fn items(list: &[(&str, &str, i64)]) -> Vec<u8> {
    let v: Vec<Value> = list.iter().map(|(id, k, n)| serde_json::json!({"id": id, *k: n})).collect();
    serde_json::to_vec_pretty(&serde_json::json!({ "items": v })).unwrap()
}
fn ids(text: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(text).unwrap();
    v["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect()
}
fn damage_of(text: &str, id: &str) -> i64 {
    let v: Value = serde_json::from_str(text).unwrap();
    v["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap()["damage"].as_i64().unwrap()
}
const BASE_ITEMS: &[(&str, &str, i64)] = &[("sword", "damage", 5), ("shield", "armour", 3)];

#[test]
fn changes_in_different_places_merge_without_asking() {
    let r = Repo::new("apart", &[("items.json", &items(BASE_ITEMS)), ("player.cfg", b"speed = 5\njump = 2\n")]);
    let merged = r.merge(
        &[
            ("items.json", Some(&items(&[("sword", "damage", 7), ("shield", "armour", 3), ("potion", "heal", 10)]))),
            ("player.cfg", Some(b"speed = 6\njump = 2\n")),
        ],
        &[
            ("items.json", Some(&items(&[("sword", "damage", 5), ("shield", "armour", 3), ("bow", "damage", 4)]))),
            ("player.cfg", Some(b"speed = 5\njump = 3\n")),
        ],
    );
    assert!(matches!(merged, Merged::Merged(_)), "{merged:?}");
    assert_eq!(ids(&r.read("items.json")), ["sword", "shield", "potion", "bow"]);
    assert_eq!(damage_of(&r.read("items.json"), "sword"), 7);
    assert_eq!(r.read("player.cfg"), "speed = 6\njump = 3\n");
    assert!(!in_merge(&r.0));
}

#[test]
fn the_same_change_on_both_sides_is_not_a_clash() {
    let r = Repo::new("same", &[("player.cfg", b"speed = 5\n")]);
    let merged = r.merge(&[("player.cfg", Some(b"speed = 8\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    assert!(matches!(merged, Merged::Merged(_) | Merged::UpToDate), "{merged:?}");
    assert_eq!(r.read("player.cfg"), "speed = 8\n");
}

#[test]
fn a_clash_in_a_text_file_leaves_markers_and_waits_for_the_user() {
    let r = Repo::new("text", &[("player.cfg", b"speed = 5\njump = 2\n")]);
    let merged = r.merge(&[("player.cfg", Some(b"speed = 6\njump = 2\n"))], &[("player.cfg", Some(b"speed = 8\njump = 2\n"))]);
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["player.cfg"]), "{merged:?}");
    assert!(in_merge(&r.0));
    let text = r.read("player.cfg");
    assert!(has_markers(&text), "{text}");
    assert!(
        text.contains("<<<<<<< yours") && text.contains("speed = 6") && text.contains("speed = 8") && text.contains(">>>>>>> theirs"),
        "{text}"
    );
    assert!(finish_merge(&r.0, "too early").is_err(), "a merge with an open clash cannot be finished");
}

#[test]
fn keep_mine_takes_my_side_of_the_clash_and_keeps_their_other_work() {
    let r = Repo::new("mine", &[("items.json", &items(BASE_ITEMS))]);
    let merged = r.merge(
        &[("items.json", Some(&items(&[("sword", "damage", 7), ("shield", "armour", 3), ("potion", "heal", 10)])))],
        &[("items.json", Some(&items(&[("sword", "damage", 9), ("shield", "armour", 3), ("bow", "damage", 4)])))],
    );
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["items.json"]), "{merged:?}");
    resolve(&r.0, "items.json", "ours").unwrap();
    let text = r.read("items.json");
    assert_eq!(damage_of(&text, "sword"), 7);
    assert_eq!(ids(&text), ["sword", "shield", "potion", "bow"], "their new bow stays");
    assert!(r.conflicted().is_empty());
    finish_merge(&r.0, "merged").unwrap();
    assert!(!in_merge(&r.0));
}

#[test]
fn use_theirs_takes_their_side_of_the_clash_and_keeps_my_other_work() {
    let r = Repo::new("theirs", &[("items.json", &items(BASE_ITEMS))]);
    r.merge(
        &[("items.json", Some(&items(&[("sword", "damage", 7), ("shield", "armour", 3), ("potion", "heal", 10)])))],
        &[("items.json", Some(&items(&[("sword", "damage", 9), ("shield", "armour", 3), ("bow", "damage", 4)])))],
    );
    resolve(&r.0, "items.json", "theirs").unwrap();
    let text = r.read("items.json");
    assert_eq!(damage_of(&text, "sword"), 9);
    assert!(ids(&text).contains(&"potion".to_string()), "my new potion stays: {text}");
    assert!(ids(&text).contains(&"bow".to_string()));
}

#[test]
fn both_versions_of_a_clash_are_saved_in_the_rescue_folder() {
    let r = Repo::new("rescue", &[("player.cfg", b"speed = 5\n")]);
    r.merge(&[("player.cfg", Some(b"speed = 6\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    resolve(&r.0, "player.cfg", "ours").unwrap();
    let mut saved = vec![];
    for dir in std::fs::read_dir(r.0.join(".git").join(RESCUE)).unwrap().flatten() {
        for f in std::fs::read_dir(dir.path()).unwrap().flatten() {
            saved.push(std::fs::read_to_string(f.path()).unwrap_or_default());
        }
    }
    assert!(saved.iter().any(|s| s == "speed = 6\n") && saved.iter().any(|s| s == "speed = 8\n"), "{saved:?}");
}

#[test]
fn fix_by_hand_then_mark_as_fixed_finishes_the_merge() {
    let r = Repo::new("hand", &[("player.cfg", b"speed = 5\n")]);
    r.merge(&[("player.cfg", Some(b"speed = 6\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    std::fs::write(r.0.join("player.cfg"), "speed = 7\n").unwrap();
    assert!(!has_markers(&r.read("player.cfg")));
    mark_resolved(&r.0, "player.cfg").unwrap();
    finish_merge(&r.0, "fixed by hand").unwrap();
    assert_eq!(git::show(&r.0, "HEAD:player.cfg").unwrap(), b"speed = 7\n");
}

#[test]
fn markers_are_found_only_at_the_start_of_a_line() {
    assert!(has_markers("a\n<<<<<<< yours\nb\n=======\nc\n>>>>>>> theirs\n"));
    // How Markdown underlines a title.
    assert!(!has_markers("Title\n=======\n"));
    assert!(!has_markers("a = \"<<<<<<< not a marker\"\n// ======= banner =======\n"));
}

#[test]
fn keep_mine_in_a_text_file_keeps_their_other_lines() {
    let text = |speed: u32, jump: u32| format!("speed = {speed}\n\n\n\n\n\n\n\njump = {jump}\n").into_bytes();
    let r = Repo::new("mine-text", &[("player.cfg", &text(5, 2))]);
    let merged = r.merge(&[("player.cfg", Some(&text(6, 2)))], &[("player.cfg", Some(&text(8, 3)))]);
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["player.cfg"]), "{merged:?}");
    resolve(&r.0, "player.cfg", "ours").unwrap();
    assert_eq!(r.read("player.cfg").into_bytes(), text(6, 3));
}

#[test]
fn a_clash_that_is_being_fixed_by_hand_is_never_written_over() {
    let r = Repo::new("half-done", &[("player.cfg", b"speed = 5\n")]);
    r.merge(&[("player.cfg", Some(b"speed = 6\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    let file = r.0.join("player.cfg");
    std::fs::write(&file, "speed = 7 <<<<<<< not done yet\n").unwrap();
    // Later than the merge also where the clock of the disk is coarse.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
    assert_eq!(combine_untouched(&r.0), 0);
    assert_eq!(r.read("player.cfg"), "speed = 7 <<<<<<< not done yet\n");
}

#[test]
fn stored_changes_wait_while_a_clash_is_open() {
    let r = Repo::new("pop-clash", &[("player.cfg", b"speed = 5\n"), ("notes.txt", b"one\n")]);
    std::fs::write(r.0.join("notes.txt"), "stored\n").unwrap();
    stash_save(&r.0, "later").unwrap();
    let id = stash_list(&r.0)[0].id.clone();
    r.merge(&[("player.cfg", Some(b"speed = 6\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    std::fs::write(r.0.join("player.cfg"), "half fixed\n").unwrap();
    assert!(stash_pop(&r.0, &id).is_err());
    assert_eq!(r.read("player.cfg"), "half fixed\n");
    assert_eq!((r.conflicted(), stash_list(&r.0).len()), (vec!["player.cfg".to_string()], 1));
}

#[test]
fn each_side_of_stored_changes_that_clash_has_its_own_name() {
    let r = Repo::new("pop-names", &[("player.cfg", b"speed = 5\n")]);
    for (side, kept) in [("ours", "newer"), ("theirs", "stored")] {
        r.commit(&[("player.cfg", format!("speed = before {kept}\n").as_bytes())], "base");
        std::fs::write(r.0.join("player.cfg"), "speed = stored\n").unwrap();
        stash_save(&r.0, "later").unwrap();
        r.commit(&[("player.cfg", b"speed = newer\n")], "newer");
        assert!(stash_pop(&r.0, &stash_list(&r.0)[0].id).is_err());
        let text = r.read("player.cfg");
        assert!(text.contains("<<<<<<< newer\nspeed = newer") && text.contains("speed = stored\n>>>>>>> stored"), "{text}");
        resolve(&r.0, "player.cfg", side).unwrap();
        assert_eq!(r.read("player.cfg"), format!("speed = {kept}\n"));
    }
}

#[test]
fn stored_changes_stay_stored_while_a_new_file_of_them_is_missing() {
    let r = Repo::new("pop-new", &[("items.json", &items(BASE_ITEMS))]);
    std::fs::write(r.0.join("items.json"), items(&[("sword", "damage", 7), ("shield", "armour", 3)])).unwrap();
    std::fs::write(r.0.join("new.txt"), "stored\n").unwrap();
    stash_save(&r.0, "later").unwrap();
    let id = stash_list(&r.0)[0].id.clone();
    assert!(!new_files_back(&r.0, &id).unwrap());
    r.commit(&[("items.json", &items(&[("sword", "damage", 5), ("shield", "armour", 4)])), ("new.txt", b"another\n")], "newer");
    assert!(stash_pop(&r.0, &id).is_err());
    assert_eq!(r.read("new.txt"), "another\n");
    assert_eq!(stash_list(&r.0).len(), 1);
    std::fs::write(r.0.join("new.txt"), "stored\n").unwrap();
    assert!(new_files_back(&r.0, &id).unwrap());
}

#[test]
fn a_question_about_a_settled_file_deletes_nothing() {
    let r = Repo::new("settled", &[("player.cfg", b"speed = 5\n")]);
    r.merge(&[("player.cfg", Some(b"speed = 6\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    std::fs::write(r.0.join("player.cfg"), "speed = 7\n").unwrap();
    mark_resolved(&r.0, "player.cfg").unwrap();
    assert!(resolve(&r.0, "player.cfg", "ours").is_err());
    assert_eq!(r.read("player.cfg"), "speed = 7\n");
}

#[test]
fn uncommitted_work_waits_until_the_merge_is_over() {
    for finish in [true, false] {
        let r = Repo::new(&format!("shelf-{finish}"), &[("player.cfg", b"speed = 5\n"), ("notes.txt", b"one\n")]);
        git::run(&r.0, &["switch", "-q", "teammate"]).unwrap();
        r.commit(&[("player.cfg", b"speed = 8\n")], "theirs");
        git::run(&r.0, &["switch", "-q", "main"]).unwrap();
        r.commit(&[("player.cfg", b"speed = 6\n")], "mine");
        std::fs::write(r.0.join("notes.txt"), "one\nnot committed\n").unwrap();
        assert!(matches!(merge(&r.0, "teammate").unwrap(), Merged::Conflicts(_)));
        assert!(shelf::filled(&r.0));
        assert_eq!(r.read("notes.txt"), "one\n");
        if finish {
            resolve(&r.0, "player.cfg", "theirs").unwrap();
            finish_merge(&r.0, "merged").unwrap();
        } else {
            merge_abort(&r.0).unwrap();
        }
        assert_eq!(r.read("player.cfg"), if finish { "speed = 8\n" } else { "speed = 6\n" });
        assert_eq!(r.read("notes.txt"), "one\nnot committed\n");
        assert_eq!(file_states(&r.0).len(), 1, "the work is not part of the merge");
        assert!(!shelf::filled(&r.0));
    }
}

#[test]
fn cancel_goes_back_to_how_things_were() {
    let r = Repo::new("cancel", &[("player.cfg", b"speed = 5\n")]);
    r.merge(&[("player.cfg", Some(b"speed = 6\n"))], &[("player.cfg", Some(b"speed = 8\n"))]);
    merge_abort(&r.0).unwrap();
    assert!(!in_merge(&r.0));
    assert_eq!(r.read("player.cfg"), "speed = 6\n");
}

#[test]
fn deleted_on_one_side_and_changed_on_the_other_is_asked() {
    let r = Repo::new("deleted", &[("notes.txt", b"one\n")]);
    let merged = r.merge(&[("notes.txt", None)], &[("notes.txt", Some(b"one\ntwo\n"))]);
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["notes.txt"]), "{merged:?}");
    resolve(&r.0, "notes.txt", "theirs").unwrap();
    assert_eq!(r.read("notes.txt"), "one\ntwo\n");
    finish_merge(&r.0, "kept theirs").unwrap();
}

#[test]
fn deleted_on_one_side_can_stay_deleted() {
    let r = Repo::new("deleted-mine", &[("notes.txt", b"one\n")]);
    r.merge(&[("notes.txt", None)], &[("notes.txt", Some(b"one\ntwo\n"))]);
    resolve(&r.0, "notes.txt", "ours").unwrap();
    assert!(!r.0.join("notes.txt").exists());
    finish_merge(&r.0, "kept deleted").unwrap();
}

#[test]
fn a_clash_in_a_binary_file_is_asked_without_markers() {
    let base: &[u8] = b"\x00\x01base";
    let r = Repo::new("binary", &[("data.bin", base)]);
    let merged = r.merge(&[("data.bin", Some(b"\x00\x01mine"))], &[("data.bin", Some(b"\x00\x01theirs"))]);
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["data.bin"]), "{merged:?}");
    assert_eq!(std::fs::read(r.0.join("data.bin")).unwrap(), b"\x00\x01mine");
    resolve(&r.0, "data.bin", "theirs").unwrap();
    assert_eq!(std::fs::read(r.0.join("data.bin")).unwrap(), b"\x00\x01theirs");
}

#[test]
fn a_file_both_added_differently_has_no_common_version_and_is_asked() {
    let r = Repo::new("added", &[("readme.txt", b"x\n")]);
    let merged = r.merge(&[("new.txt", Some(b"mine\n"))], &[("new.txt", Some(b"theirs\n"))]);
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["new.txt"]), "{merged:?}");
    let text = r.read("new.txt");
    assert!(text.contains("mine") && text.contains("theirs") && has_markers(&text), "{text}");
}

#[test]
fn a_big_text_file_merges_changes_far_apart() {
    let base: String = (0..6000).map(|i| format!("line {i}\n")).collect();
    let r = Repo::new("big", &[("big.txt", base.as_bytes())]);
    let mine = base.replace("line 10\n", "line 10 mine\n");
    let theirs = base.replace("line 5000\n", "line 5000 theirs\n");
    let merged = r.merge(&[("big.txt", Some(mine.as_bytes()))], &[("big.txt", Some(theirs.as_bytes()))]);
    assert!(matches!(merged, Merged::Merged(_)), "{merged:?}");
    let text = r.read("big.txt");
    assert!(text.contains("line 10 mine\n") && text.contains("line 5000 theirs\n"));
}

#[test]
fn a_big_text_file_with_a_real_clash_is_asked() {
    let base: String = (0..6000).map(|i| format!("line {i}\n")).collect();
    let r = Repo::new("big-clash", &[("big.txt", base.as_bytes())]);
    let merged = r.merge(
        &[("big.txt", Some(base.replace("line 3000\n", "mine\n").as_bytes()))],
        &[("big.txt", Some(base.replace("line 3000\n", "theirs\n").as_bytes()))],
    );
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["big.txt"]), "{merged:?}");
}

#[test]
fn new_items_with_the_same_number_are_renumbered_not_a_clash() {
    // Inside Kiln's own project files (a zip with an id counter, next_id), the newer item is renumbered.
    use super::super::kiln_merge::{unzip, zip};
    let pack = |cards: &str, next: u64| {
        let doc = format!(r#"{{"boards":[{{"name":"Main","next_id":{next},"columns":[{{"name":"To do","cards":[{cards}]}}]}}]}}"#);
        zip(&[("board/boards.json".to_string(), doc.into_bytes())]).unwrap()
    };
    let base = pack(r#"{"id":1,"title":"Base","log":[]}"#, 1);
    let mine = pack(r#"{"id":1,"title":"Base","log":[]},{"id":2,"title":"Mine","log":[]}"#, 2);
    let theirs = pack(r#"{"id":1,"title":"Base","log":[]},{"id":2,"title":"Theirs","log":[]}"#, 2);
    let merged = merge_one("plan.kboard", Some(&base), &mine, &theirs).unwrap();
    assert!(!merged.clash, "{}", merged.note);
    let text = String::from_utf8(unzip(&merged.bytes).unwrap()[0].1.clone()).unwrap();
    assert!(text.contains("Mine") && text.contains("Theirs"), "{text}");
}

#[test]
fn the_same_id_with_different_content_and_no_counter_is_a_clash() {
    let base = br#"{"cards":[{"id":1,"title":"Base"}]}"#;
    let mine = br#"{"cards":[{"id":1,"title":"Base"},{"id":2,"title":"Mine"}]}"#;
    let theirs = br#"{"cards":[{"id":1,"title":"Base"},{"id":2,"title":"Theirs"}]}"#;
    assert!(merge_one("cards.json", Some(base), mine, theirs).unwrap().clash);
}

#[test]
fn a_clash_inside_a_kiln_zip_file_is_asked_and_keeps_the_rest() {
    use super::super::kiln_merge::{unzip, zip};
    let pack = |cards: &str| zip(&[("board/boards.json".to_string(), format!(r#"{{"cards":[{cards}]}}"#).into_bytes())]).unwrap();
    let base = pack(r#"{"id":1,"title":"Base"}"#);
    let r = Repo::new("zip", &[("plan.kboard", &base)]);
    let merged = r.merge(
        &[("plan.kboard", Some(&pack(r#"{"id":1,"title":"Mine"}"#)))],
        &[("plan.kboard", Some(&pack(r#"{"id":1,"title":"Theirs"},{"id":2,"title":"New"}"#)))],
    );
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["plan.kboard"]), "{merged:?}");
    resolve(&r.0, "plan.kboard", "ours").unwrap();
    let entries = unzip(&std::fs::read(r.0.join("plan.kboard")).unwrap()).unwrap();
    let text = String::from_utf8(entries[0].1.clone()).unwrap();
    assert!(text.contains("Mine") && text.contains("New") && !text.contains("Theirs"), "{text}");
}

#[cfg(feature = "m-engine")]
#[test]
fn a_clash_in_a_scene_is_asked_and_keeps_the_rest() {
    let base = "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node3D\"]\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\nfov = 70.0\n";
    let mine = base.replace("fov = 70.0", "fov = 90.0");
    let theirs = format!("{}\n[node name=\"Light\" type=\"OmniLight3D\" parent=\".\"]\n", base.replace("fov = 70.0", "fov = 60.0"));
    let r = Repo::new("scene", &[("main.tscn", base.as_bytes())]);
    let merged = r.merge(&[("main.tscn", Some(mine.as_bytes()))], &[("main.tscn", Some(theirs.as_bytes()))]);
    assert!(matches!(&merged, Merged::Conflicts(f) if f == &["main.tscn"]), "{merged:?}");
    resolve(&r.0, "main.tscn", "ours").unwrap();
    let text = r.read("main.tscn");
    assert!(text.contains("fov = 90.0") && text.contains("Light"), "{text}");
}

/// The merge driver git runs for command-line merges: `kiln --git-merge-driver base mine theirs name`.
fn drive(tag: &str, base: &[u8], mine: &[u8], theirs: &[u8], name: &str) -> (i32, Vec<u8>) {
    let d = std::env::temp_dir().join(format!("kiln-driver-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let paths = [d.join("base"), d.join("mine"), d.join("theirs")];
    for (p, b) in paths.iter().zip([base, mine, theirs]) {
        std::fs::write(p, b).unwrap();
    }
    let args: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).chain([name.to_string()]).collect();
    let code = super::super::kiln_merge::run_driver(&args);
    let out = std::fs::read(&paths[1]).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (code, out)
}

#[test]
fn the_driver_merges_what_it_can_and_says_merged() {
    let (code, out) = drive(
        "clean",
        &items(BASE_ITEMS),
        &items(&[("sword", "damage", 7), ("shield", "armour", 3)]),
        &items(&[("sword", "damage", 5), ("shield", "armour", 3), ("bow", "damage", 4)]),
        "items.json",
    );
    assert_eq!(code, 0);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(damage_of(&text, "sword"), 7);
    assert_eq!(ids(&text), ["sword", "shield", "bow"]);
}

#[test]
fn the_driver_leaves_markers_for_a_text_clash_and_says_conflict() {
    let (code, out) = drive("text", b"speed = 5\n", b"speed = 6\n", b"speed = 8\n", "player.cfg");
    assert_ne!(code, 0, "git must stop the merge");
    let text = String::from_utf8(out).unwrap();
    assert!(has_markers(&text) && text.contains("speed = 6") && text.contains("speed = 8"), "{text}");
}

#[test]
fn the_driver_keeps_mine_untouched_for_a_binary_clash_and_says_conflict() {
    let (code, out) = drive("binary", b"\x00base", b"\x00mine", b"\x00theirs", "data.bin");
    assert_ne!(code, 0);
    assert_eq!(out, b"\x00mine");
}

#[test]
fn the_driver_with_no_common_version_still_merges_json() {
    let (code, out) = drive("nobase", b"", br#"{"a":1}"#, br#"{"b":2}"#, "x.json");
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    let v: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!((v["a"].as_i64(), v["b"].as_i64()), (Some(1), Some(2)));
}

/// `save.log` is ignored: a teammate has it in git all the same, and it holds other text here.
fn ignored_here(tag: &str) -> Repo {
    let r = Repo::new(tag, &[(".gitignore", b"*.log\n"), ("a.txt", b"a\n")]);
    git::run(&r.0, &["switch", "-q", "teammate"]).unwrap();
    std::fs::write(r.0.join("save.log"), "theirs\n").unwrap();
    git::run(&r.0, &["add", "-f", "save.log"]).unwrap();
    git::run(&r.0, &["commit", "-q", "-m", "a log"]).unwrap();
    git::run(&r.0, &["switch", "-q", "main"]).unwrap();
    std::fs::write(r.0.join("save.log"), "mine\n").unwrap();
    r
}

#[test]
fn a_merge_switch_or_rebase_stops_before_it_replaces_an_ignored_file() {
    let r = ignored_here("ignored");
    let stopped = |done: Result<()>| {
        let why = format!("{:#}", done.unwrap_err());
        assert!(why.contains("save.log") && why.contains("Move or delete"), "{why}");
        assert_eq!(r.read("save.log"), "mine\n");
        assert!(!in_merge(&r.0));
    };
    stopped(super::super::net::checkout(&r.0, "teammate"));
    stopped(rebase(&r.0, "teammate").map(|_| ()));
    // Moving forward, then a merge of two sides, both with work that is not committed.
    std::fs::write(r.0.join("a.txt"), "edited\n").unwrap();
    stopped(merge(&r.0, "teammate").map(|_| ()));
    r.commit(&[("b.txt", b"b\n")], "mine");
    std::fs::write(r.0.join("a.txt"), "edited again\n").unwrap();
    stopped(merge(&r.0, "teammate").map(|_| ()));
    assert_eq!(r.read("a.txt"), "edited again\n");
    assert!(!shelf::filled(&r.0));
    std::fs::remove_file(r.0.join("save.log")).unwrap();
    merge(&r.0, "teammate").unwrap();
    assert_eq!((r.read("save.log"), r.read("a.txt")), ("theirs\n".to_string(), "edited again\n".to_string()));
}

#[test]
fn a_file_taken_out_of_git_and_ignored_does_not_stop_a_merge() {
    let r = Repo::new("untracked-since", &[("own.cfg", b"common\n"), ("a.txt", b"a\n")]);
    git::run(&r.0, &["switch", "-q", "teammate"]).unwrap();
    r.commit(&[("a.txt", b"theirs\n")], "theirs");
    git::run(&r.0, &["switch", "-q", "main"]).unwrap();
    git::run(&r.0, &["rm", "-q", "--cached", "own.cfg"]).unwrap();
    r.commit(&[(".gitignore", b"own.cfg\n"), ("own.cfg", b"mine\n")], "mine");
    merge(&r.0, "teammate").unwrap();
    assert_eq!((r.read("own.cfg"), r.read("a.txt")), ("mine\n".to_string(), "theirs\n".to_string()));
}

#[test]
fn going_back_or_copying_a_commit_stops_before_it_replaces_an_ignored_file() {
    use super::super::history;
    let r = Repo::new("ignored-undo", &[("own.cfg", b"common\n"), ("a.txt", b"a\n")]);
    r.change(&[("own.cfg", None), (".gitignore", Some(b"own.cfg\n"))], "out of git");
    r.commit(&[("a.txt", b"b\n")], "later");
    std::fs::write(r.0.join("own.cfg"), "mine\n").unwrap();
    let tip = git::commit_id(&r.0, "HEAD");
    let stopped = |r: &Repo, file: &str, done: Result<String>| {
        let why = format!("{:#}", done.unwrap_err());
        assert!(why.contains(file) && why.contains("Nothing was changed"), "{why}");
        assert_eq!(r.read(file), "mine\n");
    };
    stopped(&r, "own.cfg", reset_hard(&r.0, "HEAD~2").map(|_| String::new()));
    stopped(&r, "own.cfg", revert_commit(&r.0, "HEAD~1"));
    stopped(&r, "own.cfg", history::rewrite(&r.0, &history::editable(&r.0, 2)));
    assert_eq!(git::commit_id(&r.0, "HEAD"), tip);
    // What the newer commits do not touch is no reason to stop.
    reset_hard(&r.0, "HEAD~1").unwrap();
    assert_eq!((r.read("own.cfg"), r.read("a.txt")), ("mine\n".to_string(), "a\n".to_string()));
    let r = ignored_here("ignored-copy");
    stopped(&r, "save.log", cherry_pick(&r.0, "teammate"));
}
