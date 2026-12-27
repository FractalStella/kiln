use super::*;

#[test]
fn a_setup_survives_a_trip_through_the_tres() {
    let setup = json!({
        "actors": {"hero": {"name": "Hero \"H\"", "hp": 60, "stats": {"attack": 14, "magic": 8}, "skills": ["fire"], "growth": {"hp": 10}}},
        "enemies": {"slime": {"name": "Slime", "hp": 20, "weak": {"fire": 2.0}, "actions": [{"skill": "attack", "weight": 3}],
                    "phases": [{"hp_below": 0.5, "say": "Line one\nline two"}]}},
        "skills": {"fire": {"name": "Fire", "mp": 3, "base": 4.0, "scale": 1.5, "ranged": true}},
        "states": {"sleep": {"name": "Sleep", "turns": 2, "skip": true}},
        "troops": {"slimes": {"enemies": ["slime", "slime"], "can_escape": false}},
    });
    let file = to_tres(&setup);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnBattleSetup\""), "{file}");
    assert!(file.contains("res://addons/kiln_battle/battle_enemy.gd"));
    assert_eq!(from_tres(&file), setup);
}

#[test]
fn a_missing_file_is_an_empty_setup() {
    assert_eq!(read(Path::new("/no/such/project")), json!({}));
}
