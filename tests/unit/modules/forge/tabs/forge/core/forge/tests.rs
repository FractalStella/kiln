use super::*;
#[test]
fn only_four_stations_belong_to_the_content_package() {
    let count = STATIONS.iter().filter(|s| is_content(s.0)).count();
    assert_eq!(count, 4);
    assert!(!is_content(Station::Forge) && !is_content(Station::Stage) && !is_content(Station::Fire));
    for (i, s) in STATIONS.iter().enumerate() {
        assert!(STATIONS.iter().skip(i + 1).all(|o| o.0 != s.0));
    }
    assert_eq!(STATIONS[0].0, Station::Forge);
}
#[test]
fn paths_belong_to_stations() {
    assert_eq!(station_of_path("kiln/cast.tres"), Station::Cast);
    assert_eq!(station_of_path("events/intro.json"), Station::Flow);
    assert_eq!(station_of_path("scripts/a.gd"), Station::Stage);
    assert_eq!(station_of_path("maps/town.tscn"), Station::Stage);
    assert_eq!(station_of_path("kiln/gacha.tres"), Station::Systems);
    assert_eq!(station_of_path("art/cg1.png"), Station::Moments);
}
#[test]
fn heat_counts_changes_after_the_last_fire() {
    let d = std::env::temp_dir().join(format!("kiln-heat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::write(d.join("events/a.json"), "[]").unwrap();
    let h = compute_heat(&d);
    assert_eq!(h.count(Station::Flow), 1);
    let future = secs(std::time::SystemTime::now()) + 1000;
    std::fs::write(d.join("kiln/builds.json"), format!("[{{\"time\": {future}}}]")).unwrap();
    let c = compute_heat(&d);
    assert!(c.hot.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn an_ember_script_counts_once() {
    let d = std::env::temp_dir().join(format!("kiln-heat-ember-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.kn"), "").unwrap();
    std::fs::write(d.join("a.gd"), "extends Node\n# kiln-generated-from: a.kn\n").unwrap();
    let names: Vec<String> = compute_heat(&d).hot.into_iter().map(|h| h.0).collect();
    assert_eq!(names, ["a.kn"]);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn flow_links_events_moments_and_maps() {
    let d = std::env::temp_dir().join(format!("kiln-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::write(d.join("kiln/moments.json"), r#"[{"id":"cg1"},{"id":"lonely"}]"#).unwrap();
    std::fs::write(d.join("events/intro.json"), r#"{"map":"res://maps/town.tscn","commands":[{"c":"text","text":"x"},{"c":"unlock","moment":"cg1"},{"c":"common","name":"shop"},{"c":"warp","scene":"res://maps/cave.tscn"}]}"#).unwrap();
    std::fs::write(d.join("events/shop.json"), r#"{"commands":[]}"#).unwrap();
    let (n, e) = build_flow(&d);
    let id = |k: u8, nm: &str| n.iter().position(|x| x.kind == k && x.name == nm).unwrap();
    assert!(e.iter().any(|x| x.from == id(1, "intro") && x.to == id(2, "cg1") && x.why == "unlocks"));
    assert!(e.iter().any(|x| x.from == id(1, "intro") && x.to == id(1, "shop") && x.why == "runs"));
    assert!(e.iter().any(|x| x.from == id(0, "town.tscn") && x.to == id(1, "intro")));
    assert!(e.iter().any(|x| x.why == "warps to"));
    assert!(!e.iter().any(|x| x.to == id(2, "lonely")));
    let _ = std::fs::remove_dir_all(&d);
}

fn story_project(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-flow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"Flow\"\n").unwrap();
    std::fs::write(
        d.join("events/a.json"),
        r#"[{"c": "battle", "troop": "slimes"}, {"c": "shop", "id": "smithy"}, {"c": "quest", "id": "cat", "op": "start"}, {"c": "cutscene", "id": "intro"}]"#,
    )
    .unwrap();
    std::fs::write(
        d.join("talk.inkjson"),
        r#"{"kiln": "story/ink", "story": {"graphs": [{"id": "g1", "name": "Gate", "start": "s", "nodes": {"s": {"type": "start", "next": "l"}, "l": {"type": "line", "text": "Hi", "next": "j"}, "j": {"type": "jump", "graph": "g2"}}},
                       {"id": "g2", "name": "Yard", "start": "s2", "nodes": {"s2": {"type": "start", "next": "c"}, "c": {"type": "call", "fn": "open_gate", "next": ""}, "m": {"type": "line", "text": "Bye"}}}]}}"#,
    )
    .unwrap();
    d
}

#[test]
fn story_map_shows_systems_and_story_jumps() {
    let d = story_project("map");
    let (nodes, edges) = build_flow(&d);
    let has = |name: &str| nodes.iter().position(|n| n.name == name);
    for name in ["battle: slimes", "shop: smithy", "quest: cat", "cutscene: intro", "call: open_gate"] {
        assert!(has(name).is_some(), "{name}");
    }
    let (gate, yard) = (has("talk.inkjson · Gate").unwrap(), has("talk.inkjson · Yard").unwrap());
    assert!(edges.iter().any(|e| e.from == gate && e.to == yard && e.why == "jumps to"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn story_coverage_counts_reached_nodes() {
    let d = story_project("cov");
    let seen = serde_json::json!({"res://talk.inkjson": {"g1": ["l"]}});
    let list = story_coverage(&d, &seen);
    let gate = list.iter().find(|c| c.graph == "Gate").unwrap();
    assert_eq!((gate.seen, gate.total), (1, 1), "only what a player meets counts");
    let yard = list.iter().find(|c| c.graph == "Yard").unwrap();
    assert_eq!(yard.missed, ["line: Bye"]);
    assert!(user_dir(&d).unwrap().ends_with("app_userdata/Flow") || cfg!(windows));
    let _ = std::fs::remove_dir_all(&d);
}
