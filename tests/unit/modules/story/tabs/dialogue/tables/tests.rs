use super::*;

#[test]
fn the_cells_fill_the_row_beside_the_bin() {
    let room = 328.0;
    let w = cells(room, [0.0, TYPE_W, 0.0]);
    assert_eq!(w[1], TYPE_W);
    assert_eq!(w[0], w[2]);
    assert_eq!(w.iter().sum::<f32>() + 3.0 * size::GAP_S + size::ICON_BUTTON, room);
    assert!(cells(10.0, [0.0, 0.0]).iter().all(|w| *w == LEAST_CELL), "never a negative width");
}

#[test]
fn names_can_stand_in_code() {
    assert_eq!(identifier("my gold-2"), "my_gold_2");
    assert_eq!(arguments(" sound, volume ,"), ["sound", "volume"]);
}
