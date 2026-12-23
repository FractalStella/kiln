#[test]
fn pins_default_to_what_is_on_the_wall_and_swap_when_full() {
    let wall = ["paint", "engine", "story"];
    assert_eq!(super::shown_pins(None, &wall), ["engine", "paint"]);
    assert!(super::shown_pins(Some(&[]), &wall).is_empty());
    let six: Vec<String> = ["a", "b", "c", "d", "e", "f"].map(String::from).to_vec();
    assert_eq!(super::place_pin(&six, "z", 2), ["a", "b", "z", "d", "e", "f"]);
    assert_eq!(super::place_pin(&six, "a", 3), ["b", "c", "d", "a", "e", "f"]);
    assert_eq!(super::place_pin(&six[..2], "z", 9), ["a", "b", "z"]);
}
#[test]
fn every_group_has_a_column_at_any_width() {
    let count = |g: &str| crate::suite::MODULES.iter().filter(|m| m.group == g).count();
    for n in 1..=5 {
        let cols = super::columns(count, n, &[]);
        assert!(cols.len() <= n);
        for g in crate::suite::GROUPS {
            assert_eq!(cols.iter().flatten().filter(|x| **x == g.id).count(), 1, "{} at {n} columns", g.id);
        }
    }
}
#[test]
fn the_project_row_lists_only_modules_with_files_latest_first() {
    let wall: Vec<&'static crate::suite::Module> =
        ["paint", "model", "story", "team"].iter().map(|id| crate::suite::module(id).unwrap()).collect();
    let mut used = std::collections::BTreeMap::new();
    let mut last = std::collections::BTreeMap::new();
    assert!(super::in_this_project(&wall, &used, &last).is_empty());
    used.insert("story", 1usize);
    used.insert("paint", 2);
    let row = |last: &_| -> Vec<(&str, usize)> { super::in_this_project(&wall, &used, last).iter().map(|(m, n)| (m.id, *n)).collect() };
    assert_eq!(row(&last), vec![("paint", 2), ("story", 1)], "no times: wall order");
    let t = std::time::SystemTime::UNIX_EPOCH;
    last.insert("paint", t + std::time::Duration::from_secs(10));
    last.insert("story", t + std::time::Duration::from_secs(20));
    assert_eq!(row(&last), vec![("story", 1), ("paint", 2)], "the latest used comes first");
    assert_eq!((super::file_count(1), super::file_count(3)), ("1 file".to_string(), "3 files".to_string()));
}

#[test]
fn wall_history_undoes_and_redoes_one_change_at_a_time() {
    let mut h = super::History::default();
    h.changed(1, &1);
    assert!(!h.can_undo(), "no change, no undo step");
    h.changed(1, &2);
    h.changed(2, &3);
    assert_eq!(h.undo(3), Some(2));
    assert_eq!(h.undo(2), Some(1));
    assert_eq!(h.undo(1), None);
    assert_eq!(h.redo(1), Some(2));
    h.changed(2, &5);
    assert_eq!(h.redo(5), None, "a new change drops the redo steps");
}

#[test]
fn enter_finds_a_file_by_part_of_its_name() {
    let m = crate::suite::module("paint").unwrap();
    let t = std::time::SystemTime::UNIX_EPOCH;
    let files =
        vec![(t, std::path::PathBuf::from("/game/art/Hero_Walk.kpaint"), m), (t, std::path::PathBuf::from("/game/art/tree.kpaint"), m)];
    assert_eq!(super::first_file(&files, "walk").map(|x| x.1.clone()), Some(files[0].1.clone()));
    assert_eq!(super::first_file(&files, "tree").map(|x| x.1.clone()), Some(files[1].1.clone()));
    assert!(super::first_file(&files, "art").is_none(), "only the name counts, not the folder");
}
