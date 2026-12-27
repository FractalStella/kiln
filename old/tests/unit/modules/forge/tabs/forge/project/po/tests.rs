use super::*;
fn sample() -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut source = BTreeMap::new();
    source.insert(text_key("Hello \"you\""), "Hello \"you\"".to_string());
    source.insert(text_key("Two\nlines"), "Two\nlines".to_string());
    source.insert(text_key("Bye"), "Bye".to_string());
    let mut table = BTreeMap::new();
    table.insert(text_key("Hello \"you\""), "Hola \"tú\"".to_string());
    table.insert(text_key("Two\nlines"), "Dos\nlíneas".to_string());
    (source, table)
}
#[test]
fn po_roundtrips_quotes_and_line_breaks() {
    let (source, table) = sample();
    let po = to_po("es", &source, &table, false);
    assert!(po.contains("Language: es") && !po.contains("msgctxt"), "Godot's tr() needs entries without a context");
    let mut back = BTreeMap::new();
    assert_eq!(import_po(&po, Some(&source), &mut back), 2);
    assert_eq!(back, table);
}
#[test]
fn template_has_no_translations() {
    let (source, table) = sample();
    let pot = to_po("es", &source, &table, true);
    assert!(!pot.contains("Language:"));
    let mut back = BTreeMap::new();
    assert_eq!(import_po(&pot, Some(&source), &mut back), 0);
}
#[test]
fn import_matches_by_text_when_the_context_is_missing() {
    let (source, _) = sample();
    let po = "msgid \"Bye\"\nmsgstr \"Adiós\"\n";
    let mut t = BTreeMap::new();
    assert_eq!(import_po(po, Some(&source), &mut t), 1);
    assert_eq!(t[&text_key("Bye")], "Adiós");
}
#[test]
fn import_skips_lines_that_are_not_in_the_project_and_empty_ones() {
    let (source, _) = sample();
    let po = "msgctxt \"t_nope\"\nmsgid \"Gone\"\nmsgstr \"X\"\n\nmsgctxt \"t_1\"\nmsgid \"Bye\"\nmsgstr \"\"\n";
    let mut t = BTreeMap::new();
    assert_eq!(import_po(po, Some(&source), &mut t), 0);
}
#[test]
fn parser_reads_wrapped_msgstr_and_comments() {
    let po = "# note\n#, fuzzy\nmsgid \"A\"\nmsgstr \"\"\n\"one \"\n\"two\"\n";
    let e = parse_po(po);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].2, "one two");
}
#[test]
fn kit_data_and_stories_are_extracted() {
    let d = std::env::temp_dir().join(format!("kiln-po-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::create_dir_all(d.join("dialogue")).unwrap();
    std::fs::write(d.join("kiln/items.json"), r#"[{"id":"p","name":"Potion","desc":"Heals"}]"#).unwrap();
    std::fs::write(d.join("kiln/quests.json"), r#"{"q":{"title":"Lost cat","steps":[{"id":"a","text":"Ask"}]}}"#).unwrap();
    std::fs::write(
        d.join("kiln/battle.tres"),
        super::super::battle_data::to_tres(
            &serde_json::json!({"actors":{"h":{"name":"Hero"}},"skills":{"f":{"name":"Fire"}},"states":{"s":{"name":"Asleep"}},"enemies":{"e":{"name":"Slime"}}}),
        ),
    )
    .unwrap();
    std::fs::write(d.join("kiln/music.json"), r#"[{"id":"t","title":"Opening","artist":"Mira"}]"#).unwrap();
    std::fs::write(
        d.join("kiln/relations.tres"),
        super::super::relations_data::to_tres(&serde_json::json!({"m":{"name":"Mira","levels":[{"name":"Friend","at":20}]}})),
    )
    .unwrap();
    std::fs::write(
        d.join("kiln/time.tres"),
        super::super::time_data::to_tres(&serde_json::json!({"weekdays":["Mon"],"months":[{"name":"Spring","days":9}],"phases":[{"name":"Dawn","from":"05:00"}],"holidays":[{"name":"Fete"}]})),
    )
    .unwrap();
    std::fs::write(d.join("dialogue/a.inkjson"), r#"{"kiln":"story/ink","story":{"characters":[{"name":"Ann"}],"graphs":[{"nodes":{"a":{"type":"line","text":"Hi there"},"b":{"type":"choice","options":[{"text":"Yes"}]},"c":{"type":"set","text":"ignored"}}}]}}"#).unwrap();
    let mut o = BTreeMap::new();
    extract_kit_texts(&d, &mut o);
    extract_story_texts(&d, &mut o);
    for t in [
        "Potion", "Heals", "Lost cat", "Ask", "Hero", "Fire", "Asleep", "Slime", "Opening", "Mira", "Friend", "Mon", "Spring", "Dawn",
        "Fete", "Ann", "Hi there", "Yes",
    ] {
        assert!(o.contains_key(&text_key(t)), "{t}");
    }
    assert!(!o.contains_key(&text_key("ignored")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn plural_entries_are_left_to_the_plural_reader() {
    let po = "msgid \"apple\"\nmsgid_plural \"apples\"\nmsgstr[0] \"pomme\"\nmsgstr[1] \"pommes\"\n\nmsgid \"Bye\"\nmsgstr \"Salut\"\n";
    let mut t = BTreeMap::new();
    assert_eq!(import_po(po, None, &mut t), 1);
    assert_eq!(t[&text_key("Bye")], "Salut");
}
