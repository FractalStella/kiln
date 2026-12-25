use super::*;
use crate::test_support::rig::{bone, groups};

#[test]
fn rows_stand_as_in_the_lists_and_under_what_is_shown() {
    let mut doc = groups(&[("back", None), ("body", None), ("arm", Some(1)), ("hand", Some(2))]);
    // The child comes first in the file, and the third bone's parent is gone.
    doc.bones = vec![bone(7, "lower", Some(5), 0.0), bone(5, "upper", None, 0.0), bone(9, "loose", Some(99), 0.0)];
    let all: HashSet<Target> = (0..4).map(Target::Node).chain([5, 7, 9].map(Target::Bone)).collect();
    let rows = [
        (Target::Bone(5), 0),
        (Target::Bone(7), 1),
        (Target::Bone(9), 0),
        (Target::Node(1), 0),
        (Target::Node(2), 1),
        (Target::Node(3), 2),
        (Target::Node(0), 0),
    ];
    assert_eq!(outline(&doc, &all), rows);
    // With the arm left out, the hand stands right under the body.
    let some = HashSet::from([Target::Node(1), Target::Node(3), Target::Bone(7)]);
    assert_eq!(outline(&doc, &some), [(Target::Bone(7), 0), (Target::Node(1), 0), (Target::Node(3), 1)]);
}
