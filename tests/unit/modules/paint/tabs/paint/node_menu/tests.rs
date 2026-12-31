use super::*;

/// Types into the menu, as a wire from a picture opens it; gives the row that Enter picks.
fn entered(words: &str) -> Option<&'static str> {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let mut found = None;
    for events in [vec![], vec![], vec![egui::Event::Text(words.to_string())], vec![enter], vec![]] {
        let input = egui::RawInput { events, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            menu::at_point(ui.ctx(), egui::Id::unique("menu"), egui::pos2(10.0, 50.0), "Use this picture", |ui| {
                found = found.or(rows(ui, Some((&[Carries::Picture], Way::Give)), &[]).map(|p| match p {
                    Pick::Node(o) => o.name(),
                    Pick::Ready(r) => r.template().name.as_str(),
                    Pick::Own(_) | Pick::Delete(_) => "",
                }));
            });
        });
    }
    found
}

#[test]
fn the_search_finds_names_of_other_programs() {
    for (words, name) in [
        ("gradient map", "Gradient map"),
        ("blur", "Gaussian blur"),
        ("bloom", "Glow"),
        ("kuwahara", "Oil paint"),
        ("inpaint", "Fill holes"),
        ("displace", "Displacement map"),
        ("color balance", "Colour balance"),
        ("multiply", "Blend two pictures"),
        ("desaturate", "Hue, saturation, brightness"),
        ("quantize", "Index colours"),
        ("clouds", "Clouds"),
        ("night", "Night scene"),
        ("team colours costume", "Three colour versions"),
    ] {
        assert_eq!(entered(words), Some(name), "{words}");
    }
    assert_eq!(entered("nothing like it"), None);
}
