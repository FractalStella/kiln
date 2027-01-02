//! Tests of small pictures.
use kiln_pictures::small::small;

const RED: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0, 0, 255, 0];

#[test]
fn a_small_one_stays_as_it_is() {
    assert_eq!(small([2, 1], &[RED, CLEAR], 2), ([2, 1], vec![RED, CLEAR]));
    assert_eq!(small([0, 0], &[], 8), ([0, 0], vec![]));
}

#[test]
fn a_large_one_keeps_its_shape() {
    for (size, wanted) in [([1000, 500], [64, 32]), ([500, 1000], [32, 64]), ([8192, 1], [64, 1]), ([65, 64], [64, 64])] {
        let (got, pixels) = small(size, &vec![RED; (size[0] * size[1]) as usize], 64);
        assert_eq!(got, wanted, "{size:?}");
        assert!(pixels.len() == (wanted[0] * wanted[1]) as usize && pixels.iter().all(|pixel| *pixel == RED));
    }
}

#[test]
fn what_is_see_through_gives_no_colour() {
    let (_, pixels) = small([4, 2], &[RED, CLEAR, CLEAR, CLEAR, CLEAR, CLEAR, CLEAR, CLEAR], 2);
    assert_eq!(pixels, [[255, 0, 0, 64], [0; 4]]);
}
