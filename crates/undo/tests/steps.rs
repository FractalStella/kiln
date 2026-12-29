//! Tests of undo with steps that a module makes itself.
use kiln_undo::{Limit, Step, Steps};

/// Two kinds of steps on a list of numbers.
enum Change {
    Add(i32),
    /// Holds what was cleared, while it is.
    Clear(Vec<i32>),
}

impl Step<Vec<i32>> for Change {
    fn undo(&mut self, doc: &mut Vec<i32>) {
        match self {
            Change::Add(_) => drop(doc.pop()),
            Change::Clear(held) => std::mem::swap(doc, held),
        }
    }
    fn redo(&mut self, doc: &mut Vec<i32>) {
        match self {
            Change::Add(n) => doc.push(*n),
            Change::Clear(held) => std::mem::swap(doc, held),
        }
    }
    fn bytes(&self) -> usize {
        match self {
            Change::Add(_) => 4,
            Change::Clear(held) => held.len() * 4,
        }
    }
}

fn add(doc: &mut Vec<i32>, steps: &mut Steps<Change>, n: i32) {
    doc.push(n);
    steps.add(&format!("Add {n}"), Change::Add(n));
}

#[test]
fn steps_undo_redo_and_go_to_any_place() {
    let (mut doc, mut steps) = (vec![], Steps::new(Limit::default()));
    add(&mut doc, &mut steps, 1);
    add(&mut doc, &mut steps, 2);
    let held = std::mem::take(&mut doc);
    steps.add("Clear", Change::Clear(held));
    assert_eq!((steps.past().undo_name(), steps.past().bytes()), (Some("Clear"), 16));
    assert!(steps.back(&mut doc) && doc == [1, 2]);
    assert_eq!((steps.past().redo_name(), steps.past().bytes()), (Some("Clear"), 8), "the step gave back what it held");
    assert!(steps.go_to(&mut doc, 0) && doc.is_empty());
    assert!(!steps.back(&mut doc));
    assert!(steps.go_to(&mut doc, 2) && doc == [1, 2]);
    assert!(!steps.go_to(&mut doc, 2));
    assert!(steps.forward(&mut doc) && doc.is_empty());
    assert!(!steps.forward(&mut doc));
    steps.start_over();
    assert_eq!((steps.past().list().count(), steps.past().bytes()), (0, 0));
}

#[test]
fn steps_have_the_same_limits_and_a_new_one_ends_the_redo() {
    let (mut doc, mut steps) = (vec![], Steps::new(Limit { steps: 2, bytes: 1000 }));
    for n in 1..=3 {
        add(&mut doc, &mut steps, n);
    }
    assert!(steps.back(&mut doc) && steps.back(&mut doc) && !steps.back(&mut doc));
    assert_eq!(doc, [1], "only two steps are kept");
    add(&mut doc, &mut steps, 9);
    assert!(!steps.forward(&mut doc));
    let names: Vec<_> = steps.past().list().map(|s| s.name).collect();
    assert_eq!(names, ["Add 9"]);
}
