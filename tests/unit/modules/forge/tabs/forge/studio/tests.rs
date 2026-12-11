use super::*;
fn banner() -> Value {
    json!({"top": "5", "mid": "4", "rates": {"5": 0.006, "4": 0.051, "3": 0.943}, "pool": {"5": ["a", "b"]}, "featured": {"5": ["a"]}, "featured_rate": 0.5, "pity": {"hard": 90, "soft_start": 74, "soft_step": 0.06, "guarantee_mid_in": 10}})
}
#[test]
fn pity_caps_the_gap_and_rates_hold() {
    let s = simulate(&banner(), 400_000, 3);
    assert!(s.max_gap <= 90, "{}", s.max_gap);
    let r = s.top as f64 / s.pulls as f64;
    assert!(r > 0.011 && r < 0.020, "{r}");
    assert!(s.featured as f64 / s.top as f64 > 0.6);
}
#[test]
fn key_matches_godot() {
    assert_eq!(text_key("Hello"), "t_185f8db32271");
}
#[test]
fn csv_roundtrip() {
    let mut src = BTreeMap::new();
    src.insert("t_aaaaaaaaaaaa".to_string(), "Hi, \"you\"\nthere".to_string());
    let mut t = BTreeMap::new();
    t.insert("t_aaaaaaaaaaaa".to_string(), "Hola, \"tú\"".to_string());
    let csv = to_csv(&src, &t);
    let mut back = BTreeMap::new();
    assert_eq!(import_csv(&csv, &mut back), 1);
    assert_eq!(back["t_aaaaaaaaaaaa"], "Hola, \"tú\"");
}
#[test]
fn extracts_cast_moments_goals_and_items() {
    let d = std::env::temp_dir().join(format!("kiln-extract-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    super::super::cast_data::save(&d, &[json!({"id": "a", "name": "Mira", "voice_clips": [{"id": "s", "title": "Smile"}]})]);
    std::fs::write(d.join("kiln/moments.json"), r#"[{"id":"m","title":"Beach day"}]"#).unwrap();
    super::super::goals_data::write(&d, &[json!({"id": "rich", "name": "Rich", "desc": "Hold gold"})]).unwrap();
    std::fs::write(
        d.join("kiln/gacha.json"),
        r#"{"items":{"x":{"name":"Sword"}},"banners":[{"name":"Standard"}],"currencies":{"gems":{"name":"Gems"}}}"#,
    )
    .unwrap();
    let o = extract_texts(&d);
    for t in ["Mira", "Smile", "Beach day", "Rich", "Hold gold", "Sword", "Standard", "Gems", "Achievement"] {
        assert!(o.contains_key(&text_key(t)), "{t}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn extracts_text_and_choices() {
    let v = json!([{"c": "text", "text": "Hola"}, {"c": "choice", "options": [{"text": "Sí", "then": [{"c": "text", "text": "Nested"}]}]}]);
    let mut o = BTreeMap::new();
    collect_texts(&v, &mut o);
    assert_eq!(o.len(), 3);
    assert!(o.contains_key(&text_key("Sí")));
}

#[test]
fn steam_gets_a_table_and_a_translation_file() {
    let goals = vec![serde_json::json!({"id": "first win!", "name": "The \"first\"", "desc": "Win\nonce, then stop", "hidden": true})];
    let (table, tokens) = steam_files(&goals);
    assert_eq!(table, "api_name,display_name,description,hidden\nFIRST_WIN_,\"The \"\"first\"\"\",\"Win\nonce, then stop\",1\n");
    assert!(tokens.starts_with("\"lang\"\n{\n"));
    assert!(tokens.contains("\"FIRST_WIN__NAME\"\t\"The \\\"first\\\"\""));
    assert!(tokens.contains("\"FIRST_WIN__DESC\"\t\"Win once, then stop\""));
}
