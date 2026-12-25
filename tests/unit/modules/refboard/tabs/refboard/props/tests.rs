use super::*;

#[test]
fn the_palette_keeps_the_newest_colours_once_each() {
    let mut picks: Vec<[u8; 3]> = (0..PICKS as u8).map(|k| [k, 0, 0]).collect();
    keep_colours(&mut picks, &[[0, 0, 0], [200, 0, 0]]);
    assert_eq!(picks.len(), PICKS);
    assert_eq!(picks[PICKS - 2..], [[0, 0, 0], [200, 0, 0]]);
    assert_eq!(picks[0], [2, 0, 0]);
}
