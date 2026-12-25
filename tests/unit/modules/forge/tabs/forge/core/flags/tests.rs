use super::*;
fn project(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-flags-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    d
}
#[test]
fn identifiers_skip_words_calls_numbers_and_strings() {
    assert_eq!(identifiers("gold >= 5 and not has_pass or \"x y\" == name and f(a)"), vec!["gold", "has_pass", "name", "a"]);
    assert_eq!(identifiers("a.b + 2.5"), vec!["a.b"]);
}
#[test]
fn template_reads_find_variables_and_conditions() {
    assert_eq!(
        template_reads("{They:hero} has {gold} {#coins:coin|coins} {if met and gold > 3}x{end}{~a|b}"),
        vec!["hero", "gold", "coins", "met", "gold"]
    );
}
#[test]
fn scan_collects_sets_and_reads_across_events_and_stories() {
    let d = project("scan");
    std::fs::write(d.join("events/a.json"), r#"{"pages":[{"conditions":{"switch":"door"},"commands":[{"c":"set_var","name":"n","value":1},{"c":"if","cond":{"all":[{"var":["n",">=",1]},{"item":["key",1]}]},"then":[{"c":"text","text":"Hi {name}"}]},{"c":"set_switch","name":"lamp","value":true}]}]}"#).unwrap();
    std::fs::write(d.join("a.inkjson"), r#"{"kiln":"story/ink","story":{"variables":[{"name":"mood"}],"graphs":[{"nodes":{"a":{"type":"set","variable":"n","op":"+=","value":"1"},"b":{"type":"condition","expr":"mood == 1 and door"},"c":{"type":"line","text":"x"}}}]}}"#).unwrap();
    let rows = scan(&d);
    let get = |n: &str, k: &str| rows.iter().find(|r| r.name == n && r.kind == k).cloned();
    assert_eq!(get("door", "switch").unwrap().reads, vec!["events/a.json"]);
    assert!(get("n", "var").unwrap().sets.len() == 2 && get("n", "var").unwrap().reads.len() == 2);
    assert_eq!(get("key", "item").unwrap().sets.len(), 0);
    assert!(get("name", "var").unwrap().sets.is_empty());
    assert!(get("mood", "var").unwrap().reads.contains(&"a.inkjson".to_string()));
    assert_eq!(get("lamp", "switch").unwrap().sets.len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn problems_name_dead_and_unused_flags_but_not_kit_ones() {
    let d = project("prob");
    std::fs::write(d.join("events/a.json"), r#"{"commands":[{"c":"set_switch","name":"lamp"},{"c":"if","cond":{"all":[{"switch":"never_set"},{"var":["time.hour",">",3]}]},"then":[]}]}"#).unwrap();
    std::fs::write(d.join("kiln/quests.json"), r#"{"cat":{"title":"Cat"}}"#).unwrap();
    let p = problems(&scan(&d)).join("\n");
    assert!(p.contains("never_set") && p.contains("nothing ever sets"));
    assert!(p.contains("lamp") && p.contains("nothing reads"));
    assert!(!p.contains("time.hour"));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn text_search_covers_events_and_stories() {
    let d = project("find");
    std::fs::write(
        d.join("events/a.json"),
        r#"[{"c":"text","text":"The Moon is out"},{"c":"choice","options":[{"text":"Look at the moon","then":[]}]}]"#,
    )
    .unwrap();
    std::fs::write(
        d.join("a.inkjson"),
        r#"{"kiln":"story/ink","story":{"graphs":[{"nodes":{"a":{"type":"line","text":"Moonlight again"}}}]}}"#,
    )
    .unwrap();
    let r = find_text(&d, "moon");
    assert_eq!(r.len(), 3);
    assert!(find_text(&d, "").is_empty() && find_text(&d, "zzz").is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
