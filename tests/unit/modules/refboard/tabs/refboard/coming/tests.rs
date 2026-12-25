use super::*;

pub(in super::super) fn picture(w: u32, h: u32) -> New {
    let png = crate::imgfmt::png(w, h, &vec![200; (w * h * 4) as usize], image::ExtendedColorType::Rgba8).unwrap();
    New::read(png, "red.png".into(), "red.png".into()).unwrap()
}

fn wait(b: &mut RefBoard) {
    let start = std::time::Instant::now();
    while !b.coming.is_empty() {
        assert!(start.elapsed().as_secs() < 20, "the file was never read");
        std::thread::sleep(std::time::Duration::from_millis(2));
        b.receive();
    }
}

#[test]
fn a_file_keeps_its_name_and_its_own_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("harbour.jpg");
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpg).encode_image(&image::RgbImage::new(6, 4)).unwrap();
    std::fs::write(&file, &jpg).unwrap();
    std::fs::write(dir.path().join("no.png"), b"not a picture").unwrap();
    let mut b = RefBoard::fresh();
    b.add_files(vec![file, dir.path().join("no.png"), dir.path().join("gone.png")], Some(pos2(50.0, 60.0)));
    wait(&mut b);
    assert_eq!(b.doc.items.len(), 1);
    let it = &b.doc.items[0];
    assert_eq!((it.name.as_str(), it.source.as_str()), ("harbour.jpg", "harbour.jpg"));
    assert_eq!((it.w, it.h, it.rect().center()), (6, 4, pos2(50.0, 60.0)));
    let kept = it.file.as_ref().unwrap();
    assert_eq!((kept.kind(), kept.bytes()), ("JPEG", &jpg[..]));
}

#[test]
fn several_pictures_do_not_lie_on_each_other() {
    let mut b = RefBoard::fresh();
    b.place((1..6).map(|n| picture(n * 10, 20)).collect(), Some(pos2(0.0, 0.0)));
    for (k, i) in b.doc.items.iter().enumerate() {
        assert!(b.doc.items[k + 1..].iter().all(|o| !o.rect().intersects(i.rect())));
    }
}

#[test]
fn a_link_is_remembered_without_what_can_hold_a_sign_in() {
    assert_eq!(origin_of_link("https://me:pw@example.com/a/b.png?token=1#x"), "https://example.com/a/b.png");
    assert_eq!(origin_of_link("https://example.com?token=1"), "https://example.com");
}

/// A save made from another tab must have the picture, and must know that the board changed.
#[test]
fn a_picture_that_arrives_while_another_tab_shows_is_on_the_board() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("late.png");
    std::fs::write(&file, crate::imgfmt::png(2, 2, &[200; 16], image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    let mut b = RefBoard::fresh();
    b.add_files(vec![file], None);
    let (before, ctx, start) = (b.rev, egui::Context::default(), std::time::Instant::now());
    while !b.coming.is_empty() {
        assert!(start.elapsed().as_secs() < 20, "the file was never read");
        std::thread::sleep(std::time::Duration::from_millis(2));
        crate::modules::Tab::while_hidden(&mut b, &ctx);
    }
    assert_eq!((b.doc.items.len(), b.rev), (1, before + 1));
}
