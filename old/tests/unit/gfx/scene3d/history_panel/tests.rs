use super::*;

#[test]
fn a_step_reads_as_a_sentence() {
    assert_eq!(step_words("add shape"), "Add shape");
    assert_eq!(step_words("3D text"), "3D text");
    assert_eq!(step_words(""), "");
}

#[test]
fn every_step_has_an_icon() {
    assert_eq!(step_glyph(OPENED), "open");
    assert_eq!(step_glyph("Delete material"), "delete");
    assert_eq!(step_glyph("Weight gradient"), "edit");
}
