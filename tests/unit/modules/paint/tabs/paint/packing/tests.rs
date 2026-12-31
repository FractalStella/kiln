use super::*;

/// A canvas with three layers and a mask, and one in the trash.
fn bench<'a>(paint: &mut Paint, cx: &mut TabCtx<'a>) -> u32 {
    let gone = paint.add_tex(cx, "gone", 16, 16, vec![9; 16 * 16 * 4]);
    let mut doc = paint.load_doc(cx, gone).unwrap();
    doc.stack.add(&mut doc.buf, Some([1, 2, 3, 255].repeat(16 * 16)), None);
    Paint::publish(&mut doc, cx);
    paint.canvases.docs.insert(gone, doc);
    paint.take_out(cx, vec![trash::Gone { id: gone, tab: None }], false);
    let id = paint.add_tex(cx, "t", 16, 16, vec![255; 16 * 16 * 4]);
    let mut doc = paint.load_doc(cx, id).unwrap();
    for n in 1..3u8 {
        doc.stack.add(&mut doc.buf, Some([n * 40, 60, 90, 128].repeat(16 * 16)), None);
    }
    Paint::publish(&mut doc, cx);
    paint.canvases.docs.insert(id, doc);
    id
}

fn sorted(mut all: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    all.sort();
    all
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn an_autosave_holds_what_a_save_holds_from_the_moment_it_began() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = bench(&mut paint, &mut cx);
    cx.shared.autosave.later = Some(vec![]);
    let mut autosaved = paint.save_entries(&mut cx);
    let later = cx.shared.autosave.later.take().unwrap();
    assert!(!autosaved.iter().any(|(name, _)| name.ends_with(".png")), "no picture is packed on the window's thread");
    let saved = paint.save_entries(&mut cx);
    let d = paint.canvases.docs.get_mut(&id).unwrap();
    let all = d.buf.full();
    d.buf.touch(all);
    d.buf.px.fill(7);
    autosaved.extend(later.into_iter().flat_map(|make| make()));
    assert!(saved.iter().any(|(name, _)| *name == format!("layers/{id}_2.png")));
    assert!(saved.iter().any(|(name, _)| name.starts_with("trash/")));
    assert!(sorted(autosaved) == sorted(saved));
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn layers_are_copied_one_a_frame_before_an_autosave() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    bench(&mut paint, &mut cx);
    cx.shared.autosave.soon = true;
    let mut frames = 0;
    loop {
        cx.shared.autosave.copying = false;
        paint.copy_for_autosave(&mut cx);
        frames += 1;
        assert_eq!(lock(&paint.canvases.copies).len(), frames);
        if !cx.shared.autosave.copying {
            break;
        }
    }
    assert_eq!(frames, 5, "three layers here, two in the trash");
    // A canvas read from a file has its pictures packed already.
    let saved: HashMap<String, Vec<u8>> = paint.save_entries(&mut cx).into_iter().collect();
    cx.shared.autosave.soon = false;
    paint.copy_for_autosave(&mut cx);
    assert!(lock(&paint.canvases.copies).is_empty(), "no copy stays in memory");
    let mut opened = Paint::new(&gpu, &rs);
    opened.load_entries(&saved, &mut cx);
    let id = *opened.canvases.kept.keys().next().unwrap();
    let doc = opened.load_doc(&cx, id).unwrap();
    opened.canvases.docs.insert(id, doc);
    cx.shared.autosave.soon = true;
    opened.copy_for_autosave(&mut cx);
    assert!(lock(&opened.canvases.copies).is_empty());
    let again: HashMap<String, Vec<u8>> = opened.save_entries(&mut cx).into_iter().collect();
    for (name, bytes) in saved.iter().filter(|(name, _)| name.starts_with("layers/") && name.ends_with(".png")) {
        assert!(again.get(name) == Some(bytes), "{name}");
    }
}

/// The picture for the other modules is composed some rows a frame, also while the drawing goes on.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn a_picture_composed_in_parts_is_the_whole_picture() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 200, 300, vec![255; 200 * 300 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    doc.stack.add(&mut doc.buf, None, None);
    let k = doc.stack.active;
    doc.stack.list[k].effects.shadow.on = true;
    let dab = |doc: &mut Doc, x: i32, y: i32| {
        doc.buf.touch(Rect::new(x, y, 40, 40));
        for (px, py) in (0..1600).map(|i| (x + i % 40, y + i / 40)) {
            doc.buf.put(px, py, [200, 30, 30, 255]);
        }
    };
    dab(&mut doc, 20, 10);
    dab(&mut doc, 120, 240);
    let past = Instant::now();
    assert!(!doc.refresh_view_until(past), "300 rows are more than one part");
    // Over a part that is done already.
    dab(&mut doc, 60, 5);
    let mut parts = 1;
    while !doc.refresh_view_until(past) {
        parts += 1;
        assert!(parts < 20);
    }
    let want = doc.stack.flat(&doc.buf);
    assert!(doc.view.as_ref().unwrap().px == want);
    Paint::publish(&mut doc, &mut cx);
    assert!(*cx.shared.texture(id).unwrap().rgba == want);
}
