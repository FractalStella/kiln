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

/// What draws or shows an icon, and which of its arguments the icon's id is.
const TAKE_AN_ICON: [(&str, usize); 20] = [
    ("glyph", 1),
    ("glyph_sized", 1),
    ("corner_badge", 2),
    ("tab", 0),
    ("item", 1),
    ("sub", 1),
    ("named", 1),
    ("icon", 1),
    ("thing", 1),
    ("item_if", 2),
    ("row", 1),
    ("icon_btn", 1),
    ("icon_text_button", 1),
    ("icon_btn_if", 2),
    ("icon_toggle", 2),
    ("btn_icon", 1),
    ("tool_button", 1),
    ("empty_note", 1),
    ("primary_button", 1),
    ("danger_button", 1),
];
/// Those of them that can only be Kiln's icon buttons, so that any text there is an id, a miswritten one too.
const ONLY_ICONS: [&str; 3] = ["icon_btn", "icon_btn_if", "icon_toggle"];
/// Those of them whose first argument is not a `ui`.
const NO_UI: [&str; 4] = ["glyph", "glyph_sized", "corner_badge", "tab"];

/// The first four arguments of a call, from the text after its bracket.
fn arguments(text: &str) -> Vec<String> {
    let (mut out, mut arg) = (vec![], String::new());
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for c in text.chars() {
        if quoted {
            quoted = c != '"' || escaped;
            escaped = c == '\\' && !escaped;
        } else {
            match c {
                '"' => quoted = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => break,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    out.push(std::mem::take(&mut arg).trim().to_string());
                    if out.len() == 4 {
                        return out;
                    }
                    continue;
                }
                _ => {}
            }
        }
        arg.push(c);
    }
    out.push(arg.trim().to_string());
    out
}

/// The ids written in an argument: a text, or the texts that an `if` picks from. `any` takes every text, else only one
/// that is written like an id.
fn ids(arg: &str, any: bool) -> Vec<String> {
    let id = |s: &str| {
        let s = s.trim().strip_prefix('"')?.strip_suffix('"')?;
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        (!s.is_empty() && (any || s.chars().all(plain))).then(|| s.to_string())
    };
    if arg.starts_with("if ") { arg.split(['{', '}']).filter_map(id).collect() } else { id(arg).into_iter().collect() }
}

fn icon_ids(source: &str) -> Vec<String> {
    let mut out: Vec<String> =
        source.split("glyph: \"").skip(1).filter_map(|s| s.split('"').next()).filter(|s| !s.is_empty()).map(str::to_string).collect();
    for (name, nth) in TAKE_AN_ICON {
        let call = format!("{name}(");
        for (at, _) in source.match_indices(&call) {
            let before = &source[..at];
            let other_name = before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
            if other_name || before.ends_with("fn ") {
                continue;
            }
            let args = arguments(&source[at + call.len()..]);
            let on_a_ui = NO_UI.contains(&name) || args[0].ends_with("ui") || args[0].ends_with("end");
            if on_a_ui && let Some(arg) = args.get(nth) {
                out.extend(ids(arg, ONLY_ICONS.contains(&name)));
            }
        }
    }
    out
}

#[test]
fn icon_ids_are_read_from_calls() {
    let source = r#"menu::item(ui, "plus", &f(a, "no")); x.item(ui, "no"); fn item(ui, "no") {}
        btn_icon(ui, if on { "eye" } else { "lock" }, "Hide"); menu::item_if(ui, a.b(1, 2), "tag", "Label");
        glyph(p, "pin", c); item(n, "no"); PanelTab { glyph: "note", name: "No" }; icon_btn(ui, icon, "no");
        icon_toggle(ui, &mut on, "Star", "no"); btn_icon(ui, "No", "no")"#;
    let mut found = icon_ids(source);
    found.sort();
    assert_eq!(found, ["Star", "eye", "lock", "note", "pin", "plus", "tag"]);
}

/// An unknown id draws a plain ring, which says nothing: it is a typing mistake or an icon that was never drawn.
#[test]
fn every_icon_id_in_the_source_is_drawn() {
    let mut files = vec![];
    super::type_scale_tests::walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    let mut used: std::collections::BTreeMap<String, String> = Default::default();
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        for id in icon_ids(&source) {
            used.entry(id).or_insert_with(|| file.display().to_string());
        }
    }
    assert!(used.len() > 100, "the search finds the calls: {}", used.len());
    let mut unknown = vec![];
    let _ = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
        unknown = used
            .iter()
            .filter(|(id, _)| !super::glyphs::draw_glyph(ui.painter(), id, egui::pos2(50.0, 50.0), crate::theme::TEXT))
            .map(|(id, file)| format!("{id} in {file}"))
            .collect();
    });
    assert!(unknown.is_empty(), "icons that nothing draws: {unknown:?}");
}
