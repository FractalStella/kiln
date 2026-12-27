use super::*;

#[test]
fn an_arrow_is_a_shaft_and_a_head_at_its_end() {
    let lines = arrow_lines((0.0, 0.0), (40.0, 0.0), 2.0);
    assert_eq!(lines[0], ((0.0, 0.0), (40.0, 0.0)));
    assert!(lines[1..].iter().all(|(tip, wing)| *tip == (40.0, 0.0) && wing.0 < 40.0), "both sides start at the tip and go back");
    assert_eq!(lines[1].1.1, -lines[2].1.1, "one side each way");
    assert!(arrow_lines((1.0, 1.0), (1.0, 1.2), 3.0).is_empty(), "too short to point anywhere");
}
