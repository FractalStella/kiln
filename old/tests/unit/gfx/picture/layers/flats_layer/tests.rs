use super::super::{Edit, LayerKind};
use super::*;

const SIDE: i32 = 120;
const RED: [u8; 3] = [200, 40, 40];
const BLUE: [u8; 3] = [40, 60, 200];
const INK: [u8; 4] = [0, 0, 0, 255];

/// Two boxes side by side, drawn with thick lines on nothing, or on white paper.
fn boxes(paper: bool) -> Vec<u8> {
    let line = |x: i32, y: i32| {
        let inside = |x0: i32, x1: i32, by: i32| x >= x0 + by && x < x1 - by && y >= 30 + by && y < 90 - by;
        [(10, 55), (65, 110)].iter().any(|(a, b)| inside(*a, *b, 0) && !inside(*a, *b, 4))
    };
    let bare = if paper { [255; 4] } else { [0; 4] };
    (0..SIDE * SIDE).flat_map(|i| if line(i % SIDE, i / SIDE) { INK } else { bare }).collect()
}

fn canvas(paper: bool) -> (Stack, PixBuf) {
    (Stack::default(), PixBuf::new(SIDE, SIDE, boxes(paper)))
}

fn scribble(c: [u8; 3], x: f32) -> Scribble {
    Scribble::drawn(Some(c), 6.0, &[[x, 50.0], [x + 6.0, 60.0], [x, 70.0]])
}

/// What the worker does, at once.
fn work(s: &mut Stack, live: &mut PixBuf) {
    let k = s.flats_target().unwrap();
    let flats = s.list[k].flats_due().unwrap().clone();
    let art = s.line_art(k, live).unwrap();
    let (w, h) = (live.w as usize, live.h as usize);
    let lines = Lines::read(&s.line_picture(&art, live), w, h, &|| false).unwrap();
    let px = flats.paint(&lines, w, h);
    let uid = s.list[k].uid;
    s.show_flats(live, uid, flats, px);
}

fn at(s: &Stack, k: usize, live: &PixBuf, x: i32, y: i32) -> [u8; 4] {
    s.pixels(k, live).get(x, y)
}

fn solid(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

#[test]
fn a_scribble_fills_its_shape_under_the_lines() {
    let (mut s, mut live) = canvas(false);
    assert!(s.add_flats(&mut live, scribble(RED, 30.0)));
    assert_eq!((s.active, s.list.len()), (0, 2), "the flats lie under the lines and are the current layer");
    assert_eq!(s.list[0].kind(), LayerKind::Flats);
    work(&mut s, &mut live);
    for (x, y) in [(16, 36), (48, 84), (30, 60)] {
        assert_eq!(at(&s, 0, &live, x, y), solid(RED), "{x}, {y}");
    }
    assert_eq!(at(&s, 0, &live, 88, 60)[3], 0, "the box without a scribble stays empty");
    assert_eq!(at(&s, 0, &live, 60, 10)[3], 0, "and so does what is outside");
    assert!(s.list[0].flats_due().is_none());
}

#[test]
fn over_a_drawing_on_paper_the_flats_multiply() {
    let (mut s, mut live) = canvas(true);
    assert!(s.add_flats(&mut live, scribble(RED, 30.0)));
    assert_eq!((s.active, s.list[1].mode_name()), (1, "Multiply"));
    work(&mut s, &mut live);
    let seen = s.flat(&live);
    let i = ((60 * SIDE + 30) * 4) as usize;
    assert_eq!(seen[i..i + 4], solid(RED));
}

#[test]
fn a_blank_layer_on_top_is_not_taken_for_the_lines() {
    let (mut s, mut live) = canvas(true);
    s.add(&mut live, None, None);
    assert!(s.add_flats(&mut live, scribble(RED, 30.0)));
    assert!(s.list[s.active].flats.as_ref().unwrap().below);
    let mut empty = PixBuf::new(SIDE, SIDE, vec![0; (SIDE * SIDE * 4) as usize]);
    assert!(!Stack::default().add_flats(&mut empty, scribble(RED, 30.0)), "no lines anywhere");
}

#[test]
fn a_background_under_the_lines_stays_a_background() {
    let (mut s, mut live) = Stack::with_background(SIDE, SIDE, vec![255; (SIDE * SIDE * 4) as usize]);
    live.replace_quiet(boxes(false));
    s.switch(&mut live, 0);
    assert!(s.add_flats(&mut live, scribble(RED, 30.0)));
    let k = s.active;
    assert_eq!((k, s.list[k].mode, s.list[k].flats.as_ref().unwrap().below), (1, 0, false));
    work(&mut s, &mut live);
    assert_eq!(at(&s, k, &live, 30, 60), solid(RED));
    assert_eq!(at(&s, k, &live, 88, 60)[3], 0);
}

#[test]
fn the_reference_layer_holds_the_lines() {
    let (mut s, mut live) = canvas(false);
    s.list[0].reference = true;
    s.add(&mut live, Some(vec![90; (SIDE * SIDE * 4) as usize]), None);
    assert!(s.add_flats(&mut live, scribble(RED, 30.0)));
    work(&mut s, &mut live);
    let k = s.flats_target().unwrap();
    assert_eq!(at(&s, k, &live, 30, 60), solid(RED));
    assert_eq!(at(&s, k, &live, 88, 60)[3], 0);
}

#[test]
fn scribbles_undo_and_redo_and_the_colours_follow() {
    let (mut s, mut live) = canvas(false);
    s.track(true);
    s.add_flats(&mut live, scribble(RED, 30.0));
    s.track(true);
    work(&mut s, &mut live);
    let one = s.list[0].flats.clone().unwrap();
    s.set_flats(0, one.with(scribble(BLUE, 84.0)));
    s.track(true);
    work(&mut s, &mut live);
    assert_eq!(at(&s, 0, &live, 88, 60), solid(BLUE));
    assert!(s.undo(&mut live));
    work(&mut s, &mut live);
    assert_eq!(at(&s, 0, &live, 88, 60)[3], 0);
    assert!(s.redo(&mut live));
    work(&mut s, &mut live);
    assert_eq!(at(&s, 0, &live, 88, 60), solid(BLUE));
    s.undo(&mut live);
    s.undo(&mut live);
    assert_eq!(s.list.len(), 1, "the first scribble and its layer are one step");
}

#[test]
fn an_empty_scribble_clears_its_shape() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    let now = s.list[0].flats.clone().unwrap().with(Scribble::drawn(None, 10.0, &[[14.0, 60.0], [50.0, 60.0], [20.0, 40.0], [45.0, 80.0]]));
    s.set_flats(0, now);
    work(&mut s, &mut live);
    assert_eq!(at(&s, 0, &live, 44, 60)[3], 0);
}

#[test]
fn rubbing_out_cuts_a_scribble() {
    let flats = Flats::new(vec![Scribble::drawn(Some(RED), 4.0, &[[10.0, 10.0], [90.0, 10.0]]), scribble(BLUE, 30.0)], false);
    assert!(flats.rubbed(&[[10.0, 100.0], [90.0, 100.0]], 10.0).is_none(), "it touched nothing");
    let cut = flats.rubbed(&[[50.0, 0.0], [50.0, 20.0]], 10.0).unwrap();
    let left: Vec<&Scribble> = cut.scribbles().filter(|s| s.ink() == Some(RED)).collect();
    assert_eq!(left.len(), 2);
    assert!(left.iter().all(|s| s.points().iter().all(|p| (p[0] - 50.0).abs() >= 7.0)));
    assert_eq!(cut.scribbles().filter(|s| s.ink() == Some(BLUE)).count(), 1);
    let gone = cut.rubbed(&[[0.0, 10.0], [100.0, 10.0]], 10.0).unwrap();
    assert!(gone.scribbles().all(|s| s.ink() == Some(BLUE)));
}

#[test]
fn flats_survive_saving() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    work(&mut s, &mut live);
    let (meta, pictures) = s.save(&live).unwrap().unwrap();
    let (back, there) = Stack::load(&meta, &pictures, &s.flat(&live), SIDE, SIDE).unwrap();
    assert_eq!(back.list[0].flats, s.list[0].flats);
    assert!(back.list[0].flats_due().is_none(), "its saved pixels are what the scribbles make");
    assert_eq!(at(&back, 0, &there, 30, 60), solid(RED));
}

#[test]
fn a_crop_takes_the_scribbles_along() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    work(&mut s, &mut live);
    let before = s.list[0].flats.clone();
    let place = Remap::framed((1.0, 1.0), (-10, -20));
    s.reshape(&mut live, ("crop", "Crop"), place, |img| {
        super::super::super::ops::crop_rect(img, super::super::super::buf::Rect::new(10, 20, 100, 80))
    });
    let points = |f: &Option<Arc<Flats>>| f.as_ref().unwrap().scribbles().next().unwrap().points().to_vec();
    assert_eq!(points(&s.list[0].flats)[0], [20.0, 30.0]);
    assert!(s.list[0].flats_due().is_none(), "the pixels went along");
    assert_eq!(at(&s, 0, &live, 20, 40), solid(RED));
    s.undo(&mut live);
    assert_eq!(s.list[0].flats, before);
    assert!(s.list[0].flats_due().is_none());
}

#[test]
fn turning_and_doubling_keep_a_scribble_in_place() {
    let flats = Flats::new(vec![scribble(RED, 30.0)], false);
    let twice = flats.moved(&Remap::framed((2.0, 2.0), (0, 0)));
    assert_eq!(twice.scribbles().next().unwrap().points()[0], [60.0, 100.0]);
    let turned = flats.moved(&Remap::quarter(SIDE));
    assert_eq!(turned.scribbles().next().unwrap().points()[0], [70.0, 30.0]);
}

#[test]
fn flats_become_a_layer_for_each_colour() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    let both = s.list[0].flats.clone().unwrap().with(scribble(BLUE, 84.0));
    s.set_flats(0, both);
    work(&mut s, &mut live);
    s.track(true);
    let seen = s.flat(&live);
    s.split_flats(&mut live);
    s.track(true);
    assert_eq!(s.list.len(), 3);
    assert!(s.list[..2].iter().all(|l| l.kind() == LayerKind::Pixels));
    assert_eq!(s.flat(&live), seen, "it looks the same");
    assert_eq!(s.why_not(Edit::Paint), None);
    assert_eq!([at(&s, 0, &live, 30, 60), at(&s, 1, &live, 88, 60)], [solid(RED), solid(BLUE)]);
    s.undo(&mut live);
    assert_eq!((s.list.len(), s.list[0].kind()), (2, LayerKind::Flats), "one step takes it back");
}

#[test]
fn rasterized_flats_take_paint() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    work(&mut s, &mut live);
    assert!(s.why_not(Edit::Paint).is_some_and(|w| w.contains("flats layer")));
    s.rasterize();
    assert_eq!(s.why_not(Edit::Paint), None);
    assert_eq!(at(&s, 0, &live, 30, 60), solid(RED));
}

#[test]
fn scribbles_saved_before_their_colours_get_them_when_opened() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    let (meta, pictures) = s.save(&live).unwrap().unwrap();
    let (back, _) = Stack::load(&meta, &pictures, &s.flat(&live), SIDE, SIDE).unwrap();
    assert!(back.list[0].flats_due().is_some());
}

#[test]
fn an_applied_mask_makes_flats_ordinary_pixels() {
    let (mut s, mut live) = canvas(false);
    s.add_flats(&mut live, scribble(RED, 30.0));
    work(&mut s, &mut live);
    s.add_mask(&mut live, None);
    s.apply_mask(&mut live);
    assert_eq!(s.list[0].kind(), LayerKind::Pixels, "made again, the colours would come back from under the mask");
    s.undo(&mut live);
    assert_eq!(s.list[0].kind(), LayerKind::Flats);
}
