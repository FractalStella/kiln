//! Tests of guides, grids and the lines of a page, of what snaps to them, and of the pressure of the pen.
use kiln_layers::Guides;
use kiln_paint::Layout;
use kiln_paint_module::aids::{Lines, page_lines};
use kiln_paint_module::pen_curve::PenCurve;

fn guides() -> Lines {
    Lines { at: Guides { upright: vec![20.0, 60.0], level: vec![30.0] }, grid: None, reach: 4.0 }
}

#[test]
fn a_shape_between_two_guides_has_exactly_the_pixels_between_them() {
    let lines = guides();
    let begin = lines.end((18.0, 33.0), None);
    assert_eq!((begin.at, begin.pixel), ((20.0, 30.0), [20, 30]));
    let end = lines.end((62.0, 50.5), Some(begin.pixel));
    assert_eq!((end.at, end.pixel), ((60.0, 50.5), [59, 50]), "each way on its own");
    // Drawn from right to left, both are whole as well.
    let right = lines.end((61.0, 50.0), None);
    assert_eq!(lines.end((21.0, 33.0), Some(right.pixel)).pixel, [20, 30]);
}

#[test]
fn nothing_snaps_from_far_or_without_lines() {
    assert_eq!(guides().end((25.5, 40.2), None).at, (25.5, 40.2));
    let none = Lines::default().end((20.0, 30.9), None);
    assert_eq!((none.at, none.pixel), ((20.0, 30.9), [20, 30]));
}

#[test]
fn the_nearest_of_guide_and_grid_wins() {
    let both = Lines { grid: Some(16), ..guides() };
    assert_eq!(both.end((17.5, 0.0), None).at.0, 16.0);
    assert_eq!(both.end((18.5, 0.0), None).at.0, 20.0);
    assert_eq!(both.end((-15.0, 100.0), None).at, (-16.0, 96.0), "the grid goes on outside");
}

#[test]
fn a_page_has_its_lines_where_they_fit() {
    let layout = Layout { bleed_mm: 3.0, margin_mm: 5.0, ..Layout::default() };
    // 3 mm are 35 pixels at 300 dots per inch, and 5 are 59.
    let [cut, safe] = page_lines([1000, 2000], 300, &layout).map(Option::unwrap);
    assert_eq!((cut.min.x, cut.max.y, safe.min.y, safe.max.x), (35.0, 1965.0, 94.0, 906.0));
    assert_eq!(page_lines([100, 2000], 300, &layout).map(|lines| lines.is_some()), [true, false]);
    assert_eq!(page_lines([50, 50], 300, &layout), [None, None]);
}

#[test]
fn the_curve_of_the_pen_keeps_its_ends() {
    let usual = PenCurve::default();
    assert!([0.0, 0.3, 1.0].iter().all(|pressure| usual.shape(*pressure) == *pressure));
    assert_eq!(PenCurve { counts: false, ..usual }.shape(0.1), 1.0);
    let weak = PenCurve { lightest: 0.1, full: 0.6, bend: 2.0, ..usual };
    assert_eq!((weak.shape(0.05), weak.shape(0.9)), (0.0, 1.0));
    assert!((weak.shape(0.35) - 0.25).abs() < 1e-5);
    // Ends that lie on each other, as a damaged file can have, still give a number.
    let none = PenCurve { lightest: 0.5, full: 0.5, bend: 0.0, ..usual };
    assert!([0.0, 0.5, 1.0].iter().all(|pressure| (0.0..=1.0).contains(&none.shape(*pressure))));
}

#[test]
fn a_test_stroke_fits_the_curve_to_the_hand() {
    assert_eq!(PenCurve::fitting(&[0.5; 5]), None, "too few to say anything");
    assert_eq!(PenCurve::fitting(&[0.0; 50]), None, "a mouse");
    let readings: Vec<f32> = (0..100).map(|n| 0.1 + 0.5 * n as f32 / 99.0).collect();
    let fitted = PenCurve::fitting(&readings).unwrap();
    assert!((fitted.lightest - 0.1).abs() < 0.01 && (fitted.full - 0.585).abs() < 0.02, "{fitted:?}");
    assert!((fitted.shape(0.35) - 0.5).abs() < 0.03, "the middle press comes out at half");
}
