use super::*;

/// A canvas with Paint on it, the way the other history tests set one up.
#[cfg(feature = "m-engine")]
fn canvas() -> (Paint, Doc) {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 32, 32, [0u8, 0, 255, 255].repeat(32 * 32));
    let doc = paint.load_doc(&cx, id).unwrap();
    paint.pick.sel_of = Some(id);
    (paint, doc)
}

#[cfg(feature = "m-engine")]
fn add_guide(paint: &mut Paint, doc: &Doc, at: f32) {
    paint.edit_aid(doc.id, paint.guides_aid(doc.id));
    paint.rules.guides.entry(doc.id).or_default().v.push(at);
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn guide_changes_undo_and_redo_in_order() {
    let (mut paint, mut doc) = canvas();
    paint.flush_aids(&mut doc);
    add_guide(&mut paint, &doc, 8.0);
    paint.flush_aids(&mut doc);
    add_guide(&mut paint, &doc, 20.0);
    paint.flush_aids(&mut doc);
    assert_eq!(paint.rules.guides[&doc.id].v, vec![8.0, 20.0]);
    paint.undo(&mut doc);
    assert_eq!(paint.rules.guides[&doc.id].v, vec![8.0], "one undo takes the last guide");
    paint.undo(&mut doc);
    assert!(paint.rules.guides[&doc.id].v.is_empty());
    paint.redo(&mut doc);
    assert_eq!(paint.rules.guides[&doc.id].v, vec![8.0]);
    assert!(paint.rules.aid_check.missed().is_empty(), "{:?}", paint.rules.aid_check.missed());
}

/// A flip moves the guides in the same step: one undo takes back both.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn a_flip_and_its_guides_undo_together() {
    let (mut paint, mut doc) = canvas();
    paint.flush_aids(&mut doc);
    add_guide(&mut paint, &doc, 8.0);
    paint.reshape_canvas(&mut doc, ("mirror", "Flip horizontal"), layers::Remap::flip_h(32), Img::clone);
    paint.flush_aids(&mut doc);
    assert_eq!(paint.rules.guides[&doc.id].v, vec![24.0]);
    paint.undo(&mut doc);
    assert_eq!(paint.rules.guides[&doc.id].v, vec![8.0], "one undo takes back the flip, and the guide is still there");
    paint.redo(&mut doc);
    assert_eq!(paint.rules.guides[&doc.id].v, vec![24.0]);
    assert!(paint.rules.aid_check.missed().is_empty(), "{:?}", paint.rules.aid_check.missed());
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn selection_changes_undo_and_redo_in_order() {
    let (mut paint, mut doc) = canvas();
    paint.flush_aids(&mut doc);
    paint.select_all(&doc);
    paint.flush_aids(&mut doc);
    assert_eq!(paint.pick.sel, Some(doc.buf.full()));
    paint.deselect();
    paint.flush_aids(&mut doc);
    assert!(paint.pick.sel.is_none());
    paint.undo(&mut doc);
    assert_eq!(paint.pick.sel, Some(doc.buf.full()), "undo brings the selection back");
    paint.undo(&mut doc);
    assert!(paint.pick.sel.is_none(), "and again takes the select all back");
    paint.redo(&mut doc);
    assert_eq!(paint.pick.sel, Some(doc.buf.full()));
    assert!(paint.rules.aid_check.missed().is_empty(), "{:?}", paint.rules.aid_check.missed());
}

/// The safety check itself: a change that skips `edit_aid` is reported, so the two tests above mean something.
#[cfg(all(feature = "m-engine", debug_assertions))]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn an_aid_changed_with_no_edit_is_reported() {
    let (mut paint, mut doc) = canvas();
    paint.flush_aids(&mut doc);
    paint.rules.guides.entry(doc.id).or_default().h.push(5.0);
    paint.flush_aids(&mut doc);
    assert_eq!(paint.rules.aid_check.missed().len(), 1);
    assert!(paint.rules.aid_check.missed()[0].contains("Guides"));
}

/// Redo waits for a layer effect being dragged, as undo does.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn redo_waits_for_an_effect_drag() {
    let (mut paint, mut doc) = canvas();
    paint.flush_aids(&mut doc);
    paint.select_all(&doc);
    paint.flush_aids(&mut doc);
    paint.undo(&mut doc);
    paint.layer_list.fx_drag = Some((doc.id, doc.stack.list[0].uid, Default::default()));
    paint.redo(&mut doc);
    assert!(paint.pick.sel.is_none(), "nothing is redone under the drag");
    paint.layer_list.fx_drag = None;
    paint.redo(&mut doc);
    assert_eq!(paint.pick.sel, Some(doc.buf.full()));
}
