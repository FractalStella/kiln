pub(crate) fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn text_sizes_name_their_role() {
    let mut files = Vec::new();
    walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    assert!(files.len() > 100);
    let mut off = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for opener in [".size(", "FontId::new(", "FontId::proportional(", "FontId::monospace("] {
            for (at, _) in text.match_indices(opener) {
                // A spinner's .size( is a widget size, not text.
                if text[..at].rsplit('\n').next().is_some_and(|line| line.contains("Spinner::new()")) {
                    continue;
                }
                let rest = text[at + opener.len()..].trim_start();
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                let after = rest[digits.len()..].trim_start();
                if !digits.contains('.') || !(after.starts_with(',') || after.starts_with(')')) {
                    continue;
                }
                let Ok(size) = digits.parse::<f32>() else { continue };
                // Interface text names its role (theme::text); only big previews of artwork (above 30) write a number.
                if size > 1.0 && size <= 30.0 {
                    off.push(format!("{}: {opener}{digits}", file.display()));
                }
            }
        }
    }
    assert!(off.is_empty(), "{} written text sizes, use theme::text:\n{}", off.len(), off.join("\n"));
}

#[test]
fn every_greyed_group_says_why() {
    let mut files = Vec::new();
    walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    let bare: Vec<String> = files
        .iter()
        .filter(|f| !f.ends_with("ui/theme.rs") && !f.ends_with("ui/theme/widgets.rs") && !f.ends_with("ui/theme/buttons.rs"))
        .filter(|f| std::fs::read_to_string(f).unwrap().contains("add_enabled_ui("))
        .map(|f| f.display().to_string())
        .collect();
    assert!(bare.is_empty(), "use theme::enabled_group with a reason: {bare:?}");
}

#[test]
fn a_greyed_group_shows_its_reason_on_hover() {
    let ctx = egui::Context::default();
    let mut shown = false;
    for frame in 0..40 {
        let mut events = vec![egui::Event::PointerMoved(egui::pos2(20.0, 20.0))];
        if frame > 2 {
            events.clear();
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
            time: Some(frame as f64 * 0.1),
            events,
            ..Default::default()
        };
        let out = super::run_headless(&ctx, input, |ui| {
            super::enabled_group(ui, false, "Because of the test", |ui| ui.add_sized([120.0, 40.0], egui::Button::new("Greyed")));
        });
        shown |= out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("Because of the test")));
    }
    assert!(shown);
}
