use super::*;

#[test]
fn every_icon_is_there_once_and_has_a_drawing() {
    let kept: HashSet<&str> = ICONS.iter().map(|i| i.0).collect();
    let drawn: HashSet<&str> = ICONS.iter().map(|i| i.1).collect();
    assert_eq!((kept.len(), drawn.len()), (ICONS.len(), ICONS.len()));
    assert_eq!(glyph_of(&Bd::default().icon), Some("board"));
    assert_eq!(glyph_of("🦊"), None, "an older file keeps its letter");
}
