use super::*;

const SIDE: i32 = 21;

/// A mask that is full in the square from `from` to `to`.
fn square(from: i32, to: i32) -> Mask {
    let on = |i: i32| (from..to).contains(&(i % SIDE)) && (from..to).contains(&(i / SIDE));
    Mask { w: SIDE, h: SIDE, d: Arc::new((0..SIDE * SIDE).map(|i| if on(i) { 255 } else { 0 }).collect()) }
}
fn at(m: &Mask, x: i32, y: i32) -> u8 {
    m.d[(y * SIDE + x) as usize]
}
fn sum(m: &Mask) -> usize {
    m.d.iter().filter(|v| **v >= HALF).count()
}

#[test]
fn a_colour_is_found_within_reach_and_never_where_nothing_is() {
    let img = Img { w: 3, h: 1, d: vec![200, 40, 40, 255, 40, 40, 200, 255, 200, 40, 40, 0] };
    assert_eq!(*of_colour(&img, [200, 40, 40], 0.05, 0.0).d, [255, 0, 0]);
    assert_eq!(*of_colour(&img, [200, 40, 40], 1.0, 0.0).d, [255, 255, 0]);
}

#[test]
fn the_three_parts_of_the_light_cover_a_picture_once() {
    let d = (0..=255u8).flat_map(|v| [v, v, v, 255]).collect();
    let parts = of_light(&Img { w: 256, h: 1, d }, [0.33, 0.66], 0.2);
    for i in 0..256 {
        let all: i32 = parts.iter().map(|m| i32::from(m.d[i])).sum();
        assert!((254..=256).contains(&all), "{all} at {i}");
    }
    assert_eq!([parts[0].d[0], parts[1].d[127], parts[2].d[255]], [255; 3]);
}

#[test]
fn a_fade_goes_down_from_the_inner_shape_to_the_outer_edge() {
    let m = square(9, 12).faded_to(&square(1, 20), false);
    let row: Vec<u8> = (10..SIDE).map(|x| at(&m, x, 10)).collect();
    assert_eq!((row[0], row[10]), (255, 0));
    assert!(row.windows(2).all(|p| p[0] >= p[1]) && row[5] > 60 && row[5] < 200, "{row:?}");
    let nothing = square(0, 0).faded_to(&square(1, 20), true);
    assert_eq!(sum(&nothing), 0, "no inner shape, nothing to fade from");
}

#[test]
fn a_fade_without_an_outer_edge_covers_all() {
    let of = |f: &dyn Fn(i32) -> u8| Mask { w: 16, h: 16, d: Arc::new((0..256).map(f).collect()) };
    let inner = of(&|i| if i % 16 < 4 { 255 } else { 0 });
    let out = inner.faded_to(&of(&|_| 255), false);
    assert!(out.d.iter().all(|v| *v > 250), "{:?}", &out.d[..16]);
}
