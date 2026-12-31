use super::*;
use crate::gfx::sprite_sheet::MS;

const SIDE: i32 = 64;
const RED: [u8; 4] = [200, 30, 10, 255];
const SHAKE: Wiggle = Wiggle { on: true, amount: 4, size: 24 };

fn clear() -> Vec<u8> {
    vec![0; (SIDE * SIDE * 4) as usize]
}
/// A red bar across the middle.
fn bar() -> Vec<u8> {
    let mut px = clear();
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        if (28..36).contains(&(i as i32 / SIDE)) {
            p.copy_from_slice(&RED);
        }
    }
    px
}
/// A clear bottom layer under an empty one, which is current.
fn canvas() -> (Stack, PixBuf) {
    let (mut s, b) = Stack::with_background(SIDE, SIDE, clear());
    s.resync();
    (s, b)
}
/// The bar on a wiggly layer.
fn shaking() -> (Stack, PixBuf) {
    let (mut s, mut b) = canvas();
    b.replace_all(SIDE, SIDE, bar());
    s.list[s.active].effects.wiggle = SHAKE;
    (s, b)
}

#[test]
fn a_bend_keeps_the_edges_and_stays_within_its_amount() {
    let bend = SHAKE.bend(SIDE, SIDE, 1);
    let (cols, rows) = bend.cells();
    let to = bend.positions();
    assert_eq!(to.len(), ((cols + 1) * (rows + 1)) as usize);
    let side = SIDE as f32;
    let mut moved = false;
    for (n, p) in to.iter().enumerate() {
        let (i, j) = (n as u32 % (cols + 1), n as u32 / (cols + 1));
        let from = [i as f32 / cols as f32 * side, j as f32 / rows as f32 * side];
        assert!((0..2).all(|k| (p[k] - from[k]).abs() <= SHAKE.amount as f32 + 1e-3));
        assert!(i != 0 || p[0] == 0.0, "the left edge stays");
        assert!(j != rows || p[1] == side, "the bottom edge stays");
        moved |= (p[0] - from[0]).abs() > 0.5;
    }
    assert!(moved);
}

#[test]
fn every_copy_differs_and_no_colour_gets_dark_edges() {
    let (s, b) = shaking();
    let a = s.animation(&b).expect("it moves");
    assert_eq!(a.ms, [PICTURE_MS; PICTURES as usize]);
    assert!(a.pictures[0] != a.pictures[1] && a.pictures[1] != a.pictures[2] && a.pictures[0] != a.pictures[2]);
    assert!(a.pictures.iter().all(|p| *p != bar()));
    let red = |p: &[u8]| p[3] < 8 || (p[0].abs_diff(RED[0]) <= 8 && p[1].abs_diff(RED[1]) <= 8);
    assert!(a.pictures.iter().all(|p| p.chunks_exact(4).all(red)));
    assert_eq!(s.flat(&b), bar(), "the pixels stay as painted");
}

#[test]
fn a_still_canvas_plays_nothing() {
    let (mut s, mut b) = shaking();
    s.list[s.active].shown = false;
    assert!(!s.moves() && s.playing().is_empty() && s.animation(&b).is_none());
    s.list[s.active].shown = true;
    assert!(s.moves());
    // A wiggly layer that holds nothing else keeps the canvas from being one plain picture.
    assert!(!s.simple());
    s.add(&mut b, None, None);
    assert!(s.moves());
}

#[test]
fn a_clipped_layer_moves_with_its_base() {
    let (mut s, mut b) = shaking();
    s.add(&mut b, Some(bar()), None);
    let top = s.active;
    s.list[top].effects.wiggle = Wiggle { amount: 9, ..SHAKE };
    s.list[top].clipped = true;
    let w = s.wiggles();
    assert_eq!((w[top - 1], w[top]), (Some(SHAKE), Some(SHAKE)));
    s.list[top - 1].effects.wiggle.on = false;
    assert_eq!(s.wiggles()[top], None);
    assert!(!s.moves(), "its own setting moves nothing");
}

#[test]
fn a_layer_in_a_hidden_folder_is_still() {
    let (mut s, mut b) = shaking();
    let inside = s.active;
    s.add_folder(&mut b);
    let folder = s.active;
    let uid = s.list[folder].uid;
    s.list[inside].parent = uid;
    assert!(s.moves());
    s.list[folder].shown = false;
    assert!(!s.moves());
}

#[test]
fn a_new_wiggly_layer_stays_out_of_a_clipping_group() {
    let (mut s, mut b) = canvas();
    b.replace_all(SIDE, SIDE, bar());
    s.wrote();
    let base = s.active;
    s.add(&mut b, Some(bar()), None);
    s.list[base + 1].clipped = true;
    s.switch(&mut b, base);
    assert!(s.wiggle_layer(&mut b, SHAKE));
    assert_eq!(s.active, base + 2, "over the clipped layer");
    assert!(s.list[base + 1].clipped && !s.list[base + 2].clipped);
}

#[test]
fn frames_go_on_shaking_and_keep_their_times() {
    let (mut s, mut b) = shaking();
    s.add_frame(&mut b);
    let playing = s.playing();
    // Two frames of one copy each: three loops, so each frame shows every copy.
    assert_eq!(playing.len(), 6);
    assert!(playing.iter().all(|p| p.ms == MS));
    let first: Vec<u8> = playing.iter().filter(|p| p.frame == playing[0].frame).map(|p| p.picture).collect();
    assert_eq!(first, [0, 2, 1]);
    let k = s.frames()[0];
    s.list[k].frame = Some(250);
    let long: Vec<Shown> = s.playing().into_iter().take_while(|p| p.frame == Some(k)).collect();
    assert_eq!((long.len(), long.iter().map(|p| p.ms).sum::<u32>()), (3, 250));
}

#[test]
fn a_wiggly_brush_finds_or_makes_its_layer() {
    let (mut s, mut b) = canvas();
    let here = s.active;
    assert!(s.wiggle_layer(&mut b, SHAKE), "an empty layer becomes wiggly");
    assert_eq!((s.active, s.list[here].effects.wiggle), (here, SHAKE));
    assert!(!s.wiggle_layer(&mut b, SHAKE), "and is used again");
    s.switch(&mut b, 0);
    b.replace_all(SIDE, SIDE, bar());
    s.wrote();
    assert!(!s.wiggle_layer(&mut b, SHAKE), "the wiggly layer right over a painted one is used");
    assert_eq!(s.active, here);
    let other = Wiggle { amount: 9, ..SHAKE };
    b.replace_all(SIDE, SIDE, bar());
    s.wrote();
    assert!(s.wiggle_layer(&mut b, other), "another shake gets a layer of its own");
    assert_eq!((s.active, s.list.len()), (here + 1, 3));
    assert!(s.undo(&mut b));
    assert_eq!(s.list.len(), 2, "making it is one step");
}

#[test]
fn a_wiggle_is_saved_and_older_files_are_still() {
    assert_eq!(Wiggle::from_json(&SHAKE.json()), SHAKE);
    assert_eq!(Wiggle::from_json(&serde_json::Value::Null), Wiggle::default());
}
