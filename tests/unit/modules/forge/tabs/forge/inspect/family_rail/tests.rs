use super::*;

#[test]
fn the_column_stays_the_same_between_a_node_and_its_children() {
    let tree = json!({"n": "Main", "p": ".", "k": [
        {"n": "Sun", "p": "Sun"},
        {"n": "Generator", "p": "Generator", "k": [{"n": "Mesh", "p": "Generator/Mesh"}, {"n": "Light", "p": "Generator/Light"}]},
    ]});
    let names = |sel: &str| family(&tree, sel).iter().map(|n| n["n"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(names("Generator"), ["Generator", "Mesh", "Light"]);
    assert_eq!(names("Generator/Light"), names("Generator"));
    assert_eq!(names("Sun"), ["Main", "Sun", "Generator"]);
    assert!(names("Gone").is_empty());
}
