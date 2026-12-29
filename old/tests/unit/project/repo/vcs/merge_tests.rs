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
