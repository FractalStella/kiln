use super::*;
use serde_json::json;
fn card(id: u64, title: &str, log: usize) -> Value {
    json!({"id": id, "title": title, "created": "2026-12-01", "log": (0..log).map(|i| json!(["2026-12-01", format!("step {i}")])).collect::<Vec<_>>(), "comments": []})
}
fn board(cols: Vec<(&str, Vec<Value>)>, next: u64) -> Value {
    json!({"boards": [{"name": "Board", "next_id": next, "columns": cols.into_iter().map(|(n, c)| json!({"name": n, "cards": c})).collect::<Vec<_>>()}]})
}
#[test]
fn both_teammates_keep_their_cards() {
    let base = card(1, "Shared", 1);
    let mine = board(vec![("To do", vec![base.clone(), card(2, "Mine", 1)]), ("Done", vec![])], 2);
    let mut moved = base.clone();
    moved["log"] = json!([["2026-12-01", "Created"], ["2026-12-01", "To do → Done"]]);
    let theirs = board(vec![("To do", vec![card(2, "Theirs", 1)]), ("Done", vec![moved])], 2);
    let out = combine_boards_json(&mine, &theirs);
    let all: Vec<(String, String, u64)> = cards(&out["boards"][0])
        .into_iter()
        .map(|(col, k)| (col, k["title"].as_str().unwrap().to_string(), k["id"].as_u64().unwrap()))
        .collect();
    assert!(all.contains(&("To do".into(), "Mine".into(), 2)));
    assert!(all.contains(&("To do".into(), "Theirs".into(), 3)), "a clashing id gets a new number: {all:?}");
    assert!(all.contains(&("Done".into(), "Shared".into(), 1)), "the card with more history wins: {all:?}");
    assert_eq!(all.len(), 3);
    assert_eq!(out["boards"][0]["next_id"], 3);
}
#[test]
fn a_board_conflict_in_git_is_combined() {
    use crate::tabs::projects::{net, vcs};
    let kboard = |doc: &Value| zip(&[("board/boards.json".to_string(), serde_json::to_vec(doc).unwrap())]).unwrap();
    let make = |name: &str| {
        let d = std::env::temp_dir().join(format!("kiln-boardmerge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    };
    let commit = |dir: &std::path::Path, msg: &str| {
        vcs::stage_all(dir).unwrap();
        vcs::commit_staged(dir, msg, false).unwrap();
    };
    let setup = |r: &git2::Repository| {
        let mut c = r.config().unwrap();
        c.set_str("user.name", "t").unwrap();
        c.set_str("user.email", "t@example.com").unwrap();
    };
    let origin = make("origin");
    std::fs::create_dir_all(&origin).unwrap();
    setup(&git2::Repository::init(&origin).unwrap());
    std::fs::write(origin.join("plan.kboard"), kboard(&board(vec![("To do", vec![card(1, "Base", 1)])], 1))).unwrap();
    commit(&origin, "base");
    let mine = make("mine");
    setup(&git2::Repository::clone(origin.to_str().unwrap(), &mine).unwrap());
    std::fs::write(origin.join("plan.kboard"), kboard(&board(vec![("To do", vec![card(1, "Base", 1), card(2, "Theirs", 1)])], 2))).unwrap();
    commit(&origin, "theirs");
    std::fs::write(mine.join("plan.kboard"), kboard(&board(vec![("To do", vec![card(1, "Base", 1), card(2, "Mine", 1)])], 2))).unwrap();
    commit(&mine, "mine");
    assert!(net::pull(&mine, "").is_err());
    vcs::combine_board_conflict(&mine, "plan.kboard").unwrap();
    vcs::finish_merge(&mine, "merged").unwrap();
    let bytes = std::fs::read(mine.join("plan.kboard")).unwrap();
    let entries = unzip(&bytes).unwrap();
    let doc: Value = serde_json::from_slice(&entries.iter().find(|e| e.0 == "board/boards.json").unwrap().1).unwrap();
    let titles: Vec<String> = cards(&doc["boards"][0]).into_iter().map(|(_, k)| k["title"].as_str().unwrap().to_string()).collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    assert!(titles.contains(&"Mine".to_string()) && titles.contains(&"Theirs".to_string()));
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
