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
    let (mut q, mut h) = (Quick::default(), steps());
    for id in ["a", "b"] {
        assert!(change(&mut h, &mut q, format!("adding {id}"), |q| {
            q.add(tool(id));
        }));
    }
    assert!(change(&mut h, &mut q, "taking out a".into(), |q| {
        q.remove(0);
    }));
    assert_eq!(h.undo_name(), Some("taking out a"));
    assert!(h.undo(&mut q));
    assert_eq!(q.set().unwrap().entries, [tool("a"), tool("b")], "it is back in its place");
    assert!(h.redo(&mut q));
    assert_eq!(q.set().unwrap().entries, [tool("b")]);
}

#[test]
fn what_changes_no_set_is_no_undo_step() {
    let (mut q, mut h) = (Quick::default(), steps());
    change(&mut h, &mut q, "adding a set".into(), Quick::new_set);
    change(&mut h, &mut q, "adding a set".into(), Quick::new_set);
    assert!(!change(&mut h, &mut q, "showing Set 1".into(), |q| q.current = 0));
    assert!(!change(&mut h, &mut q, "renaming Set 1".into(), |q| q.rename("  ")));
    assert_eq!(h.undo_name(), Some("adding a set"));
}

#[test]
fn a_redo_shows_the_set_it_changes() {
    let (mut q, mut h) = (Quick::default(), steps());
    change(&mut h, &mut q, "adding a set".into(), Quick::new_set);
    change(&mut h, &mut q, "adding a set".into(), Quick::new_set);
    change(&mut h, &mut q, "adding a".into(), |q| {
        q.add(tool("a"));
    });
    q.current = 0;
    h.undo(&mut q);
    q.current = 0;
    h.redo(&mut q);
    assert_eq!(q.current, 1);
}

#[test]
fn a_set_deleted_again_by_redo_can_be_brought_back() {
    let (mut q, mut h) = (Quick::default(), steps());
    change(&mut h, &mut q, "adding a set".into(), Quick::new_set);
    change(&mut h, &mut q, "deleting Set 1".into(), |q| {
        q.delete_set();
    });
    h.undo(&mut q);
    let before = q.clone();
    assert!(lost_set(&q, &before).is_none());
    h.redo(&mut q);
    assert_eq!(lost_set(&before, &q).unwrap().1.name, "Set 1");
}
