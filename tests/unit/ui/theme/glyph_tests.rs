#[test]
fn every_ui_character_has_a_glyph() {
    use ab_glyph::Font;
    let defs = egui::FontDefinitions::default();
    let mut fonts: Vec<Vec<u8>> = [
        &include_bytes!("../../../../assets/fonts/KilnIcons.ttf")[..],
        include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"),
        include_bytes!("../../../../assets/fonts/Inter-Medium.ttf"),
        include_bytes!("../../../../assets/fonts/ChakraPetch-Regular.ttf"),
        include_bytes!("../../../../assets/fonts/JetBrainsMono.ttf"),
    ]
    .iter()
    .map(|b| b.to_vec())
    .collect();
    for d in defs.font_data.values() {
        fonts.push((*d.font).as_ref().to_vec());
    }
    let parsed: Vec<ab_glyph::FontRef> = fonts.iter().filter_map(|b| ab_glyph::FontRef::try_from_slice(b).ok()).collect();
    let has = |c: char| parsed.iter().any(|f| f.glyph_id(c).0 != 0);
    let mut missing: std::collections::BTreeMap<char, String> = Default::default();
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = vec![];
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    for p in files {
        let Ok(t) = std::fs::read_to_string(&p) else { continue };
        for (ln, line) in t.lines().enumerate() {
            let mut inside = false;
            let mut esc = false;
            for c in line.chars() {
                if inside {
                    if esc {
                        esc = false;
                    } else if c == '\\' {
                        esc = true;
                    } else if c == '"' {
                        inside = false;
                    } else if (c as u32) > 127 && !c.is_control() && c != '\u{fe0f}' && c != '\u{200d}' && !has(c) {
                        missing.entry(c).or_insert_with(|| format!("{}:{}", p.display(), ln + 1));
                    }
                } else if c == '"' {
                    inside = true;
                } else if c == '/' && line.contains("//") && !inside {
                    break;
                }
            }
        }
    }
    assert!(missing.is_empty(), "characters with no glyph (they draw as empty boxes): {:?}", missing);
}

#[test]
fn labels_pick_their_icon_and_colour() {
    for (label, glyph) in [
        ("+ New scene", "plus"),
        ("Create", "plus"),
        ("Save changes", "check"),
        ("Clone", "import"),
        ("Publish to GitHub", "git"),
        ("Push 2 commits", "export"),
        ("Restart the engine", "loop"),
        ("Open scene", "open"),
        ("Delete", "delete"),
        ("Undo", "undo"),
        ("Preferences", "gear"),
        ("Search  Ctrl K", "search"),
        ("Who are you?", "user"),
        ("Cancel", ""),
    ] {
        assert_eq!(crate::theme::infer_glyph(label), glyph, "{label}");
    }
    let ink = |id| crate::theme::icon_ink(id, crate::theme::TOOL);
    assert_eq!(ink("plus"), crate::theme::TOOL, "an action icon is neutral");
    assert_ne!(ink("delete"), crate::theme::TOOL);
}
