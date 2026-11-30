use super::*;
#[test]
fn built_in_letter_comes_out_upright_at_the_asked_height() {
    let f = builtin_faces();
    assert!(f.len() >= 3, "egui's emoji faces are missing");
    let s = Source::new(f[0].clone(), 700.0, 1050.0);
    let g = s.glyph('H', 0).unwrap();
    let (lo, hi) = g.contours.iter().flatten().fold((i16::MAX, i16::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    assert!(lo.abs() <= 2 && (hi - 700).abs() <= 2, "{lo}..{hi}");
    assert!(g.advance > 400 && g.advance < 1000);
    assert!(s.glyph('\u{1F600}', 0).is_none());
    assert!(s.glyph(' ', 0).is_some_and(|g| g.contours.is_empty()));
}
#[test]
fn every_listed_character_has_a_built_in_picture() {
    let f = builtin_faces();
    let mut bad = String::new();
    for s in super::super::chars::SETS {
        let miss: String = s.chars.chars().filter(|c| !f.iter().any(|f| f.glyph_id(*c).0 != 0)).collect();
        if !miss.is_empty() {
            bad += &format!("{}:{}\n", s.id, miss);
        }
    }
    assert!(bad.is_empty(), "no built-in face shows these, so their boxes would be unlabelled:\n{bad}");
}
