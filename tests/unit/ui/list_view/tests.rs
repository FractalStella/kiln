use super::*;

#[test]
fn tiles_drop_a_column_before_a_tile_gets_narrower_than_its_minimum() {
    let gap = 8.0;
    let wide = cells(ListMode::Tiles, 3.0 * TILE_MIN_W + 2.0 * gap, gap);
    assert_eq!(wide.cols, 3);
    let narrow = cells(ListMode::Tiles, 3.0 * TILE_MIN_W + 2.0 * gap - 1.0, gap);
    assert_eq!(narrow.cols, 2);
    assert!(narrow.cell.x >= TILE_MIN_W);
    // A dock narrower than one tile still gets one column, as wide as the dock.
    let tiny = cells(ListMode::Tiles, 50.0, gap);
    assert_eq!((tiny.cols, tiny.cell.x), (1, 50.0));
}

#[test]
fn rows_fill_the_width_and_names_are_the_shortest() {
    let names = cells(ListMode::Names, 300.0, 8.0);
    let strokes = cells(ListMode::Strokes, 300.0, 8.0);
    assert_eq!((names.cols, strokes.cols), (1, 1));
    assert_eq!((names.cell.x, strokes.cell.x), (300.0, 300.0));
    assert!(names.cell.y < strokes.cell.y);
}

#[test]
fn only_names_draws_no_preview_and_the_name_stops_before_the_trailing_icon() {
    for m in ListMode::ALL {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), cells(m, 300.0, 8.0).cell);
        let at = parts(m, rect);
        assert_eq!(at.preview.is_some(), m.previews());
        assert_eq!(m.preview().is_some(), m.previews());
        assert!(at.name_at.x < at.trailing.x);
        if let Some(w) = at.preview {
            assert!(rect.contains_rect(w), "{m:?} preview leaves its cell");
        }
    }
}

#[test]
fn a_preview_shrinks_to_fit_its_well_keeping_its_shape_and_never_grows() {
    assert_eq!(fitted(vec2(200.0, 100.0), vec2(100.0, 100.0)), vec2(100.0, 50.0));
    assert_eq!(fitted(vec2(100.0, 200.0), vec2(100.0, 100.0)), vec2(50.0, 100.0));
    assert_eq!(fitted(vec2(40.0, 20.0), vec2(100.0, 100.0)), vec2(40.0, 20.0));
}
