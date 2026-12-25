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

#[test]
fn every_change_undoes_and_redoes() {
    let mut q = Quick::default();
    let mut h = History::default();
    assert!(!h.step(&mut q, false), "nothing to undo yet");
    for id in ["a", "b"] {
        assert!(h.change(&mut q, format!("adding {id}"), |q| {
            q.add(tool(id));
        }));
    }
    assert!(h.change(&mut q, "taking out a".into(), |q| {
        q.remove(0);
    }));
    assert_eq!(h.next(false), Some("taking out a"));
    assert!(h.step(&mut q, false));
    assert_eq!(q.set().unwrap().entries, [tool("a"), tool("b")], "it is back in its place");
    assert_eq!(h.next(true), Some("taking out a"));
    assert!(h.step(&mut q, true));
    assert_eq!(q.set().unwrap().entries, [tool("b")]);
    assert!(h.step(&mut q, false));
    h.change(&mut q, "the new set".into(), Quick::new_set);
    assert_eq!(h.next(true), None, "a new change drops what could be redone");
}

#[test]
fn what_changes_no_set_is_no_undo_step() {
    let mut q = Quick::default();
    let mut h = History::default();
    h.change(&mut q, "the new set".into(), Quick::new_set);
    h.change(&mut q, "the new set".into(), Quick::new_set);
    assert!(!h.change(&mut q, "showing Set 1".into(), |q| q.current = 0));
    assert!(!h.change(&mut q, "renaming Set 1".into(), |q| q.rename("  ")));
    assert_eq!(h.next(false), Some("the new set"));
}
