use super::super::super::buf::PixBuf;
use super::*;

/// Layer 1 under a folder that holds Layer 2 and Layer 3, listed as the panel lists it: folder, 3, 2, 1.
fn listed(open: bool) -> (Stack, Vec<Listed>) {
    let (mut s, mut b) = (Stack::default(), PixBuf::new(2, 2, vec![0; 16]));
    s.add(&mut b, None, None);
    s.add(&mut b, None, None);
    let picked = [s.list[1].uid, s.list[2].uid];
    s.group(&mut b, &picked);
    s.list[3].open = open;
    let shown: Vec<usize> = (0..4).rev().filter(|k| !s.folded_away(*k)).collect();
    let rows = shown.into_iter().enumerate().map(|(n, k)| {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, n as f32 * 40.0), egui::vec2(200.0, 40.0));
        Listed { k, rect, level: s.depth(k) as f32 * INDENT }
    });
    let rows = rows.collect();
    (s, rows)
}

fn at(s: &Stack, rows: &[Listed], x: f32, y: f32) -> (usize, Place) {
    let l = landing(s, rows, egui::pos2(x, y)).unwrap();
    (l.to, l.place)
}

#[test]
fn a_folder_takes_layers_in_except_at_its_edges() {
    let (s, rows) = listed(true);
    assert_eq!(at(&s, &rows, 100.0, 2.0), (3, Place::Above));
    assert_eq!(at(&s, &rows, 100.0, 20.0), (3, Place::Into));
    assert_eq!(at(&s, &rows, 100.0, 38.0), (3, Place::Into), "open: right under its row is the top of its contents");
    let (s, rows) = listed(false);
    assert_eq!(at(&s, &rows, 100.0, 20.0), (3, Place::Into));
    assert_eq!(at(&s, &rows, 100.0, 38.0), (3, Place::Below), "shut: right under its row is under the folder");
}

#[test]
fn a_layers_row_is_split_in_half_and_the_ends_of_the_list_hold_past_them() {
    let (s, rows) = listed(true);
    assert_eq!(at(&s, &rows, 100.0, 45.0), (2, Place::Above));
    assert_eq!(at(&s, &rows, 100.0, 75.0), (2, Place::Below));
    assert_eq!(at(&s, &rows, 100.0, -30.0), (3, Place::Above));
    assert_eq!(at(&s, &rows, 100.0, 900.0), (0, Place::Below));
    assert_eq!(landing(&s, &[], egui::pos2(0.0, 0.0)), None);
}

#[test]
fn moving_left_at_the_end_of_a_folder_lands_under_the_folder() {
    let (s, rows) = listed(true);
    assert_eq!(at(&s, &rows, 100.0, 115.0), (1, Place::Below), "the end of the folder's contents");
    assert_eq!(at(&s, &rows, 4.0, 115.0), (3, Place::Below), "under the folder");
    assert_eq!(at(&s, &rows, 4.0, 75.0), (2, Place::Below), "not the last one in it");
}
