use super::*;

#[test]
fn the_code_of_a_warning_can_be_read_back_from_its_text() {
    let warning: Diag =
        Diag { line: 0, col: 0, end: 1, msg: "Unused thing (UNUSED_VARIABLE)".into(), warn: true, code: None, faded: false };
    assert_eq!(warning.code_name().as_deref(), Some("UNUSED_VARIABLE"));
    let error: Diag = Diag {
        line: 0,
        col: 0,
        end: 1,
        msg: "Too many arguments (3) (Warning treated as error.)".into(),
        warn: false,
        code: None,
        faded: false,
    };
    assert_eq!(error.code_name(), None);
}
