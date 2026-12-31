use super::super::super::buf::PixBuf;
use super::*;

fn decal() -> Decal {
    let image = Img { w: 2, h: 1, d: vec![9, 8, 7, 255, 1, 2, 3, 128] };
    let spot = Spot { middle: Vec2::new(100.0, 50.0), height: 20.0, wide: 1.0, turn: 0.0, is_flipped: false };
    let on = Anchor { object: 4, at: [1.0, 2.0, 3.0], normal: [0.0, 1.0, 0.0], up: [0.0, 0.0, 1.0], mirror: true };
    Decal {
        shows: Shows::Picture(Stamp::new("Star".into(), image).unwrap()),
        on: Some(on),
        spot,
        colour: true,
        greys: [Some(7), None, None],
    }
}

#[test]
fn a_decal_is_the_same_after_it_was_saved() {
    let words = Words { words: "Hi".into(), font: "x".into(), bold: true, italic: false, ink: [1, 2, 3] };
    for decal in [decal(), Decal { shows: Shows::Words(words), on: None, ..decal() }] {
        let file = serde_json::to_string(&decal).unwrap();
        let back: Decal = serde_json::from_str(&file).unwrap();
        assert!(back == decal && back.mark() == decal.mark());
        if let (Shows::Picture(a), Shows::Picture(b)) = (&back.shows, &decal.shows) {
            assert_eq!((&a.image.d, &a.name), (&b.image.d, &b.name));
        }
    }
}
#[test]
fn a_decal_layer_takes_no_paint_until_it_is_rasterized() {
    use super::super::Edit;
    let (mut s, mut live) = (Stack::default(), PixBuf::new(2, 2, vec![0; 16]));
    s.add(&mut live, None, None);
    let k = s.active;
    s.list[k].decal = Some(Arc::new(decal()));
    assert!(s.decal().is_some() && s.why_not(Edit::Paint).is_some());
    s.rasterize();
    assert!(s.decal().is_none() && s.why_not(Edit::Paint).is_none());
}
#[test]
fn corners_go_row_by_row_and_turn_with_it() {
    let spot = decal().spot;
    assert_eq!(spot.corners(2.0), [(80.0, 40.0), (120.0, 40.0), (80.0, 60.0), (120.0, 60.0)].map(Vec2::from));
    let flipped = Spot { is_flipped: true, ..spot }.corners(2.0);
    assert_eq!(flipped[..2], [(120.0, 40.0), (80.0, 40.0)].map(Vec2::from));
    let turned = Spot { turn: 90.0, ..spot }.corners(2.0);
    assert!(turned[0].distance(Vec2::new(110.0, 30.0)) < 0.01, "{:?}", turned[0]);
}
#[test]
fn words_become_a_picture_and_none_have_none() {
    let words = |words: &str| Words {
        words: words.into(),
        font: crate::gfx::lettering::fonts::DEFAULT.into(),
        bold: false,
        italic: false,
        ink: [200, 10, 10],
    };
    let made = words("Hi").picture().unwrap();
    assert!(made.h > EM as i32 / 3 && made.d.chunks(4).any(|c| c == [200, 10, 10, 255]));
    assert!(words(" ").picture().is_none());
}

/// A canvas of 8 by 4 with a decal layer on it that shows `value`.
fn with_decal(decal: &Decal, value: u8) -> (Stack, PixBuf) {
    let (mut s, mut live) = Stack::with_background(8, 4, vec![9; 8 * 4 * 4]);
    s.add(&mut live, Some(vec![value; 8 * 4 * 4]), None);
    let k = s.active;
    s.list[k].decal = Some(Arc::new(decal.clone()));
    s.track(true);
    (s, live)
}
fn flat_one() -> Decal {
    let spot = Spot { middle: Vec2::new(3.0, 1.0), height: 2.0, wide: 1.5, turn: 30.0, is_flipped: false };
    Decal { on: None, spot, ..decal() }
}
#[test]
fn a_change_of_a_decal_is_undone_and_redone() {
    let (first, second) = (decal(), Decal { colour: false, ..decal() });
    let (mut s, mut live) = with_decal(&first, 50);
    let k = s.active;
    s.list[k].decal = Some(Arc::new(second.clone()));
    s.track(true);
    assert!(s.undo(&mut live));
    assert!(**s.decal().unwrap() == first);
    assert!(s.redo(&mut live));
    assert!(**s.decal().unwrap() == second);
}
#[test]
fn a_canvas_is_saved_and_opened_with_its_decal() {
    let (s, live) = with_decal(&decal(), 50);
    let (meta, pictures) = s.save(&live).unwrap().unwrap();
    let (back, _) = Stack::load(&meta, &pictures, &s.flat(&live), 8, 4).unwrap();
    assert!(back.list.last().unwrap().decal.as_deref() == Some(&decal()));
}
#[test]
fn a_layer_merged_onto_a_decal_makes_it_pixels_until_that_is_undone() {
    let (mut s, mut live) = with_decal(&decal(), 50);
    s.add(&mut live, Some(vec![200; 8 * 4 * 4]), None);
    s.track(true);
    let count = s.list.len();
    let is_kept = |s: &Stack| s.list.iter().any(|l| l.decal.as_deref() == Some(&decal()));
    s.merge_down(&mut live);
    assert_eq!((s.list.len(), is_kept(&s)), (count - 1, false));
    s.undo(&mut live);
    assert!(is_kept(&s));
}
#[test]
fn a_decal_on_the_flat_picture_goes_along_when_the_canvas_is_changed() {
    use super::super::super::ops;
    let shape = 2.0;
    let steps: [(Remap, fn(&Img) -> Img); 4] = [
        (Remap::flip_h(8), |i| i.clone()),
        (Remap::flip_v(4), ops::flip_v),
        (Remap::quarter(4), ops::rot90),
        (Remap::framed((2.0, 2.0), (-2, 1)), |i| i.clone()),
    ];
    for (place, change) in steps {
        let (mut s, mut live) = with_decal(&flat_one(), 50);
        s.reshape(&mut live, ("fit", "Change"), place, change);
        // Its picture lies where its pixels went.
        let (was, now) = (flat_one().spot.corners(shape), s.decal().unwrap().spot.corners(shape));
        for (was, now) in was.into_iter().zip(now) {
            let want = Vec2::from(place.at(was.into()));
            assert!(want.distance(now) < 1e-3, "{place:?}: {want} is not {now}");
        }
        assert!(s.undo(&mut live));
        assert!(**s.decal().unwrap() == flat_one());
    }
    let (mut s, mut live) = with_decal(&decal(), 50);
    s.reshape(&mut live, ("fit", "Change"), Remap::flip_v(4), ops::flip_v);
    assert!(**s.decal().unwrap() == decal(), "one on a model stays where it is");
}
#[test]
fn a_folder_moves_with_the_decals_in_it() {
    let (mut s, mut live) = with_decal(&flat_one(), 50);
    let uid = s.list[s.active].uid;
    s.group(&mut live, &[uid]);
    let folder = s.list.iter().position(|l| l.folder).unwrap();
    s.shift_folder(&mut live, folder, 2, 1);
    let decal = |s: &Stack| s.list.iter().find_map(|l| l.decal.clone()).unwrap();
    assert_eq!(decal(&s).spot.middle, Vec2::new(5.0, 2.0));
    s.undo(&mut live);
    assert_eq!(decal(&s).spot.middle, Vec2::new(3.0, 1.0));
}
#[test]
fn a_changed_decal_goes_to_the_other_canvas_of_its_layers() {
    use super::super::Shares;
    let (mut s, live) = with_decal(&decal(), 50);
    let mut shares = Shares::default();
    let (mut other, mut other_live, mut others) = s.copied(&live, &mut shares, true).open();
    other.track(true);
    let k = s.active;
    let second = Decal { colour: false, ..decal() };
    s.list[k].decal = Some(Arc::new(second.clone()));
    s.track(true);
    assert!(other.take_over(&mut other_live, s.copied(&live, &mut shares, false), &mut others).is_some());
    assert!(other.list.iter().any(|l| l.decal.as_deref() == Some(&second)));
}
#[test]
fn a_locked_decal_says_why_it_stays_as_it_is() {
    let (mut s, _) = with_decal(&decal(), 50);
    let k = s.active;
    assert!(s.why_not_decal(true).is_none());
    s.list[k].lock_pos = true;
    assert!(s.why_not_decal(false).is_none() && s.why_not_decal(true).is_some_and(|why| why.contains("position")));
    s.list[k].lock_pixels = true;
    assert!(s.why_not_decal(false).is_some_and(|why| why.contains("pixels")));
}
