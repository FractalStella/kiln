use super::*;

#[test]
fn every_tool_has_a_name_in_the_column() {
    for spec in super::super::SPECS.iter() {
        assert!(!spec.tool.name().is_empty());
    }
}

#[test]
fn no_brush_amount_is_named_twice() {
    let rows = brush_values();
    for (n, row) in rows.iter().enumerate() {
        assert!(rows[n + 1..].iter().all(|other| other.1 != row.1), "{} twice", row.1);
        assert!(!row.4.is_empty(), "{} has a tip", row.1);
    }
}
