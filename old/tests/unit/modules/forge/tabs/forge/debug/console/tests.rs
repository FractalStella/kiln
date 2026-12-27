use super::*;

#[test]
fn sources_are_found_in_error_lines() {
    assert_eq!(source_of("SCRIPT ERROR: Parse Error at res://player/mover.gd:42 - oops"), Some(("res://player/mover.gd".to_string(), 42)));
    assert_eq!(source_of("   at: _ready (res://main.gd:7)"), Some(("res://main.gd".to_string(), 7)));
    assert_eq!(source_of("plain line"), None);
    assert_eq!(source_of("see res://a.png for details"), None);
}

#[test]
fn repeats_fold_into_counts() {
    let lines: Vec<String> = ["a", "a", "a", "b", "a"].iter().map(|text| text.to_string()).collect();
    assert_eq!(collapse(&lines), vec![("a".to_string(), 3), ("b".to_string(), 1), ("a".to_string(), 1)]);
}

#[test]
fn a_folded_row_points_at_its_first_time() {
    let groups: Vec<Vec<String>> = ["a", "b", "a", "a", "a"].iter().map(|l| vec![l.to_string()]).collect();
    let rows = collapse_groups(later_repeats(groups));
    let seen: Vec<(&str, usize, usize)> = rows.iter().map(|r| (r.lines[0].as_str(), r.count, r.later)).collect();
    assert_eq!(seen, vec![("a", 1, 3), ("b", 1, 0), ("a", 3, 2)]);
}

#[test]
fn levels_come_from_the_prefix() {
    assert!(level_of("ERROR: x") == Level::Error && level_of("WARNING: x") == Level::Warn && level_of("hi") == Level::Info);
}

#[test]
fn error_locations_on_the_next_line_belong_to_the_error() {
    let lines: Vec<String> = [
        "hello",
        "SCRIPT ERROR: Invalid call. Nonexistent function 'is_active' in base 'Control'.",
        "          at: _process (res://scripts/boom.gd:3)",
        "after",
    ]
    .iter()
    .map(|l| l.to_string())
    .collect();
    let g = group(&lines);
    assert_eq!(g.len(), 3, "{g:?}");
    assert_eq!(g[1].len(), 2);
    assert_eq!(group_source(&g[1]), Some(("res://scripts/boom.gd".to_string(), 3)));
    assert_eq!(group_source(&g[0]), None);
    assert!(is_continuation("   at: x (res://a.gd:1)") && !is_continuation("at: nothing"));
}

#[test]
fn a_location_line_after_plain_output_is_not_glued_to_it() {
    let lines: Vec<String> = ["info line", "   at: f (res://a.gd:9)"].iter().map(|l| l.to_string()).collect();
    assert_eq!(group(&lines).len(), 2);
}

#[test]
fn errors_that_alternate_are_one_line_each() {
    let groups: Vec<Vec<String>> = ["ERROR: a", "ERROR: b", "ERROR: a", "ERROR: b"].iter().map(|l| vec![l.to_string()]).collect();
    let rows = collapse_groups(later_repeats(groups));
    let seen: Vec<(&str, usize)> = rows.iter().map(|r| (r.lines[0].as_str(), r.count)).collect();
    assert_eq!(seen, vec![("ERROR: a", 2), ("ERROR: b", 2)]);
}
