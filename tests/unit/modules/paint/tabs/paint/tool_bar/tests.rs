use super::*;

#[test]
fn every_tool_has_a_name_in_the_column() {
    for spec in super::super::SPECS.iter() {
        assert!(!tool_name(spec.tool).is_empty());
    }
}
