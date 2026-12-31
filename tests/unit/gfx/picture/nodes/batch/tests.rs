use super::super::{Kind, Pic, Value};
use super::*;
use crate::gfx::picture::ops::Img;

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

#[test]
fn a_colour_of_flat_colours_goes_on_to_the_steps_after_it() {
    let square = |px: fn(usize, usize) -> [u8; 4]| {
        let img = Img { w: 96, h: 96, d: (0..96 * 96).flat_map(|i| px(i % 96, i / 96)).collect() };
        Source::Ready(Passed { rev: new_version(), value: Value::Picture(Pic::new(img, "p")) })
    };
    let lines = square(|x, y| if x % 80 < 4 || y % 80 < 4 { [0, 0, 0, 255] } else { [255; 4] });
    let hints = square(|x, y| if (30..60).contains(&x) && (40..46).contains(&y) { [200, 40, 40, 255] } else { [0; 4] });
    let inputs = vec![(Dot::Main, lines), (Dot::nth(1), hints)];
    let flats = Step { node: node(Kind::Flats), inputs };
    let batch = Batch { steps: vec![flats], last: Source::Step(0, Dot::nth(1)), switch: None };
    let mut red = None;
    batch
        .run(|_, v| {
            if let Some(Value::Picture(p)) = v {
                red = Some(p.rgba[(20 * 96 + 20) * 4..][..4].to_vec());
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(red, Some(vec![200, 40, 40, 255]));
}

#[test]
fn every_variation_goes_through_the_switch_it_sets() {
    let mut names = node(Kind::Variations);
    names.text = "Day, Night, Rain".into();
    let names = Step { node: names, inputs: vec![] };
    let mut inputs: Vec<(Dot, Source)> = [10, 20, 30].map(|g| (Dot::Main, ready(g))).to_vec();
    inputs.push((Dot::Set(0), Source::Step(0, Dot::Main)));
    let switch = Step { node: node(Kind::Switch), inputs };
    let batch = Batch { steps: vec![names, switch], last: Source::Step(1, Dot::Main), switch: Some((0, 3)) };
    let mut seen = vec![];
    batch
        .run(|_, v| {
            if let Some(Value::Picture(p)) = v {
                seen.push(p.rgba[0]);
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(seen, [10, 20, 30]);
}

#[test]
fn a_wire_that_says_what_a_switch_shows_is_none_of_its_pictures() {
    let inputs = vec![(Dot::Set(0), Source::Missing), (Dot::Main, ready(10)), (Dot::Main, ready(20))];
    let switch = Step { node: node(Kind::Switch), inputs };
    let batch = Batch { steps: vec![switch], last: Source::Step(0, Dot::Main), switch: Some((0, 2)) };
    let mut seen = vec![];
    batch
        .run(|_, v| {
            if let Some(Value::Picture(p)) = v {
                seen.push(p.rgba[0]);
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(seen, [10, 20]);
}
