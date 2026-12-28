use kiln_pictures::svg::rasterize;

#[test]
fn shapes_are_drawn_as_big_as_fits() {
    let shapes = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 10'>\
        <rect width='10' height='10' fill='#ff0000'/><circle cx='15' cy='5' r='4' fill='blue' opacity='0.5'/></svg>";
    let drawn = rasterize(shapes, 100, 100).unwrap();
    assert_eq!(drawn.dimensions(), (100, 50), "it keeps its proportions");
    assert_eq!(drawn.get_pixel(20, 25).0, [255, 0, 0, 255]);
    let [r, g, b, opacity] = drawn.get_pixel(75, 25).0;
    assert_eq!([r, g, b], [0, 0, 255], "half see-through, and still as blue");
    assert!((127..=128).contains(&opacity));
    assert_eq!(drawn.get_pixel(98, 1).0[3], 0);
    assert_eq!(rasterize(shapes, 1, 1).unwrap().dimensions(), (1, 1));
}

#[test]
fn groups_curves_and_missing_names_work() {
    let drawing = "<svg width='40' height='40'><g transform='translate(10 10)' fill='green'><path d='M0 0 H20 V20 H0 Z'/></g>\
        <path d='M30 5 a5 5 0 1 0 0.1 0z' fill='red'/></svg>";
    let drawn = rasterize(drawing, 80, 80).unwrap();
    assert_eq!(drawn.get_pixel(40, 40).0, [0, 128, 0, 255]);
    assert_eq!(drawn.get_pixel(60, 14).0, [255, 0, 0, 255]);
}

#[test]
fn what_is_not_an_svg_gives_nothing() {
    for wrong in ["", "hello", "<html></html>", "<svg"] {
        assert!(rasterize(wrong, 10, 10).is_none(), "{wrong}");
    }
}
