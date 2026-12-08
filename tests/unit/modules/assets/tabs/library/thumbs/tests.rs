use super::*;
#[test]
fn box_scale_averages() {
    let mut src = vec![0u8; 4 * 4 * 4];
    for p in src.chunks_mut(4) {
        p.copy_from_slice(&[200, 100, 0, 255]);
    }
    let o = box_scale(&src, 4, 4, 2, 2);
    assert_eq!(&o[0..4], &[200, 100, 0, 255]);
    let o = box_scale(&src, 4, 4, 8, 8);
    assert_eq!(o.len(), 8 * 8 * 4);
    assert_eq!(&o[0..4], &[200, 100, 0, 255]);
}
#[test]
fn box_scale_transparent_is_clear() {
    let o = box_scale(&vec![0u8; 64], 4, 4, 2, 2);
    assert!(o.iter().all(|v| *v == 0));
}
#[test]
fn thumb_is_cell_sized_and_opaque() {
    let t = thumb_tex(&vec![255u8; 300 * 100 * 4], 300, 100);
    assert_eq!(t.len(), (CELL * CELL * 4) as usize);
    assert!(t.chunks(4).all(|p| p[3] == 255));
    assert_eq!(&t[0..3], &[43, 37, 29]);
    let c = ((64 * CELL + 64) * 4) as usize;
    assert_eq!(&t[c..c + 3], &[255, 255, 255]);
}
#[test]
fn model_thumb_draws_something() {
    let m = Arc::new(crate::gfx::scene3d::emesh::make_box(1.0, 1.0, 1.0));
    let t = thumb_model(&[(m, Mat4::IDENTITY)]);
    let bg = [38u8, 32, 26];
    assert!(t.chunks(4).filter(|p| p[..3] != bg).count() > 500);
}
#[test]
fn slot_uv_inside_page() {
    let r = Atlas::uv(SLOTS - 1);
    assert!(r.max.x <= 1.0 && r.max.y <= 1.0 && r.min.x > 0.9);
}
