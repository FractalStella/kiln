use super::*;
fn guides() -> Guides {
    [40.0, 80.0, 168.0, 360.0, 460.0]
}
fn page(layout: &Layout, n: usize) -> image::RgbaImage {
    let g = grid(layout.paper, layout.cell);
    let rgb = render(layout, n, "Test", &guides(), true, &Default::default());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(g.w, g.h, rgb).unwrap()).to_rgba8()
}
fn scribble(img: &mut image::RgbaImage, g: &Grid, k: usize) {
    let (x, y) = g.at(k);
    for dy in 0..g.cell / 2 {
        for dx in 0..10 {
            img.put_pixel(x + g.cell / 3 + dx, y + g.cell / 4 + dy, image::Rgba([20, 20, 30, 255]));
        }
    }
}
#[test]
fn layout_fits_the_paper() {
    for p in 0..PAPERS.len() as u8 {
        for (_, c) in BOXES {
            let g = grid(p, c);
            let (x, y) = g.at(g.per_page() - 1);
            assert!(x + g.cell <= g.w - 150 && y + g.cell <= g.h - 150 && g.per_page() >= 12);
        }
    }
}
#[test]
fn empty_page_reads_as_nothing_and_knows_its_number() {
    let list: Vec<char> = (0..150u32).filter_map(|k| char::from_u32(0x41 + k)).collect();
    let lay = paginate(&list, 0, BOXES[1].1, 5);
    assert!(lay.pages.len() >= 3);
    let old = paginate(&list[..20], 1, BOXES[2].1, 4);
    let r = read(&page(&lay, 2), &[lay.clone(), old.clone()], None, 0.55).unwrap();
    assert!(r.aligned);
    assert_eq!(r.page, 2);
    let mut p = page(&old, 0);
    let g = grid(old.paper, old.cell);
    scribble(&mut p, &g, 3);
    let r2 = read(&p, &[old, lay.clone()], None, 0.55).unwrap();
    assert_eq!(r2.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec![list[3]]);
    assert!(r.glyphs.is_empty(), "guides or labels were read as ink: {:?}", r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>());
}
#[test]
fn drawn_boxes_come_back_even_from_a_shrunk_shifted_scan() {
    let list: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect();
    let lay = paginate(&list, 0, BOXES[1].1, 0);
    let g = grid(lay.paper, lay.cell);
    let mut img = page(&lay, 0);
    scribble(&mut img, &g, 0);
    scribble(&mut img, &g, 7);
    let r = read(&img, std::slice::from_ref(&lay), None, 0.55).unwrap();
    assert_eq!(r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec!['A', 'H']);
    let m = &r.glyphs[0].1;
    assert!(m[(CELL / 2) * CELL + CELL / 3 + 8] > 200 && m[(CELL / 2) * CELL + CELL * 3 / 4] == 0);
    let small = image::imageops::resize(&img, 1240, 1754, image::imageops::FilterType::Triangle);
    let mut scan = image::RgbaImage::from_pixel(1400, 1900, image::Rgba([250, 250, 250, 255]));
    image::imageops::overlay(&mut scan, &small, 90, 60);
    let r = read(&scan, std::slice::from_ref(&lay), None, 0.55).unwrap();
    assert!(r.aligned);
    assert_eq!(r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec!['A', 'H']);
}
#[test]
fn homography_maps_the_corners() {
    let a = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [10.0, 10.0]];
    let b = [[1.0, 2.0], [21.0, 3.0], [0.0, 25.0], [24.0, 22.0]];
    let h = homography(&a, &b).unwrap();
    for k in 0..4 {
        let (x, y) = project(&h, a[k][0], a[k][1]);
        assert!((x - b[k][0]).abs() < 1e-3 && (y - b[k][1]).abs() < 1e-3);
    }
}
/// A page lies in the scanner any way up, and says itself which one it is.
#[test]
fn a_turned_page_is_read_and_one_without_its_code_is_not_guessed() {
    let list: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect();
    let lay = paginate(&list, 0, BOXES[1].1, 0);
    let mut img = page(&lay, 0);
    scribble(&mut img, &grid(lay.paper, lay.cell), 7);
    let turned = [image::imageops::rotate90(&img), image::imageops::rotate180(&img), image::imageops::rotate270(&img)];
    for (i, scan) in turned.iter().enumerate() {
        let r = read(scan, std::slice::from_ref(&lay), None, 0.55).unwrap();
        assert_eq!(r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec!['H'], "turn {i}");
    }
    let photo = image::RgbaImage::from_pixel(1240, 1754, image::Rgba([250, 250, 250, 255]));
    assert!(read(&photo, std::slice::from_ref(&lay), None, 0.55).is_err());
    assert!(!read(&photo, std::slice::from_ref(&lay), Some(0), 0.55).unwrap().aligned);
    assert!(read(&photo, std::slice::from_ref(&lay), Some(9), 0.55).is_err());
}
