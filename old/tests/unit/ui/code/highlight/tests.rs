use super::*;

#[test]
fn recolor_splits_sections_without_changing_text() {
    let text = "let foo = bar;";
    let mut job = highlight_as(text, Style::Braces, false, FontId::monospace(13.0), true);
    let before: String = job.text.clone();
    recolor(&mut job, text, &[(4, 7, Color32::RED)]);
    assert_eq!(job.text, before);
    let red: Vec<_> = job.sections.iter().filter(|s| s.format.color == Color32::RED).collect();
    assert_eq!(red.len(), 1);
    assert_eq!((red[0].byte_range.start.0, red[0].byte_range.end.0), (4, 7));
    let mut covered = 0;
    for s in &job.sections {
        assert_eq!(s.byte_range.start.0, covered);
        covered = s.byte_range.end.0;
    }
    assert_eq!(covered, text.len());
    assert!(token_colour("class").is_some());
    assert!(token_colour("whatever").is_none());
}

#[test]
fn faded_code_keeps_its_colours_but_weaker() {
    let text = "let foo = bar;";
    let mut job = highlight_as(text, Style::Braces, false, FontId::monospace(13.0), true);
    let colour_at = |job: &LayoutJob, at: usize| {
        let holds = |s: &&egui::text::LayoutSection| s.byte_range.start.0 <= at && at < s.byte_range.end.0;
        job.sections.iter().find(holds).unwrap().format.color
    };
    let (word, rest) = (colour_at(&job, 4), colour_at(&job, 10));
    fade(&mut job, text, &[(4, 7)]);
    assert_eq!(colour_at(&job, 4), word.gamma_multiply(FADE));
    assert_eq!(colour_at(&job, 10), rest);
}
