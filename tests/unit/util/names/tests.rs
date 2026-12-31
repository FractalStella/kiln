use super::*;

#[test]
fn a_name_that_is_taken_gets_the_next_number() {
    let mut names = Names::new(["Cone", "Cone 3"]);
    let free = ["Cone", "Cone", "Cone 2", "Box", "Box"].map(|name| names.free(name));
    assert_eq!(free, ["Cone 2", "Cone 4", "Cone 5", "Box", "Box 2"]);
}
