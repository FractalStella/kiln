use super::telling::{Look, RAMP, TONES, check, colour_blind, info, light, print_check};
use super::*;

fn plain(id: u32, c: [u8; 4], w: u32, h: u32) -> Pic {
    let rgba = Arc::new(c.repeat((w * h) as usize));
    Pic { id, name: format!("Page {id}"), w, h, dpi: 300, role: Role::Page, places: None, rgba }
}
/// A node with values at its dots, by their places.
fn job(kind: Kind, inputs: Vec<(usize, Value)>) -> Job {
    let inputs = inputs.into_iter().map(|(n, value)| (Dot::nth(n), Passed { rev: new_version(), value })).collect();
    Job { node: Node::new(1, kind, [0, 0], 100), inputs, taken: true, read: None, wired: vec![], had: vec![], marks: Default::default() }
}
fn pictures(all: Vec<Pic>) -> Vec<(usize, Value)> {
    all.into_iter().map(|p| (0, Value::Picture(p))).collect()
}
fn first_pixel(v: &Option<Value>) -> [u8; 4] {
    let Some(Value::Picture(p)) = v else { panic!("no picture") };
    p.rgba[..4].try_into().unwrap()
}

#[test]
fn canvases_with_the_same_colours_match() {
    let all = vec![plain(1, [200, 30, 30, 255], 20, 20), plain(2, [200, 30, 30, 255], 30, 9), plain(3, [0, 200, 220, 255], 20, 20)];
    let Some(Made::Match(m)) = job(Kind::Match, pictures(all)).run().made else { panic!("no match") };
    assert!(m[1].close > 0.95 && m[2].close < 0.1, "{m:?}");
    assert!(job(Kind::Match, pictures(vec![plain(1, [0; 4], 4, 4)])).run().made.is_none(), "one canvas has nothing to match");
}

#[test]
fn a_check_view_shows_its_three_tones_with_their_shares() {
    let mut d = [0, 0, 0, 255].repeat(3);
    d.extend([255; 4]);
    let Made::Picture(img, Some(shares)) = check(Img { w: 4, h: 1, d }, Look::Tones) else { panic!("no shares") };
    assert_eq!(shares, [0.75, 0.0, 0.25]);
    assert_eq!((img.d[0], img.d[12]), (TONES[0], TONES[2]));
    let two = Img { w: 2, h: 1, d: vec![1, 1, 1, 255, 2, 2, 2, 255] };
    let Made::Picture(img, None) = check(two, Look::Mirrored) else { panic!("no picture") };
    assert_eq!(img.d, [2, 2, 2, 255, 1, 1, 1, 255]);
}

fn shown(made: Made) -> Vec<u8> {
    let Made::Picture(img, _) = made else { panic!("no picture") };
    img.d
}
fn pixels(d: &[u8]) -> Img {
    Img { w: d.len() as i32 / 4, h: 1, d: d.to_vec() }
}

#[test]
fn a_value_check_weighs_colours_as_light_does() {
    // Pure red, green and blue: far apart in value, though taking the saturation away would make all three 128.
    let d = shown(check(pixels(&[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255]), Look::Grey));
    assert_eq!((d[0], d[4], d[8]), (127, 220, 76));
    // A grey stays itself.
    assert_eq!(shown(check(pixels(&[90, 90, 90, 255]), Look::Grey)), [90, 90, 90, 255]);
}

#[test]
fn a_silhouette_is_the_shape_in_black_and_asks_for_a_see_through_picture() {
    let d = shown(check(pixels(&[200, 10, 10, 255, 0, 0, 0, 0]), Look::Silhouette));
    assert_eq!(d, [0, 0, 0, 255, 255, 255, 255, 255]);
    assert!(matches!(check(pixels(&[1, 2, 3, 255]), Look::Silhouette), Made::Facts(_)));
    assert_eq!(shown(check(pixels(&[20, 0, 0, 255]), Look::Saturation)), [20, 20, 20, 255]);
}

#[test]
fn colour_blindness_brings_red_and_green_together_and_leaves_grey() {
    let d = shown(colour_blind(pixels(&[120, 120, 120, 255]), 0));
    assert!(d[..3].iter().all(|v| v.abs_diff(120) <= 1), "{d:?}");
    let d = shown(colour_blind(pixels(&[255, 0, 0, 255]), 0));
    assert!(d[1] > 100, "red gains green: {d:?}");
}

#[test]
fn picture_info_counts_colours_and_the_see_through_part() {
    let mut p = plain(1, [255, 0, 0, 255], 4, 2);
    let mut px = p.rgba.to_vec();
    px[..4].fill(0);
    p.rgba = Arc::new(px);
    let Made::Facts(said) = info(&p) else { panic!("no facts") };
    assert_eq!(said, ["4 × 2 pixels", "0.0 × 0.0 cm at 300 dpi", "1 colour", "12% see-through", "Power-of-two size"]);
}

#[test]
fn a_print_check_names_what_is_wrong() {
    let mut book: Vec<Pic> = (1..=6).map(|n| plain(n, [255; 4], 40, 60)).collect();
    for p in &mut book {
        let mut px = p.rgba.to_vec();
        px[0] = 0;
        p.rgba = Arc::new(px);
    }
    (book[0].role, book[5].role) = (Role::Cover, Role::BackCover);
    let bad = |book: &[Pic]| {
        print_check(&book.iter().collect::<Vec<_>>()).unwrap().into_iter().filter(|f| !f.good).map(|f| f.text).collect::<Vec<_>>()
    };
    assert_eq!(bad(&book), [] as [&str; 0], "nothing to put right");
    book[1].dpi = 72;
    book[2] = plain(3, [255; 4], 41, 60);
    let bad = bad(&book).join("; ");
    assert!(bad.contains("72 dpi") && bad.contains("differ in size") && bad.contains("Page 3 is blank"), "{bad}");
}

#[test]
fn a_filter_works_at_full_size_and_only_where_its_mask_is() {
    let p = plain(1, [200, 10, 10, 255], 700, 2);
    let mut half = vec![255u8; 700];
    half.extend([0; 700]);
    let mask = Value::Mask(Mask { w: 700, h: 2, d: Arc::new(half) });
    let mut j = job(Kind::Filter, vec![(0, Value::Picture(p)), (1, mask)]);
    j.node.adjust = Some(Adjust { kind: adjust::Kind::Posterize, params: Params { steps: 2, ..Params::default() } });
    let done = j.run();
    let Some(Value::Picture(out)) = &done.outs[0] else { panic!("no picture") };
    assert_eq!((out.w, out.h), (700, 2));
    assert_eq!((&out.rgba[..3], &out.rgba[2800..2803]), (&[255, 0, 0][..], &[200, 10, 10][..]));
}

#[test]
fn a_correction_is_there_without_a_picture_and_changes_one() {
    let mut j = job(Kind::Correction, vec![]);
    let invert = Adjust { kind: adjust::Kind::Invert, params: Params::default() };
    j.node.adjust = Some(invert.clone());
    let done = j.run();
    assert!(done.made.is_none() && matches!(&done.outs[..], [Some(Value::Correction(c)), None] if c.kind == adjust::Kind::Invert));
    let mut j = job(Kind::Correction, pictures(vec![plain(1, [255, 0, 0, 255], 2, 2)]));
    j.node.adjust = Some(invert);
    assert_eq!(first_pixel(&j.run().outs[1]), [0, 255, 255, 255]);
}

#[test]
fn every_kind_is_listed_once_with_dots_that_fit_it() {
    let all: Vec<Kind> = Kind::all().collect();
    for k in &all {
        assert_eq!((k.spec().kind, all.iter().filter(|o| *o == k).count()), (*k, 1), "{k:?}");
        let alone = match k {
            // Which one, and one for each of the two it starts with.
            Kind::Variations => 3,
            Kind::Correction | Kind::Generate | Kind::Solid | Kind::Gradient | Kind::Pattern => 1,
            Kind::IfColour | Kind::IfNumber | Kind::YesNo | Kind::CompareNumbers | Kind::Number | Kind::Maths | Kind::Random => 1,
            _ => 0,
        };
        assert_eq!(job(*k, vec![]).run().outs.iter().flatten().count(), alone, "{k:?} needs its input");
    }
}

