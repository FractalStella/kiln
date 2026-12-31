use super::super::{Dot, Passed, Role, new_version};
use super::*;

/// A node set to `values`, with what comes in at its dots.
fn job(kind: Kind, values: &[f32], inputs: Vec<(Dot, Value)>) -> Job {
    let inputs = inputs.into_iter().map(|(dot, value)| (dot, Passed { rev: new_version(), value })).collect();
    let node = Node { values: values.to_vec(), ..Node::new(1, kind, [0, 0], 100) };
    Job { node, inputs, taken: true, read: None, wired: vec![], had: vec![], marks: Default::default() }
}
fn number_of(j: &Job) -> f32 {
    let Some(Some(Value::Number(v))) = j.run().outs.into_iter().next() else { panic!("no number") };
    v
}
fn truth_of(j: &Job) -> bool {
    let Some(Some(Value::Truth(v))) = j.run().outs.into_iter().next() else { panic!("no yes or no") };
    v
}
fn picture(c: [u8; 4]) -> Value {
    Value::Picture(Pic { id: 1, name: "p".into(), w: 2, h: 3, dpi: 72, role: Role::Page, places: None, rgba: Arc::new(c.repeat(6)) })
}
fn place(names: &[&str], name: &str) -> f32 {
    names.iter().position(|n| *n == name).unwrap() as f32
}

#[test]
fn maths_does_what_its_choice_says() {
    let sum = |how: &str, a: f32, b: f32| number_of(&job(Kind::Maths, &[place(SUMS, how), a, b], vec![]));
    assert_eq!(sum("A + B", 2.0, 3.0), 5.0);
    assert_eq!(sum("A − B", 2.0, 3.0), -1.0);
    assert_eq!(sum("A ÷ B", 3.0, 2.0), 1.5);
    assert_eq!(sum("Remainder of A ÷ B", -1.0, 4.0), 3.0);
    assert_eq!(sum("The larger one", 2.0, 3.0), 3.0);
    assert_eq!(sum("Round A to steps of B", 13.0, 5.0), 15.0);
}

#[test]
fn nothing_that_is_no_number_goes_on() {
    for how in ["A ÷ B", "Remainder of A ÷ B"] {
        assert_eq!(number_of(&job(Kind::Maths, &[place(SUMS, how), 1.0, 0.0], vec![])), 0.0, "{how}");
    }
    assert_eq!(number_of(&job(Kind::Maths, &[place(SUMS, "A to the power B"), -1.0, 0.5], vec![])), 0.0);
}

#[test]
fn numbers_are_compared_without_the_last_digits_of_fractions() {
    let asks = |how: &str, a: f32, b: f32| truth_of(&job(Kind::CompareNumbers, &[place(ASKS, how), a, b], vec![]));
    assert!(asks("A is B", 0.1 + 0.2, 0.3) && !asks("A is not B", 0.1 + 0.2, 0.3) && !asks("A is more than B", 0.1 + 0.2, 0.3));
    assert!(asks("A is more than B", 2.0, 1.0) && !asks("A is less than B", 2.0, 1.0));
    assert!(asks("A is at least B", 1.0, 1.0) && asks("A is at most B", 1.0, 1.0));
}

#[test]
fn and_or_not_reads_every_wire() {
    let says = |how: &str, all: &[bool]| {
        truth_of(&job(Kind::Logic, &[place(RULES, how)], all.iter().map(|yes| (Dot::Main, Value::Truth(*yes))).collect()))
    };
    assert!(says("Yes when all are", &[true, true]) && !says("Yes when all are", &[true, false]));
    assert!(says("Yes when any is", &[true, false]) && !says("Yes when any is", &[false]));
    assert!(says("Yes when none is", &[false]) && !says("Yes when none is", &[true]), "with one wire it is a not");
    assert!(says("Yes when just one is", &[true, false]) && !says("Yes when just one is", &[true, true]));
    assert!(job(Kind::Logic, &[], vec![]).run().outs.is_empty(), "nothing joined says nothing");
}

#[test]
fn a_wire_sets_a_setting_in_place_of_its_control() {
    let j = job(Kind::Maths, &[0.0, 1.0, 1.0], vec![(Dot::Set(2), Value::Number(41.0))]);
    assert_eq!(number_of(&j), 42.0);
    assert_eq!(j.node.value(2), 1.0, "its own value stays");
    // An amount stays between its ends, and a choice counts from 1.
    let opacity = Kind::Blend.spec().sets[1];
    assert_eq!(opacity.read(&Value::Number(250.0)), Some(100.0));
    let mode = Kind::Blend.spec().sets[0];
    assert_eq!((mode.read(&Value::Number(1.0)), mode.read(&Value::Number(-4.0))), (Some(0.0), Some(0.0)));
    assert_eq!(mode.read(&Value::Truth(true)), None);
    let red = Value::Colours(Arc::new(Slots::of(&[[255, 0, 0], [0, 0, 255]])));
    let solid = job(Kind::Solid, &[packed([0, 0, 0]), 16.0, 16.0], vec![(Dot::Set(0), red)]);
    let Some(Some(Value::Picture(p))) = solid.run().outs.into_iter().next() else { panic!("no picture") };
    assert_eq!(p.rgba[..4], [255, 0, 0, 255], "the first colour of a palette");
}

#[test]
fn a_variation_is_picked_by_name_and_switches_pictures() {
    let mut j = job(Kind::Variations, &[1.0], vec![]);
    j.node.text = " Day, Night ,, Rain".into();
    assert_eq!(j.node.variations(), ["Day", "Night", "Rain"]);
    assert_eq!(j.node.gives(0).len(), 4, "which one, and a dot for each");
    let outs = j.run().outs;
    let truths: Vec<bool> = outs[1..].iter().filter_map(|v| if let Some(Value::Truth(t)) = v { Some(*t) } else { None }).collect();
    assert_eq!(truths, [false, true, false]);
    let which = outs[0].clone().unwrap();
    let pictures = [[1, 1, 1, 255], [2, 2, 2, 255]].map(|c| (Dot::Main, picture(c)));
    let switch = job(Kind::Switch, &[0.0], pictures.into_iter().chain([(Dot::Set(0), which)]).collect());
    let Some(Some(Value::Picture(p))) = switch.run().outs.into_iter().next() else { panic!("no picture") };
    assert_eq!(p.rgba[0], 2);
    j.node.text.clear();
    assert_eq!(j.node.variations().len(), 2, "without names it still has something to pick");
}

#[test]
fn if_leaves_a_part_out_when_the_other_picture_is_not_there() {
    let shows = |yes: bool| {
        let then = vec![(Dot::Main, picture([9, 9, 9, 255])), (Dot::Set(0), Value::Truth(yes))];
        let Some(Some(Value::Picture(p))) = job(Kind::IfPicture, &[], then).run().outs.into_iter().next() else { panic!("no picture") };
        ((p.w, p.h), p.rgba[..4].to_vec())
    };
    assert_eq!(shows(true), ((2, 3), vec![9, 9, 9, 255]));
    assert_eq!(shows(false), ((2, 3), vec![0; 4]));
    assert!(job(Kind::IfPicture, &[], vec![]).run().outs.is_empty());
}

#[test]
fn if_passes_on_a_whole_palette_or_one_colour() {
    let palette = Value::Colours(Arc::new(Slots::of(&[[1, 2, 3], [4, 5, 6]])));
    let colours = |yes: bool| {
        let j = job(Kind::IfColour, &[], vec![(Dot::Set(0), Value::Truth(yes)), (Dot::Set(1), palette.clone())]);
        let Some(Some(Value::Colours(c))) = j.run().outs.into_iter().next() else { panic!("no colours") };
        c.colours.clone()
    };
    assert_eq!(colours(true), [[1, 2, 3], [4, 5, 6]]);
    assert_eq!(colours(false).len(), 1);
}

#[test]
fn a_random_number_stays_and_keeps_to_its_ends() {
    let mut seen = std::collections::HashSet::new();
    for variation in 1..=100 {
        let j = job(Kind::Random, &[6.0, 1.0, variation as f32], vec![]);
        let v = number_of(&j);
        assert_eq!(v, number_of(&j));
        assert!((1.0..=6.0).contains(&v) && v.fract() == 0.0, "{v}");
        seen.insert(v as i32);
    }
    assert_eq!(seen.len(), 6, "every side of the die");
    let between = number_of(&job(Kind::Random, &[1.2, 1.8, 3.0], vec![]));
    assert!((1.2..=1.8).contains(&between), "no whole number is there: {between}");
}

#[test]
fn a_picture_is_measured() {
    let outs = job(Kind::Measure, &[], vec![(Dot::Main, picture([255, 255, 255, 255]))]).run().outs;
    let all: Vec<f32> = outs.iter().filter_map(|v| if let Some(Value::Number(n)) = v { Some(*n) } else { None }).collect();
    assert_eq!(all.len(), 4);
    assert_eq!(all[..2], [2.0, 3.0]);
    assert!((all[2] - 100.0).abs() < 0.01 && (all[3] - 100.0).abs() < 0.01, "{all:?}");
}

#[test]
fn only_what_would_do_the_same_keeps_its_version() {
    assert!(same(&Value::Number(2.0), &Value::Number(2.0)) && !same(&Value::Number(2.0), &Value::Number(3.0)));
    assert!(same(&Value::Truth(true), &Value::Truth(true)) && !same(&Value::Truth(true), &Value::Number(1.0)));
    assert!(!same(&picture([0; 4]), &picture([0; 4])), "comparing pictures would take long");
}
