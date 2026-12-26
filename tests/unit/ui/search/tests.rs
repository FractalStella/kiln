use super::*;

fn entry(name: &str) -> Entry {
    Entry::new(name, "Test")
}

fn names(query: &str, entries: &[Entry]) -> Vec<String> {
    rank(query, entries).into_iter().map(|i| entries[i].name.clone()).collect()
}

#[test]
fn a_name_that_starts_with_the_query_comes_before_a_word_inside_and_other_words() {
    let list = [entry("Export").words("save a copy"), entry("Autosave"), entry("Quick save"), entry("Save as…"), entry("Save")];
    assert_eq!(names("save", &list), ["Save", "Save as…", "Quick save", "Autosave", "Export"]);
    assert_eq!(names("zzzz", &list), Vec::<String>::new());
}

#[test]
fn every_word_must_be_found_and_the_dots_of_a_name_do_not_count() {
    let list = [entry("Bake normal map…"), entry("Normals menu"), entry("Recalculate normals")];
    assert_eq!(names("Normal map", &list), ["Bake normal map…"]);
    assert_eq!(names("map bake", &list), ["Bake normal map…"]);
}

#[test]
fn before_anything_is_typed_far_rows_are_left_out_and_favourites_lead() {
    let mut far = entry("Far");
    far.far = true;
    let mut liked = entry("Liked");
    liked.star = Some(true);
    let list = [entry("Plain"), far, liked];
    assert_eq!(names("", &list), ["Liked", "Plain"]);
    assert_eq!(names("far", &list), ["Far"]);
}

#[test]
fn a_typing_slip_offers_the_closest_names() {
    let list = [entry("Geometry nodes"), entry("Open…")];
    assert!(rank("geomtry", &list).is_empty());
    assert_eq!(closest("geomtry", &list), [0]);
    assert!(closest("qqqq", &list).is_empty());
}

fn frame(ctx: &egui::Context, search: &mut Search, entries: &[Entry]) -> egui::FullOutput {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
    let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
    crate::theme::run_headless(ctx, input, |ui| {
        show(ui.ctx(), search, entries);
    })
}

/// The window's height and where each of `texts` starts, after it has settled.
fn drawn(query: &str, entries: &[Entry], texts: &[&str]) -> (f32, Vec<f32>) {
    let ctx = egui::Context::default();
    let mut search = Search { query: query.to_string(), ..Default::default() };
    let mut out = frame(&ctx, &mut search, entries);
    for _ in 0..3 {
        out = frame(&ctx, &mut search, entries);
    }
    let height = ctx.memory(|m| m.area_rect(egui::Id::unique(TITLE))).map_or(0.0, |r| r.height());
    let at = |text: &str| {
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.x),
            _ => None,
        })
    };
    (height, texts.iter().filter_map(|t| at(t)).collect())
}

#[test]
fn the_window_is_as_tall_as_its_results_and_rows_are_left_aligned() {
    let list: Vec<Entry> = ["Save", "Save as…", "A much longer name than the others", "Open…", "Help", "About"].map(entry).to_vec();
    let (all, starts) = drawn("", &list, &["Save", "Save as…", "A much longer name than the others"]);
    assert_eq!(starts.len(), 3, "every name is drawn");
    assert!(starts.iter().all(|x| (x - starts[0]).abs() < 0.5), "names start at one edge: {starts:?}");
    let (one, _) = drawn("about", &list, &[]);
    let (none, _) = drawn("qqqq", &list, &[]);
    assert!((all - one - 5.0 * ROW_H).abs() < 2.0, "six rows against one: {all} {one}");
    assert!((one - none).abs() < 2.0, "nothing found leaves no tall empty box: {one} {none}");
}

#[test]
fn the_only_result_is_in_view() {
    let ctx = egui::Context::default();
    let mut search = Search { query: "about".into(), ..Default::default() };
    let list = ["Save", "About"].map(entry);
    let mut out = frame(&ctx, &mut search, &list);
    for _ in 0..3 {
        out = frame(&ctx, &mut search, &list);
    }
    let whole = out.shapes.iter().any(|s| match &s.shape {
        egui::Shape::Text(t) => t.galley.text() == "About" && s.clip_rect.contains_rect(t.visual_bounding_rect()),
        _ => false,
    });
    assert!(whole, "the title strip leaves room for the row");
}
