use super::*;

fn png(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    crate::imgfmt::png_tagged(w, h, px, Default::default()).unwrap()
}

fn meta() -> RefMeta {
    RefMeta { name: "sky".into(), pos: [10.0, 20.0], width: 100.0 }
}

#[test]
fn a_reference_reads_its_picture_and_keeps_the_aspect() {
    let p = Picture::read(&png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255])).unwrap();
    assert_eq!(p.height(100.0), 50.0);
}

#[test]
fn picking_reads_the_pixel_under_the_point() {
    let p = Picture::read(&png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255])).unwrap();
    assert_eq!(p.rgb_at(0.1, 0.5), Some([255, 0, 0]));
    assert_eq!(p.rgb_at(0.9, 0.5), Some([0, 0, 255]));
    assert_eq!(p.rgb_at(1.0, 1.0), Some([0, 0, 255]));
}

#[test]
fn picking_a_transparent_pixel_gives_nothing() {
    let p = Picture::read(&png(1, 1, &[9, 9, 9, 0])).unwrap();
    assert_eq!(p.rgb_at(0.5, 0.5), None);
}

#[test]
fn a_file_that_is_not_a_picture_is_kept_and_known_as_unreadable() {
    let refs = [Reference::new(vec![1, 2, 3], meta()), Reference::new(png(1, 1, &[9, 9, 9, 255]), meta())];
    read_later(refs.iter());
    let read: Vec<bool> = refs.iter().map(|r| r.picture.wait().is_some()).collect();
    assert_eq!(read, [false, true]);
    assert_eq!(*refs[0].bytes, vec![1, 2, 3]);
}
