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
    assert_eq!(station_of_path("kiln/cast.json"), Station::Cast);
    assert_eq!(station_of_path("events/intro.json"), Station::Flow);
    assert_eq!(station_of_path("scripts/a.gd"), Station::Code);
    assert_eq!(station_of_path("maps/town.tscn"), Station::Stage);
    assert_eq!(station_of_path("kiln/gacha.json"), Station::Systems);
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
    assert!(h.level() > 0.0);
    let future = secs(std::time::SystemTime::now()) + 1000;
    std::fs::write(d.join("kiln/builds.json"), format!("[{{\"time\": {future}}}]")).unwrap();
    let c = compute_heat(&d);
    assert!(c.hot.is_empty() && c.level() == 0.0);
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
