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
    e.outline.on = true;
    e.outline.rings[0] = Ring { colour: BLACK, size };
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
    s.list[0].effects.outline.rings[0].size = 2;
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

const WHITE: [u8; 4] = [255, 255, 255, 255];

/// A 1 px white ring inside a 1 px black one (QA-0262).
fn two_rings() -> Effects {
    let mut e = outline(1);
    e.outline.rings[0].colour = WHITE;
    assert!(e.outline.add_ring());
    e.outline.rings[1].colour = BLACK;
    e
}

#[test]
fn rings_nest_inside_first() {
    let e = two_rings();
    assert_eq!(e.outline.used().len(), 2);
    assert_eq!(e.reach(), 3, "the rings' sizes add up");
    let px = render(&e, &dot(), 9, 9);
    assert_eq!(at(&px, 9, 5, 4), WHITE, "the first ring sits on the paint");
    assert_eq!(at(&px, 9, 6, 4), BLACK, "the next ring goes around it");
    assert_eq!(at(&px, 9, 8, 4)[3], 0);
}

#[test]
fn rings_add_up_to_four_and_one_always_stays() {
    let mut e = two_rings();
    assert!(e.outline.add_ring() && e.outline.add_ring());
    assert!(!e.outline.add_ring(), "at most MAX_RINGS");
    assert_eq!(e.outline.used().len(), MAX_RINGS);
    e.outline.remove_ring(0);
    assert_eq!(e.outline.used()[0].colour, BLACK, "the rings outside move in");
    for _ in 0..MAX_RINGS {
        e.outline.remove_ring(0);
    }
    assert_eq!(e.outline.used().len(), 1);
}

#[test]
fn rings_survive_json_and_the_old_format_loads_as_one_ring() {
    let e = two_rings();
    assert_eq!(Effects::from_json(&e.json()), e);
    let old = serde_json::json!({ "outline": { "on": true, "colour": [1, 2, 3, 255], "size": 9 } });
    let o = Effects::from_json(&old).outline;
    assert_eq!(o.used(), &[Ring { colour: [1, 2, 3, 255], size: 9 }]);
}

/// A 7 by 7 canvas: an empty bottom layer, then a folder holding a layer with a red dot in the middle.
fn dot_in_folder() -> (Stack, PixBuf) {
    let mut b = PixBuf::new(7, 7, vec![0u8; 7 * 7 * 4]);
    let mut s = Stack::default();
    s.add_folder(&mut b);
    let mut px = vec![0u8; 7 * 7 * 4];
    px[(3 * 7 + 3) * 4..(3 * 7 + 3) * 4 + 4].copy_from_slice(&RED);
    s.add(&mut b, Some(px), Some("Dot".into()));
    s.switch(&mut b, 0);
    (s, b)
}

#[test]
fn a_folder_takes_effects_from_what_its_contents_show() {
    let (mut s, mut b) = dot_in_folder();
    assert!(s.list[2].folder && s.list[1].parent == s.list[2].uid);
    s.list[2].effects = outline(1);
    assert!(!s.list[2].passes_through(), "effects need the folder's own picture");
    let flat = s.flat(&b);
    assert_eq!(at(&flat, 7, 3, 3), RED);
    assert_eq!(at(&flat, 7, 4, 3), BLACK);
    assert_eq!(at(&flat, 7, 5, 3)[3], 0);
    assert!(s.draw_plan(&b).is_some(), "the GPU draws a folder's effects");
    // A layer's own effects inside it count as part of the folder's shape: the folder's ring goes around them.
    s.list[1].effects = outline(1);
    s.list[1].effects.outline.rings[0].colour = WHITE;
    let flat = s.flat(&b);
    assert_eq!(at(&flat, 7, 4, 3), WHITE);
    assert_eq!(at(&flat, 7, 5, 3), BLACK);
    assert_eq!(s.fx_area(Rect::new(3, 3, 1, 1)), Rect::new(3, 3, 1, 1), "the current layer has no effects");
    s.switch(&mut b, 1);
    assert_eq!(s.fx_reach(), 4, "a stroke inside reaches out by the layer's and the folder's effects");
}

#[test]
fn convert_to_layer_keeps_the_folders_effects() {
    let (mut s, mut b) = dot_in_folder();
    s.list[2].effects = outline(1);
    let look = s.flat(&b);
    s.switch(&mut b, 2);
    s.convert_to_layer(&mut b);
    let k = s.active;
    assert!(!s.list[k].folder && s.list[k].effects == outline(1));
    assert_eq!(s.flat(&b), look);
}

#[test]
fn applying_effects_bakes_the_layer_colour_under_them_not_over() {
    let (mut s, mut b) = outlined();
    (s.list[0].tint_on, s.list[0].tint) = (true, [0, 0, 255]);
    s.track(true);
    let seen = s.flat(&b);
    s.apply_effects(&mut b);
    assert!(!s.list[0].tint_on);
    assert_eq!(s.flat(&b), seen, "it looks the same");
    assert!(s.undo(&mut b));
    assert!(s.list[0].tint_on && s.list[0].effects.outline.on);
    assert_eq!(s.flat(&b), seen);
    assert!(s.redo(&mut b));
    assert_eq!((s.list[0].tint_on, s.flat(&b)), (false, seen));
}
