use super::*;

#[test]
fn goals_survive_a_trip_through_the_tres() {
    let goals = vec![
        json!({"id": "rich", "name": "Rich \"R\"", "desc": "Hold gold, lots", "tag": "side", "hidden": true, "target": 100, "needs": []}),
        json!({"id": "all", "name": "All", "desc": "", "tag": "", "hidden": false, "target": 0, "needs": ["rich", "a, b"]}),
    ];
    let file = to_tres(&goals);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnGoals\""), "{file}");
    assert!(file.contains("res://addons/kiln_achievements/goal.gd"));
    let back = from_tres(&file);
    assert_eq!(back, goals);
}

#[test]
fn a_missing_file_has_no_goals() {
    assert!(read(Path::new("/no/such/project")).is_empty());
}
