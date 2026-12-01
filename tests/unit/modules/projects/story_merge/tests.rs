use super::*;
use serde_json::json;

fn node(id: &str, text: &str) -> Value {
    json!({"id": id, "text": text})
}
fn story(nodes: Vec<Value>, chars: Vec<Value>) -> Value {
    json!({"dialogue": {"graphs": [{"id": "g1", "name": "Intro", "start": "n0", "nodes": nodes, "groups": []}], "characters": chars, "functions": [], "variables": []}, "images": [], "next_img": 0})
}

#[test]
fn two_writers_keep_both_lines() {
    let base = story(vec![node("n0", "start"), node("n1", "Hi")], vec![]);
    let mine = story(vec![node("n0", "start"), node("n1", "Hello there"), node("n2", "Mine")], vec![]);
    let theirs = story(vec![node("n0", "start"), node("n1", "Hi"), node("n3", "Theirs")], vec![json!({"id": "c1", "name": "Ann", "portraits": []})]);
    let out = combine_story_json(Some(&base), &mine, &theirs);
    let nodes = out["dialogue"]["graphs"][0]["nodes"].as_array().unwrap();
    let texts: Vec<&str> = nodes.iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!(texts, vec!["start", "Hello there", "Mine", "Theirs"]);
    assert_eq!(out["dialogue"]["characters"][0]["name"], "Ann");
}

#[test]
fn a_line_deleted_by_one_writer_stays_deleted() {
    let base = story(vec![node("n0", "start"), node("n1", "Old")], vec![]);
    let mine = story(vec![node("n0", "start")], vec![]);
    let theirs = story(vec![node("n0", "start"), node("n1", "Old"), node("n2", "New")], vec![]);
    let out = combine_story_json(Some(&base), &mine, &theirs);
    let ids: Vec<&str> = out["dialogue"]["graphs"][0]["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["n0", "n2"]);
}

#[test]
fn clashing_portrait_pictures_are_renumbered() {
    let with = |png: &[u8], name: &str| {
        let doc = json!({"dialogue": {"graphs": [], "characters": [{"id": name, "name": name, "portraits": [{"name": "neutral", "tex": 1}]}], "functions": [], "variables": []}, "images": [{"id": 1, "name": name}], "next_img": 1});
        zip(&[(DOC.to_string(), serde_json::to_vec(&doc).unwrap()), ("dialogue/img/1.png".to_string(), png.to_vec())]).unwrap()
    };
    let out = combine_stories(None, &with(b"mine", "a"), &with(b"theirs", "b")).unwrap();
    let e = unzip(&out).unwrap();
    let doc: Value = serde_json::from_slice(&e.iter().find(|x| x.0 == DOC).unwrap().1).unwrap();
    let chars = doc["dialogue"]["characters"].as_array().unwrap();
    assert_eq!(chars.len(), 2);
    assert_eq!(chars[1]["portraits"][0]["tex"], 2);
    assert_eq!(e.iter().find(|x| x.0 == "dialogue/img/2.png").unwrap().1, b"theirs");
    assert_eq!(e.iter().find(|x| x.0 == "dialogue/img/1.png").unwrap().1, b"mine");
}
