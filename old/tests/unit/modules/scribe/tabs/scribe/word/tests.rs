use super::*;
#[test]
fn change_case_keeps_apostrophes_inside_words() {
    assert_eq!(change_case("the ferry's LAST night", 2), "The Ferry's Last Night");
    assert_eq!(change_case("Ab c", 0), "AB C");
}
