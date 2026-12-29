//! Tests of undo for documents that are compared whole.
use kiln_undo::{Document, Limit, Undo};
use std::sync::Arc;

/// A document with words and large pictures that copies share.
#[derive(Clone, PartialEq, Debug, Default)]
struct Page {
    words: Vec<u32>,
    pictures: Vec<Arc<Vec<u8>>>,
}

impl Document for Page {
    fn bytes_beside(&self, other: &Self) -> usize {
        let own = self.pictures.iter().filter(|p| !other.pictures.iter().any(|q| Arc::ptr_eq(p, q)));
        self.words.len() * 4 + own.map(|p| p.len()).sum::<usize>()
    }
}

fn page(words: &[u32]) -> Page {
    Page { words: words.to_vec(), pictures: vec![] }
}

fn names(undo: &Undo<Page>) -> Vec<String> {
    undo.past().list().map(|s| s.name.to_string()).collect()
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % sides
    }
}

#[test]
fn all_that_changed_since_the_last_step_is_one_step() {
    let mut doc = page(&[1]);
    let mut undo = Undo::new(&doc, Limit::default());
    assert!(!undo.keep(&doc, "Nothing"), "nothing changed");
    assert_eq!(undo.past().undo_name(), None);
    doc.words.extend([2, 3]);
    assert!(undo.keep(&doc, "Add words"));
    assert_eq!(undo.past().undo_name(), Some("Add words"));
    assert!(undo.back(&mut doc));
    assert_eq!((&doc, undo.past().redo_name()), (&page(&[1]), Some("Add words")));
    assert!(!undo.back(&mut doc), "nothing left to undo");
    assert!(undo.forward(&mut doc) && !undo.forward(&mut doc));
    assert_eq!(doc, page(&[1, 2, 3]));
}

#[test]
fn a_new_step_ends_what_could_be_redone() {
    let mut doc = page(&[]);
    let mut undo = Undo::new(&doc, Limit::default());
    for n in 1..=3 {
        doc.words.push(n);
        undo.keep(&doc, &format!("Add {n}"));
    }
    undo.back(&mut doc);
    undo.back(&mut doc);
    doc.words.push(9);
    undo.keep_with(&doc, |before, after| format!("From {} to {}", before.words.len(), after.words.len()));
    assert_eq!(names(&undo), ["Add 1", "From 1 to 2"]);
    assert!(!undo.forward(&mut doc));
    assert_eq!(doc, page(&[1, 9]));
}

#[test]
fn undo_in_the_middle_of_something_loses_nothing() {
    let mut doc = page(&[1]);
    let mut undo = Undo::new(&doc, Limit::default());
    doc.words.push(2);
    assert!(undo.back(&mut doc), "the change was not kept yet");
    assert_eq!(doc, page(&[1]));
    assert!(undo.forward(&mut doc));
    assert_eq!(doc, page(&[1, 2]));
    // A redo never throws away what changed after the undo.
    undo.back(&mut doc);
    doc.words.push(7);
    assert!(!undo.forward(&mut doc));
    assert_eq!(doc, page(&[1, 7]));
}

#[test]
fn a_change_from_elsewhere_is_no_step() {
    let mut doc = page(&[1]);
    let mut undo = Undo::new(&doc, Limit::default());
    doc.words.push(2);
    undo.keep(&doc, "Add");
    doc.words.push(3);
    undo.adopt(&doc);
    assert!(!undo.keep(&doc, "Add") && names(&undo).len() == 1);
    undo.back(&mut doc);
    assert_eq!(doc, page(&[1]));
    undo.start_over(&page(&[5]));
    assert_eq!((undo.kept(), names(&undo).len(), undo.past().bytes()), (&page(&[5]), 0, 0));
}

#[test]
fn hundreds_of_changes_come_back_in_both_directions() {
    let mut dice = Dice(7);
    let mut doc = page(&[]);
    let mut undo = Undo::new(&doc, Limit { steps: 1000, bytes: usize::MAX });
    let mut states = vec![doc.clone()];
    while states.len() < 400 {
        match dice.roll(3) {
            0 if !doc.words.is_empty() => {
                let at = dice.roll(doc.words.len() as u64) as usize;
                doc.words.remove(at);
            }
            1 => doc.pictures.push(Arc::new(vec![dice.roll(200) as u8; 100])),
            _ => doc.words.push(dice.roll(100) as u32),
        }
        if undo.keep(&doc, "Change") {
            states.push(doc.clone());
        }
    }
    for state in states.iter().rev().skip(1) {
        assert!(undo.back(&mut doc) && doc == *state);
    }
    assert!(!undo.back(&mut doc));
    for state in &states[1..] {
        assert!(undo.forward(&mut doc) && doc == *state);
    }
    // Any step of the History panel, in any order.
    for _ in 0..200 {
        let to = dice.roll(states.len() as u64) as usize;
        undo.go_to(&mut doc, to);
        assert_eq!((undo.past().done(), &doc), (to, &states[to]));
    }
    assert!(!undo.go_to(&mut doc, undo.past().done()), "already there");
}

#[test]
fn the_oldest_steps_go_first() {
    let mut doc = page(&[]);
    let mut undo = Undo::new(&doc, Limit { steps: 2, bytes: usize::MAX });
    for n in 1..=4 {
        doc.words.push(n);
        undo.keep(&doc, &format!("Add {n}"));
    }
    assert_eq!(names(&undo), ["Add 3", "Add 4"]);
    while undo.back(&mut doc) {}
    assert_eq!(doc, page(&[1, 2]));
}

#[test]
fn memory_stays_within_the_limit_whatever_happens() {
    const MOST: usize = 5000;
    let mut dice = Dice(3);
    let mut doc = page(&[]);
    let mut undo = Undo::new(&doc, Limit { steps: 50, bytes: MOST });
    for _ in 0..2000 {
        match dice.roll(5) {
            0 | 1 => drop(undo.back(&mut doc)),
            2 => drop(undo.forward(&mut doc)),
            _ => {
                doc.pictures.clear();
                doc.pictures.push(Arc::new(vec![0; dice.roll(1500) as usize]));
                doc.words = vec![dice.roll(1000) as u32];
                undo.keep(&doc, "Change");
            }
        }
        assert!(undo.past().bytes() <= MOST && undo.past().list().count() <= 50);
    }
}

#[test]
fn a_step_larger_than_the_limit_can_still_be_undone() {
    let mut doc = Page { words: vec![], pictures: vec![Arc::new(vec![1; 9000])] };
    let first = doc.clone();
    let mut undo = Undo::new(&doc, Limit { steps: 50, bytes: 1000 });
    doc.pictures.clear();
    undo.keep(&doc, "Delete picture");
    assert!(undo.back(&mut doc) && doc == first);
    assert!(undo.forward(&mut doc) && doc.pictures.is_empty());
    assert_eq!(undo.past().undo_name(), Some("Delete picture"));
}

#[test]
fn shared_pictures_are_counted_once() {
    let mut doc = Page { words: vec![], pictures: vec![Arc::new(vec![1; 9000])] };
    let mut undo = Undo::new(&doc, Limit::default());
    for n in 0..10 {
        doc.words = vec![n];
        undo.keep(&doc, "Write");
    }
    assert!(undo.past().bytes() < 100);
}

#[test]
fn every_change_can_be_noticed() {
    let mut doc = page(&[]);
    let mut undo = Undo::new(&doc, Limit::default());
    let start = undo.past().changes();
    doc.words.push(1);
    undo.keep(&doc, "Add");
    undo.back(&mut doc);
    undo.back(&mut doc);
    undo.forward(&mut doc);
    assert_eq!(undo.past().changes(), start + 3, "one that did nothing does not count");
    assert!(undo.past().list().all(|step| step.at > 1_700_000_000), "steps know when they were made");
}

#[test]
fn one_undo_takes_back_the_change_that_is_no_step_yet_and_only_that() {
    let mut doc = page(&[]);
    let mut undo = Undo::new(&doc, Limit::default());
    doc.words.push(1);
    undo.keep(&doc, "Add 1");
    assert!(!undo.has_unkept(&doc));
    doc.words.push(2);
    assert!(undo.has_unkept(&doc));
    // What the Undo button asks for: back to the last step that was kept.
    assert!(undo.go_to(&mut doc, 1));
    assert_eq!((&doc, undo.past().done()), (&page(&[1]), 1));
    assert!(undo.go_to(&mut doc, 0) && !undo.go_to(&mut doc, 0));
    assert_eq!(doc, page(&[]));
    // A change after an undo ends the redo, so going on does nothing and loses nothing.
    doc.words.push(9);
    assert!(!undo.go_to(&mut doc, 1));
    assert_eq!((&doc, undo.past().done()), (&page(&[9]), 1));
}

#[test]
fn going_back_far_with_little_memory_stops_at_the_right_step() {
    for bytes in [100, 1500, 2500, 4000] {
        let mut doc = page(&[]);
        let mut undo = Undo::new(&doc, Limit { steps: 50, bytes });
        for n in 1..=8 {
            doc.words = vec![n];
            doc.pictures = vec![Arc::new(vec![n as u8; 100 * n as usize])];
            undo.keep(&doc, "Paint");
        }
        let done = undo.past().done();
        undo.go_to(&mut doc, done - 1);
        assert_eq!(doc.words, [7], "{bytes}");
        let done = undo.past().done();
        undo.go_to(&mut doc, done.saturating_sub(2));
        assert_eq!(doc.words, [7 - done.min(2) as u32], "{bytes}");
    }
}
