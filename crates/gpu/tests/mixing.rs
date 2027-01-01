//! The card mixes the same picture as the processor.

mod common;

use common::{PLAIN, SIDE, SIZE, assert_same, by_processor, draw, lower, mixed, over, pixels, send, send_grey, upper};
use kiln_base::blend::{Blend, BlendSpace, CLEAR, fade, mix, tinted};
use kiln_base::correct::Map;
use kiln_gpu::{Bend, Cut, Look, Mask, Step, What};

const BOTH: [BlendSpace; 2] = [BlendSpace::Linear, BlendSpace::Gamma];

/// How many pixels may differ with this mode: some jump from one colour to another, and the last digit decides where.
fn few(blend: Blend) -> usize {
    match blend {
        Blend::HardMix | Blend::DarkerColour | Blend::LighterColour | Blend::Dissolve => (SIDE * SIDE / 50) as usize,
        _ => 0,
    }
}

#[test]
fn every_blend_mode_is_the_same() {
    let (under, top) = (lower(), upper());
    let (under_sent, top_sent) = (send(&under), send(&top));
    for space in BOTH {
        for (blend, key, _) in Blend::ALL {
            let card = mixed(space, &[draw(&under_sent, PLAIN), draw(&top_sent, Look { opacity: 0.7, blend, ..PLAIN })]);
            let processor = by_processor(space, |n, at| over(space, under[n], top[n], 0.7, blend, at));
            assert_same(&format!("{key}, {}", space.key()), &card, &processor, few(blend));
        }
    }
}

#[test]
fn a_mask_hides_and_shows_its_own_value_outside() {
    let (under, top) = (lower(), upper());
    let (under_sent, top_sent) = (send(&under), send(&top));
    let grey: Vec<u8> = (0..SIDE * SIDE).map(|n| (n % 256) as u8).collect();
    let grey_sent = send_grey(&grey);
    // Moved by 8 across and -4 down.
    let mask = Mask { picture: &grey_sent, at: [8, -4], outside: 0.25 };
    let card = mixed(BlendSpace::Linear, &[draw(&under_sent, PLAIN), draw(&top_sent, Look { mask: Some(mask), ..PLAIN })]);
    let processor = by_processor(BlendSpace::Linear, |n, at| {
        let [x, y] = [at[0] - 8, at[1] + 4];
        let inside = x >= 0 && y < SIDE as i32;
        let shows = if inside { f32::from(grey[(y * SIDE as i32 + x) as usize]) / 255.0 } else { 0.25 };
        over(BlendSpace::Linear, under[n], top[n], shows, Blend::Normal, at)
    });
    assert_same("mask", &card, &processor, 0);
}

#[test]
fn a_tint_is_the_same_for_a_picture_and_for_a_group() {
    let (under, top) = (lower(), upper());
    let (under_sent, top_sent) = (send(&under), send(&top));
    for space in BOTH {
        let processor = by_processor(space, |n, at| {
            let [r, g, b, a] = top[n].map(|v| f32::from(v) / 255.0);
            let [r, g, b] = tinted([r, g, b], [200.0 / 255.0, 40.0 / 255.0, 10.0 / 255.0]).map(|v| space.decode_between(v));
            mix(space.decode_pixel(under[n]), [r, g, b, a], 1.0, Blend::Multiply, at)
        });
        let look = Look { blend: Blend::Multiply, tint: Some([200, 40, 10]), ..PLAIN };
        assert_same("picture", &mixed(space, &[draw(&under_sent, PLAIN), draw(&top_sent, look)]), &processor, 0);
        let group = Step::Group(vec![draw(&top_sent, PLAIN)], look);
        assert_same("group", &mixed(space, &[draw(&under_sent, PLAIN), group]), &processor, 0);
    }
}

#[test]
fn a_cut_follows_a_picture_or_what_steps_make() {
    let (base, top) = (lower(), upper());
    let (base_sent, top_sent) = (send(&base), send(&top));
    let space = BlendSpace::Linear;
    let expected = |opacity: f32| {
        by_processor(space, |n, at| over(space, base[n], top[n], f32::from(base[n][3]) / 255.0 * opacity, Blend::Screen, at))
    };
    let with = |cut| [draw(&base_sent, PLAIN), draw(&top_sent, Look { blend: Blend::Screen, cut: Some(cut), ..PLAIN })];
    assert_same("picture", &mixed(space, &with(Cut::Picture(&base_sent, [0, 0]))), &expected(1.0), 0);

    let half = [draw(&base_sent, Look { opacity: 0.5, ..PLAIN })];
    assert_same("steps", &mixed(space, &with(Cut::Steps(&half))), &expected(0.5), 0);

    // A group that is cut by steps needs a level more than either.
    let group = Step::Group(vec![draw(&top_sent, PLAIN)], Look { blend: Blend::Screen, cut: Some(Cut::Steps(&half)), ..PLAIN });
    assert_same("group", &mixed(space, &[draw(&base_sent, PLAIN), group]), &expected(0.5), 0);
}

#[test]
fn a_group_is_mixed_by_itself_first() {
    let (under, top) = (lower(), upper());
    let (under_sent, top_sent) = (send(&under), send(&top));
    for space in BOTH {
        let inside = vec![draw(&under_sent, PLAIN), draw(&top_sent, Look { blend: Blend::Add, ..PLAIN })];
        let group = Step::Group(inside, Look { opacity: 0.6, blend: Blend::Multiply, ..PLAIN });
        let card = mixed(space, &[draw(&top_sent, PLAIN), group]);
        let processor = by_processor(space, |n, at| {
            let inside = over(space, under[n], top[n], 1.0, Blend::Add, at);
            mix(space.decode_pixel(top[n]), inside, 0.6, Blend::Multiply, at)
        });
        assert_same(space.key(), &card, &processor, 0);
    }
}

#[test]
fn steps_that_go_through_fade_in() {
    let (under, top) = (lower(), upper());
    let (under_sent, top_sent) = (send(&under), send(&top));
    let space = BlendSpace::Linear;
    let inside = vec![draw(&top_sent, Look { blend: Blend::Multiply, ..PLAIN })];
    let card = mixed(space, &[draw(&under_sent, PLAIN), Step::Through(inside, Look { opacity: 0.4, ..PLAIN })]);
    let processor =
        by_processor(space, |n, at| fade(space.decode_pixel(under[n]), over(space, under[n], top[n], 1.0, Blend::Multiply, at), 0.4));
    assert_same("through", &card, &processor, 0);
}

#[test]
fn every_correction_is_the_same() {
    let under = lower();
    let under_sent = send(&under);
    let push = [[40.0, -10.0, 0.0], [0.0, 30.0, -20.0], [-30.0, 0.0, 50.0]];
    let mut six = [[0.0; 3]; 6];
    (six[0], six[3]) = ([50.0, 40.0, -30.0], [-60.0, -80.0, 60.0]);
    let maps = [
        ("channels", Map::channels(|channel, v| if channel == 1 { 255 - v } else { v / 2 })),
        ("light", Map::light(|v| [v, 255 - v, 128])),
        ("hue", Map::Hue { hue: 75.0, vivid: -30.0, bright: 10.0, contrast: 25.0, one_hue: false }),
        ("one hue", Map::Hue { hue: 200.0, vivid: 20.0, bright: 0.0, contrast: 0.0, one_hue: true }),
        ("balance", Map::Balance { push, keep_light: false }),
        ("balance that keeps the light", Map::Balance { push, keep_light: true }),
        ("by hue", Map::by_hue(&six)),
    ];
    for space in BOTH {
        for (name, map) in &maps {
            let look = Look { opacity: 0.8, ..PLAIN };
            let card = mixed(space, &[draw(&under_sent, PLAIN), Step::Draw(What::Correction(map), look)]);
            let processor = by_processor(space, |n, at| {
                let [r, g, b, a] = under[n];
                let [red, green, blue] = map.at([r, g, b]);
                let to = space.decode_pixel([red, green, blue, 255]);
                let from = space.decode_pixel([r, g, b, 255]);
                let out = mix(from, to, 0.8, Blend::Normal, at);
                if a == 0 { CLEAR } else { [out[0], out[1], out[2], f32::from(a) / 255.0] }
            });
            // The nearest byte of a sum that ends right between two can go either way.
            assert_same(&format!("{name}, {}", space.key()), &card, &processor, 10);
        }
    }
}

#[test]
fn one_colour_covers_everything() {
    let card = mixed(BlendSpace::Linear, &[Step::Draw(What::Colour([10, 200, 90]), PLAIN)]);
    assert_same("colour", &card, &pixels(|_, _| [10, 200, 90, 255]), 0);
}

#[test]
fn a_bend_that_moves_nothing_changes_nothing() {
    let top = upper();
    let top_sent = send(&top);
    let grid = |by: f32| {
        let corner = move |x: u32, y: u32| [(x * 8) as f32 + by, (y * 16) as f32];
        Bend { cells: [4, 2], corners: (0..=2).flat_map(|y| (0..=4).map(move |x| corner(x, y))).collect() }
    };
    let (still, moved) = (grid(0.0), grid(3.0));
    let bent = |bend| mixed(BlendSpace::Gamma, &[Step::Draw(What::Bent(&top_sent, [0, 0], bend), PLAIN)]);
    assert_same("still", &bent(&still), &top, 0);
    let expected = by_processor(BlendSpace::Gamma, |n, at| if at[0] < 3 { CLEAR } else { BlendSpace::Gamma.decode_pixel(top[n - 3]) });
    assert_same("moved", &bent(&moved), &expected, 0);
}

#[test]
fn a_picture_partly_outside_the_canvas_keeps_its_place() {
    let top = upper();
    let top_sent = send(&top);
    let card = mixed(BlendSpace::Linear, &[Step::Draw(What::Picture(&top_sent, [-5, 7]), PLAIN)]);
    let expected = by_processor(BlendSpace::Linear, |n, [x, y]| {
        let inside = x + 5 < SIZE[0] as i32 && y >= 7;
        if inside { BlendSpace::Linear.decode_pixel(top[n + 5 - 7 * SIDE as usize]) } else { CLEAR }
    });
    assert_same("moved", &card, &expected, 0);
}
