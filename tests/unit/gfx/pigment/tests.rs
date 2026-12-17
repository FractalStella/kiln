use super::*;

const BLUE: [f32; 3] = [0.0, 0.1, 0.8];
const YELLOW: [f32; 3] = [1.0, 0.9, 0.0];

#[test]
fn a_colour_comes_back_as_itself() {
    for c in [[0.2, 0.4, 0.6], [1.0, 1.0, 1.0], [0.9, 0.1, 0.1], [0.5, 0.5, 0.5]] {
        let back = Pigment::from_srgb(c).to_srgb();
        for k in 0..3 {
            assert!((back[k] - c[k]).abs() < 0.02, "{c:?} came back as {back:?}");
        }
    }
}

#[test]
fn yellow_and_blue_make_green_not_grey() {
    let g = mix_srgb(YELLOW, BLUE, 0.5);
    assert!(g[1] > g[0] + 0.1 && g[1] > g[2] + 0.1, "not green: {g:?}");
    let digital: [f32; 3] = std::array::from_fn(|k| (YELLOW[k] + BLUE[k]) / 2.0);
    assert!((digital[0] - digital[2]).abs() < 0.2 && digital[1] > digital[2], "digital mixing is the grey-ish average");
}

#[test]
fn the_ends_of_a_mix_are_its_colours() {
    assert_eq!(mix_srgb(YELLOW, BLUE, 0.0), YELLOW);
    assert_eq!(mix_srgb(YELLOW, BLUE, 1.0), BLUE);
}

#[test]
fn more_of_a_colour_pulls_the_mix_towards_it() {
    let a = mix_srgb(YELLOW, BLUE, 0.25);
    let b = mix_srgb(YELLOW, BLUE, 0.75);
    assert!(a[0] > b[0], "the yellow-heavy mix has more red");
    assert!(a[2] < b[2], "the blue-heavy mix has more blue");
}

#[test]
fn mixing_a_colour_with_itself_changes_nothing() {
    let c = [0.3, 0.6, 0.2];
    let m = mix_srgb(c, c, 0.5);
    for k in 0..3 {
        assert!((m[k] - c[k]).abs() < 0.02);
    }
}

#[test]
fn black_and_white_stay_in_range() {
    for t in [0.1, 0.5, 0.9] {
        for v in mix_srgb([0.0; 3], [1.0; 3], t) {
            assert!((0.0..=1.0).contains(&v));
        }
    }
}

#[test]
fn the_mixer_answers_like_a_direct_mix_and_remembers() {
    let mut m = Mixer::default();
    let under = [0, 25, 204];
    let a = m.over(under, YELLOW, 0.5);
    let b = m.over(under, YELLOW, 0.5);
    assert_eq!(a, b);
    assert_eq!(m.over(under, YELLOW, 0.0), [0.0, 25.0 / 255.0, 0.8]);
    assert_eq!(m.over(under, YELLOW, 1.0), YELLOW);
    assert!(a[1] > a[0] && a[1] > a[2], "green: {a:?}");
}

#[test]
fn a_mix_outside_the_screen_loses_chroma_not_lightness() {
    use super::gamut;
    let lin = [-0.2, 0.9, 0.1];
    let mapped = gamut::map(lin);
    assert!(mapped.iter().all(|v| (0.0..=1.0).contains(v)), "{mapped:?}");
    let clamped = lin.map(|v: f32| v.clamp(0.0, 1.0));
    assert_ne!(mapped, clamped);
    assert_eq!(gamut::map([0.2, 0.3, 0.4]), [0.2, 0.3, 0.4]);
}
