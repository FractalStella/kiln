use super::*;

const CANVAS: ERect = ERect { min: pos2(50.0, 80.0), max: pos2(1250.0, 860.0) };

#[test]
fn it_floats_only_where_the_picture_is_not() {
    let picture = |left: f32, right: f32| ERect::from_min_max(pos2(left, 100.0), pos2(right, 800.0));
    let float = |at: [f32; 4]| ERect::from_min_size(pos2(at[0], at[1]), vec2(at[2], at[3]));
    for free in [picture(60.0, 800.0), picture(500.0, 1240.0), picture(400.0, 800.0)] {
        let at = float(beside(CANVAS, free).expect("room beside it"));
        assert!(!at.intersects(free) && CANVAS.contains_rect(at), "{at:?} by {free:?}");
    }
    assert_eq!(beside(CANVAS, picture(60.0, 1240.0)), None);
}

#[test]
fn without_room_it_is_a_tab_with_the_layers() {
    let tree = docks::default_tree();
    assert_eq!(home(&tree, None), Drop::Into("layers".into()));
    assert_eq!(home(&Tree::default(), None), Drop::Edge(Side::Right));
    let at = [1.0, 2.0, 3.0, 4.0];
    assert_eq!(home(&tree, Some(at)), Drop::Float(at));
}

/// A stroke while a blur is open goes on the layer without the blur, as a step of its own, and the blur is then made
/// again over it; Cancel leaves only the stroke.
#[cfg(feature = "m-engine")]
#[test]
fn painting_goes_under_an_open_filter() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 32, 32, [0u8, 0, 255, 255].repeat(32 * 32));
    let mut doc = paint.load_doc(&cx, id);
    let ctx = egui::Context::default();
    let clean = doc.as_ref().unwrap().buf.px.clone();
    paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::Blur);
    paint.adjust_tick(&ctx, &mut doc);

    paint.tool = Tool::Select;
    paint.begin_draw(doc.as_mut().unwrap(), 4, 4, 1, false, false);
    assert!(paint.drag.is_none(), "a tool that does not paint waits");

    paint.tool = Tool::Pencil;
    paint.set_color(1, [255, 0, 0]);
    let d = doc.as_mut().unwrap();
    paint.begin_draw(d, 16, 16, 1, false, false);
    paint.adjust_tick(&ctx, &mut doc);
    let d = doc.as_mut().unwrap();
    assert_eq!(d.buf.get(16, 16), [255, 0, 0, 255], "no blur while painting");
    paint.end_draw(d);
    let painted = d.buf.px.clone();
    paint.adjust_tick(&ctx, &mut doc);
    let d = doc.as_mut().unwrap();
    assert_ne!(d.buf.px, painted, "the blur is back");
    assert_eq!(paint.unpreviewed(d).expect("a preview").px, painted, "over the new stroke");

    paint.adjust_cancel(d);
    assert_eq!(d.buf.px, painted);
    paint.undo(d);
    assert_eq!(d.buf.px, clean, "the stroke is one undo step");
}

/// QA-0269: Hue and saturation opens at nothing after Apply and after Cancel; a filter keeps its last strength.
#[cfg(feature = "m-engine")]
#[test]
fn an_adjustment_starts_at_nothing_the_next_time() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 8, 8, [0u8, 0, 255, 255].repeat(64));
    let mut doc = paint.load_doc(&cx, id);
    let ctx = egui::Context::default();
    let clean = doc.as_ref().unwrap().buf.px.clone();
    for apply in [false, true] {
        paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::HueSat);
        assert_eq!(paint.adjust.hsbc, [0.0; 4]);
        paint.adjust.hsbc[0] = 120.0;
        paint.live.as_mut().unwrap().act = Some(apply);
        paint.adjust_tick(&ctx, &mut doc);
        assert!(paint.live.is_none());
        assert_eq!(doc.as_ref().unwrap().buf.px != clean, apply, "the change itself stays applied");
    }
    paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::HueSat);
    assert_eq!(paint.adjust.hsbc, [0.0; 4]);
    paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::Blur);
    paint.adjust.blur_px = 9.0;
    paint.live.as_mut().unwrap().act = Some(true);
    paint.adjust_tick(&ctx, &mut doc);
    paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::Blur);
    assert_eq!(paint.adjust.blur_px, 9.0);
}
