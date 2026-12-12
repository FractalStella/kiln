use super::*;

fn png(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    crate::imgfmt::png_tagged(w, h, px, Default::default()).unwrap()
}

fn meta() -> RefMeta {
    RefMeta { name: "sky".into(), pos: [10.0, 20.0], width: 100.0 }
}

#[test]
fn a_reference_reads_its_picture_and_keeps_the_aspect() {
    let r = Reference::new(png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]), meta()).unwrap();
    assert_eq!(r.height(), 50.0);
}

#[test]
fn picking_reads_the_pixel_under_the_point() {
    let r = Reference::new(png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]), meta()).unwrap();
    assert_eq!(r.rgb_at(0.1, 0.5), Some([255, 0, 0]));
    assert_eq!(r.rgb_at(0.9, 0.5), Some([0, 0, 255]));
    assert_eq!(r.rgb_at(1.0, 1.0), Some([0, 0, 255]));
}

#[test]
fn picking_a_transparent_pixel_gives_nothing() {
    let r = Reference::new(png(1, 1, &[9, 9, 9, 0]), meta()).unwrap();
    assert_eq!(r.rgb_at(0.5, 0.5), None);
}

#[test]
fn bytes_that_are_not_a_picture_are_refused() {
    assert!(Reference::new(vec![1, 2, 3], meta()).is_none());
}
