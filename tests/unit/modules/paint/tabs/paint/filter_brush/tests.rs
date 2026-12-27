use super::*;

/// The brush asks for one tile at a time: every filter must make of a tile what it makes there of the whole picture,
/// or the tiles show in the stroke.
#[test]
fn a_part_of_the_picture_is_filtered_like_the_whole_of_it() {
    let (w, h) = (230usize, 200usize);
    let px: Vec<[u8; 4]> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let wave = |a: f32, b: f32| (128.0 + 120.0 * (x * a + y * b).sin()) as u8;
            [wave(0.05, 0.02), wave(0.01, 0.07), (x + y) as u8 / 2, 255]
        })
        .collect();
    for kind in 0..KINDS.len() {
        let whole = Whole { size: [w as i32, h as i32], colours: colours(kind, 0.5, &|| px.clone()) };
        let all = run(kind, 0.5, &px, w, h, [0, 0], &whole);
        let far = reach(kind, 0.5) as usize * 2;
        let (x0, y0) = (64usize.saturating_sub(far), 64usize.saturating_sub(far));
        let (x1, y1) = ((128 + far).min(w), (128 + far).min(h));
        let part: Vec<[u8; 4]> = (y0..y1).flat_map(|y| px[y * w + x0..y * w + x1].to_vec()).collect();
        let part = run(kind, 0.5, &part, x1 - x0, y1 - y0, [x0 as i32, y0 as i32], &whole);
        let worst = (64..128)
            .flat_map(|y| (64..128).map(move |x| (x, y)))
            .flat_map(|(x, y)| (0..4).map(move |k| (x, y, k)))
            .map(|(x, y, k)| all[y * w + x][k].abs_diff(part[(y - y0) * (x1 - x0) + x - x0][k]))
            .max();
        assert!(worst <= Some(2), "{:?} is {worst:?} steps off", engines::FILTER_NAMES[kind]);
    }
}
