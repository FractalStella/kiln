use super::*;

#[test]
fn fitting_keeps_the_shape() {
    assert_eq!(fit_size(400, 200, 100, 100, true), (100, 50), "shrinks a wide picture by its long side");
    assert_eq!(fit_size(10, 20, 100, 100, true), (50, 100), "grows a small one to fill the canvas");
    assert_eq!(fit_size(10, 20, 100, 100, false), (10, 20), "without grow a small one stays");
    assert_eq!(fit_size(16000, 4000, 8192, 8192, false), (8192, 2048), "too big for a canvas: both sides shrink together");
    assert_eq!(fit_size(1000, 1, 10, 10, true), (10, 1), "never below one pixel");
}

#[test]
fn a_picture_fitted_into_a_canvas_is_centred_on_a_clear_layer_of_its_size() {
    let img = Img { w: 2, h: 1, d: [255, 0, 0, 255].repeat(2) };
    let out = fit_into(&img, 4, 4, false);
    assert_eq!((out.w, out.h), (4, 4), "the layer is the canvas's size");
    let at = |x: i32, y: i32| out.d[((y * 4 + x) * 4) as usize..][..4].to_vec();
    assert_eq!(at(0, 0), vec![0, 0, 0, 0], "above the picture stays clear");
    assert_eq!(at(0, 1), vec![255, 0, 0, 255], "the 2 x 1 picture fills the width at 4 x 2, centred");
    assert_eq!(at(3, 2), vec![255, 0, 0, 255]);
    assert_eq!(at(3, 3), vec![0, 0, 0, 0], "below it too");
    let smooth = fit_into(&img, 4, 4, true);
    assert_eq!((smooth.w, smooth.h), (4, 4));
}

#[test]
fn resize_keeps_the_shape_from_the_side_that_changed() {
    let was = (200, 100);
    assert_eq!(same_shape(was, was, (100, 100), 8192), (100, 50));
    assert_eq!(same_shape(was, was, (200, 25), 8192), (50, 25));
    assert_eq!(same_shape(was, (80, 30), (80, 30), 8192), (80, 30), "nothing typed, nothing changes");
    assert_eq!(same_shape(was, was, (200, 6000), 8192), (8192, 4096), "the other side stops at the limit and the shape stays");
}
