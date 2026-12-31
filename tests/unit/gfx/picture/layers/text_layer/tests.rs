use super::super::{Edit, LayerKind};
use super::*;

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn layer(words: &str) -> TextLayer {
    let mut b = Block::new([4.0, 6.0], Look { size: 26.0, ink: BLACK, ..Look::default() });
    b.rewrite(words);
    Lettering::of(b)
}

/// The pixels of a `w` by `h` layer that holds `t`.
fn paint(t: &TextLayer, w: i32, h: i32) -> Vec<u8> {
    let all = Area { x: 0, y: 0, w, h };
    draw::picture(t, all, all)
}

#[test]
fn new_text_starts_readable_on_any_canvas() {
    assert_eq!(default_size(1000, 1000), 50.0);
    assert_eq!(default_size(4000, 2000), 100.0);
    assert_eq!(default_size(64, 64), 10.0);
}

#[test]
fn settings_survive_saving() {
    let mut t = layer("one\ntwo");
    t.blocks[0].align = Align::Right;
    t.sheet = Some(crate::gfx::lettering::panels::Sheet::sized(100.0, 100.0));
    assert_eq!(from_json(&json(&t)), Some(t));
}

#[test]
fn a_layer_of_an_older_kiln_opens_where_it_was() {
    let v =
        serde_json::json!({ "words": "Hi\nthere", "font": 4, "size": 32, "align": 0, "gap": 130, "ink": [1, 2, 3, 255], "x": -5, "y": 7 });
    let t = from_json(&v).unwrap();
    let b = &t.blocks[0];
    assert_eq!((b.words.as_str(), b.look().font.as_str(), b.look().ink), ("Hi\nthere", "kiln/JetBrains Mono", [1, 2, 3, 255]));
    assert_eq!((b.at, b.gap), ([-5.0, 7.0], 130.0));
    assert!(b.size() < 32.0, "its size was the height of a line");
}

#[test]
fn bad_saved_settings_are_refused() {
    let v = serde_json::json!({ "words": "Hi", "font": 99, "size": 32, "align": 0, "gap": 130, "ink": [1, 2, 3, 255], "x": 0, "y": 0 });
    assert!(from_json(&v).is_none());
    assert!(from_json(&serde_json::Value::Null).is_none());
}

#[test]
fn a_picture_of_words_is_as_big_as_they_are() {
    let b = &layer("Hi").blocks[0];
    let img = image(b, false).unwrap();
    assert!(img.w > 5 && img.w < 60 && img.h > 5 && img.h < 40, "{} {}", img.w, img.h);
    assert!(img.d.chunks(4).all(|p| p[3] == 0 || p[3] == 255));
    assert!(image(&layer(" ").blocks[0], true).is_none());
}

#[test]
fn an_edit_keeps_only_the_tiles_it_changes() {
    let (mut stack, mut live) = Stack::with_background(2000, 2000, vec![0; 2000 * 2000 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    let before = live.undo_len();
    stack.retext(&mut live, layer("Ho"), true);
    stack.retext(&mut live, layer("How are you?"), false);
    assert_eq!(live.undo_len(), before + 1);
    assert!(stack.undo(&mut live));
    assert!(live.px == paint(&layer("Hi"), 2000, 2000));
}

#[test]
fn a_text_layer_refuses_paint_until_rasterized() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    assert_eq!(stack.list[stack.active].kind(), LayerKind::Text);
    assert!(stack.why_not(Edit::Paint).is_some_and(|why| why.contains("text layer")));
    assert_eq!(stack.list[stack.active].name, "Hi");
    stack.rasterize();
    assert_eq!(stack.why_not(Edit::Paint), None);
}

#[test]
fn retext_makes_the_pixels_again() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer(""));
    assert!(live.px.iter().all(|b| *b == 0));
    stack.retext(&mut live, layer("Hi"), true);
    assert!(live.px.chunks(4).any(|c| c[3] > 0));
    stack.retext(&mut live, layer(""), false);
    assert!(live.px.iter().all(|b| *b == 0));
}

#[test]
fn locked_pixels_keep_the_words() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    let k = stack.active;
    stack.list[k].lock_pixels = true;
    let before = live.px.clone();
    stack.retext(&mut live, layer("Changed"), true);
    assert_eq!(stack.list[k].text.as_ref().map(|t| t.blocks[0].words.as_str()), Some("Hi"));
    assert_eq!(live.px, before);
}

#[test]
fn undo_brings_back_the_text_with_its_pixels() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    stack.retext(&mut live, layer("Hello"), true);
    stack.retext(&mut live, layer("Hello!"), false);
    let after = live.px.clone();
    assert!(stack.undo(&mut live));
    assert_eq!(stack.list[stack.active].text.as_ref().map(|t| t.blocks[0].words.as_str()), Some("Hi"));
    assert_eq!(live.px, paint(&layer("Hi"), 64, 64));
    assert!(stack.redo(&mut live));
    assert_eq!(stack.list[stack.active].text.as_ref().map(|t| t.blocks[0].words.as_str()), Some("Hello!"));
    assert_eq!(live.px, after);
}

/// A change of a text layer after another step (it was picked in the Layers panel, or the last edit was undone) can be
/// undone, even when the caller takes it for part of an edit under way.
#[test]
fn a_change_with_no_edit_of_its_own_to_join_is_a_step() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    stack.retext(&mut live, layer("Hello"), false);
    let words = |s: &Stack| s.list[s.active].text.as_ref().map(|t| t.blocks[0].words.clone());
    assert!(stack.undo(&mut live));
    assert_eq!(words(&stack).as_deref(), Some("Hi"));
    stack.retext(&mut live, layer("Ho"), false);
    assert!(stack.undo(&mut live));
    assert_eq!(words(&stack).as_deref(), Some("Hi"));
}

#[test]
fn undo_of_rasterize_brings_the_text_back() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    stack.track(true);
    stack.rasterize();
    stack.track(true);
    assert!(stack.list[stack.active].text.is_none());
    assert!(stack.undo(&mut live));
    assert!(stack.list[stack.active].text.is_some());
}

#[test]
fn typing_after_the_first_key_matches_a_full_redraw() {
    let (mut stack, mut live) = Stack::with_background(200, 120, vec![255; 200 * 120 * 4]);
    stack.add_text(&mut live, layer(""));
    stack.retext(&mut live, layer("H"), true);
    stack.retext(&mut live, layer("Hello\nthere"), false);
    let want = paint(&layer("Hello\nthere"), 200, 120);
    assert_eq!(stack.list[stack.active].text.as_ref().map(|t| t.blocks[0].words.as_str()), Some("Hello\nthere"));
    assert_eq!(live.px, want);
    stack.retext(&mut live, layer("Hi"), false);
    assert_eq!(live.px, paint(&layer("Hi"), 200, 120));
}

/// A flip turns the pixels and not the settings, so the next edit leaves nothing of the flipped words behind, also after
/// an undo.
#[test]
fn an_edit_after_a_flip_leaves_no_ghost() {
    use super::super::super::ops;
    use super::super::rulers::Remap;
    let (mut stack, mut live) = Stack::with_background(200, 60, vec![255; 200 * 60 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    stack.reshape(&mut live, ("mirror", "Flip vertical"), Remap::flip_v(60), ops::flip_v);
    let want = paint(&layer("Ho"), 200, 60);
    stack.retext(&mut live, layer("Ho"), true);
    assert_eq!(live.px, want);
    assert!(stack.undo(&mut live));
    stack.retext(&mut live, layer("Ho"), true);
    assert_eq!(live.px, want);
}
