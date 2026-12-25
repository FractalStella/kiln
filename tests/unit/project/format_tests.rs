use super::*;

#[test]
fn save_doc_and_load_doc_round_trip_outside_a_project() {
    let d = std::env::temp_dir().join(format!("kiln-fmt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("a.kiln");
    save_doc(&p, &[("doc.json".into(), b"{}".to_vec())]).unwrap();
    assert!(matches!(pack::peek(&p).unwrap(), pack::Ident::Binary { ref kind, .. } if kind == pack::AUTOSAVE_KIND));
    assert_eq!(load_doc(&p).unwrap()["doc.json"], b"{}".to_vec());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_game_file_with_conflict_marks_is_kept_before_it_is_replaced() {
    let game = tempfile::tempdir().unwrap();
    std::fs::write(game.path().join("game.kgame"), "").unwrap();
    std::fs::create_dir_all(game.path().join("kiln")).unwrap();
    let file = game.path().join("kiln/moments.json");
    let overwritten = game.path().join(".kiln/overwritten");
    super::save_game_json(&file, "[1]").unwrap();
    super::save_game_json(&file, "[2]").unwrap();
    assert!(!overwritten.exists(), "a file that reads well needs no copy");
    std::fs::write(&file, "<<<<<<< mine\n[3]\n").unwrap();
    super::save_game_json(&file, "[]").unwrap();
    let kept = std::fs::read_dir(overwritten).unwrap().next().unwrap().unwrap().path();
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "<<<<<<< mine\n[3]\n");
}
