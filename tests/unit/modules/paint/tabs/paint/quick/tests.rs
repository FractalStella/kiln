use super::*;

fn tool(id: &str) -> Entry {
    Entry::Tool(id.into())
}

#[test]
fn the_first_add_makes_a_set_and_an_entry_goes_in_once() {
    let mut q = Quick::default();
    assert!(q.set().is_none());
    assert!(q.add(tool("tool_pencil")));
    assert!(!q.add(tool("tool_pencil")));
    assert_eq!(q.set().unwrap().name, "Set 1");
    assert_eq!(q.set().unwrap().entries, [tool("tool_pencil")]);
}

#[test]
fn entries_move_before_or_after_another() {
    let mut q = Quick::default();
    for id in ["a", "b", "c"] {
        q.add(tool(id));
    }
    q.move_entry(0, 2, true);
    assert_eq!(q.set().unwrap().entries, [tool("b"), tool("c"), tool("a")]);
    q.move_entry(2, 0, false);
    assert_eq!(q.set().unwrap().entries, [tool("a"), tool("b"), tool("c")]);
    q.move_entry(1, 1, true);
    assert_eq!(q.set().unwrap().entries, [tool("a"), tool("b"), tool("c")]);
}

#[test]
fn a_deleted_set_comes_back_in_its_place() {
    let mut q = Quick::default();
    q.new_set();
    q.new_set();
    q.add(Entry::Colour([1, 2, 3]));
    assert_eq!(q.set().unwrap().name, "Set 2");
    let gone = q.delete_set().unwrap();
    assert_eq!(q.set().unwrap().name, "Set 1");
    q.new_set();
    assert_eq!(q.set().unwrap().name, "Set 2", "a free name is used again");
    q.restore(gone);
    assert_eq!(q.current, 1);
    assert_eq!(q.set().unwrap().entries, [Entry::Colour([1, 2, 3])]);
}

#[test]
fn sets_read_back_what_they_wrote() {
    let mut q = Quick::default();
    q.add(tool("tool_pencil"));
    q.add(Entry::Brush("uuid".into()));
    q.add(Entry::Colour([9, 8, 7]));
    q.add(Entry::Action("flip_h".into()));
    q.rename("  Inking ");
    let back: Quick = serde_json::from_slice(&serde_json::to_vec(&q).unwrap()).unwrap();
    assert_eq!(back, q);
    assert_eq!(back.sets[0].name, "Inking");
}
