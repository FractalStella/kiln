use super::*;

#[test]
fn every_frame_action_runs_and_others_do_not() {
    // `play_frames` is the module's own: it changes no canvas.
    let own = [actions::NEW_FRAME, actions::COPY_FRAME, actions::DELETE_FRAME, actions::FRAME_EARLIER];
    let own = own.iter().chain(&[actions::FRAME_LATER, actions::NEXT_FRAME, actions::PREV_FRAME]);
    let mut stack = layers::Stack::default();
    let mut buf = PixBuf::new(8, 8, vec![0; 8 * 8 * 4]);
    for a in own {
        assert!(run(a.id, &mut stack, &mut buf), "{}", a.id);
    }
    assert!(!run("duplicate_layer", &mut stack, &mut buf));
}

#[test]
fn the_library_gets_an_animated_canvas_and_only_changed_frames_are_drawn_again() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 8, 8, vec![0; 8 * 8 * 4]);
    let mut d = paint.load_doc(&cx, id).unwrap();
    d.stack.add_frame(&mut d.buf);
    d.stack.add_frame(&mut d.buf);
    let frames = d.stack.frames().len();
    let ctx = egui::Context::default();
    // One frame a pass.
    for n in 1..=frames {
        paint.animation_upkeep(&ctx, &d);
        assert_eq!(paint.frames.drawn[&id].len(), n);
        assert_eq!(paint.animations_given().len(), usize::from(n == frames), "offered once every frame is drawn");
    }
    let pictures = |p: &Paint| p.frames.made_for_library.lock().unwrap()[&id].pictures.clone();
    let before = pictures(&paint);
    let shown = d.stack.frames().iter().position(|k| d.stack.list[*k].uid == d.stack.frame_uid()).unwrap();
    d.buf.begin();
    d.buf.put(1, 1, [255, 0, 0, 255]);
    d.buf.end();
    paint.animation_upkeep(&ctx, &d);
    for (n, (a, b)) in before.iter().zip(pictures(&paint)).enumerate() {
        assert_eq!(Arc::ptr_eq(a, &b), n != shown, "only the frame painted on is drawn again");
    }
    paint.canvases.docs.insert(id, d);
    let given = paint.animations_given();
    assert_eq!((given.len(), given[0].detail.clone()), (1, format!("8 × 8, {frames} frames")));
    let names: Vec<String> = (given[0].files)().into_iter().map(|f| f.0).collect();
    assert_eq!(names.len(), frames + 2, "every frame, the strip and its SpriteFrames: {names:?}");
}

#[test]
fn a_still_canvas_is_not_offered() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 8, 8, vec![0; 8 * 8 * 4]);
    let d = paint.load_doc(&cx, id).unwrap();
    paint.animation_upkeep(&egui::Context::default(), &d);
    paint.canvases.docs.insert(id, d);
    assert!(paint.animations_given().is_empty(), "it is a game file already");
}

#[test]
fn an_open_animation_behind_another_canvas_is_offered_until_it_closes() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let ids = ["behind", "current"].map(|name| paint.add_tex(&mut cx, name, 8, 8, vec![0; 8 * 8 * 4]));
    let mut behind = paint.load_doc(&cx, ids[0]).unwrap();
    behind.stack.add_frame(&mut behind.buf);
    let frames = behind.stack.frames().len();
    let current = paint.load_doc(&cx, ids[1]).unwrap();
    paint.canvases.docs.insert(ids[0], behind);
    let ctx = egui::Context::default();
    // The current canvas has its turn first, then one frame a pass.
    for _ in 0..=frames {
        paint.animation_upkeep(&ctx, &current);
    }
    let given = paint.animations_given();
    assert_eq!(given.len(), 1);
    assert_eq!((given[0].files)().len(), frames + 2);
    paint.canvases.docs.remove(&ids[0]);
    paint.animation_upkeep(&ctx, &current);
    assert!(paint.animations_given().is_empty() && paint.frames.drawn.is_empty());
}
