/// A page is laid out, cut and joined through the tool's own entry points, each one undo step.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn panels_are_cut_and_joined_on_their_layer() {
    use super::super::super::*;
    use super::*;
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 200, 200, vec![255; 200 * 200 * 4]);
    let mut d = paint.load_doc(&cx, id).unwrap();
    paint.tool = Tool::Panel;
    paint.panel_sync(&mut d);
    paint.panel_want(&mut d, Want::Layout(0));
    let count = |d: &Doc| d.stack.list[d.stack.active].text.as_ref().and_then(|t| t.sheet.as_ref()).map(|s| s.panels.len());
    assert_eq!(count(&d), Some(1));
    paint.text.hold = Some(Hold::Cut { from: [100.0, 0.0], to: [100.0, 200.0], n: 0 });
    paint.panel_release(&mut d);
    assert_eq!(count(&d), Some(2));
    assert_eq!(d.buf.get(100, 100), [255; 4], "the gutter is paper");
    assert_eq!(d.buf.get(50, 100)[3], 0, "a panel shows the art");
    paint.undo(&mut d);
    paint.panel_sync(&mut d);
    assert_eq!((count(&d), paint.text.sheet.panels.len()), (Some(1), 1));
}
