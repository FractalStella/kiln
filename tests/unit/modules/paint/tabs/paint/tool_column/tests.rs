use super::*;

#[test]
fn the_default_column_is_the_spec_order_in_groups() {
    let col = default_column();
    assert!(col.len() > 1);
    assert_eq!(col[0][0], SPECS.iter().find(|s| s.tool.shown()).unwrap().tool);
    assert!(to_ids(&col).is_empty(), "the default is saved as nothing");
    assert_eq!(from_ids(&[]), col);
}

#[test]
fn a_tool_moves_into_another_group() {
    let mut col = default_column();
    let (a, b) = (col[0][0], col[1][0]);
    move_tool(&mut col, a, b, true);
    assert_eq!(place(&col, a).map(|p| p.1), Some(place(&col, b).unwrap().1 + 1));
    assert_eq!(from_ids(&to_ids(&col)), col, "it saves and loads");
}

#[test]
fn a_group_moves_whole() {
    let mut col = default_column();
    let first = col[0].clone();
    let last_tool = *col.last().unwrap().last().unwrap();
    move_group(&mut col, first[0], last_tool, true);
    assert_eq!(col.last().unwrap(), &first);
}

#[test]
fn saved_orders_drop_unknown_tools_and_gain_missing_ones() {
    let saved = vec![vec!["tool_pencil".to_string(), "tool_gone".to_string(), "tool_pencil".to_string()]];
    let col = from_ids(&saved);
    assert_eq!(col[0][0], Tool::Pencil);
    assert_eq!(col.iter().flatten().filter(|t| **t == Tool::Pencil).count(), 1);
    assert_eq!(col.iter().flatten().count(), default_column().iter().flatten().count(), "every shown tool is there once");
}

#[test]
fn a_tool_gets_a_group_of_its_own() {
    let mut col = default_column();
    let g = col.iter().position(|g| g.len() > 1).unwrap();
    let (t, groups) = (col[g][0], col.len());
    split_tool(&mut col, t);
    assert_eq!(col[g + 1], [t], "right after the group it left");
    assert!(!col[g].contains(&t));
    assert_eq!(from_ids(&to_ids(&col)), col, "it saves and loads");
    split_tool(&mut col, t);
    assert_eq!(col.len(), groups + 1, "a tool alone stays where it is");
}
