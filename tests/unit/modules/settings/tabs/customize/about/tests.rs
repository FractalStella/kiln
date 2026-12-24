use super::*;

#[test]
fn every_component_has_a_name_and_the_fonts_their_licence_text() {
    let all = read().expect("the list build/credits.rs made");
    assert!(all.len() > 100, "the crates are in it: {}", all.len());
    assert!(all.iter().all(|c| !c.name.is_empty()));
    for font in ["Inter", "Chakra Petch and JetBrains Mono", "Kiln Icons"] {
        let entry = all.iter().find(|c| c.name == font).expect(font);
        assert!(entry.text.contains("SIL OPEN FONT LICENSE"), "{font}");
    }
    assert!(all.iter().any(|c| c.name.starts_with("egui ") && c.licence.contains("MIT")));
}

#[test]
fn a_search_finds_names_and_licences() {
    let c = Component { name: "egui 0.33".into(), licence: "MIT OR Apache-2.0".into(), text: String::new() };
    assert!(found(&c, "egui") && found(&c, "apache") && found(&c, ""));
    assert!(!found(&c, "gpl"));
}
