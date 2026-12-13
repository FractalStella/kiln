use super::*;
use crate::gfx::brush::settings::CSP;

const BLUE: [u8; 4] = [0, 25, 204, 255];
const YELLOW: [f32; 3] = [1.0, 0.9, 0.0];

#[test]
fn pigment_mixing_turns_yellow_over_blue_green() {
    let mut mixer = Mixer::default();
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, Some(&mut mixer));
    assert_eq!(px[3], 255);
    assert!(px[1] > px[0] && px[1] > px[2], "not green: {px:?}");
}

#[test]
fn digital_mixing_is_left_as_it_was() {
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, None);
    assert!(px[2] < 160 && px[0] > 100, "plain opacity blend: {px:?}");
}

#[test]
fn paint_over_nothing_goes_down_as_it_is() {
    let mut mixer = Mixer::default();
    let px = onto([0; 4], YELLOW, 0.5, 0, false, false, Some(&mut mixer));
    assert_eq!(&px[..3], &[255, 230, 0]);
    assert_eq!(px[3], 128);
}

#[test]
fn pigment_mixing_keeps_a_locked_alpha_and_other_blend_modes() {
    let mut mixer = Mixer::default();
    assert_eq!(onto([10, 20, 30, 77], YELLOW, 0.5, 0, false, true, Some(&mut mixer))[3], 77);
    let multiply = onto(BLUE, YELLOW, 1.0, 2, false, false, Some(&mut mixer));
    assert_eq!(multiply, onto(BLUE, YELLOW, 1.0, 2, false, false, None));
}

#[test]
fn only_paints_in_kiln_paint_mix_like_pigment() {
    let mut b = Brush::default();
    assert!(!pigment_mixing(KILN, &b));
    b.vals.set("mixing", 1.0);
    assert!(pigment_mixing(KILN, &b));
    assert!(!pigment_mixing(CSP, &b));
}

#[test]
fn painting_presets_mix_like_pigment_and_pencils_and_inks_do_not() {
    let mixes = |n: &str| crate::gfx::brush::kiln::builtins().iter().find(|b| b.name == n).is_some_and(|b| pigment_mixing(KILN, b));
    for n in [
        "Paint brush",
        "Soft round",
        "Flat brush",
        "Airbrush",
        "Tilt shader",
        "Oil brush",
        "Acrylic brush",
        "Gouache",
        "Watercolour",
        "Blender",
        "Palette knife",
    ] {
        assert!(mixes(n), "{n}");
    }
    for n in ["Hard round", "Ink pen", "Soft pencil", "Marker", "Calligraphy pen"] {
        assert!(!mixes(n), "{n}");
    }
}
