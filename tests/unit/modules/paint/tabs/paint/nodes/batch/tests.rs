use super::super::{Kind, Pic, Value};
use super::*;
use crate::modules::paint::tabs::paint::ops::Img;

fn ready(grey: u8) -> Source {
    let img = Img { w: 2, h: 2, d: [grey, grey, grey, 255].repeat(4) };
    Source::Ready(Passed { rev: new_version(), value: Value::Picture(Pic::new(img, "p")) })
}
fn node(kind: Kind) -> Node {
    Node::new(1, kind, [0; 2], 100)
}

#[test]
fn every_picture_of_the_switch_goes_through_the_nodes_after_it() {
    let switch = Step { node: node(Kind::Switch), inputs: vec![(Dot::Main, ready(10)), (Dot::Main, ready(20)), (Dot::Main, ready(30))] };
    let turned = Step { node: node(Kind::Directions), inputs: vec![(Dot::Main, Source::Step(0, Dot::Main))] };
    let batch = Batch { steps: vec![switch, turned], last: Source::Step(1, Dot::nth(1)), switch: Some((0, 3)) };
    let mut seen = vec![];
    batch
        .run(|n, v| {
            let Some(Value::Picture(p)) = v else { anyhow::bail!("nothing for {n}") };
            seen.push((n, p.rgba[0]));
            Ok(())
        })
        .unwrap();
    assert_eq!(seen, [(0, 10), (1, 20), (2, 30)]);
}

#[test]
fn a_node_without_what_it_needs_gives_nothing() {
    let batch = Batch { steps: vec![Step { node: node(Kind::Tidy), inputs: vec![] }], last: Source::Step(0, Dot::Main), switch: None };
    let mut none = 0;
    batch
        .run(|_, v| {
            none += usize::from(v.is_none());
            Ok(())
        })
        .unwrap();
    assert_eq!(none, 1);
}

#[test]
fn a_picture_that_is_missing_takes_no_others_name() {
    let switch = Step { node: node(Kind::Switch), inputs: vec![(Dot::Main, Source::Missing), (Dot::Main, ready(20))] };
    let batch = Batch { steps: vec![switch], last: Source::Step(0, Dot::Main), switch: Some((0, 2)) };
    let mut there = vec![];
    batch
        .run(|_, v| {
            there.push(v.is_some());
            Ok(())
        })
        .unwrap();
    assert_eq!(there, [false, true]);
}
