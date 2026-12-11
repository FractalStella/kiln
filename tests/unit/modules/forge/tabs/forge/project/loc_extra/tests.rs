use super::*;

#[test]
fn xliff_round_trips_targets_and_notes() {
    let source: BTreeMap<String, String> = [("t_1".to_string(), "Hi <you> & \"them\"".to_string())].into();
    let table: BTreeMap<String, String> = [("t_1".to_string(), "Salut".to_string())].into();
    let notes: BTreeMap<String, String> = [("t_1".to_string(), "A greeting".to_string())].into();
    let text = to_xliff("fr", &source, &table, &notes);
    assert!(text.contains("&lt;you&gt;") && text.contains("<note>A greeting</note>"));
    let mut back = BTreeMap::new();
    assert_eq!(import_xliff(&text, &source, &mut back), 1);
    assert_eq!(back["t_1"], "Salut");
}

#[test]
fn po_plurals_use_the_language_categories() {
    let pairs = vec![("apple".to_string(), "apples".to_string())];
    let key = crate::modules::forge::tabs::forge::studio::text_key("apple");
    let po = po_plurals("ru", &pairs, &BTreeMap::new(), true);
    assert!(po.contains("msgid_plural \"apples\"") && po.contains("msgstr[2]") && !po.contains("msgstr[3]"));
    let filled = po.replacen("msgstr[0] \"\"", "msgstr[0] \"яблоко\"", 1).replacen("msgstr[1] \"\"", "msgstr[1] \"яблока\"", 1);
    let mut table = BTreeMap::new();
    assert_eq!(import_po_plurals("ru", &filled, &mut table), 2);
    assert_eq!(table[&format!("{key}#few")], "яблока");
    assert!(plural_header("ja").contains("nplurals=1"));
}

#[test]
fn long_translations_are_flagged_against_the_box() {
    let table: BTreeMap<String, String> = [("a".to_string(), "x".repeat(50)), ("b".to_string(), "short".to_string())].into();
    assert_eq!(too_long(&table, 20), vec!["a".to_string()]);
    assert!(box_capacity(Path::new("/nonexistent")) > 100);
}
