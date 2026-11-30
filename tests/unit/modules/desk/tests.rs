#[test]
fn dates() {
    assert_eq!(super::civil(0), (1970, 1, 1));
    assert_eq!(super::civil(19782), (2024, 2, 29));
    assert_eq!(super::civil(20770), (2026, 11, 13));
    assert!(super::is_date("2026-11-13") && !super::is_date("13/11/2026"));
}
