//! Kiln's logo.
use kiln_program::logo::logo;

#[test]
fn a_beta_is_told_apart_by_its_blue_logo() {
    let warm = |is_beta: bool| {
        let picture = logo(64, is_beta).unwrap();
        assert_eq!(picture.dimensions(), (64, 64));
        picture.pixels().map(|pixel| i64::from(pixel.0[0]) - i64::from(pixel.0[2])).sum::<i64>()
    };
    assert!(warm(false) > 0 && warm(true) < 0);
}
