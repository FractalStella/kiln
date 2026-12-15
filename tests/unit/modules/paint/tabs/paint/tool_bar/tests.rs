use super::*;

#[test]
fn every_tool_has_a_name_in_the_column() {
    for (tool, _, ..) in TOOLS.iter() {
        assert!(!tool_name(*tool).is_empty());
    }
}
