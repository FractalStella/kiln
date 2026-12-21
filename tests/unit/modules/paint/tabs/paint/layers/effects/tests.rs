use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * w + x) * 4;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

/// A 9 by 9 alpha with one covered pixel in the middle.
fn dot() -> Vec<u8> {
    let mut a = vec![0u8; 81];
    a[4 * 9 + 4] = 255;
    a
}

fn outline(size: u32) -> Effects {
    let mut e = Effects::default();
    e.outline = Outline { on: true, colour: BLACK, size };
    e
}

#[test]
fn distance_is_euclidean() {
    let d = distance(&dot(), 9, 9);
    assert_eq!(d[4 * 9 + 4], 0.0);
    assert!((d[4 * 9 + 6] - 2.0).abs() < 1e-4);
    assert!((d[0] - (32.0f32).sqrt()).abs() < 1e-4);
}

#[test]
fn nothing_on_draws_nothing() {
    let e = Effects::default();
    assert!(!e.any());
    assert_eq!(e.reach(), 0);
    assert!(render(&e, &dot(), 9, 9).iter().all(|v| *v == 0));
}

#[test]
fn outline_reaches_its_size() {
    let px = render(&outline(2), &dot(), 9, 9);
    assert_eq!(at(&px, 9, 5, 4), BLACK);
    assert_eq!(at(&px, 9, 6, 4), BLACK);
    let rim = at(&px, 9, 6, 5)[3];
    assert!(rim > 0 && rim < 255, "a soft rim on the diagonal");
    assert_eq!(at(&px, 9, 7, 4)[3], 0);
}

#[test]
fn shadow_moves_and_blurs() {
    let mut e = Effects::default();
    e.shadow = Shadow { on: true, colour: BLACK, dx: 2, dy: 1, blur: 0 };
    let px = render(&e, &dot(), 9, 9);
    assert_eq!(at(&px, 9, 6, 5), BLACK);
    assert_eq!(at(&px, 9, 4, 4)[3], 0);
    e.shadow.blur = 3;
    let soft = render(&e, &dot(), 9, 9);
    assert!(at(&soft, 9, 6, 5)[3] < 255 && at(&soft, 9, 7, 5)[3] > 0);
}

#[test]
fn glow_fades_out() {
    let mut e = Effects::default();
    e.glow = Glow { on: true, colour: BLACK, size: 4 };
    let px = render(&e, &dot(), 9, 9);
    let (near, far) = (at(&px, 9, 5, 4)[3], at(&px, 9, 7, 4)[3]);
    assert!(near > far && far > 0);
    assert_eq!(at(&px, 9, 8, 0)[3], 0);
}

#[test]
fn blur_zero_keeps_the_picture() {
    let a = vec![0.0, 1.0, 0.0, 0.5];
    assert_eq!(blur(&a, 2, 2, 0), a);
}

#[test]
fn effects_survive_json() {
    let mut e = outline(5);
    e.glow.on = true;
    e.shadow.dx = -7;
    assert_eq!(Effects::from_json(&e.json()), e);
    assert_eq!(Effects::from_json(&serde_json::Value::Null), Effects::default());
}

/// One 5 by 5 layer with a red dot in the middle and a 1 px black outline.
fn outlined() -> (Stack, PixBuf) {
    let mut px = vec![0u8; 100];
    px[48..52].copy_from_slice(&RED);
    let b = PixBuf::new(5, 5, px);
    let mut s = Stack::default();
    s.track(true);
    s.list[0].effects = outline(1);
    s.track(true);
    (s, b)
}

#[test]
fn the_stack_shows_effects_and_they_stay_editable() {
    let (mut s, b) = outlined();
    assert!(!s.simple());
    let flat = s.flat(&b);
    assert_eq!(at(&flat, 5, 2, 2), RED);
    assert_eq!(at(&flat, 5, 3, 2), BLACK);
    assert_eq!(at(&flat, 5, 4, 2)[3], 0);
    assert_eq!(b.get(3, 2)[3], 0, "the layer's own pixels are untouched");
    s.list[0].effects.outline.size = 2;
    assert_eq!(at(&s.flat(&b), 5, 4, 2), BLACK);
    s.list[0].effects.outline.on = false;
    assert_eq!(at(&s.flat(&b), 5, 3, 2)[3], 0);
}

#[test]
fn effects_changes_undo() {
    let (mut s, mut b) = outlined();
    s.list[0].effects.glow.on = true;
    s.track(true);
    assert!(s.undo(&mut b));
    assert!(!s.list[0].effects.glow.on && s.list[0].effects.outline.on);
}

#[test]
fn apply_effects_bakes_them_in_as_one_step() {
    let (mut s, mut b) = outlined();
    s.apply_effects(&mut b);
    assert!(!s.list[0].effects.any());
    assert_eq!(b.get(3, 2), BLACK);
    assert!(s.undo(&mut b));
    assert!(s.list[0].effects.outline.on);
    assert_eq!(b.get(3, 2)[3], 0);
}

#[test]
fn merge_down_bakes_the_upper_layers_effects() {
    let (mut s, mut b) = outlined();
    s.list[0].effects = Effects::default();
    s.add(&mut b, Some(vec![0u8; 100]), None);
    b.px[48..52].copy_from_slice(&RED);
    s.list[1].effects = outline(1);
    s.merge_down(&mut b);
    assert_eq!(s.list.len(), 1);
    assert_eq!(b.get(3, 2), BLACK);
}

#[test]
fn effects_survive_save_load_and_duplicate() {
    let (s, b) = outlined();
    let flat = s.flat(&b);
    let (meta, pics) = s.save(&b).unwrap().unwrap();
    let (mut back, mut live) = Stack::load(&meta, &pics, &flat, 5, 5).unwrap();
    assert_eq!(back.list[0].effects, outline(1));
    back.duplicate(&mut live);
    assert_eq!(back.list[1].effects, outline(1));
}

#[test]
fn faint_paint_gets_an_outline_as_strong_as_it_is_covered() {
    let mut a = vec![0u8; 81];
    a[4 * 9 + 4] = 60;
    let px = render(&outline(2), &a, 9, 9);
    let near = at(&px, 9, 6, 4)[3];
    assert!(near > 0 && near < 255, "a soft stroke gets a fainter outline, not none");
    assert_eq!(at(&px, 9, 7, 4)[3], 0);
}
