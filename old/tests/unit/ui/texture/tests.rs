use super::*;
#[test]
fn only_a_picture_too_big_for_the_card_is_shrunk() {
    let strip = [7u8, 8, 9, 255].repeat(100 * 10);
    assert!(shrunk([100, 10], &strip, 100).is_none());
    let (size, px) = shrunk([100, 10], &strip, 50).unwrap();
    assert_eq!((size, px.len(), px[..4].to_vec()), ([50, 5], 50 * 5 * 4, vec![7, 8, 9, 255]));
    let (size, _) = shrunk([1000, 1], &[0; 4000], 100).unwrap();
    assert_eq!(size, [100, 1]);
}
