use super::*;
fn live() -> PixBuf {
    PixBuf::new(4, 4, [200u8, 200, 200, 255].repeat(16))
}
#[test]
fn layers_composite_with_modes_opacity_and_clipping() {
    let mut b = live();
    let mut s = Stack::default();
    s.blend = BlendSpace::Gamma;
    assert!(s.simple());
    s.add(&mut b, None, None);
    b.put(1, 1, [100, 0, 0, 255]);
    assert_eq!(&s.flat(&b)[(5 * 4)..(5 * 4 + 4)], &[100, 0, 0, 255]);
    s.list[1].mode = 1;
    assert_eq!(&s.flat(&b)[20..24], &[78, 0, 0, 255]);
    s.list[1].mode = 0;
    s.list[1].opacity = 0.5;
    assert_eq!(&s.flat(&b)[20..24], &[150, 100, 100, 255]);
    s.list[1].shown = false;
    assert_eq!(&s.flat(&b)[20..24], &[200, 200, 200, 255]);
    let mut base = PixBuf::new(4, 4, vec![0; 64]);
    base.put(0, 0, [0, 0, 0, 255]);
    let mut c = Stack::default();
    c.add(&mut base, Some([255u8, 0, 0, 255].repeat(16)), None);
    c.list[1].clipped = true;
    let flat = c.flat(&base);
    assert_eq!(&flat[0..4], &[255, 0, 0, 255]);
    assert_eq!(flat[4 * 5 + 3], 0, "clipped paint only shows where the layer below has paint");
}
#[test]
fn undo_follows_the_order_you_worked_in_across_layers() {
    let mut b = live();
    let mut s = Stack::default();
    let paint = |s: &mut Stack, b: &mut PixBuf, x: i32| {
        b.begin();
        b.put(x, 0, [1, 2, 3, 255]);
        if b.end() {
            s.wrote();
        }
    };
    paint(&mut s, &mut b, 0);
    s.add(&mut b, None, None);
    paint(&mut s, &mut b, 1);
    s.switch(&mut b, 0);
    paint(&mut s, &mut b, 2);
    assert!(s.undo(&mut b));
    assert_eq!(s.active, 0);
    assert_eq!(b.get(2, 0), [200, 200, 200, 255]);
    assert!(s.undo(&mut b));
    assert_eq!(s.active, 1);
    assert_eq!(b.get(1, 0)[3], 0);
    assert!(s.redo(&mut b));
    assert_eq!(b.get(1, 0), [1, 2, 3, 255]);
}
/// QA-0294: undoing a small stroke on a big canvas costs its size, not the canvas's; undoing a merge shows it all again.
#[test]
fn undoing_a_stroke_marks_only_what_it_changed() {
    let mut b = PixBuf::new(256, 256, [200u8, 200, 200, 255].repeat(256 * 256));
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    let paint = |s: &mut Stack, b: &mut PixBuf| {
        b.begin();
        b.put(70, 70, [1, 2, 3, 255]);
        assert!(b.end());
        s.wrote();
    };
    paint(&mut s, &mut b);
    let mut shown = s.flat(&b);
    let tile = Some(Rect::new(64, 64, 64, 64));
    for back in [true, false] {
        b.dirty = None;
        assert!(if back { s.undo(&mut b) } else { s.redo(&mut b) });
        assert_eq!(b.dirty, tile);
        s.show_into(&b, &mut shown, b.dirty.unwrap());
        assert_eq!(shown, s.flat(&b), "the marked part is all that changed");
    }
    s.merge_down(&mut b);
    for back in [true, false] {
        b.dirty = None;
        assert!(if back { s.undo(&mut b) } else { s.redo(&mut b) });
        assert_eq!(b.dirty, Some(b.full()));
    }
}
#[test]
fn merge_delete_restore_resize_and_saving() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    b.put(1, 1, [10, 20, 30, 255]);
    let before = s.flat(&b);
    let (meta, pics) = s.save(&b).unwrap().unwrap();
    let (back, buf) = Stack::load(&meta, &pics, &before, 4, 4).unwrap();
    assert_eq!(back.list.len(), 2);
    assert_eq!(back.flat(&buf), before);
    assert!(Stack::load(&meta, &pics, &vec![9; 64], 4, 4).is_none(), "a picture changed elsewhere drops the old layers");
    s.remove(&mut b);
    assert_eq!(s.list.len(), 1);
    s.restore(&mut b);
    assert_eq!(s.flat(&b), before);
    s.merge_down(&mut b);
    assert_eq!(s.list.len(), 1);
    assert_eq!(b.px, before);
    s.add(&mut b, None, None);
    b.replace_all(8, 8, vec![0; 256]);
    s.same_size(8, 8);
    assert_eq!(s.flat(&b).len(), 256);
}

/// QA-0053: a new filled canvas draws on an empty layer over its background, and saves and loads as two layers.
#[test]
fn a_new_canvas_draws_on_an_empty_layer_over_its_background() {
    let fill = [255u8, 255, 255, 255].repeat(16);
    let (mut s, mut b) = Stack::with_background(4, 4, fill.clone());
    assert_eq!(s.list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Background", "Layer 1"]);
    assert_eq!(s.active, 1, "the empty layer is the one drawn on");
    assert!(b.px.iter().all(|v| *v == 0), "it starts empty");
    assert_eq!(s.flat(&b), fill, "the canvas shows the fill");
    b.begin();
    b.put(1, 1, [255, 0, 0, 255]);
    b.end();
    let (meta, pictures) = s.save(&b).unwrap().expect("two layers are saved");
    let flat = s.flat(&b);
    let (loaded, live) = Stack::load(&meta, &pictures, &flat, 4, 4).expect("loads back");
    assert_eq!(loaded.list.len(), 2);
    assert_eq!(live.get(1, 1), [255, 0, 0, 255]);
    assert_eq!(loaded.list[0].buf.as_ref().map(|p| p.get(1, 1)), Some([255, 255, 255, 255]), "the background is untouched");
    s.add(&mut b, None, None);
    assert_eq!(s.list[s.active].name, "Layer 2");
}

/// The picker reads what the canvas shows: an empty Layer 1 over the Background still gives the fill.
#[test]
fn the_seen_pixel_comes_from_every_layer() {
    let (s, b) = Stack::with_background(4, 4, [10u8, 20, 30, 255].repeat(16));
    assert_eq!(s.seen(&b, 2, 2), [10, 20, 30, 255]);
    assert_eq!(s.seen(&b, -1, 2), [0; 4]);
}

#[test]
fn layer_colour_tints_what_shows_but_not_the_pixels() {
    assert_eq!(tinted([0, 0, 0, 200], [10, 100, 250]), [10, 100, 250, 200]);
    assert_eq!(tinted([255, 255, 255, 255], [10, 100, 250]), [255, 255, 255, 255]);
    let mut b = PixBuf::new(1, 1, vec![0, 0, 0, 255]);
    let mut s = Stack::default();
    s.list[0].tint_on = true;
    s.list[0].tint = [200, 0, 0];
    assert!(!s.simple());
    assert_eq!(s.flat(&b), vec![200, 0, 0, 255]);
    assert_eq!(b.px, vec![0, 0, 0, 255]);
    s.list[0].tint_on = false;
    s.add(&mut b, Some(vec![0, 0, 0, 255]), None);
    s.list[1].tint_on = true;
    s.list[1].tint = [0, 0, 200];
    s.merge_down(&mut b);
    assert_eq!(b.px, vec![0, 0, 200, 255], "merging down bakes the layer colour in, as it was seen");
}

/// QA-0151: Merge selected joins the chosen layers into the lowest of them, Merge visible every shown layer.
#[test]
fn merge_many_and_merge_visible_join_layers() {
    let (mut s, mut b) = Stack::with_background(1, 1, vec![255, 0, 0, 255]);
    s.add(&mut b, Some(vec![0, 255, 0, 255]), None);
    s.add(&mut b, Some(vec![0, 0, 255, 255]), None);
    assert_eq!(s.list.len(), 4);
    s.merge_many(&mut b, &[1, 3]);
    assert_eq!(s.list.len(), 3, "two layers joined into one");
    assert_eq!(s.flat(&b), vec![0, 255, 0, 255], "the layer left between them still lies above the merged one");
    s.list[0].shown = false;
    s.merge_visible(&mut b);
    assert_eq!(s.list.len(), 2, "the hidden layer stays, the two shown ones join");
    assert_eq!(s.flat(&b), vec![0, 255, 0, 255]);
}

#[test]
fn a_dragged_layer_lands_where_it_was_dropped_and_the_live_layer_stays_active() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, Some("B".into()));
    s.add(&mut b, None, Some("C".into()));
    s.switch(&mut b, 1);
    let names = |s: &Stack| s.list.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    s.move_block(&mut b, 2, 0, Place::Below);
    assert_eq!(names(&s), ["C", "Layer 1", "B"]);
    assert_eq!(s.list[s.active].name, "B");
    assert!(s.list[s.active].buf.is_none(), "the active layer's pixels are the live buffer");
    s.move_block(&mut b, 2, 0, Place::Below);
    assert_eq!(names(&s), ["B", "C", "Layer 1"]);
    assert_eq!(s.active, 0);
    s.move_block(&mut b, 0, 9, Place::Above);
    assert_eq!(names(&s), ["B", "C", "Layer 1"], "out of range moves nothing");
}
fn names(s: &Stack) -> Vec<String> {
    s.list.iter().map(|l| l.name.clone()).collect()
}
/// Background, then a folder holding one red layer, with "Top" over the folder.
fn with_folder() -> (Stack, PixBuf) {
    let mut b = live();
    let mut s = Stack::default();
    s.blend = BlendSpace::Gamma;
    s.add_folder(&mut b);
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), Some("Red".into()));
    s.list[2].open = false;
    s.switch(&mut b, 2);
    s.add(&mut b, None, Some("Top".into()));
    s.list[2].open = true;
    (s, b)
}
#[test]
fn a_new_layer_on_an_open_folder_goes_inside_it_and_a_folder_shows_as_one_picture() {
    let (mut s, b) = with_folder();
    assert_eq!(names(&s), ["Layer 1", "Red", "Folder 1", "Top"]);
    assert!(s.is_inside(1, s.list[2].uid) && !s.is_inside(3, s.list[2].uid));
    assert_eq!(s.depth(1), 1);
    assert_eq!(s.block(2), 1..3);
    assert_eq!(&s.flat(&b)[0..4], &[255, 0, 0, 255]);
    s.list[2].opacity = 0.5;
    assert_eq!(&s.flat(&b)[0..4], &[228, 100, 100, 255], "the folder's opacity acts on its contents");
    s.list[2].shown = false;
    assert_eq!(&s.flat(&b)[0..4], &[200, 200, 200, 255], "a hidden folder hides its contents");
    assert!(s.hidden_by_folder(1));
    s.list[2].shown = true;
    s.list[2].open = false;
    assert!(s.folded_away(1) && !s.folded_away(2));
}
#[test]
fn convert_to_layer_keeps_the_look_and_bring_back_returns_the_folder() {
    let (mut s, mut b) = with_folder();
    s.list[2].opacity = 0.5;
    let before = s.flat(&b);
    s.switch(&mut b, 2);
    s.convert_to_layer(&mut b);
    assert_eq!(names(&s), ["Layer 1", "Folder 1", "Top"]);
    assert!(!s.list[1].folder && s.active == 1);
    assert_eq!(s.flat(&b), before, "the new layer looks like the folder did");
    s.restore(&mut b);
    assert_eq!(names(&s), ["Layer 1", "Red", "Folder 1", "Folder 1", "Top"]);
    assert!(s.list[2].folder && s.is_inside(1, s.list[2].uid));
}
#[test]
fn folders_move_delete_and_duplicate_with_their_contents() {
    let (mut s, mut b) = with_folder();
    s.move_block(&mut b, 2, 0, Place::Below);
    assert_eq!(names(&s), ["Red", "Folder 1", "Layer 1", "Top"], "the folder moves with its contents");
    assert_eq!(s.list[s.active].name, "Top");
    s.move_block(&mut b, 3, 1, Place::Into);
    assert_eq!(names(&s), ["Red", "Top", "Folder 1", "Layer 1"]);
    assert!(s.is_inside(1, s.list[2].uid), "dropped into the folder, at the top of its contents");
    s.move_block(&mut b, 2, 0, Place::Above);
    assert_eq!(names(&s), ["Red", "Top", "Folder 1", "Layer 1"], "a folder can't go inside itself");
    assert_eq!(s.shift_target(true), None, "Top is at the top of its folder");
    assert_eq!(s.shift_target(false), Some(0));
    assert_eq!(s.merge_down_why_not(s.active), None, "Top merges into Red, both in the folder");
    s.switch(&mut b, 2);
    s.duplicate(&mut b);
    assert_eq!(names(&s), ["Red", "Top", "Folder 1", "Red", "Top", "Folder 1 copy", "Layer 1"]);
    assert!(s.is_inside(3, s.list[5].uid) && !s.is_inside(3, s.list[2].uid));
    s.remove(&mut b);
    assert_eq!(names(&s), ["Red", "Top", "Folder 1", "Layer 1"]);
    s.restore(&mut b);
    assert_eq!(s.list.len(), 7);
}
#[test]
fn folders_survive_save_and_load() {
    let (s, b) = with_folder();
    let (meta, pictures) = s.save(&b).unwrap().unwrap();
    let flat = s.flat(&b);
    let (t, _) = Stack::load(&meta, &pictures, &flat, 4, 4).unwrap();
    assert_eq!(names(&t), names(&s));
    assert!(t.list[2].folder && t.is_inside(1, t.list[2].uid) && t.list[3].parent == 0);
}
#[test]
fn a_folder_holding_everything_stays_and_into_a_plain_layer_just_lands_over_it() {
    let mut b = live();
    let mut s = Stack::default();
    s.add_folder(&mut b);
    s.move_block(&mut b, 0, 1, Place::Into);
    assert_eq!(s.block(1), 0..2);
    assert!(!s.can_remove(), "the only folder holds every layer");
    s.add(&mut b, None, Some("Top".into()));
    s.move_block(&mut b, 0, 1, Place::Into);
    assert_eq!(names(&s), ["Top", "Layer 1", "Folder 1"]);
    assert!(s.is_inside(1, s.list[2].uid));
}
#[test]
fn undo_after_merging_down_brings_the_upper_layer_back() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    b.begin();
    b.put(1, 1, [1, 2, 3, 255]);
    assert!(b.end());
    s.wrote();
    s.merge_down(&mut b);
    assert_eq!(s.list.len(), 1);
    assert!(s.undo(&mut b));
    assert_eq!(s.list.len(), 2, "the merged layer is back");
    assert_eq!(s.flat(&b)[20..24], [1, 2, 3, 255]);
    assert!(s.undo(&mut b));
    assert_eq!(s.flat(&b)[20..24], [200, 200, 200, 255], "the stroke undoes on its own layer");
    assert!(s.redo(&mut b) && s.redo(&mut b));
    assert_eq!(s.list.len(), 1);
    assert_eq!(s.flat(&b)[20..24], [1, 2, 3, 255]);
}
#[test]
fn merging_keeps_clipped_paint_inside_its_base_and_brings_every_layer_back() {
    let mut base = PixBuf::new(4, 4, vec![0; 64]);
    base.put(0, 0, [0, 0, 0, 255]);
    let mut s = Stack::default();
    s.add(&mut base, Some([255u8, 0, 0, 255].repeat(16)), None);
    s.list[1].clipped = true;
    s.add(&mut base, Some([0u8, 255, 0, 255].repeat(16)), None);
    s.list[2].clipped = true;
    let seen = s.flat(&base);
    s.merge_many(&mut base, &[0, 1, 2]);
    assert_eq!(s.list.len(), 1);
    assert_eq!(s.flat(&base), seen, "merged looks the same as the clipped stack");
    assert_eq!(base.get(3, 3)[3], 0);
    assert_eq!(s.removed.last().map(|r| r.len()), Some(2), "Bring back keeps both layers");
    s.restore(&mut base);
    assert_eq!(s.list.len(), 3);
}
#[test]
fn two_merges_undo_one_after_the_other() {
    let mut b = live();
    let mut s = Stack::default();
    for x in [0, 1] {
        s.add(&mut b, None, None);
        s.resync();
        b.begin();
        b.put(x, 0, [9, 9, 9, 255]);
        assert!(b.end());
        s.wrote();
        s.merge_down(&mut b);
    }
    assert_eq!(s.list.len(), 1);
    assert!(s.undo(&mut b));
    assert_eq!(s.list.len(), 2);
    assert!(s.undo(&mut b) && s.undo(&mut b));
    assert_eq!(s.list.len(), 3, "the first merge's layer comes back too");
}

fn undoing_layer_changes_in(s: &mut Stack, b: &mut PixBuf) {
    s.track(true);
    s.add(b, None, Some("B".into()));
    s.track(true);
    s.list[s.active].opacity = 0.5;
    s.track(true);
    s.list[s.active].mode = 2;
    s.track(true);
    assert_eq!(s.list.len(), 2);
    assert!(s.undo(b));
    assert_eq!(s.list[1].mode, 0, "the blend mode change is undone first");
    assert_eq!(s.list[1].opacity, 0.5);
    assert!(s.undo(b));
    assert_eq!(s.list[1].opacity, 1.0);
    assert!(s.undo(b));
    assert_eq!(s.list.len(), 1, "then the new layer goes");
    assert_eq!(s.active, 0);
    assert!(s.redo(b));
    assert_eq!(s.list.len(), 2, "redo brings it back");
    assert_eq!(s.active, 1);
    assert!(s.redo(b) && s.redo(b));
    assert_eq!((s.list[1].opacity, s.list[1].mode), (0.5, 2));
}

/// Gap review 30: add, opacity and blend mode changes are undo steps in the order they were made.
#[test]
fn layer_changes_undo_and_redo_in_order() {
    let mut b = live();
    let mut s = Stack::default();
    undoing_layer_changes_in(&mut s, &mut b);
}

/// Gap review 30: deleting a layer and moving one are undoable, and strokes interleave with them in order.
#[test]
fn delete_and_move_undo_with_the_strokes_between() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    s.add(&mut b, None, Some("B".into()));
    s.track(true);
    b.begin();
    b.put(0, 0, [9, 9, 9, 255]);
    assert!(b.end());
    s.wrote();
    s.remove(&mut b);
    s.track(true);
    assert_eq!(s.list.len(), 1);
    assert!(s.undo(&mut b), "the delete");
    assert_eq!(s.list.len(), 2);
    assert_eq!(s.list[1].name, "B");
    assert_eq!(s.active, 1);
    assert_eq!(b.get(0, 0), [9, 9, 9, 255], "the deleted layer comes back with its paint");
    assert!(s.undo(&mut b), "the stroke");
    assert_eq!(b.get(0, 0), [0; 4]);
    assert!(s.undo(&mut b), "the new layer");
    assert_eq!(s.list.len(), 1);
    assert!(s.redo(&mut b) && s.redo(&mut b) && s.redo(&mut b));
    assert_eq!(s.list.len(), 1, "redo of the delete");
    s.add(&mut b, None, Some("B".into()));
    s.track(true);
    assert_eq!(s.list.len(), 2);
    s.shift(&mut b, false);
    s.track(true);
    assert_eq!(s.list[0].name, "B");
    assert!(s.undo(&mut b));
    assert_eq!(s.list[1].name, "B");
}

/// A slider drag is one step: nothing is recorded while the pointer is down.
#[test]
fn a_drag_is_one_step() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    for o in [0.9, 0.7, 0.4] {
        s.list[0].opacity = o;
        s.track(false);
    }
    s.track(true);
    assert!(s.undo(&mut b));
    assert_eq!(s.list[0].opacity, 1.0);
    assert!(!s.undo(&mut b), "nothing else was recorded");
}

/// Merging three or more layers keeps every merged-away layer for Bring back, in its old place.
#[test]
fn bring_back_after_merging_many_returns_every_layer() {
    let (mut s, mut b) = Stack::with_background(1, 1, vec![255, 0, 0, 255]);
    for _ in 0..3 {
        s.add(&mut b, Some(vec![0, 255, 0, 128]), None);
    }
    let names: Vec<String> = s.list.iter().map(|l| l.name.clone()).collect();
    s.merge_many(&mut b, &[1, 2, 3, 4]);
    assert_eq!(s.list.len(), 2);
    s.restore(&mut b);
    assert_eq!(s.list.len(), 5, "all three merged-away layers come back");
    assert_eq!(s.list.iter().map(|l| l.name.clone()).collect::<Vec<_>>(), names, "in their old order");
}

#[test]
fn the_old_blend_mode_numbers_keep_their_names_and_the_new_ones_work() {
    assert_eq!(MODES.len(), 25);
    assert_eq!(MODES[1], "Multiply");
    assert_eq!(MODES[6], "Lighten");
    let grey = [200u8, 200, 200, 255];
    // Difference and Subtract of a 50 layer over a 200 backdrop.
    assert_eq!(mix(grey, [50, 50, 50, 255], 1.0, 14, BlendSpace::Gamma), [150, 150, 150, 255]);
    assert_eq!(mix(grey, [50, 50, 50, 255], 1.0, 16, BlendSpace::Gamma), [150, 150, 150, 255]);
    // Divide: 100 over 200 is one half.
    let half = mix([100, 100, 100, 255], [200, 200, 200, 255], 1.0, 17, BlendSpace::Gamma)[0];
    assert!(half.abs_diff(128) <= 1, "{half}");
    // Hue and Saturation over grey: a grey has no saturation, so Hue keeps the backdrop's grey.
    let hue = mix([128, 128, 128, 255], [255, 0, 0, 255], 1.0, 18, BlendSpace::Gamma);
    assert!(hue[0].abs_diff(128) <= 1 && hue[1].abs_diff(128) <= 1 && hue[2].abs_diff(128) <= 1, "{hue:?}");
    // Every mode stays inside 0..255 and keeps an opaque backdrop opaque.
    for mode in 0..MODES.len() as u8 {
        let out = mix([30, 90, 200, 255], [250, 10, 120, 255], 0.7, mode, BlendSpace::Gamma);
        assert_eq!(out[3], 255, "mode {mode}");
    }
}

#[test]
fn a_reference_layer_is_the_picture_fill_and_the_wand_search_when_it_is_not_the_current_layer() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    s.list[0].reference = true;
    s.active = 1;
    assert_eq!(s.reference_at(), Some(0));
    s.active = 0;
    assert_eq!(s.reference_at(), None);
}

#[test]
fn history_names_each_step_and_lists_undone_ones_apart() {
    let mut s = Stack::default();
    let mut b = live();
    s.track(true);
    s.add(&mut b, None, Some("Sky".into()));
    s.track(true);
    s.list[s.active].opacity = 0.5;
    s.track(true);
    let (done, undone) = s.steps();
    assert_eq!(done.len(), 2);
    let words = |r: &StepRow| (r.glyph, r.text.clone());
    assert_eq!(words(&done[0]), ("plus", "New layer: Sky".to_string()));
    assert_eq!(words(&done[1]), ("layers", "Opacity of Sky".to_string()));
    assert!(undone.is_empty());
    assert!(s.undo(&mut b));
    let (done, undone) = s.steps();
    assert_eq!(done.len(), 1);
    assert_eq!(undone.iter().map(words).collect::<Vec<_>>(), vec![("layers", "Opacity of Sky".to_string())]);
}

#[test]
fn a_step_keeps_the_time_it_was_done_through_undo_and_redo() {
    let mut s = Stack::default();
    let mut b = live();
    s.track(true);
    let before = crate::util::time::unix_now();
    s.add(&mut b, None, Some("Sky".into()));
    s.track(true);
    let at = s.steps().0[0].at;
    assert!(at >= before && at <= crate::util::time::unix_now());
    assert!(s.undo(&mut b));
    assert_eq!(s.steps().1[0].at, at);
    assert!(s.redo(&mut b));
    assert_eq!(s.steps().0[0].at, at);
}

#[test]
fn effects_made_again_only_where_painted_match_a_full_redraw() {
    // Blur 4 spreads 6 px (three box passes of radius 2), past the blur + 1 a reach once counted.
    for blur in [5, 4, 1] {
        patched_effects_match(blur);
    }
}

fn patched_effects_match(blur: u32) {
    let n = 96;
    let mut b = PixBuf::new(n, n, vec![0; (n * n * 4) as usize]);
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    let k = s.active;
    s.list[k].effects.shadow.on = true;
    s.list[k].effects.shadow.blur = blur;
    s.list[k].effects.outline.on = true;
    let mut view = s.flat(&b);
    b.dirty = None;
    for y in 40..52 {
        for x in 30..47 {
            b.put(x, y, [250, 20, 20, 255]);
        }
    }
    let area = s.fx_area(b.dirty.take().unwrap());
    assert!(area.w < n / 2, "only the painted area is redrawn");
    s.compose_into(&b, &mut view, area);
    s.fx_cache.lock().unwrap().clear();
    assert!(view == s.flat(&b), "patched effects differ from a full redraw (shadow blur {blur})");
}

/// Audit A1: Resize is one undo step over every layer, mask and deleted layer; undo and redo bring back each
/// one's own pixels, not a rescaled copy.
#[test]
fn a_canvas_change_is_one_step_over_every_layer() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    s.add(&mut b, None, Some("B".into()));
    s.track(true);
    s.add_mask(&mut b, None);
    s.edit_mask(&mut b, false);
    s.add(&mut b, None, Some("C".into()));
    s.track(true);
    s.remove(&mut b);
    s.track(true);
    s.switch(&mut b, 0);
    b.begin();
    b.put(3, 3, [1, 2, 3, 255]);
    assert!(b.end());
    s.wrote();
    let rows = s.steps().0.len();
    s.reshape(&mut b, ("fit", "Resize canvas"), Remap::framed((1.0, 1.0), (0, 0)), |i| super::super::ops::crop_pad(i, 2, 2, 0, 0));
    assert_eq!(s.steps().0.len(), rows + 1, "one step");
    assert_eq!((b.w, b.h), (2, 2));
    for buf in s.stored_bufs() {
        assert_eq!((buf.w, buf.h), (2, 2));
    }
    assert!(s.removed.iter().flatten().flat_map(|(_, g)| g).all(|l| l.buf.as_ref().is_some_and(|x| (x.w, x.h) == (2, 2))));
    assert!(s.undo(&mut b));
    assert_eq!((b.w, b.h), (4, 4));
    assert_eq!(b.get(3, 3), [1, 2, 3, 255], "the corner cut away comes back");
    for buf in s.stored_bufs() {
        assert_eq!((buf.w, buf.h), (4, 4));
    }
    assert!(s.undo(&mut b), "the stroke before it still undoes");
    assert_eq!(b.get(3, 3), [200, 200, 200, 255]);
    assert!(s.redo(&mut b) && s.redo(&mut b));
    assert_eq!((b.w, b.h), (2, 2));
    // "Bring back" after the resize gives a layer of the new size.
    s.restore(&mut b);
    assert_eq!((b.w, b.h), (2, 2));
}

/// Audit A8: undo and redo follow only the recorded steps; a stroke a new step dropped never comes back.
#[test]
fn redo_never_brings_back_a_dropped_stroke() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    b.begin();
    b.put(0, 0, [9, 9, 9, 255]);
    assert!(b.end());
    s.wrote();
    assert!(s.undo(&mut b));
    s.list[0].opacity = 0.5;
    s.track(true);
    assert!(!s.redo(&mut b), "the opacity change dropped the redo");
    assert_eq!(b.get(0, 0), [200, 200, 200, 255]);
}

/// Audit A9: a layer deleted long ago still comes back with its undo, past "Bring back"'s 32.
#[test]
fn undo_of_an_old_delete_finds_its_layer() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    s.add(&mut b, None, Some("Old".into()));
    s.track(true);
    s.remove(&mut b);
    s.track(true);
    for _ in 0..40 {
        s.add(&mut b, None, None);
        s.track(true);
        s.remove(&mut b);
        s.track(true);
    }
    for _ in 0..80 {
        assert!(s.undo(&mut b));
    }
    assert!(s.undo(&mut b));
    assert!(s.list.iter().any(|l| l.name == "Old"));
}

/// Audit A10: History lists only the strokes their layer still keeps.
#[test]
fn history_drops_strokes_whose_pixels_are_gone() {
    let mut b = live();
    let mut s = Stack::default();
    for k in 0..130 {
        b.begin();
        b.put(k % 4, 0, [k as u8, 0, 0, 255]);
        assert!(b.end());
        s.wrote();
        s.forget_lost(&b);
    }
    assert_eq!(s.steps().0.len(), b.undo_len());
    let n = s.steps().0.len();
    for _ in 0..n {
        assert!(s.undo(&mut b));
    }
    assert!(!s.undo(&mut b));
}

/// Audit A14: a single layer with a name or a lock is saved with its layer, not only as a flat picture.
#[test]
fn a_single_named_layer_keeps_its_settings() {
    let b = live();
    let mut s = Stack::default();
    assert!(s.save(&b).unwrap().is_none());
    s.list[0].name = "Sky".into();
    let flat = s.flat(&b);
    let (meta, pics) = s.save(&b).unwrap().expect("the name is kept");
    let (back, _) = Stack::load(&meta, &pics, &flat, 4, 4).unwrap();
    assert_eq!(back.list[0].name, "Sky");
}

#[test]
fn switching_layers_keeps_their_effects_pictures() {
    // A switch used to renumber the incoming layer's version, which made its effects again over the whole canvas (B13).
    let mut b = PixBuf::new(16, 16, vec![0; 16 * 16 * 4]);
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    let k = s.active;
    s.list[k].effects.outline.on = true;
    let serial = |s: &Stack, b: &PixBuf| s.fx_pictures(b, None)[k].as_ref().map(|p| p.1);
    let first = serial(&s, &b);
    assert!(first.is_some());
    s.switch(&mut b, 0);
    s.switch(&mut b, k);
    assert_eq!(serial(&s, &b), first, "the effects picture is kept across a layer switch");
}

/// A grey background, a new folder over it holding a red layer in Multiply.
fn multiply_in_folder() -> (Stack, PixBuf) {
    let mut b = live();
    let mut s = Stack::default();
    s.add_folder(&mut b);
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), Some("Red".into()));
    s.switch(&mut b, 0);
    s.list[1].mode = 1;
    (s, b)
}
#[test]
fn a_new_folder_passes_its_contents_through_and_isolated_mixes_them_alone() {
    let (mut s, b) = multiply_in_folder();
    assert_eq!(names(&s), ["Layer 1", "Red", "Folder 1"]);
    assert!(s.list[2].passes_through(), "new folders pass through");
    let through = s.flat(&b)[0..4].to_vec();
    assert_eq!(through, [200, 0, 0, 255], "Multiply reaches the grey under the folder");
    assert!(s.draw_plan(&b).is_some(), "the GPU draws a full pass-through folder in place");
    s.list[2].isolated = true;
    assert_eq!(&s.flat(&b)[0..4], &[255, 0, 0, 255], "isolated, Multiply only has the folder's own empty picture");
    s.list[2].isolated = false;
    s.list[2].opacity = 0.5;
    // Half way in linear light (the default): 0.578 linear for 200 halves to 0.289, which is 146 encoded.
    assert_eq!(&s.flat(&b)[0..4], &[200, 146, 146, 255], "a pass-through folder's opacity fades its contents in");
    assert!(s.draw_plan(&b).is_none(), "a faded pass-through folder is left to the CPU");
}
#[test]
fn isolated_saves_and_old_folders_load_isolated() {
    let (mut s, b) = multiply_in_folder();
    let (mut meta, pics) = s.save(&b).unwrap().unwrap();
    let (t, _) = Stack::load(&meta, &pics, &s.flat(&b), 4, 4).unwrap();
    assert!(!t.list[2].isolated);
    s.list[2].isolated = true;
    let isolated_look = s.flat(&b);
    for l in meta["layers"].as_array_mut().unwrap() {
        l.as_object_mut().unwrap().remove("isolated");
    }
    let (old, _) = Stack::load(&meta, &pics, &isolated_look, 4, 4).unwrap();
    assert!(old.list[2].isolated, "folders saved before pass through keep their isolated look");
    let (meta, pics) = s.save(&b).unwrap().unwrap();
    let (t, _) = Stack::load(&meta, &pics, &isolated_look, 4, 4).unwrap();
    assert!(t.list[2].isolated);
}
#[test]
fn a_clipped_layer_follows_its_base_opacity_on_the_cpu_and_the_gpu() {
    let mut base = PixBuf::new(1, 1, vec![0, 0, 0, 255]);
    let mut s = Stack::default();
    s.list[0].opacity = 0.5;
    s.add(&mut base, Some(vec![255, 0, 0, 255]), None);
    s.list[1].clipped = true;
    let clipped = s.flat(&base);
    assert!(clipped[3] < 200, "the clipped red is as faint as its half-opaque base");
    let plan = s.draw_plan(&base).unwrap();
    let clipped = plan.iter().find_map(|p| match p {
        PlanStep::Draw(d) if d.clip.is_some() => Some(d.opacity),
        _ => None,
    });
    assert_eq!(clipped, Some(0.5));
    let clipped_seen = s.flat(&base);
    s.list[1].clipped = false;
    s.list[1].opacity = 0.5;
    assert!(near(&clipped_seen, &s.flat(&base)), "like the red at half opacity over the fully covering base");
}
#[test]
fn merge_down_bakes_the_lower_layer_settings_to_normal_full_opacity() {
    let mut b = live();
    let mut s = Stack::default();
    s.list[0].opacity = 0.5;
    s.list[0].tint_on = true;
    s.list[0].tint = [0, 0, 250];
    s.add(&mut b, None, None);
    b.put(1, 1, [10, 20, 30, 255]);
    let seen = s.flat(&b);
    s.merge_down(&mut b);
    let l = &s.list[0];
    assert!(l.opacity == 1.0 && l.mode == 0 && !l.tint_on, "the merged layer is Normal at full opacity");
    assert_eq!(s.flat(&b), seen, "it shows what the two layers showed");
    assert!(s.undo(&mut b));
    assert!(s.list[0].opacity == 0.5 && s.list[0].tint_on, "undo gives the lower layer its settings back");
}
#[test]
fn merging_layers_in_folders_bakes_the_folders_and_drops_the_emptied_ones() {
    let mut b = live();
    let mut s = Stack::default();
    s.add_folder(&mut b);
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), Some("Red".into()));
    let f = 2;
    (s.list[f].opacity, s.list[f].isolated, s.list[f].open) = (0.5, true, false);
    s.switch(&mut b, f);
    s.add(&mut b, Some([0u8, 0, 255, 255].repeat(16)), Some("Blue".into()));
    s.list.last_mut().unwrap().opacity = 0.5;
    assert_eq!(names(&s), ["Layer 1", "Red", "Folder 1", "Blue"]);
    let seen = s.flat(&b);
    s.merge_many(&mut b, &[1, 3]);
    assert_eq!(names(&s), ["Layer 1", "Red"], "the emptied folder goes with the merged layers");
    assert_eq!(s.list[1].parent, 0);
    assert!(near(&s.flat(&b), &seen), "the merged layer shows what the folder and the layer over it showed");
    assert!(s.list[1].opacity == 1.0 && s.list[1].mode == 0);
    assert!(s.undo(&mut b));
    assert_eq!(names(&s), ["Layer 1", "Red", "Folder 1", "Blue"]);
    assert!(s.is_inside(1, s.list[2].uid));
    assert_eq!(s.flat(&b), seen);
    assert!(s.redo(&mut b));
    assert_eq!(names(&s), ["Layer 1", "Red"]);
    assert!(near(&s.flat(&b), &seen));
}
#[test]
fn merge_visible_leaves_hidden_folders_and_merge_onto_a_hidden_layer_shows() {
    let (mut s, mut b) = with_folder();
    s.list[2].shown = false;
    s.switch(&mut b, 3);
    b.put(0, 0, [0, 0, 255, 255]);
    let seen = s.flat(&b);
    s.merge_visible(&mut b);
    assert_eq!(names(&s), ["Layer 1", "Red", "Folder 1"]);
    assert_eq!(s.flat(&b), seen);
    let mut s = Stack::default();
    let mut b = live();
    s.list[0].shown = false;
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), None);
    s.merge_many(&mut b, &[0, 1]);
    assert!(s.list[0].shown, "merged onto a hidden layer, the result still shows");
    assert_eq!(&s.flat(&b)[0..4], &[255, 0, 0, 255]);
}
#[test]
fn nothing_merges_into_a_layer_with_locked_pixels() {
    let mut b = live();
    let mut s = Stack::default();
    s.list[0].lock_pixels = true;
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), None);
    assert!(s.merge_down_why_not(s.active).is_some());
    s.merge_many(&mut b, &[0, 1]);
    assert_eq!(s.list.len(), 2);
}
#[test]
fn merging_a_clipped_layer_clips_it_like_the_canvas_does() {
    let mut b = PixBuf::new(2, 1, vec![0; 8]);
    let mut s = Stack::default();
    b.put(0, 0, [0, 0, 0, 255]);
    s.add(&mut b, Some([0u8, 255, 0, 255].repeat(2)), None);
    s.list[1].clipped = true;
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(2)), None);
    s.list[2].clipped = true;
    let seen = s.flat(&b);
    s.merge_many(&mut b, &[1, 2]);
    assert_eq!(s.list.len(), 2);
    assert!(s.list[1].clipped, "two layers clipped to one base stay clipped once merged");
    assert_eq!(s.flat(&b), seen);
}
#[test]
fn duplicate_keeps_visibility_and_locks() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    let l = &mut s.list[1];
    (l.shown, l.keep_alpha, l.lock_pixels, l.lock_pos) = (false, true, true, true);
    s.duplicate(&mut b);
    let c = &s.list[2];
    assert!(!c.shown && c.keep_alpha && c.lock_pixels && c.lock_pos);
}
#[test]
fn bring_back_returns_a_layer_to_its_folder() {
    let (mut s, mut b) = with_folder();
    s.switch(&mut b, 1);
    s.remove(&mut b);
    assert_eq!(names(&s), ["Layer 1", "Folder 1", "Top"]);
    s.switch(&mut b, 2);
    s.move_block(&mut b, 2, 1, Place::Into);
    assert_eq!(names(&s), ["Layer 1", "Top", "Folder 1"]);
    s.restore(&mut b);
    let red = s.list.iter().position(|l| l.name == "Red").unwrap();
    let folder = s.list.iter().position(|l| l.folder).unwrap();
    assert!(s.is_inside(red, s.list[folder].uid), "Red goes back into its folder");
    assert_eq!(s.list[folder].parent, 0);
}
#[test]
fn effect_settings_are_saved_while_the_effects_are_off() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    s.list[1].effects.outline.rings[0].size = 7;
    let (meta, pics) = s.save(&b).unwrap().unwrap();
    let (t, _) = Stack::load(&meta, &pics, &s.flat(&b), 4, 4).unwrap();
    assert_eq!(t.list[1].effects.outline.rings[0].size, 7);
}
/// Equal but for rounding: a merge mixes the same layers in another order of steps.
fn near(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 2)
}

/// Move's Auto-select takes the topmost shown layer with paint under the pointer.
#[test]
fn auto_select_takes_the_topmost_painted_layer() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    assert_eq!(s.painted_at(&b, 1, 1), Some(0), "the new layer is empty there");
    b.put(1, 1, [100, 0, 0, 255]);
    assert_eq!(s.painted_at(&b, 1, 1), Some(1));
    s.list[1].shown = false;
    assert_eq!(s.painted_at(&b, 1, 1), Some(0), "a hidden layer is passed over");
    assert_eq!(s.painted_at(&b, -1, 1), None);
    s.list[1].shown = true;
    s.add_mask(&mut b, None);
    assert_eq!(s.painted_at(&b, 1, 1), Some(1), "also while its mask is painted on");
    b.put(1, 1, [0, 0, 0, 255]);
    assert_eq!(s.painted_at(&b, 1, 1), Some(0), "paint the mask hides does not count");
}
#[test]
fn auto_select_passes_over_paint_a_folder_mask_hides() {
    let (mut s, mut b) = with_folder();
    let folder = s.list.iter().position(|l| l.folder).unwrap();
    let inside = s.painted_at(&b, 0, 0).unwrap();
    assert!(inside < folder && s.list[inside].parent == s.list[folder].uid);
    s.switch(&mut b, folder);
    let hidden = vec![0; (b.w * b.h) as usize];
    s.add_mask(&mut b, Some(hidden));
    let now = s.painted_at(&b, 0, 0).unwrap();
    assert_eq!(s.list[now].parent, 0);
}
#[test]
fn moving_a_folder_moves_its_layers_in_one_undo_step() {
    let (mut s, mut b) = with_folder();
    s.switch(&mut b, 2);
    s.shift_folder(&mut b, 2, 1, 0);
    let flat = s.flat(&b);
    assert_eq!(&flat[0..4], &[200, 200, 200, 255], "the red moved off the first column");
    assert_eq!(&flat[4..8], &[255, 0, 0, 255]);
    assert!(s.undo(&mut b));
    assert_eq!(&s.flat(&b)[0..4], &[255, 0, 0, 255], "one undo puts it back");
    assert!(s.redo(&mut b));
    assert_eq!(&s.flat(&b)[0..4], &[200, 200, 200, 255], "and redo moves it again");
}

/// Card 238: half red over green mixes light, so it stays bright yellow instead of the dark olive gamma maths gives.
#[test]
fn linear_light_mixes_saturated_colours_without_going_dark() {
    let (red, green) = ([255, 0, 0, 255], [0, 255, 0, 255]);
    let gamma = mix(green, red, 0.5, 0, BlendSpace::Gamma);
    let linear = mix(green, red, 0.5, 0, BlendSpace::Linear);
    assert!(gamma[0].abs_diff(128) <= 1 && gamma[1].abs_diff(128) <= 1, "{gamma:?}");
    assert!(linear[0].abs_diff(188) <= 1 && linear[1].abs_diff(188) <= 1 && linear[2] == 0, "{linear:?}");
    // Opaque colours over each other are the same in both: only the in-between changes.
    assert_eq!(mix(green, red, 1.0, 0, BlendSpace::Linear), red);
}

/// The mask shown in grey is only on the screen: saved with that as its picture, a canvas lost its layers.
#[test]
fn the_picture_stays_the_picture_while_the_canvas_shows_a_mask() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), None);
    s.add_mask(&mut b, Some(vec![255; 16]));
    s.mask_view = true;
    assert!(s.shows_mask());
    let flat = s.flat(&b);
    assert_eq!(&flat[0..4], &[255, 0, 0, 255]);
    let mut screen = vec![0; b.px.len()];
    s.show_into(&b, &mut screen, b.full());
    assert_eq!(&screen[0..4], &[255, 255, 255, 255], "the canvas shows the mask");
    let (meta, pictures) = s.save(&b).unwrap().unwrap();
    assert!(Stack::load(&meta, &pictures, &flat, 4, 4).is_some(), "the saved layers still make the saved picture");
}

#[test]
fn undoing_a_merge_after_an_undone_bring_back_returns_its_layers() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), Some("Top".into()));
    s.track(true);
    s.merge_down(&mut b);
    assert_eq!(s.list.len(), 1);
    s.restore(&mut b);
    s.track(true);
    assert_eq!(s.list.len(), 2);
    assert!(s.undo(&mut b));
    assert_eq!(s.list.len(), 1, "the brought back layer goes");
    assert!(s.undo(&mut b));
    assert_eq!(names(&s), ["Layer 1", "Top"], "and the merge gives it back");
    assert!(s.redo(&mut b));
    assert_eq!(s.list.len(), 1);
}

fn revision_of(s: &Stack, b: &PixBuf) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.revision(b, &mut h);
    h.finish()
}
#[test]
fn a_ruler_change_counts_as_unsaved() {
    let mut b = live();
    let mut s = Stack::default();
    s.edit_rulers(&b, |r| r.sym.x = false);
    let before = revision_of(&s, &b);
    s.edit_rulers(&b, |r| r.sym.x = true);
    assert_ne!(revision_of(&s, &b), before);
    s.set_blend(&mut b, BlendSpace::Gamma);
    assert_eq!(s.steps().0.last().map(|r| r.text.as_str()), Some("Linear blending off"));
    assert!(s.undo(&mut b));
    assert_eq!(s.blend, BlendSpace::Linear);
    assert!(s.redo(&mut b));
    assert_eq!(s.blend, BlendSpace::Gamma);
}

#[test]
fn undo_memory_counts_the_layers_taken_out() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    for _ in 0..6 {
        s.add(&mut b, None, None);
        s.track(true);
        s.remove(&mut b);
        s.track(true);
    }
    assert_eq!((s.removed.len(), s.history.len()), (6, 12));
    let layer = 4 * 4 * 4;
    s.keep_budget(2 * layer);
    assert!(s.removed.len() <= 3, "the oldest removals went");
    assert!(!s.history.is_empty() && s.undo(&mut b), "the newest step is still there");
    assert_eq!(s.list.len(), 2, "and brings its layer back");
}

#[test]
fn a_copy_of_a_layer_takes_every_setting_but_its_place_and_reference() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, Some("Ink".into()));
    let l = &mut s.list[1];
    (l.opacity, l.mode, l.clipped, l.lock_pos, l.reference, l.tint_on) = (0.5, 3, true, true, true, true);
    s.duplicate(&mut b);
    let (from, to) = (&s.list[1], &s.list[2]);
    assert_eq!(to.name, "Ink copy");
    assert_eq!((to.opacity, to.mode, to.clipped, to.lock_pos, to.tint_on), (0.5, 3, true, true, true));
    assert!(from.reference && !to.reference, "one reference layer at a time");
}

/// The status bar asks for one pixel each frame while painting. It must be the composed picture's, and must leave the
/// layer's effects right for the pixels around it.
#[test]
fn one_shown_pixel_is_the_composed_one_and_keeps_the_effects_right() {
    let (mut s, mut b) = Stack::with_background(40, 40, [10u8, 20, 30, 255].repeat(1600));
    s.add(&mut b, None, None);
    let a = s.active;
    s.list[a].opacity = 0.5;
    s.list[a].effects.outline.on = true;
    b.put(10, 10, [200, 0, 0, 255]);
    let mut view = vec![0; b.px.len()];
    s.show_into(&b, &mut view, b.full());
    b.put(25, 25, [0, 200, 0, 255]);
    let changed = s.fx_area(Rect::new(25, 25, 1, 1));
    let one = s.shown_at(&b, 25, 25, changed);
    s.show_into(&b, &mut view, changed);
    s.fx_cache.lock().unwrap().clear();
    let fresh = s.flat(&b);
    assert_eq!(one, view[(25 * 40 + 25) * 4..][..4]);
    assert!(view == fresh, "the outline round the new paint is there");
}
