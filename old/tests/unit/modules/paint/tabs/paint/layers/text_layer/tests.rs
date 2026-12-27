use super::super::{Edit, LayerKind};
use super::*;

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn layer(words: &str) -> TextLayer {
    let mut t = TextLayer::new(4, 6, 32, BLACK);
    t.words = words.to_string();
    t
}

#[test]
fn new_text_starts_readable_on_any_canvas() {
    assert_eq!(default_size(1024, 1024), 64);
    assert_eq!(default_size(4096, 2048), 128);
    assert_eq!(default_size(64, 64), 12);
    assert_eq!(default_size(100000, 100000), 512);
}

#[test]
fn lines_sit_by_alignment() {
    assert_eq!(line_x(100.0, 40.0, Align::Left), 0.0);
    assert_eq!(line_x(100.0, 40.0, Align::Centre), 30.0);
    assert_eq!(line_x(100.0, 40.0, Align::Right), 60.0);
    assert_eq!(line_x(100.0, 120.0, Align::Right), 0.0);
}

#[test]
fn more_lines_make_a_taller_box() {
    let one = measure(&layer("Hi"));
    let two = measure(&layer("Hi\nHi"));
    let three = measure(&layer("Hi\nHi\n"));
    assert_eq!(one.0, two.0);
    assert!(two.1 > one.1);
    assert!(three.1 > two.1);
}

#[test]
fn line_spacing_stretches_the_box() {
    let tight = layer("a\nb");
    let mut loose = tight.clone();
    loose.gap = 200;
    assert!(measure(&loose).1 > measure(&tight).1);
}

#[test]
fn a_bigger_size_makes_a_bigger_box() {
    let mut big = layer("Hello");
    big.size = 64;
    let (sw, sh) = measure(&layer("Hello"));
    let (bw, bh) = measure(&big);
    assert!(bw > sw && bh > sh);
}

#[test]
fn blank_words_ink_nothing() {
    assert!(layer("").blank());
    assert!(layer(" \n ").blank());
    assert!(image(&layer(" \n "), true).is_none());
    assert!(paint(&layer(""), 8, 8).iter().all(|b| *b == 0));
}

#[test]
fn paint_puts_the_words_at_the_corner_and_clips_at_the_edge() {
    let t = layer("Hi");
    let px = paint(&t, 200, 100);
    assert_eq!(px.len(), 200 * 100 * 4);
    let inked: Vec<usize> = (0..200 * 100).filter(|i| px[i * 4 + 3] > 0).collect();
    assert!(!inked.is_empty());
    assert!(inked.iter().all(|i| i % 200 >= 4 && i / 200 >= 6));
    let off = TextLayer { x: 500, ..layer("Hi") };
    assert!(paint(&off, 200, 100).iter().all(|b| *b == 0));
    let half = TextLayer { x: -10, ..layer("Hi") };
    assert!(paint(&half, 200, 100).chunks(4).any(|c| c[3] > 0));
}

#[test]
fn centred_text_moves_the_short_line_right() {
    let mut left = layer("MMMMMM\ni");
    left.x = 0;
    left.y = 0;
    let mut mid = left.clone();
    mid.align = Align::Centre;
    let ink_x = |t: &TextLayer| {
        let img = image(t, true).unwrap();
        let line = img.h / 2 + 4;
        (0..img.w).find(|x| img.d[((line * img.w + x) * 4 + 3) as usize] > 0).unwrap()
    };
    assert!(ink_x(&mid) > ink_x(&left));
}

#[test]
fn each_font_draws() {
    for font in 0..FONTS.len() as u8 {
        let t = TextLayer { font, ..layer("Ag") };
        assert!(image(&t, true).is_some(), "font {font}");
    }
}

#[test]
fn settings_survive_saving() {
    let t = TextLayer { words: "one\ntwo".into(), font: 3, size: 90, align: Align::Right, gap: 130, ink: [1, 2, 3, 255], x: -5, y: 7 };
    assert_eq!(TextLayer::from_json(&t.json()), Some(t));
}

#[test]
fn bad_saved_settings_are_refused() {
    let mut v = layer("a").json();
    v["font"] = serde_json::json!(99);
    assert!(TextLayer::from_json(&v).is_none());
    assert!(TextLayer::from_json(&serde_json::Value::Null).is_none());
}

#[test]
fn the_title_is_the_first_line() {
    assert_eq!(layer("\n  Hello\nworld").title(), "Hello");
    assert_eq!(layer("").title(), "Text");
}

#[test]
fn a_click_inside_the_box_hits() {
    let t = layer("Hello");
    assert!(covers(&t, 5, 7));
    assert!(!covers(&t, 3, 7));
    assert!(!covers(&t, 5, 5000));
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
    assert_eq!(stack.list[k].text.as_ref().map(|t| t.words.as_str()), Some("Hi"));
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
    assert_eq!(stack.list[stack.active].text.as_ref().map(|t| t.words.as_str()), Some("Hi"));
    assert_eq!(live.px, paint(&layer("Hi"), 64, 64));
    assert!(stack.redo(&mut live));
    assert_eq!(stack.list[stack.active].text.as_ref().map(|t| t.words.as_str()), Some("Hello!"));
    assert_eq!(live.px, after);
}

/// A change of a text layer after another step (it was picked in the Layers panel, or the last edit was undone) can be
/// undone, even when the caller takes it for part of an edit under way.
#[test]
fn a_change_with_no_edit_of_its_own_to_join_is_a_step() {
    let (mut stack, mut live) = Stack::with_background(64, 64, vec![255; 64 * 64 * 4]);
    stack.add_text(&mut live, layer("Hi"));
    stack.retext(&mut live, layer("Hello"), false);
    let words = |s: &Stack| s.list[s.active].text.as_ref().map(|t| t.words.clone());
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
    assert_eq!(stack.list[stack.active].text.as_ref().map(|t| t.words.as_str()), Some("Hello\nthere"));
    assert_eq!(live.px, want);
    stack.retext(&mut live, layer("Hi"), false);
    assert_eq!(live.px, paint(&layer("Hi"), 200, 120));
}

#[test]
fn measuring_again_gives_the_same_box() {
    let t = layer("Same words");
    assert_eq!(measure(&t), measure(&t));
    let mut bigger = t.clone();
    bigger.size = 64;
    assert!(measure(&bigger).0 > measure(&t).0);
}
