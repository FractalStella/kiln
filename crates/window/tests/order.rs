//! The order of the tabs and their groups, and what fits.
use kiln_window::order::{Order, that_fit};

fn order(ids: &str) -> Order {
    let mut order = Order::default();
    ids.split(' ').for_each(|id| order.add(id));
    order
}

/// The tabs in order; the members of a group in brackets.
fn shown(order: &Order) -> String {
    let mut out = String::new();
    let mut last = None;
    for id in &order.open {
        let group = order.group_of(id);
        if group != last && last.is_some() {
            out.push(']');
        }
        out.push(' ');
        if group != last && group.is_some() {
            out.push('[');
        }
        out.push_str(id);
        last = group;
    }
    if last.is_some() {
        out.push(']');
    }
    out.trim().into()
}

#[test]
fn a_group_stands_together_and_ends_with_its_last_member() {
    let mut tabs = order("a b c d");
    tabs.new_group("a");
    tabs.join("c", 0);
    assert_eq!(shown(&tabs), "[a c] b d");
    tabs.leave("a");
    assert_eq!(shown(&tabs), "[c] a b d", "it goes right after its group");
    tabs.leave("c");
    assert_eq!((shown(&tabs), tabs.groups.len()), ("c a b d".into(), 0));
}

#[test]
fn joining_the_group_after_one_that_goes_finds_the_right_one() {
    let mut tabs = order("a b c");
    tabs.new_group("a");
    tabs.new_group("b");
    tabs.groups[1].folded = true;
    tabs.join("a", 1);
    assert_eq!(shown(&tabs), "[a b] c");
    assert!(!tabs.groups[0].folded, "what was put in a group is seen");
    tabs.join("a", 7);
    assert_eq!(shown(&tabs), "[a b] c");
}

#[test]
fn a_closed_module_is_back_in_its_group_when_it_opens() {
    let mut tabs = order("a b c");
    tabs.new_group("a");
    tabs.join("b", 0);
    tabs.remove("a");
    assert_eq!(shown(&tabs), "[b] c");
    tabs.add("a");
    assert_eq!(shown(&tabs), "[b a] c");
    tabs.add("a");
    assert_eq!(tabs.open.len(), 3);
}

#[test]
fn a_moved_tab_joins_the_group_it_lands_in() {
    let mut tabs = order("a b c d");
    tabs.new_group("a");
    tabs.join("b", 0);
    tabs.move_before("d", Some("b"));
    assert_eq!(shown(&tabs), "[a d b] c");
    tabs.move_before("a", None);
    assert_eq!(shown(&tabs), "[d b] c a");
    tabs.move_before("c", Some("c"));
    tabs.move_before("gone", None);
    assert_eq!(shown(&tabs), "[d b] c a");
    let mut alone = order("a b c");
    alone.new_group("a");
    alone.move_before("a", None);
    assert_eq!(shown(&alone), "b c [a]", "a group of one moves with its tab");
}

#[test]
fn groups_get_other_colours_and_short_names() {
    let mut tabs = order("a b c");
    ["a", "b", "c"].iter().for_each(|id| tabs.new_group(id));
    assert_eq!(tabs.groups.iter().map(|group| group.colour).collect::<Vec<_>>(), [0, 1, 2]);
    tabs.rename(0, &format!("  {}", "ä".repeat(50)));
    assert_eq!(tabs.groups[0].name, "ä".repeat(24));
}

#[test]
fn the_open_tab_always_fits() {
    let widths = [100.0, 100.0, 100.0, 100.0];
    assert_eq!(that_fit(&widths, Some(3), 400.0, 40.0), [0, 1, 2, 3]);
    assert_eq!(that_fit(&widths, Some(3), 399.0, 40.0), [0, 1, 3]);
    assert_eq!(that_fit(&widths, Some(3), 50.0, 40.0), [3]);
    assert_eq!(that_fit(&widths, None, 50.0, 40.0), [0usize; 0]);
}
