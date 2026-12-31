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
    for (label, icon) in [
        ("+ New scene", "plus"),
        ("Create", "plus"),
        ("+ Language", "plus"),
        ("Save changes", "save"),
        ("Clone", "import"),
        ("Publish to GitHub", "export"),
        ("Push 2 commits", "export"),
        ("Restart the engine", "refresh"),
        ("Open scene", "open"),
        ("Open recent", "history"),
        ("DELETE 3 files", "delete"),
        ("Undo", "undo"),
        ("Preferences", "gear"),
        ("Search  Ctrl K", "search"),
        ("Keyboard shortcuts", "keyboard"),
        ("Cancel", "close"),
        ("Don't save", "delete"),
        ("Close other tabs", "close"),
        ("Clear-cut", ""),
        ("Additional words", ""),
        ("Who are you?", ""),
        ("Élan", ""),
        ("", ""),
    ] {
        assert_eq!(crate::theme::action_icon(label), icon, "{label}");
    }
    let ink = |id| crate::theme::icon_ink(id, crate::theme::TOOL);
    assert_eq!(ink("plus"), crate::theme::TOOL, "an action icon is neutral");
    assert_ne!(ink("delete"), crate::theme::TOOL);
}

/// The shapes of an icon as text, or None when nothing draws it.
fn drawing(ctx: &egui::Context, id: &str) -> Option<String> {
    let mut drawn = false;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        drawn = super::glyphs::draw_glyph(ui.painter(), id, egui::pos2(50.0, 50.0), crate::theme::TEXT);
    });
    out.textures_delta.clear();
    drawn.then(|| format!("{:?}", out.shapes))
}

#[test]
fn an_action_has_one_icon_of_its_own() {
    use std::collections::{BTreeMap, BTreeSet};
    let (mut icons, mut starts) = (BTreeSet::new(), BTreeSet::new());
    for (icon, words) in super::icons::ACTIONS {
        assert!(icons.insert(*icon), "{icon} is in the table twice");
        for start in *words {
            assert_eq!(*start, start.to_lowercase(), "a label's start is written in lower case");
            assert!(starts.insert(*start), "\"{start}\" has two icons");
        }
    }
    let ctx = egui::Context::default();
    let used = used_icons();
    let mut drawings: BTreeMap<String, &str> = BTreeMap::new();
    let (mut missing, mut same) = (vec![], vec![]);
    for id in icons.into_iter().chain(used.keys().map(String::as_str)).collect::<BTreeSet<_>>() {
        match drawing(&ctx, id) {
            None => missing.push(format!("{id} in {}", used.get(id).map_or("the table", String::as_str))),
            Some(shapes) => {
                if let Some(other) = drawings.insert(shapes, id) {
                    same.push((other, id));
                }
            }
        }
    }
    assert!(missing.is_empty(), "icons that nothing draws: {missing:?}");
    assert!(same.is_empty(), "icons that look the same: {same:?}");
}

/// Verbs that act on many kinds of thing: "New folder" may show the folder, so a list of new things can be told apart.
const SHOWS_THE_THING: [&str; 5] = ["plus", "open", "eye", "play", "record"];
/// Label starts that name another thing than the action in the table, with why.
const NOT_THAT_ACTION: [&str; 18] = [
    "Frame the selection",       // a command's name, not an icon
    "Sort by due date",          // beside Sort by priority
    "Lock pixels:",              // the three locks of a layer stand side by side
    "Lock position:",            // the same
    "Fill settings",             // the settings of a layer that is a fill
    "Split",                     // a colour harmony
    "Scale smooth",              // two ways to scale, side by side
    "Scale pixels",              // the same
    "Back to the straight line", // what a curve is
    "Push:",                     // a warp tool
    "Restore:",                  // the same
    "Pull light and dark",       // what a filter does
    "Copy onto Points",          // a node of a graph
    "Save this canvas",          // the tip of Paint's Export button, after the tab's id
    "Unfold {",                  // the arrow of a panel's header
    "Fold {",                    // the same
    "Link: change all sizes",    // the icon shows how it is now: not linked
    "Send a signal",             // an event of a game
];

/// An icon id followed by a literal label, in a call or in a table: `"id", "Label"`, the label maybe in a `format!`.
fn labelled(source: &str) -> Vec<(&str, &str)> {
    let mut out = vec![];
    for (at, _) in source.match_indices("\",") {
        let Some(icon) = source[..at].rsplit('"').next() else { continue };
        let after = source[at + 2..].trim_start();
        let after = after.strip_prefix('&').unwrap_or(after);
        let after = after.strip_prefix("format!(").unwrap_or(after);
        let Some(label) = after.strip_prefix('"').and_then(|l| l.split('"').next()) else { continue };
        let is_id = !icon.is_empty() && icon.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if is_id && label.starts_with(|c: char| c.is_uppercase()) {
            out.push((icon, label));
        }
    }
    out
}

#[test]
fn a_label_and_its_icon_name_the_same_action() {
    let ctx = egui::Context::default();
    let (mut wrong, mut pairs) = (vec![], 0);
    for (file, source) in sources() {
        // A key list writes an action's own id before its label, not an icon.
        let file_path = file.replace('\\', "/");
        let is_list = ["icons.rs", "key_lists.rs", "keymap.rs", "model/screen/keys.rs"].iter().any(|name| file_path.ends_with(name));
        if is_list || file_path.contains("model/screen/keys/") {
            continue;
        }
        for (icon, label) in labelled(&source) {
            let action = crate::theme::action_icon(label);
            pairs += 1;
            // Not every pair is an icon and a label: a command's name and its label are written the same way.
            if !action.is_empty()
                && action != icon
                && !SHOWS_THE_THING.contains(&action)
                && !NOT_THAT_ACTION.iter().any(|start| label.starts_with(start))
                && drawing(&ctx, icon).is_some()
            {
                wrong.push(format!("{file}: \"{label}\" shows {icon}, not {action}"));
            }
        }
    }
    assert!(pairs > 500, "the search finds the labels: {pairs}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Symbols of a font that say what an icon says. Text may hold them ("3 × 4", "Sort ▾"); a control that shows only one
/// takes an icon.
const FONT_SYMBOLS: &str = "+-−×✕✖✗✓✔…⋯⋮☰≡▾▸◂▴▲▼◀▶⏵⏸⏹⏮⏭↻⟳↺⟲⚙🗑📁📂🔒🔓👁🔍✎✏⧉⊞★☆📌↗🎲✨◧";

#[test]
fn no_control_shows_a_font_symbol_for_an_icon() {
    let (mut wrong, mut buttons) = (vec![], 0);
    let made = [
        ("Button::new(", 0),
        ("quiet_button(", 1),
        ("btn(", 1),
        ("menu_button(", 1),
        ("selectable_label(", 2),
        ("small_button(", 1),
        ("small(", 1),
    ];
    for (file, source) in sources() {
        for (call, nth) in made {
            for (at, _) in source.match_indices(call) {
                let args = arguments(&source[at + call.len()..]);
                let Some(arg) = args.get(nth) else { continue };
                buttons += 1;
                let text = arg.split('"').nth(1).unwrap_or_default().trim();
                let starts_so = arg.starts_with('"') || arg.contains("RichText::new(\"");
                if starts_so && !text.is_empty() && text.chars().all(|c| FONT_SYMBOLS.contains(c)) {
                    wrong.push(format!("{file}: {call}\"{text}\""));
                }
            }
        }
    }
    assert!(buttons > 100, "the search finds the buttons: {buttons}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What draws or shows an icon, and which of its arguments the icon's id is.
const TAKE_AN_ICON: [(&str, usize); 22] = [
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
    ("icon_mark", 1),
    ("btn_icon_wide", 1),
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

/// The calls of `names` in a source that take an icon: the name, the first arguments and which of them the icon is.
fn calls<'a>(source: &str, names: &[&'a str]) -> Vec<(&'a str, Vec<String>, usize)> {
    let mut out = vec![];
    for name in names {
        let nth = TAKE_AN_ICON.iter().find(|(n, _)| n == name).expect("a call that takes an icon").1;
        let call = format!("{name}(");
        for (at, _) in source.match_indices(&call) {
            let before = &source[..at];
            let other_name = before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
            if other_name || before.ends_with("fn ") {
                continue;
            }
            let args = arguments(&source[at + call.len()..]);
            if NO_UI.contains(name) || args[0].ends_with("ui") || args[0].ends_with("end") {
                out.push((*name, args, nth));
            }
        }
    }
    out
}

fn icon_ids(source: &str) -> Vec<String> {
    let mut out: Vec<String> =
        source.split("glyph: \"").skip(1).filter_map(|s| s.split('"').next()).filter(|s| !s.is_empty()).map(str::to_string).collect();
    for (name, args, nth) in calls(source, &TAKE_AN_ICON.map(|(name, _)| name)) {
        out.extend(args.get(nth).into_iter().flat_map(|arg| ids(arg, ONLY_ICONS.contains(&name))));
    }
    out
}

/// Every source file of Kiln: its path and its text.
fn sources() -> Vec<(String, String)> {
    let mut files = vec![];
    super::type_scale_tests::walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    files.into_iter().map(|file| (file.display().to_string(), std::fs::read_to_string(&file).unwrap())).collect()
}

/// The icon ids written in the source, each with a file that uses it.
fn used_icons() -> std::collections::BTreeMap<String, String> {
    let mut used = std::collections::BTreeMap::new();
    for (file, source) in sources() {
        for id in icon_ids(&source) {
            used.entry(id).or_insert_with(|| file.clone());
        }
    }
    assert!(used.len() > 100, "the search finds the calls: {}", used.len());
    used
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
