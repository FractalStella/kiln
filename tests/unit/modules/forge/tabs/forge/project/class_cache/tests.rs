use super::*;

#[test]
fn the_cache_lists_every_class_name_with_its_base_and_round_trips() {
    let dir = std::env::temp_dir().join(format!("kiln-class-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".godot")).unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/stats.gd"), "class_name EnemyStats\nextends Resource\n\n@export var hp := 3\n").unwrap();
    std::fs::write(dir.join("boss_stats.gd"), "@tool\n@icon(\"res://boss.svg\")\nclass_name BossStats extends \"res://data/stats.gd\"\n")
        .unwrap();
    std::fs::write(dir.join("helper.gd"), "extends Node\n").unwrap();
    std::fs::write(dir.join(".godot/global_script_class_cache.cfg"), "list=[{\n\"base\": &\"Node\",\n\"class\": &\"Sharp\",\n\"icon\": \"\",\n\"is_abstract\": false,\n\"is_tool\": false,\n\"language\": &\"C#\",\n\"path\": \"res://Sharp.cs\"\n}]\n").unwrap();
    assert!(sync(&dir));
    let text = std::fs::read_to_string(dir.join(".godot/global_script_class_cache.cfg")).unwrap();
    let entries = read(&text);
    let names: Vec<&str> = entries.iter().map(|e| e.class.as_str()).collect();
    assert_eq!(names, vec!["BossStats", "EnemyStats", "Sharp"], "{text}");
    let boss = entries.iter().find(|e| e.class == "BossStats").unwrap();
    assert_eq!((boss.base.as_str(), boss.is_tool, boss.icon.as_str()), ("EnemyStats", true, "res://boss.svg"));
    assert_eq!(entries.iter().find(|e| e.class == "EnemyStats").unwrap().base, "Resource");
    assert!(!sync(&dir), "a second sync changes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}
