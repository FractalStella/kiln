use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255; 4];
const N: usize = 8 * 8;

/// A white backdrop under an empty layer.
fn canvas() -> (Stack, PixBuf) {
    let (mut s, b) = Stack::with_background(8, 8, WHITE.repeat(N));
    s.resync();
    (s, b)
}
fn paint(b: &mut PixBuf, c: [u8; 4]) {
    b.replace_all(8, 8, c.repeat(N));
}
fn at(s: &Stack, b: &PixBuf) -> [u8; 4] {
    s.seen(b, 1, 1)
}
fn names(s: &Stack) -> Vec<String> {
    s.frames().iter().map(|k| s.list[*k].name.clone()).collect()
}
/// Two frames on a white backdrop: red, then blue, which shows.
fn two() -> (Stack, PixBuf) {
    let (mut s, mut b) = canvas();
    paint(&mut b, RED);
    s.add_frame(&mut b);
    paint(&mut b, BLUE);
    (s, b)
}

#[test]
fn the_first_new_frame_keeps_the_picture_and_leaves_the_backdrop_out() {
    let (mut s, mut b) = canvas();
    paint(&mut b, RED);
    s.add_frame(&mut b);
    assert_eq!(names(&s), ["Frame 1", "Frame 2"]);
    assert_eq!(s.list[0].parent, 0, "the backdrop is in no frame");
    assert_eq!(at(&s, &b), WHITE, "the new frame is empty over the backdrop");
    s.step_frame(&mut b, -1);
    assert_eq!(at(&s, &b), RED);
}

#[test]
fn a_canvas_without_a_backdrop_goes_whole_into_the_first_frame() {
    let (mut s, mut b) = (Stack::default(), PixBuf::new(8, 8, RED.repeat(N)));
    s.add_frame(&mut b);
    assert_eq!(at(&s, &b), [0; 4]);
    assert!(s.list.iter().filter(|l| l.parent == 0).all(|l| l.frame.is_some()));
}

#[test]
fn only_the_current_frame_shows() {
    let (mut s, mut b) = two();
    assert_eq!(at(&s, &b), BLUE);
    let red = s.frames()[0];
    assert!(s.hidden_by_folder(red - 1) && s.other_frame(red));
    assert_eq!(s.frame_flat(&b, red, false)[..4], RED);
    s.show_frame(&mut b, red);
    assert_eq!(at(&s, &b), RED);
    // The backdrop is in no frame: working on it leaves the frame showing.
    s.switch(&mut b, 0);
    assert_eq!(at(&s, &b), RED);
    s.step_frame(&mut b, 1);
    assert_eq!(at(&s, &b), BLUE);
    s.step_frame(&mut b, 1);
    assert_eq!(at(&s, &b), RED, "after the last comes the first");
}

#[test]
fn a_copied_frame_follows_its_original_with_its_time() {
    let (mut s, mut b) = two();
    let blue = s.frames()[1];
    s.list[blue].frame = Some(250);
    s.step_frame(&mut b, -1);
    s.copy_frame(&mut b);
    assert_eq!(names(&s), ["Frame 1", "Frame 3", "Frame 2"]);
    assert_eq!(at(&s, &b), RED);
    assert_eq!(s.frame_times(), [MS, MS, 250]);
    paint(&mut b, WHITE);
    s.step_frame(&mut b, -1);
    assert_eq!(at(&s, &b), RED, "the copy has pixels of its own");
}

#[test]
fn frames_move_and_are_deleted_and_the_last_one_stays() {
    let (mut s, mut b) = two();
    s.move_frame(&mut b, false);
    assert_eq!(names(&s), ["Frame 2", "Frame 1"]);
    assert_eq!(at(&s, &b), BLUE, "the moved frame still shows");
    s.move_frame(&mut b, false);
    assert_eq!(names(&s), ["Frame 2", "Frame 1"], "nothing before the first");
    s.delete_frame(&mut b);
    assert_eq!(names(&s), ["Frame 1"]);
    assert_eq!(at(&s, &b), RED);
    s.delete_frame(&mut b);
    assert_eq!(names(&s), ["Frame 1"]);
}

#[test]
fn a_new_frame_is_one_undo_step() {
    let (mut s, mut b) = canvas();
    s.track(true);
    s.add_frame(&mut b);
    s.track(true);
    assert_eq!(s.steps().0.last().unwrap().text, "New frame: Frame 2");
    assert!(s.undo(&mut b));
    assert!(s.frames().is_empty());
    assert_eq!(s.list.len(), 2);
    assert!(s.redo(&mut b));
    assert_eq!(names(&s), ["Frame 1", "Frame 2"]);
}

#[test]
fn frames_are_saved_with_the_layers() {
    let (mut s, mut b) = two();
    let red = s.frames()[0];
    s.list[red].frame = Some(40);
    s.show_frame(&mut b, red);
    // On the backdrop: the frame that shows is not the current layer's.
    s.switch(&mut b, 0);
    let (meta, pictures) = s.save(&b).unwrap().unwrap();
    let (s2, b2) = Stack::load(&meta, &pictures, &s.flat(&b), 8, 8).expect("the layers still make the picture");
    assert_eq!(s2.frame_times(), [40, MS]);
    assert_eq!(at(&s2, &b2), RED);
}

#[test]
fn merging_visible_layers_keeps_to_the_frame() {
    let (mut s, mut b) = two();
    s.add(&mut b, Some(WHITE.repeat(N)), None);
    s.merge_visible(&mut b);
    assert_eq!(at(&s, &b), WHITE);
    assert_eq!(s.frames().len(), 2);
    assert_eq!((s.list[0].name.as_str(), s.list[0].parent), ("Background", 0));
}

#[test]
fn a_frame_turned_into_a_layer_stays_a_frame() {
    let (mut s, mut b) = two();
    s.add(&mut b, None, None);
    let f = s.frame_at().unwrap();
    s.switch(&mut b, f);
    s.convert_to_layer(&mut b);
    assert_eq!(names(&s), ["Frame 1", "Frame 2"]);
    let f = s.frame_at().unwrap();
    assert_eq!(s.block(f).len(), 2);
    assert_eq!(at(&s, &b), BLUE);
}

#[test]
fn a_frames_key_follows_its_picture_and_the_backdrop() {
    let (mut s, mut b) = two();
    let (red, blue) = (s.frames()[0], s.frames()[1]);
    let keys = |s: &Stack, b: &PixBuf| [(red, false), (red, true), (blue, false), (blue, true)].map(|(k, alone)| s.frame_key(b, k, alone));
    let was = keys(&s, &b);
    paint(&mut b, WHITE);
    let now = keys(&s, &b);
    assert_eq!(now[..2], was[..2], "painting on blue leaves red's");
    assert!(now[2] != was[2] && now[3] != was[3]);
    s.list[0].opacity = 0.5;
    let then = keys(&s, &b);
    assert!(then[0] != now[0] && then[1] == now[1], "alone leaves the backdrop out");
}

#[test]
fn the_frame_due_loops_and_keeps_each_time() {
    let ms = [100, 50];
    assert_eq!(due(&ms, 0), (0, 100));
    assert_eq!(due(&ms, 99), (0, 1));
    assert_eq!(due(&ms, 100), (1, 50));
    assert_eq!(due(&ms, 150), (0, 100));
}

#[test]
fn only_a_moving_picture_is_an_animation() {
    let (s, b) = canvas();
    assert!(s.animation(&b).is_none());
    let (s, b) = two();
    let a = s.animation(&b).unwrap();
    assert_eq!((a.pictures.len(), a.ms.len()), (2, 2));
    assert_eq!((a.pictures[0][..4].to_vec(), a.pictures[1][..4].to_vec()), (RED.to_vec(), BLUE.to_vec()));
}

#[test]
fn the_frame_stays_when_the_current_layer_is_dragged_out_of_it() {
    let (mut s, mut b) = two();
    s.step_frame(&mut b, -1);
    s.step_frame(&mut b, 1);
    s.add(&mut b, None, None);
    let shown = s.frame_uid();
    let (own, frame) = (s.list[s.active].uid, s.frame_at().unwrap());
    s.move_many(&mut b, &[own], frame, super::super::Place::Below);
    assert!(s.list[s.active].uid == own && s.list[s.active].parent == 0);
    assert_eq!(s.frame_uid(), shown);
}
