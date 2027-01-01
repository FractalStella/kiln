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
fn a_picture_is_measured() {
    let outs = job(Kind::Measure, &[], vec![(Dot::Main, picture([255, 255, 255, 255]))]).run().outs;
    let all: Vec<f32> = outs.iter().filter_map(|v| if let Some(Value::Number(n)) = v { Some(*n) } else { None }).collect();
    assert_eq!(all.len(), 4);
    assert_eq!(all[..2], [2.0, 3.0]);
    assert!((all[2] - 100.0).abs() < 0.01 && (all[3] - 100.0).abs() < 0.01, "{all:?}");
}

