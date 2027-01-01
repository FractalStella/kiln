//! Tests of outlines, shadows, glows and lines that shake.

mod common;

use common::{BLUE, RED, block, busy, canvas, folder, id, paint, picture};
use kiln_layers::effects::{Effects, Glow, Outline, Shadow};
use kiln_layers::wiggle::{PICTURES, Wiggle};
use kiln_layers::{Area, Change, Layer, Layers, Made, Mask};

const MIDDLE: Area = Area::new(40, 30, 20, 20);
const WHITE: [u8; 4] = [255; 4];

fn with(effects: Effects) -> Layers {
    canvas(vec![(Layer { effects, ..paint("a", block(RED, MIDDLE)) }, None)])
}

/// One of each.
fn all() -> Effects {
    Effects {
        outlines: vec![Outline { colour: WHITE, size: 2 }, Outline { colour: BLUE, size: 3 }],
        shadow: Some(Shadow { moved: [6, -4], ..Shadow::default() }),
        glow: Some(Glow::default()),
        wiggle: None,
    }
}

#[test]
fn outlines_go_around_each_other() {
    let outlines = vec![Outline { colour: WHITE, size: 2 }, Outline { colour: BLUE, size: 3 }];
    let shown = picture(&with(Effects { outlines, ..Effects::default() }));
    let row: Vec<_> = (33..41).map(|x| shown.get([x, 40])).collect();
    assert_eq!(row, [[0; 4], [0; 4], BLUE, BLUE, BLUE, WHITE, WHITE, RED]);
}

#[test]
fn a_shadow_is_moved_and_soft() {
    let shadow = Shadow { colour: BLUE, moved: [30, 10], blur: 0 };
    let hard = picture(&with(Effects { shadow: Some(shadow), ..Effects::default() }));
    assert_eq!([[40, 30], [69, 45], [70, 40], [89, 59], [90, 60]].map(|at| hard.get(at)), [RED, [0; 4], BLUE, BLUE, [0; 4]]);
    let soft = picture(&with(Effects { shadow: Some(Shadow { blur: 6, ..shadow }), ..Effects::default() }));
    let edge: Vec<u8> = (84..97).map(|x| soft.get([x, 50])[3]).collect();
    assert!(edge.is_sorted_by(|a, b| a >= b) && edge[0] > 200 && edge[12] == 0, "{edge:?}");
}

#[test]
fn a_glow_fades_out() {
    let shown = picture(&with(Effects { glow: Some(Glow { colour: BLUE, size: 10 }), ..Effects::default() }));
    let fade: Vec<u8> = (60..72).map(|x| shown.get([x, 40])[3]).collect();
    assert!(fade.is_sorted_by(|a, b| a > b || (a, b) == (&0, &0)) && fade[0] > 180 && fade[10] == 0, "{fade:?}");
}

#[test]
fn nothing_is_drawn_farther_than_they_reach() {
    for blur in [0, 4, 9] {
        let effects = Effects { shadow: Some(Shadow { blur, moved: [3, -7], ..Shadow::default() }), ..all() };
        let reach = effects.reach();
        let drawn = picture(&with(effects)).drawn();
        assert_eq!(drawn.join(&MIDDLE.grown(reach)), MIDDLE.grown(reach), "{blur}");
    }
    assert_eq!(Effects::default().reach(), 0);
}

#[test]
fn they_follow_the_mask_and_what_is_in_a_folder() {
    let mut mask = Mask::open(common::SIZE);
    mask.pixels.write(Area::new(0, 0, 50, 80), &[[0, 0, 0, 255]; 50 * 80]);
    let effects = Effects { outlines: vec![Outline { colour: BLUE, size: 2 }], ..Effects::default() };
    let layer = Layer { mask: Some(mask), effects: effects.clone(), ..paint("a", block(RED, MIDDLE)) };
    let shown = picture(&canvas(vec![(layer, None)]));
    assert_eq!([[39, 40], [48, 40], [50, 40], [61, 40]].map(|at| shown.get(at)), [[0; 4], BLUE, RED, BLUE]);

    let other = paint("b", block(RED, Area::new(62, 30, 20, 20)));
    let two = canvas(vec![(paint("a", block(RED, MIDDLE)), Some(2)), (other, Some(2)), (Layer { effects, ..folder("f", false) }, None)]);
    let shown = picture(&two);
    assert_eq!([[39, 40], [60, 40], [61, 40], [83, 40]].map(|at| shown.get(at)), [BLUE; 4], "around both, and between them");
}

#[test]
fn painting_on_makes_the_same_as_from_nothing() {
    let inner = Layer { effects: all(), ..paint("a", busy(1)) };
    let outer = Layer { effects: all(), ..folder("f", true) };
    let mut layers = canvas(vec![(inner, Some(2)), (paint("b", busy(2)), Some(2)), (outer, None)]);
    let mut made = Made::default();
    layers.picture(&mut made, None);
    for (name, area) in [("a", Area::new(3, 5, 9, 4)), ("b", Area::new(70, 60, 20, 20)), ("a", Area::new(20, 20, 50, 50))] {
        for colour in [BLUE, [0; 4]] {
            let id = id(&layers, name);
            let pixels = layers.get_mut(id).and_then(Layer::paint).expect("it is painted");
            pixels.write(area, &vec![colour; (area.w * area.h) as usize]);
            assert_eq!(layers.picture(&mut made, None), picture(&layers), "{name} {area:?}");
        }
    }
    let f = id(&layers, "f");
    layers.get_mut(f).expect("f").effects.glow = None;
    assert_eq!(layers.picture(&mut made, None), picture(&layers), "another effect");
}

#[test]
fn a_change_says_how_far_it_shows() {
    let before = with(all());
    let mut now = before.clone();
    assert_eq!(now.change_since(&before), Change::Nothing);
    let id = id(&now, "a");
    now.get_mut(id).and_then(Layer::paint).expect("it is painted").set([70, 10], BLUE);
    let Change::Area(area) = now.change_since(&before) else { panic!("only pixels changed") };
    let (was, is) = (picture(&before), picture(&now));
    for part in is.parts(is.area()) {
        for ([x, y], row) in part.rows() {
            for x in x..x + row.len() as i32 {
                assert!(area.contains([x, y]) || was.get([x, y]) == is.get([x, y]), "{x} {y}");
            }
        }
    }
    now.get_mut(id).expect("a").opacity = 0.5;
    assert_eq!(now.change_since(&before), Change::All);
}

#[test]
fn each_next_outline_is_easy_to_see() {
    let mut effects = Effects::default();
    while effects.add_outline() {}
    let colours: Vec<_> = effects.outlines.iter().map(|outline| outline.colour[0]).collect();
    assert_eq!(colours, [0, 255, 0, 255]);
}

#[test]
fn a_layer_that_shakes_has_pictures_that_differ_a_little() {
    let wiggle = Wiggle { amount: 4, size: 20 };
    let layers = with(Effects { wiggle: Some(wiggle), ..Effects::default() });
    assert!(layers.moves());
    let mut made = Made::default();
    let pictures: Vec<_> = (0..PICTURES).map(|wave| layers.picture(&mut made, Some(wave))).collect();
    assert!(pictures[0] != pictures[1] && pictures[1] != pictures[2] && pictures[0] != pictures[2]);
    for shown in &pictures {
        let (most, least) = (MIDDLE.grown(wiggle.reach()), MIDDLE.grown(-wiggle.reach()));
        assert_eq!(shown.drawn().join(&most), most);
        assert!(shown.read(least).iter().all(|pixel| *pixel == RED), "only its edges move");
    }
    assert_eq!(layers.picture(&mut made, None), block(RED, MIDDLE), "without a wave it is as it was painted");
}

#[test]
fn a_clipped_layer_shakes_with_the_one_below_it() {
    let effects = Effects { wiggle: Some(Wiggle::default()), ..Effects::default() };
    let clipped = Layer { clipped: true, ..paint("b", block(BLUE, MIDDLE)) };
    let layers = canvas(vec![(Layer { effects, ..paint("a", block(RED, MIDDLE)) }, None), (clipped, None)]);
    assert_eq!(layers.wiggle_of(id(&layers, "b")), Some(Wiggle::default()));
    let still = canvas(vec![(paint("a", block(RED, MIDDLE)), None)]);
    assert!(!still.moves());
}
