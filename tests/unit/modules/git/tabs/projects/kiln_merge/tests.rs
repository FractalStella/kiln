use super::*;
use crate::modules::git::tabs::projects::{net, vcs};
use serde_json::json;

fn card(id: u64, title: &str) -> Value {
    json!({"id": id, "title": title, "log": []})
}
fn board(cards: Vec<Value>, next: u64) -> Value {
    json!({"boards": [{"name": "Main", "next_id": next, "columns": [{"name": "To do", "cards": cards}]}]})
}
fn kboard(doc: &Value) -> Vec<u8> {
    zip(&[("board/boards.json".to_string(), serde_json::to_vec(doc).unwrap())]).unwrap()
}
fn doc_of(bytes: &[u8], name: &str) -> Value {
    let e = unzip(bytes).unwrap();
    serde_json::from_slice(&e.iter().find(|x| x.0 == name).unwrap().1).unwrap()
}
fn titles(doc: &Value) -> Vec<String> {
    doc["boards"][0]["columns"][0]["cards"].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap().to_string()).collect()
}

#[test]
fn both_teammates_add_a_card_with_the_same_number() {
    let base = kboard(&board(vec![card(1, "Base")], 1));
    let mine = kboard(&board(vec![card(1, "Base"), card(2, "Mine")], 2));
    let theirs = kboard(&board(vec![card(1, "Base"), card(2, "Theirs")], 2));
    let (out, r) = merge_file("plan.kboard", Some(&base), &mine, &theirs).unwrap();
    let doc = doc_of(&out, "board/boards.json");
    assert_eq!(titles(&doc), vec!["Base", "Mine", "Theirs"]);
    let ids: Vec<u64> = doc["boards"][0]["columns"][0]["cards"].as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert_eq!(r.renumbered, 1);
    assert!(!serde_json::to_string(&doc).unwrap().contains("__kiln_new"));
}

#[test]
fn a_card_one_teammate_deleted_stays_deleted() {
    let base = kboard(&board(vec![card(1, "Old"), card(2, "Keep")], 2));
    let mine = kboard(&board(vec![card(2, "Keep")], 2));
    let theirs = kboard(&board(vec![card(1, "Old"), card(2, "Keep edited")], 2));
    let (out, _) = merge_file("plan.kboard", Some(&base), &mine, &theirs).unwrap();
    assert_eq!(titles(&doc_of(&out, "board/boards.json")), vec!["Keep edited"]);
}

#[test]
fn different_fields_of_one_item_both_survive() {
    let base = json!({"nodes": [{"id": "n1", "text": "Hi", "x": 0}]});
    let mine = json!({"nodes": [{"id": "n1", "text": "Hi", "x": 50}]});
    let theirs = json!({"nodes": [{"id": "n1", "text": "Hello", "x": 0}]});
    let mut r = Report::default();
    let out = merge_json(Some(&base), &mine, theirs, "doc", &mut r);
    assert_eq!(out["nodes"][0], json!({"id": "n1", "text": "Hello", "x": 50}));
    assert!(r.both_changed.is_empty());
}

#[test]
fn same_spot_changed_by_both_keeps_mine_and_says_so() {
    let base = json!({"title": "A"});
    let (mine, theirs) = (json!({"title": "B"}), json!({"title": "C"}));
    let mut r = Report::default();
    assert_eq!(merge_json(Some(&base), &mine, theirs, "doc", &mut r)["title"], "B");
    assert_eq!(r.both_changed.len(), 1);
    assert!(r.summary().contains("kiln-rescue"));
}

#[test]
fn long_text_is_combined_line_by_line() {
    let base = json!({"body": "one\ntwo\nthree\n"});
    let mine = json!({"body": "ONE\ntwo\nthree\n"});
    let theirs = json!({"body": "one\ntwo\nTHREE\n"});
    let mut r = Report::default();
    assert_eq!(merge_json(Some(&base), &mine, theirs, "doc", &mut r)["body"], "ONE\ntwo\nTHREE\n");
}

#[test]
fn plain_lists_keep_both_additions() {
    let base = json!({"tags": ["a", "b"]});
    let mine = json!({"tags": ["a", "b", "mine"]});
    let theirs = json!({"tags": ["theirs", "a"]});
    let mut r = Report::default();
    let out = merge_json(Some(&base), &mine, theirs, "doc", &mut r);
    assert_eq!(out["tags"], json!(["theirs", "a", "mine"]));
}

#[test]
fn counters_take_the_larger_number() {
    let base = json!({"next_id": 3});
    let mut r = Report::default();
    assert_eq!(merge_json(Some(&base), &json!({"next_id": 5}), json!({"next_id": 4}), "doc", &mut r)["next_id"], 5);
    assert!(r.both_changed.is_empty());
}

fn png(px: &[u8]) -> Vec<u8> {
    crate::imgfmt::png(2, 1, px, image::ExtendedColorType::Rgba8).unwrap()
}

#[test]
fn two_painters_on_one_layer_keep_both_strokes() {
    let base = png(&[0, 0, 0, 255, 0, 0, 0, 255]);
    let mine = png(&[255, 0, 0, 255, 0, 0, 0, 255]);
    let theirs = png(&[0, 0, 0, 255, 0, 0, 255, 255]);
    let (out, r) = merge_file("l.png", Some(&base), &mine, &theirs).unwrap();
    assert_eq!(crate::imgfmt::decode_rgba(&out).unwrap().2, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    assert!(r.both_changed.is_empty());
}

#[test]
fn new_pictures_with_the_same_number_are_renumbered_with_their_links() {
    let doc = |name: &str| json!({"images": [{"id": 1, "name": "base"}, {"id": 2, "name": name}], "characters": [{"id": format!("c-{name}"), "portraits": [{"name": "neutral", "tex": 2}]}]});
    let base = zip(&[
        ("d/doc.json".into(), serde_json::to_vec(&json!({"images": [{"id": 1, "name": "base"}], "characters": []})).unwrap()),
        ("d/img/1.png".into(), b"base".to_vec()),
    ])
    .unwrap();
    let side = |name: &str, px: &[u8]| {
        zip(&[
            ("d/doc.json".into(), serde_json::to_vec(&doc(name)).unwrap()),
            ("d/img/1.png".into(), b"base".to_vec()),
            ("d/img/2.png".into(), px.to_vec()),
        ])
        .unwrap()
    };
    let (out, _) = merge_file("s.kstory", Some(&base), &side("mine", b"MINE"), &side("theirs", b"THEIRS")).unwrap();
    let e = unzip(&out).unwrap();
    let get = |n: &str| e.iter().find(|x| x.0 == n).map(|x| x.1.clone());
    assert_eq!(get("d/img/2.png").unwrap(), b"MINE");
    assert_eq!(get("d/img/3.png").unwrap(), b"THEIRS");
    let d: Value = serde_json::from_slice(&get("d/doc.json").unwrap()).unwrap();
    let chars = d["characters"].as_array().unwrap();
    assert_eq!(chars.len(), 2);
    assert_eq!(chars[0]["portraits"][0]["tex"], 2);
    assert_eq!(chars[1]["portraits"][0]["tex"], 3);
    assert_eq!(d["images"].as_array().unwrap().len(), 3);
}

fn merged(base: Value, mine: Value, theirs: Value) -> (Value, usize) {
    let mut r = Report::default();
    let out = merge_json(Some(&base), &mine, theirs, "doc", &mut r);
    (out, r.both_changed.len())
}

#[test]
fn a_position_is_merged_number_by_number() {
    let at = |x: f64, y: f64| json!({"at": [x, y, 0.0]});
    assert_eq!(merged(at(0.0, 0.0), at(1.5, 0.0), at(0.0, 2.5)), (at(1.5, 2.5), 0));
    let (out, clashes) = merged(at(0.0, 0.0), at(1.5, 0.0), at(3.5, 0.0));
    assert_eq!((out, clashes), (at(1.5, 0.0), 1), "never four numbers in a position");
}

#[test]
fn a_field_one_removed_and_the_other_changed_is_asked() {
    let base = json!({"name": "Door", "lock": "red"});
    let (out, clashes) = merged(base.clone(), json!({"name": "Door"}), json!({"name": "Door", "lock": "blue"}));
    assert_eq!((out["lock"].as_str(), clashes), (Some("blue"), 1));
    let (out, clashes) = merged(base.clone(), json!({"name": "Door", "lock": "blue"}), json!({"name": "Door"}));
    assert_eq!((out["lock"].as_str(), clashes), (Some("blue"), 1));
    let (out, clashes) = merged(base.clone(), json!({"name": "Gate", "lock": "red"}), json!({"name": "Door"}));
    assert_eq!((out, clashes), (json!({"name": "Gate"}), 0));
}

#[test]
fn pixels_both_painted_are_asked() {
    let base = png(&[0, 0, 0, 255, 0, 0, 0, 255]);
    let mine = png(&[255, 0, 0, 255, 0, 0, 0, 255]);
    let theirs = png(&[0, 255, 0, 255, 0, 0, 255, 255]);
    let (out, r) = merge_file("l.png", Some(&base), &mine, &theirs).unwrap();
    assert_eq!(crate::imgfmt::decode_rgba(&out).unwrap().2, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    assert_eq!(r.both_changed, ["l.png"]);
}

#[test]
fn a_merged_json_file_keeps_how_it_was_written() {
    let text = |a: u8, b: u8| format!("{{\n\t\"a\": {a},\n\t\"b\": {b}\n}}\n");
    let (out, r) = merge_file("x.json", Some(text(1, 1).as_bytes()), text(2, 1).as_bytes(), text(1, 2).as_bytes()).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), text(2, 2));
    assert!(r.both_changed.is_empty());
}

#[test]
fn a_text_clash_keeps_mine_there_and_the_rest_of_theirs() {
    let text = |a: &str, b: &str| format!("{a}\n1\n2\n3\n4\n5\n6\n{b}\n");
    let (out, r) =
        merge_file("a.txt", Some(text("a", "b").as_bytes()), text("mine", "b").as_bytes(), text("theirs", "new").as_bytes()).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), text("mine", "new"));
    assert_eq!(r.both_changed, ["a.txt"]);
}

fn repo_pair(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let make = |name: &str| {
        let d = std::env::temp_dir().join(format!("kiln-merge-{tag}-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    };
    let setup = |d: &std::path::Path| {
        crate::platform::git::run(d, &["config", "user.name", "t"]).unwrap();
        crate::platform::git::run(d, &["config", "user.email", "t@example.com"]).unwrap();
    };
    let origin = make("origin");
    std::fs::create_dir_all(&origin).unwrap();
    crate::platform::git::init(&origin).unwrap();
    setup(&origin);
    std::fs::write(origin.join("plan.kboard"), kboard(&board(vec![card(1, "Base")], 1))).unwrap();
    commit(&origin, "base");
    let mine = make("mine");
    crate::platform::git::run_command(crate::platform::git::bare().args(["clone", "-q"]).arg(&origin).arg(&mine)).unwrap();
    setup(&mine);
    (origin, mine)
}
fn commit(dir: &std::path::Path, msg: &str) {
    vcs::stage_all(dir).unwrap();
    vcs::commit_staged(dir, msg, false).unwrap();
}

#[test]
fn a_pull_combines_a_board_both_teammates_changed() {
    let (origin, mine) = repo_pair("pull");
    std::fs::write(origin.join("plan.kboard"), kboard(&board(vec![card(1, "Base"), card(2, "Theirs")], 2))).unwrap();
    commit(&origin, "theirs");
    std::fs::write(mine.join("plan.kboard"), kboard(&board(vec![card(1, "Base"), card(2, "Mine")], 2))).unwrap();
    commit(&mine, "mine");
    let pulled = net::pull(&mine);
    assert!(pulled.is_ok(), "{pulled:?}");
    assert!(!vcs::in_merge(&mine));
    let t = titles(&doc_of(&std::fs::read(mine.join("plan.kboard")).unwrap(), "board/boards.json"));
    assert_eq!(t, vec!["Base", "Mine", "Theirs"]);
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_pull_keeps_work_that_was_not_committed() {
    let (origin, mine) = repo_pair("wip");
    std::fs::write(origin.join("plan.kboard"), kboard(&board(vec![card(1, "Base"), card(2, "Theirs")], 2))).unwrap();
    std::fs::write(origin.join("notes.txt"), "from them\n").unwrap();
    commit(&origin, "theirs");
    std::fs::write(mine.join("plan.kboard"), kboard(&board(vec![card(1, "Base edited")], 1))).unwrap();
    let pulled = net::pull(&mine);
    assert!(pulled.is_ok(), "{pulled:?}");
    let t = titles(&doc_of(&std::fs::read(mine.join("plan.kboard")).unwrap(), "board/boards.json"));
    assert_eq!(t, vec!["Base edited", "Theirs"]);
    assert_eq!(std::fs::read_to_string(mine.join("notes.txt")).unwrap(), "from them\n");
    assert!(vcs::has_tracked_changes(&mine));
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
