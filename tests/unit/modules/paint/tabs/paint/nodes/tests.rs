use super::*;

fn plain(id: u32, c: [u8; 4], w: u32, h: u32) -> Pic {
    let rgba = Arc::new(c.repeat((w * h) as usize));
    Pic { id, rev: 0, name: format!("Page {id}"), w, h, dpi: 300, role: Role::Page, rgba }
}
fn job(kind: Kind, pictures: Vec<Pic>, colours: Vec<[u8; 3]>) -> Job {
    Job { node: Node::new(1, kind, [0, 0], 100), pictures, colours }
}

#[test]
fn a_palette_weighs_every_canvas_the_same() {
    let pictures = vec![plain(1, [255, 0, 0, 255], 100, 100), plain(2, [0, 0, 255, 255], 10, 10)];
    let Some(Made::Colours(c)) = job(Kind::Palette, pictures, vec![]).run() else { panic!("no colours") };
    assert_eq!(c.len(), 2, "{c:?}");
    assert!((c[0].1 - 0.5).abs() < 0.05, "{c:?}");
}

#[test]
fn a_ramp_goes_from_light_to_dark_through_its_colour() {
    let Some(Made::Ramps(r)) = job(Kind::Shades, vec![], vec![[200, 100, 50]]).run() else { panic!("no ramp") };
    assert_eq!(r[0][RAMP.len() / 2], [200, 100, 50]);
    assert!(r[0].windows(2).all(|p| light(p[0]) > light(p[1])), "{r:?}");
}

#[test]
fn canvases_with_the_same_colours_match() {
    let pictures = vec![plain(1, [200, 30, 30, 255], 20, 20), plain(2, [200, 30, 30, 255], 30, 9), plain(3, [0, 200, 220, 255], 20, 20)];
    let Some(Made::Match(m)) = job(Kind::Match, pictures, vec![]).run() else { panic!("no match") };
    assert!(m[1].close > 0.95 && m[2].close < 0.1, "{m:?}");
    assert!(job(Kind::Match, vec![plain(1, [0; 4], 4, 4)], vec![]).run().is_none(), "one canvas has nothing to match");
}

#[test]
fn recolour_keeps_the_nearest_colour_and_clear_pixels_clear() {
    let palette = [[255, 0, 0], [0, 0, 0], [255, 255, 255]];
    let mut img = Img { w: 2, h: 1, d: vec![230, 20, 10, 255, 20, 20, 20, 0] };
    recolour(&mut img, &palette, false);
    assert_eq!((&img.d[..4], img.d[7]), (&[255, 0, 0, 255][..], 0));
    img.d = vec![250, 250, 250, 255, 5, 5, 5, 255];
    recolour(&mut img, &palette, true);
    assert_eq!(img.d, [255, 255, 255, 255, 0, 0, 0, 255]);
}

#[test]
fn a_check_view_shows_its_three_tones_with_their_shares() {
    let mut d = [0, 0, 0, 255].repeat(3);
    d.extend([255; 4]);
    let Made::Picture(img, Some(shares)) = check(Img { w: 4, h: 1, d }, Look::Tones) else { panic!("no shares") };
    assert_eq!(shares, [0.75, 0.0, 0.25]);
    assert_eq!((img.d[0], img.d[12]), (TONES[0], TONES[2]));
    let two = Img { w: 2, h: 1, d: vec![1, 1, 1, 255, 2, 2, 2, 255] };
    let Made::Picture(img, None) = check(two, Look::Mirrored) else { panic!("no picture") };
    assert_eq!(img.d, [2, 2, 2, 255, 1, 1, 1, 255]);
}

#[test]
fn a_print_check_names_what_is_wrong() {
    let mut book: Vec<Pic> = (1..=6).map(|n| plain(n, [255; 4], 40, 60)).collect();
    for p in &mut book {
        let mut px = p.rgba.to_vec();
        px[0] = 0;
        p.rgba = Arc::new(px);
    }
    (book[0].role, book[5].role) = (Role::Cover, Role::BackCover);
    let bad = |book: &[Pic]| print_check(book).unwrap().into_iter().filter(|f| !f.good).map(|f| f.text).collect::<Vec<_>>();
    assert_eq!(bad(&book), [] as [&str; 0], "nothing to put right");
    book[1].dpi = 72;
    book[2] = plain(3, [255; 4], 41, 60);
    let bad = bad(&book).join("; ");
    assert!(bad.contains("72 dpi") && bad.contains("differ in size") && bad.contains("Page 3 is blank"), "{bad}");
}
