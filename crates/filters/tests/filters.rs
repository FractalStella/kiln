//! What filters must do whatever their settings are. Each was also compared with the old Paint, pixel by pixel, when it moved.

use kiln_filters::{Dots, Filter, Halftone, Ink, Picture, Pixel, Whole};

/// Each filter once, with settings that change a picture.
fn all() -> Vec<Filter> {
    let halftone = |ink, even| Filter::Halftone(Halftone { cell: 6.0, angle: 30.0, dots: Dots::Round, ink, even });
    vec![
        Filter::Blur { radius: 2.0 },
        Filter::LensBlur { radius: 3.0, blades: 6, turn: 10.0, highlights: 40.0 },
        Filter::MotionBlur { angle: 30.0, distance: 8.0 },
        Filter::SpinBlur { turn: 10.0 },
        Filter::ZoomBlur { amount: 10.0 },
        Filter::OilPaint { patch: 2 },
        Filter::Sharpen { radius: 1.0, amount: 100.0 },
        Filter::HighPass { radius: 2.0 },
        Filter::Noise { amount: 30.0, seed: 1 },
        Filter::Despeckle { speck: 1 },
        Filter::Pixelate { cell: 5 },
        Filter::Emboss { light: 135.0, depth: 80.0 },
        Filter::FindEdges { strength: 60.0 },
        Filter::Glow { radius: 4.0, amount: 80.0, threshold: 30.0 },
        Filter::LightRays { length: 40.0, amount: 100.0, threshold: 30.0, from: [0.5, -0.2] },
        Filter::Stars { size: 8.0, points: 4, turn: 0.0, amount: 100.0, threshold: 60.0 },
        Filter::Vignette { amount: 50.0, reach: 60.0 },
        Filter::ColourFringe { amount: 4.0 },
        Filter::LensBend { amount: 40.0 },
        halftone(Ink::Black, None),
        halftone(Ink::Tone([200, 30, 30]), Some(40.0)),
        halftone(Ink::Colours, None),
        Filter::Dither { steps: 3 },
        Filter::FewColours { most: 3 },
        Filter::Offset { by: [3, -4] },
        Filter::Seamless { blend: 0.2 },
    ]
}

/// Shapes in several colours, with a see-through corner.
fn picture(size: [usize; 2]) -> Picture {
    let pixel = |i: usize| -> Pixel {
        let (x, y) = (i % size[0], i / size[0]);
        match (x / 7 + y / 5) % 4 {
            _ if x + y < 6 => [0; 4],
            0 => [250, 240, 220, 255],
            1 => [30, 60, 200, 255],
            2 => [(x * 5 % 256) as u8, (y * 7 % 256) as u8, 90, 255],
            _ => [200, 20, 40, 120],
        }
    };
    Picture::new(size, (0..size[0] * size[1]).map(pixel).collect()).unwrap()
}

fn after(filter: &Filter, mut picture: Picture) -> Vec<Pixel> {
    filter.run(&mut picture);
    picture.pixels
}

/// The part of a picture that begins at `at`, which knows the whole.
fn part(of: &Picture, at: [usize; 2], size: [usize; 2], filter: &Filter) -> Picture {
    let rows = (at[1]..at[1] + size[1]).flat_map(|y| of.pixels[y * of.size[0] + at[0]..][..size[0]].iter().copied());
    let whole = Whole { size: of.size.map(|side| side as i32), colours: filter.colours(|| of.pixels.clone()) };
    Picture { size, pixels: rows.collect(), at: at.map(|v| v as i32), whole: Some(whole) }
}

#[test]
fn a_picture_has_as_many_pixels_as_its_size_says() {
    assert!(Picture::new([2, 2], vec![[0; 4]; 3]).is_none());
    assert!(Picture::new([2, 2], vec![[0; 4]; 4]).is_some());
}

#[test]
fn every_filter_does_something_and_the_same_each_time() {
    for filter in all() {
        let (once, twice) = (after(&filter, picture([40, 30])), after(&filter, picture([40, 30])));
        assert_ne!(once, picture([40, 30]).pixels, "{filter:?}");
        assert_eq!(once, twice, "{filter:?}");
        assert_eq!(once.len(), 40 * 30, "{filter:?}");
    }
}

#[test]
fn every_filter_takes_pictures_of_any_size() {
    for filter in all() {
        for size in [[0, 0], [1, 1], [1, 9], [9, 1], [3, 2]] {
            assert_eq!(after(&filter, picture(size)).len(), size[0] * size[1], "{filter:?} {size:?}");
        }
    }
}

#[test]
fn settings_of_nothing_change_nothing() {
    let nothing = [
        Filter::Sharpen { radius: 2.0, amount: 0.0 },
        Filter::Noise { amount: 0.0, seed: 1 },
        Filter::Glow { radius: 4.0, amount: 0.0, threshold: 30.0 },
        Filter::Vignette { amount: 0.0, reach: 60.0 },
        Filter::ColourFringe { amount: 0.0 },
        Filter::LensBend { amount: 0.0 },
        Filter::Offset { by: [0, 0] },
        Filter::Offset { by: [40, -30] },
    ];
    for filter in nothing {
        let mut kept = after(&filter, picture([40, 30]));
        let mut was = picture([40, 30]).pixels;
        // What nobody sees may have any colour.
        kept.iter_mut().chain(&mut was).filter(|pixel| pixel[3] == 0).for_each(|pixel| *pixel = [0; 4]);
        assert_eq!(kept, was, "{filter:?}");
    }
}

#[test]
fn what_goes_out_on_one_side_comes_in_on_the_other() {
    let row: Vec<Pixel> = (0..5).map(|v| [v; 4]).collect();
    let moved =
        |by| after(&Filter::Offset { by }, Picture::new([5, 1], row.clone()).unwrap()).iter().map(|pixel| pixel[0]).collect::<Vec<_>>();
    assert_eq!(moved([1, 0]), [4, 0, 1, 2, 3]);
    assert_eq!(moved([-1, 7]), [1, 2, 3, 4, 0]);
    assert_eq!(moved([11, 0]), [4, 0, 1, 2, 3]);
}

/// A brush filters a picture piece by piece, and must not show where the pieces meet.
#[test]
fn a_part_with_its_reach_around_it_comes_out_as_in_the_whole() {
    let fits = |filter: &Filter| {
        !matches!(
            filter,
            // These need the whole picture: no brush has them.
            Filter::SpinBlur { .. }
                | Filter::ZoomBlur { .. }
                | Filter::LightRays { .. }
                | Filter::Vignette { .. }
                | Filter::LensBend { .. }
                | Filter::Offset { .. }
                | Filter::Seamless { .. }
        )
    };
    let whole = picture([90, 80]);
    let (at, size) = ([40, 35], [12, 10]);
    for filter in all().into_iter().filter(fits) {
        let round = filter.reach() as usize;
        let piece = part(&whole, at.map(|v| v - round), size.map(|v| v + 2 * round), &filter);
        let wide = piece.size[0];
        let (alone, all) = (after(&filter, piece), after(&filter, whole.clone()));
        for y in 0..size[1] {
            for x in 0..size[0] {
                let pixel = alone[(y + round) * wide + x + round];
                let same = all[(y + at[1]) * 90 + x + at[0]];
                // A blur adds up in another order in a part, so the last digit may be another one.
                assert!(pixel.iter().zip(same).all(|(a, b)| a.abs_diff(b) <= 1), "{filter:?} at {x}, {y}: {pixel:?}, not {same:?}");
            }
        }
    }
}

#[test]
fn big_pixels_have_one_colour_each() {
    let big = after(&Filter::Pixelate { cell: 5 }, picture([40, 30]));
    for (i, pixel) in big.iter().enumerate() {
        let (x, y) = (i % 40, i / 40);
        assert_eq!(*pixel, big[y / 5 * 5 * 40 + x / 5 * 5], "at {x}, {y}");
    }
}

#[test]
fn few_colours_are_as_few_as_was_asked() {
    for most in [2, 3, 8] {
        let mut left: Vec<_> =
            after(&Filter::FewColours { most }, picture([40, 30])).iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect();
        left.sort_unstable();
        left.dedup();
        assert!(left.len() <= most as usize && left.len() > 1, "{most}: {left:?}");
    }
}

#[test]
fn a_repeated_picture_meets_softly() {
    // Dark at the left and light at the right.
    let slope: Vec<Pixel> = (0..40 * 30).map(|i| [(i % 40 * 6) as u8, 0, 0, 255]).collect();
    let soft = after(&Filter::Seamless { blend: 0.25 }, Picture::new([40, 30], slope).unwrap());
    for y in 0..30 {
        assert!(soft[y * 40][0].abs_diff(soft[y * 40 + 39][0]) < 60, "row {y}: {:?} and {:?}", soft[y * 40], soft[y * 40 + 39]);
    }
}

fn plain(size: [usize; 2], pixel: Pixel) -> Picture {
    Picture::new(size, vec![pixel; size[0] * size[1]]).unwrap()
}

const BLURS: [Filter; 5] = [
    Filter::Blur { radius: 4.0 },
    Filter::LensBlur { radius: 5.0, blades: 6, turn: 0.0, highlights: 40.0 },
    Filter::MotionBlur { angle: 30.0, distance: 8.0 },
    Filter::ZoomBlur { amount: 20.0 },
    Filter::SpinBlur { turn: 20.0 },
];

#[test]
fn a_blur_keeps_one_colour_as_it_is() {
    for blur in BLURS {
        assert_eq!(after(&blur, plain([16, 16], [200, 100, 50, 255])), plain([16, 16], [200, 100, 50, 255]).pixels, "{blur:?}");
    }
}

#[test]
fn nothing_gets_darker_beside_what_is_see_through() {
    let mut half = plain([16, 16], [255; 4]);
    half.pixels[..16 * 8].fill([0; 4]);
    for filter in BLURS.into_iter().chain([Filter::Seamless { blend: 0.5 }]) {
        let soft = after(&filter, half.clone());
        assert!(soft.iter().filter(|pixel| pixel[3] > 0).all(|pixel| pixel[0] >= 254), "{filter:?}");
    }
}

#[test]
fn a_wide_blur_is_close_to_a_gaussian() {
    const SIDE: usize = 101;
    let mut line = plain([SIDE; 2], [0; 4]);
    (0..SIDE).for_each(|y| line.pixels[y * SIDE + 50] = [255; 4]);
    let soft = after(&Filter::Blur { radius: 8.0 }, line);
    let at = |x: usize| f32::from(soft[50 * SIDE + x][3]);
    // At the middle 1 / (8 √2π) of the line is left, and 8 pixels further out e^-0.5 of that.
    assert!((at(50) - 255.0 / (8.0 * std::f32::consts::TAU.sqrt())).abs() < 1.5, "{}", at(50));
    assert!((at(58) / at(50) - (-0.5_f32).exp()).abs() < 0.15, "{}", at(58));
    assert!((at(42) - at(58)).abs() <= 1.0, "the same on both sides");
}

#[test]
fn a_screen_of_dots_covers_as_much_as_was_asked() {
    for (dots, even) in [(Dots::Round, 30.0), (Dots::Square, 50.0), (Dots::Lines, 20.0)] {
        let screen = Halftone { cell: 8.0, angle: 45.0, dots, ink: Ink::Tone([10, 20, 30]), even: Some(even) };
        let made = after(&Filter::Halftone(screen), plain([64, 64], [0; 4]));
        let covers = made.iter().map(|pixel| f32::from(pixel[3]) / 255.0).sum::<f32>() / made.len() as f32;
        assert!((covers - even / 100.0).abs() < 0.03, "{dots:?}: {covers}");
        assert!(made.iter().all(|pixel| pixel[..3] == [10, 20, 30]));
    }
}

#[test]
fn darker_parts_get_more_ink() {
    let ink = |grey: u8| {
        let screen = Halftone { cell: 8.0, angle: 45.0, dots: Dots::Round, ink: Ink::Tone([0; 3]), even: None };
        let made = after(&Filter::Halftone(screen), plain([48, 48], [grey, grey, grey, 255]));
        made.iter().map(|pixel| f32::from(pixel[3]) / 255.0).sum::<f32>() / made.len() as f32
    };
    assert_eq!((ink(255), ink(0)), (0.0, 1.0));
    assert!(ink(64) > ink(192) + 0.3, "{} and {}", ink(64), ink(192));
}

#[test]
fn a_lens_bends_round_the_middle() {
    let slope = Picture::new([65, 65], (0..65 * 65).map(|i| [(i % 65) as u8, 0, 0, 255]).collect()).unwrap();
    let bent = after(&Filter::LensBend { amount: 100.0 }, slope);
    let at = |x: usize| bent[32 * 65 + x][0];
    assert_eq!(at(32), 32);
    assert!(at(42) < 40 && at(22) > 24, "larger in the middle: {} and {}", at(22), at(42));
}
