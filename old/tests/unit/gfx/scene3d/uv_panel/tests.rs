use super::*;

const BOX: ([f32; 2], [f32; 2]) = ([0.2, 0.2], [0.6, 0.4]);

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
}

#[test]
fn the_selection_turns_about_its_middle() {
    assert!(near(turned([0.6, 0.3], Turn::Quarter, BOX), [0.4, 0.5]));
    assert!(near(turned([0.2, 0.2], Turn::FlipAcross, BOX), [0.6, 0.2]));
    assert!(near(turned([0.2, 0.2], Turn::FlipDown, BOX), [0.2, 0.4]));
    let there = turned([0.2, 0.2], Turn::Bigger, BOX);
    assert!(near(turned(there, Turn::Smaller, BOX), [0.2, 0.2]));
    assert!(near(turned(BOX.0, Turn::Fit, BOX), [0.0, 0.0]) && near(turned(BOX.1, Turn::Fit, BOX), [1.0, 0.5]));
}

#[test]
fn the_view_fits_faces_that_run_past_the_texture() {
    let mut m = emesh::make_box(1.0, 1.0, 1.0);
    let faces: Vec<usize> = (0..m.faces.len()).collect();
    uv_editor::unwrap_grid(&mut m, &faces, 0.0);
    let texture = Rect::from_min_size(Pos2::ZERO, vec2(64.0, 32.0));
    assert_eq!(whole_layout(&m, &faces, (64, 32)), texture);
    m.faces[0].uv[0] = [2.0, -1.0];
    assert_eq!(whole_layout(&m, &faces, (64, 32)), Rect::from_min_max(Pos2::ZERO, pos2(128.0, 64.0)));
}
