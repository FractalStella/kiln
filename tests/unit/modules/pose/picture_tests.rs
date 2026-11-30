use super::*;
#[test]
fn a_scene_renders_to_a_png_of_the_asked_size() {
    let doc = Doc::default();
    let png = actions::picture(&doc.scenes.first().cloned().unwrap_or_else(|| Scene::new(0)), &[], 64, 48).unwrap();
    let img = image::load_from_memory(&png).unwrap();
    assert_eq!((img.width(), img.height()), (64, 48));
}
