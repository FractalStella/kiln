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
    let doc = paint.load_doc(&cx, id).unwrap();
    paint.canvases.docs.insert(id, doc);
    assert!(paint.animations_given().is_empty(), "a still picture is a game file already");
    let d = paint.canvases.docs.get_mut(&id).unwrap();
    d.stack.add_frame(&mut d.buf);
    d.stack.add_frame(&mut d.buf);
    let frames = d.stack.frames().len();
    let uid = d.stack.frame_uid();
    let given = paint.animations_given();
    assert_eq!((given.len(), given[0].detail.clone()), (1, format!("{frames} frames")));
    let names: Vec<String> = (given[0].files)().into_iter().map(|f| f.0).collect();
    assert_eq!(names.len(), frames + 2, "every frame, the strip and its SpriteFrames: {names:?}");
    let kept = |p: &Paint| -> HashMap<(u32, u32), Arc<Vec<u8>>> {
        p.frames.given.lock().unwrap().iter().map(|(k, (_, px))| (*k, px.clone())).collect()
    };
    let before = kept(&paint);
    let d = paint.canvases.docs.get_mut(&id).unwrap();
    d.buf.begin();
    d.buf.put(1, 1, [255, 0, 0, 255]);
    d.buf.end();
    paint.animations_given();
    let after = kept(&paint);
    for (k, px) in &before {
        assert_eq!(Arc::ptr_eq(px, &after[k]), k.1 != uid, "only the frame painted on is drawn again");
    }
}
