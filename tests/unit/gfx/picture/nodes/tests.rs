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
fn a_palette_weighs_every_canvas_the_same() {
    let all = vec![plain(1, [255, 0, 0, 255], 100, 100), plain(2, [0, 0, 255, 255], 10, 10)];
    let Some(Made::Colours(c)) = job(Kind::Palette, pictures(all)).run().made else { panic!("no colours") };
    assert_eq!(c.len(), 2, "{c:?}");
    assert!((c[0].1 - 0.5).abs() < 0.05, "{c:?}");
}

#[test]
fn a_ramp_goes_from_light_to_dark_through_its_colour() {
    let from = Value::Colours(Arc::new(Slots::of(&[[200, 100, 50]])));
    let Some(Made::Ramps(r)) = job(Kind::Shades, vec![(0, from)]).run().made else { panic!("no ramp") };
    assert_eq!(r[0][RAMP.len() / 2], [200, 100, 50]);
    assert!(r[0].windows(2).all(|p| light(p[0]) > light(p[1])), "{r:?}");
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
fn a_switch_passes_on_the_one_it_shows() {
    let two = || pictures(vec![plain(1, [1, 1, 1, 255], 4, 4), plain(2, [2, 2, 2, 255], 8, 8)]);
    let mut j = job(Kind::Switch, two());
    assert_eq!(first_pixel(&j.run().outs[0])[0], 1);
    j.node.set(0, 1.0);
    assert_eq!(first_pixel(&j.run().outs[0])[0], 2);
    j.node.set(0, 7.0);
    assert_eq!(first_pixel(&j.run().outs[0])[0], 2, "the wire of the one it showed was cut");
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

#[test]
fn a_board_saved_before_nodes_had_settings_keeps_them() {
    let read = |json: &str| serde_json::from_str::<Node>(json).unwrap();
    let old = |kind: &str| {
        read(&format!(r#"{{"id":3,"kind":"{kind}","at":[1,2],"width":90,"count":12,"look":"mirrored","by_light":true,"text":""}}"#))
    };
    assert_eq!((specs::COUNT[old("palette").picked(0)], old("check").picked(0), old("recolour").picked(0)), (12, 2, 1));
    let mut n = Node::new(4, Kind::Filter, [0, 0], 80);
    n.adjust.as_mut().unwrap().params.blur_px = 7.0;
    n.set(1, 0.5);
    assert_eq!(read(&serde_json::to_string(&n).unwrap()), n);
}

#[test]
fn a_colour_setting_keeps_its_colour() {
    let mut n = Node::new(1, Kind::ColourMask, [0, 0], 80);
    for c in [[255, 254, 253], [0, 0, 1], [18, 52, 86]] {
        n.set(0, packed(c));
        assert_eq!(n.ink(0), c);
    }
}

#[test]
fn a_palette_keeps_its_colours_when_told_to() {
    let mut j = job(Kind::Palette, pictures(vec![plain(1, [200, 30, 30, 255], 8, 8)]));
    j.node.hold(Slots::of(&[[1, 2, 3], [4, 5, 6]]));
    let done = j.run();
    assert!(matches!(&done.outs[0], Some(Value::Colours(c)) if c.colours == [[1, 2, 3], [4, 5, 6]]));
}

#[test]
fn split_inks_shows_a_dot_for_each_ink() {
    let mut n = Node::new(1, Kind::Split, [0, 0], 80);
    n.set(0, 2.0);
    assert_eq!((n.gives(0).len(), n.gives(5).len()), (2, 5), "a dot with a wire stays");
    assert_eq!(Node::new(1, Kind::Filter, [0, 0], 80).gives(0).len(), 1);
}

#[test]
fn work_is_done_again_only_when_it_would_turn_out_different() {
    let j = job(Kind::Filter, pictures(vec![plain(1, [9; 4], 4, 4)]));
    let mut moved = Job {
        node: j.node.clone(),
        inputs: j.inputs.clone(),
        taken: false,
        read: None,
        wired: vec![],
        had: vec![],
        marks: Default::default(),
    };
    moved.node.at = [50, 60];
    moved.node.adjust.as_mut().unwrap().params.channel = 2;
    assert!(moved.asked() == j.asked(), "where it is and what is edited change nothing");
    moved.node.adjust.as_mut().unwrap().params.blur_px = 9.0;
    assert!(moved.asked() != j.asked());
}

#[test]
fn index_colours_follows_the_palette_it_matched() {
    let palette = Slots::of(&[[255, 0, 0], [0, 0, 0]]).with_colour(0, [10, 10, 60]).unwrap();
    let picture = Value::Picture(plain(1, [230, 20, 10, 255], 4, 4));
    let done = job(Kind::Index, vec![(0, picture), (1, Value::Colours(Arc::new(palette)))]).run();
    let Some(Value::Picture(p)) = &done.outs[0] else { panic!("no picture") };
    assert_eq!(p.rgba[..4], [10, 10, 60, 255], "red is that slot still, though black is nearer to its colour now");
}

#[test]
fn a_palette_saved_with_a_plain_list_still_keeps_it() {
    let mut n = Node::new(1, Kind::Palette, [0, 0], 100);
    n.set(KEEPS, 1.0);
    let mut v = serde_json::to_value(&n).unwrap();
    v["kept"] = serde_json::json!([[1, 2, 3], [4, 5, 6]]);
    let n: Node = serde_json::from_value(v).unwrap();
    assert!(n.holds());
    assert_eq!(n.slots.unwrap().colours, [[1, 2, 3], [4, 5, 6]]);
}

/// A picture half in `a`, half in `b`.
fn halves(a: [u8; 4], b: [u8; 4]) -> Vec<(usize, Value)> {
    let mut p = plain(1, a, 16, 16);
    Arc::make_mut(&mut p.rgba)[16 * 8 * 4..].copy_from_slice(&b.repeat(16 * 8));
    vec![(0, Value::Picture(p))]
}

#[test]
fn palette_swap_and_index_change_the_colours_of_their_own_picture() {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const GOLD: [u8; 3] = [250, 200, 0];
    for (kind, way) in [(Kind::Recolour, 2.0), (Kind::Index, 16.0)] {
        let mut j = job(kind, halves(RED, BLUE));
        j.node.set(0, way);
        let done = j.run();
        assert_eq!(first_pixel(&done.outs[0]), RED, "nothing changes by itself");
        let own = done.own.expect("it lists its colours");
        let red = own.began().iter().position(|c| *c == RED[..3]).unwrap();
        j.node.hold(own.with_colour(red, GOLD).unwrap());
        assert_eq!(j.node.values, [way], "its settings stay");
        let done = j.run();
        assert_eq!(first_pixel(&done.outs[0])[..3], GOLD);
        // Red stays gold beside a colour that came later, which gets a slot of its own.
        let mut later = job(kind, halves(RED, GREEN));
        later.node = j.node.clone();
        let done = later.run();
        assert_eq!(first_pixel(&done.outs[0])[..3], GOLD);
        let own = done.own.unwrap();
        assert!(own.began().contains(&[0, 255, 0]) && !own.began().contains(&[0, 0, 255]));
        // A palette that is wired takes over.
        later.inputs.push((Dot::nth(1), Passed { rev: 1, value: Value::Colours(Arc::new(Slots::of(&[GOLD]))) }));
        assert!(later.run().own.is_none());
    }
}

#[test]
fn a_changed_colour_leaves_the_amount_of_colours_working() {
    let greys: Vec<u8> = (0..=255u8).flat_map(|v| [v, v, v, 255]).collect();
    let picture = Pic { rgba: Arc::new(greys), ..plain(1, [0; 4], 16, 16) };
    let mut j = job(Kind::Index, vec![(0, Value::Picture(picture))]);
    j.node.set(0, 16.0);
    let own = j.run().own.unwrap();
    assert_eq!(own.colours.len(), 16);
    j.node.hold(own.with_colour(3, [250, 0, 0]).unwrap());
    let again = j.run().own.unwrap();
    assert!(again == j.node.slots.clone().unwrap(), "the same slots in the same order while a colour is dragged");
    for most in [4, 32] {
        j.node.set(0, most as f32);
        let own = j.run().own.unwrap();
        assert!((most..=most + 1).contains(&own.colours.len()), "{most}: {}", own.colours.len());
        assert!(own.colours.contains(&[250, 0, 0]));
    }
}
