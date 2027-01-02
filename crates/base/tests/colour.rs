use kiln_base::colour::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// A picture made of runs of one colour each.
fn picture(runs: &[([u8; 4], usize)]) -> Vec<u8> {
    runs.iter().flat_map(|(colour, times)| colour.repeat(*times)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn colours_are_written_with_two_digits_each() {
    assert_eq!(rgb_hex([255, 122, 46]), "#ff7a2e");
    assert_eq!(rgb_hex([0, 1, 15]), "#00010f");
}

#[test]
fn colours_are_read_with_three_six_or_eight_digits() {
    assert_eq!(parse_hex("#ff7a2e"), Some([255, 122, 46, 255]));
    assert_eq!(parse_hex(" FF7A2E80 "), Some([255, 122, 46, 128]));
    assert_eq!(parse_hex("#f80"), Some([255, 136, 0, 255]));
    assert_eq!(parse_rgb("#ff7a2e80"), Some([255, 122, 46]));
    for wrong in ["", "#", "red", "#12", "#12345", "#gggggg", "#+1+2+3", "é1234", "#1234567"] {
        assert_eq!(parse_hex(wrong), None, "{wrong}");
        assert_eq!(parse_rgb(wrong), None, "{wrong}");
    }
}

#[test]
fn stored_values_turn_into_light_and_back() {
    for (stored, light) in [(0.0, 0.0), (0.04, 0.003_096), (0.5, 0.214_041), (1.0, 1.0)] {
        assert!(near(srgb_to_linear(stored), light), "{stored}");
        assert!(near(linear_to_srgb(light), stored), "{light}");
    }
    for code in 0..=255u8 {
        let back = linear_to_srgb(srgb_to_linear(f32::from(code) / 255.0)) * 255.0;
        assert_eq!(back.round() as u8, code);
    }
}

#[test]
fn green_looks_brightest_and_blue_darkest() {
    for bright in [luma, luminance] {
        assert!(near(bright([0.0; 3]), 0.0));
        assert!(near(bright([1.0; 3]), 1.0));
        let [red, green, blue] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(bright);
        assert!(green > red && red > blue);
    }
    assert!(near(luma([1.0, 0.0, 0.0]), 0.299));
    assert!(near(luminance([1.0, 0.0, 0.0]), 0.2126));
}

#[test]
fn the_average_colour_counts_every_part_of_a_picture() {
    assert_eq!(average_colour(&[]), [1.0; 3], "no pixels");
    assert_eq!(average_colour(&RED), [1.0, 0.0, 0.0]);
    assert_eq!(average_colour(&[255, 0, 0, 0]), [1.0, 0.0, 0.0], "opacity does not count");
    let [r, g, b] = average_colour(&picture(&[(RED, 3), (BLUE, 1)]));
    assert!(near(r, 0.75) && near(g, 0.0) && near(b, 0.25));
    let [r, _, b] = average_colour(&picture(&[(RED, 50_000), (BLUE, 50_000)]));
    assert!((r - 0.5).abs() < 0.01 && (b - 0.5).abs() < 0.01, "a big picture is sampled all over");
}

#[test]
fn main_colours_are_the_ones_a_picture_is_made_of() {
    let sorted = |runs: &[([u8; 4], usize)], most| {
        let mut found = main_colours(&picture(runs), most);
        found.sort();
        found
    };
    assert_eq!(sorted(&[(RED, 100), (BLUE, 100)], 2), [[0, 0, 255], [255, 0, 0]]);
    assert_eq!(sorted(&[(RED, 10), ([251, 0, 0, 255], 10), (BLUE, 20)], 2), [[0, 0, 255], [253, 0, 0]], "close colours share a group");
    assert_eq!(sorted(&[(RED, 100)], 5), [[255, 0, 0]], "one colour is one, even when more are asked for");
    assert_eq!(sorted(&[(RED, 150), (BLUE, 50)], 3), [[0, 0, 255], [255, 0, 0], [255, 0, 0]], "a common one comes several times");
    assert_eq!(sorted(&[(RED, 30_000), (BLUE, 30_000)], 2), [[0, 0, 255], [255, 0, 0]], "a big picture");
}

#[test]
fn main_colours_skip_what_cannot_be_seen() {
    let clear = [0, 255, 0, 8];
    assert_eq!(main_colours(&picture(&[(clear, 100), (RED, 1)]), 3), [[255, 0, 0]]);
    assert!(main_colours(&picture(&[(clear, 100)]), 3).is_empty());
    assert!(main_colours(&[], 3).is_empty());
    assert!(main_colours(&RED, 0).is_empty());
}

#[test]
fn two_colours_that_look_alike_are_near_each_other() {
    assert_eq!(eye_apart([9, 8, 7], [9, 8, 7]), 0.0);
    assert!((eye_apart([0; 3], [255; 3]) - 1.0).abs() < 0.03);
    assert!(eye_apart([100, 100, 100], [100, 120, 100]) > eye_apart([100, 100, 100], [100, 100, 120]), "the eye sees green best");
}

#[test]
fn main_shares_say_how_much_each_colour_takes() {
    let blue = [0, 0, 255, 255];
    let shares = main_shares(&picture(&[(blue, 100), (RED, 290), ([250, 4, 2, 255], 10)]), 4);
    assert_eq!(shares.len(), 2, "two reds that look the same are one: {shares:?}");
    assert!(shares[0].0[0] > 250 && (shares[0].1 - 0.75).abs() < 0.01 && (shares[1].1 - 0.25).abs() < 0.01, "{shares:?}");
    assert!(main_shares(&[], 4).is_empty());
}
