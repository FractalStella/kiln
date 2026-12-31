use super::*;

const SIDE: i32 = 128;

/// A canvas of two layers with `strokes` strokes of one undo tile each.
fn canvas(paint: &mut Paint, cx: &mut TabCtx, strokes: usize) -> u32 {
    let id = paint.add_tex(cx, "c", SIDE, SIDE, vec![255; (SIDE * SIDE * 4) as usize]);
    let mut d = paint.load_doc(cx, id).unwrap();
    d.stack.add(&mut d.buf, None, None);
    d.stack.track(true);
    for n in 0..strokes {
        d.buf.begin();
        d.buf.put(n as i32, 0, [9, 9, 9, 255]);
        assert!(d.buf.end());
        d.stack.wrote();
    }
    paint.canvases.docs.insert(id, d);
    id
}

#[test]
fn the_canvases_beside_the_current_one_give_up_undo_steps_evenly() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, mut shared) = (Paint::new(&gpu, &rs), crate::modules::Shared::default());
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let [old, new, cur] = [0; 3].map(|_| canvas(&mut paint, &mut cx, 5));
    paint.canvases.used.extend([(old, 1), (new, 2)]);
    paint.canvases.cur = Some(cur);
    let tile = (buf::TILE * buf::TILE * 4) as usize;
    let left = |p: &Paint| [old, new, cur].map(|id| p.canvases.docs[&id].buf.undo_len());
    paint.fit_undo_in(15 * tile);
    assert_eq!(left(&paint), [5, 5, 5], "what fits stays");
    paint.fit_undo_in(11 * tile);
    assert_eq!(left(&paint), [3, 3, 5]);
    let d = paint.canvases.docs.get_mut(&new).unwrap();
    let mut undone = 0;
    while d.buf.can_undo() && d.stack.undo(&mut d.buf) {
        undone += 1;
    }
    assert_eq!(undone, 3, "the steps that are left still undo");
}

#[test]
fn a_canvas_beside_the_current_one_looks_the_same_flat() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, mut shared) = (Paint::new(&gpu, &rs), crate::modules::Shared::default());
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let [old, new, cur] = [0; 3].map(|_| canvas(&mut paint, &mut cx, 3));
    let now = crate::util::time::unix_now();
    paint.canvases.used.extend([(old, 1), (new, now)]);
    paint.canvases.cur = Some(cur);
    assert_eq!(paint.flat_on_board_in(&[old, new], 0), [old], "one just left keeps its layers");
    assert!(paint.flat_on_board_in(&[new], 0).is_empty(), "one that is not on screen does not count");
    assert!(paint.flat_on_board_in(&[old, new], usize::MAX / 2).is_empty());

    let d = paint.canvases.docs.get_mut(&old).unwrap();
    d.show(&gpu, true);
    assert!(d.shown_on_gpu);
    while d.show_flat(&gpu, Instant::now()).is_none() {}
    assert!(d.layers_gpu.is_none() && !d.shown_on_gpu);
    let flat = d.stack.flat(&d.buf);
    assert_eq!(d.view.as_ref().unwrap().px, flat);
    // A later change goes to the texture too, and only its part.
    let copied = d.gpu.uploaded_bytes;
    d.buf.begin();
    d.buf.put(5, 5, [1, 2, 3, 255]);
    d.buf.end();
    assert!(d.show_flat(&gpu, Instant::now()).is_some());
    assert_eq!(d.gpu.uploaded_bytes - copied, 4);
    // Until a bigger change is composed whole, the last picture stays: nothing of it is copied.
    let copied = d.gpu.uploaded_bytes;
    d.buf.dirty = Some(d.buf.full());
    assert!(d.show_flat(&gpu, Instant::now()).is_some());
    assert!(d.stale.is_some() && d.gpu.uploaded_bytes == copied);
    d.show(&gpu, true);
    assert!(d.shown_on_gpu, "the layers come back when it is the current canvas again");
    d.stack.list[0].effects.wiggle.on = true;
    assert!(d.show_flat(&gpu, Instant::now()).is_none(), "a layer that shakes does not go still");
}
