use super::*;

/// A picture from rows of letters: a dot is clear, any other letter a colour of its own.
fn drawn(rows: &[&str]) -> Img {
    let px = |c: u8| if c == b'.' { [0; 4] } else { [c, c, c, 255] };
    Img { w: rows[0].len() as i32, h: rows.len() as i32, d: rows.iter().flat_map(|r| r.bytes().flat_map(px)).collect() }
}
fn read(img: &Img) -> Vec<String> {
    let one = |p: &[u8]| if p[3] == 0 { '.' } else { p[0] as char };
    img.d.chunks_exact(img.w as usize * 4).map(|r| r.chunks_exact(4).map(one).collect()).collect()
}

#[test]
fn every_pattern_fills_its_size_and_is_the_same_each_time() {
    for p in PATTERNS {
        let a = generate(p, (90, 60), 24.0, 3);
        assert_eq!((a.w, a.h, a.d.len()), (90, 60, 90 * 60 * 4), "{p:?}");
        assert_eq!(a.d, generate(p, (90, 60), 24.0, 3).d, "{p:?}");
        assert_ne!(a.d, generate(p, (90, 60), 24.0, 4).d, "{p:?} with another seed");
        let of = |k: usize| a.d.chunks_exact(4).map(move |q| q[k]);
        let shown = if matches!(p, Pattern::SpeedLines | Pattern::FocusLines) { 3 } else { 0 };
        let (least, most) = (of(shown).min().unwrap(), of(shown).max().unwrap());
        assert!(most - least > 30, "{p:?} is flat: {least} to {most}");
    }
}

#[test]
fn paper_goes_and_lines_stay() {
    let d = [[250, 248, 240, 255], [20, 20, 25, 255], [140, 190, 240, 255], [0, 0, 0, 0]].concat();
    let mut img = Img { w: 4, h: 1, d: d.clone() };
    clean_lines(&mut img, 0.85, true);
    let alpha: Vec<u8> = img.d.chunks_exact(4).map(|p| p[3]).collect();
    assert_eq!(alpha, [0, 255, 0, 0], "paper, ink, blue pencil, nothing");
    let mut kept = Img { w: 4, h: 1, d };
    clean_lines(&mut kept, 0.85, false);
    assert!(kept.d[11] > 0 && kept.d[10] > kept.d[8], "the pencil stays blue");
}

#[test]
fn a_picture_is_bent_by_the_red_and_green_of_another() {
    let mut img = Img { w: 8, h: 1, d: vec![255; 32] };
    (0..8).for_each(|x| img.d[x * 4] = x as u8 * 30);
    let grey = Img { w: 1, h: 1, d: vec![128, 128, 128, 255] };
    assert!(bend(&img, &grey, 2.0).d.iter().zip(&img.d).all(|(a, b)| a.abs_diff(*b) <= 3), "middle grey moves nothing");
    let right = Img { w: 1, h: 1, d: vec![255, 128, 0, 255] };
    let out = bend(&img, &right, 2.0);
    assert!(out.d[4 * 2].abs_diff(4 * 30) <= 1, "read from two pixels to the right: {}", out.d[8]);
}

#[test]
fn stray_pixels_go_and_dither_stays() {
    let mut img = drawn(&["aaaaaa", "aabaaa", "aaaaaa", "ababab", "bababa", "ababab"]);
    tidy_pixels(&mut img, true, false);
    assert_eq!(read(&img), ["aaaaaa", "aaaaaa", "aaaaaa", "ababab", "bababa", "ababab"]);
}

#[test]
fn double_corners_go_and_filled_shapes_keep_theirs() {
    let mut img = drawn(&["x.....", "xx....", ".xx...", "..xxxx", "......"]);
    tidy_pixels(&mut img, false, true);
    let left = read(&img).concat().matches('x').count();
    assert!(left <= 7, "{:?}", read(&img));
    let mut full = drawn(&["......", ".xxxx.", ".xxxx.", ".xxxx.", "......"]);
    let was = full.d.clone();
    tidy_pixels(&mut full, false, true);
    assert_eq!(full.d, was);
}
