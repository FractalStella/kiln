use super::*;

#[test]
fn an_opaque_frame_drops_its_alpha() {
    let mut rgba: Vec<u8> = vec![10, 20, 30, 0, 40, 50, 60, 128];
    prepare(&mut rgba, true);
    assert_eq!(rgba, vec![10, 20, 30, 255, 40, 50, 60, 255]);
}

#[test]
fn a_see_through_frame_is_premultiplied_like_egui() {
    let mut rgba: Vec<u8> = vec![200, 100, 50, 128, 9, 9, 9, 255, 77, 77, 77, 0];
    prepare(&mut rgba, false);
    let egui_made = eframe::egui::Color32::from_rgba_unmultiplied(200, 100, 50, 128).to_array();
    assert_eq!(&rgba[..4], &egui_made);
    assert_eq!(&rgba[4..], &[9, 9, 9, 255, 0, 0, 0, 0]);
}
