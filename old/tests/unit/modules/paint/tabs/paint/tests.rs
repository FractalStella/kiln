use super::*;
#[test]
fn saved_state_roundtrips() {
    let s = Saved::default();
    let j = serde_json::to_vec(&s).unwrap();
    let b: Saved = serde_json::from_slice(&j).unwrap();
    assert_eq!(b.palette.len(), 16);
    assert_eq!(b.c1, s.c1);
    assert!(serde_json::from_slice::<Saved>(b"{}").is_ok());
}
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn brush_and_layers_work_through_the_real_tab() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 64, 64, vec![0; 64 * 64 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    paint.tool = Tool::Brush;
    paint.pick_brush(soft::Soft { size: 9.0, steady: 0.6, ..soft::Soft::default() }.brush("test"));
    paint.set_color(1, [200, 20, 20]);
    paint.begin_draw(&mut doc, 8, 20, 1, false, false);
    paint.move_draw(&mut doc, 50, 20, false);
    paint.end_draw(&mut doc);
    assert!(doc.buf.get(50, 20)[3] > 200, "the steadied brush still reaches where you let go");
    assert!(doc.buf.px.chunks(4).any(|p| p[3] > 10 && p[3] < 240), "smooth edge");
    doc.stack.edit_rulers(&doc.buf, |r| r.sym.x = true);
    paint.begin_draw(&mut doc, 10, 40, 1, false, false);
    paint.end_draw(&mut doc);
    doc.stack.edit_rulers(&doc.buf, |r| r.sym.x = false);
    assert!(doc.buf.get(10, 40)[3] > 0 && doc.buf.get(53, 40)[3] > 0, "mirrored");
    doc.stack.add(&mut doc.buf, None, None);
    paint.set_color(1, [20, 200, 20]);
    paint.begin_draw(&mut doc, 30, 20, 1, false, false);
    paint.end_draw(&mut doc);
    Paint::publish(&mut doc, &mut cx);
    let flat = cx.shared.texture(id).unwrap().rgba.to_vec();
    assert_eq!(&flat[(20 * 64 + 30) * 4..(20 * 64 + 30) * 4 + 3], &[20, 200, 20]);
    paint.canvases.docs.insert(id, doc);
    let saved: HashMap<String, Vec<u8>> = paint.save_entries(&mut cx).into_iter().collect();
    assert!(saved.contains_key(&format!("layers/{id}.json")) && saved.contains_key(&format!("layers/{id}_1.png")));
    let mut again = Paint::new(&gpu, &rs);
    again.load_entries(&saved, &mut cx);
    let mut back = again.load_doc(&cx, id).unwrap();
    // The picture, the ruler layer that holds the symmetry, and the second layer.
    assert_eq!(back.stack.list.len(), 3);
    back.stack.remove(&mut back.buf);
    assert_eq!(&back.stack.flat(&back.buf)[(20 * 64 + 30) * 4..(20 * 64 + 30) * 4 + 3], &[200, 20, 20]);
    let mut doc = paint.canvases.docs.remove(&id).unwrap();
    paint.undo(&mut doc);
    assert_eq!(doc.buf.get(30, 20)[3], 0);
}
#[test]
fn palette_files_give_their_colours_in_order() {
    let gpl = "GIMP Palette\nName: Test\nColumns: 4\n255 0 0 red\n  12 34 56\tnamed\n#00ff00\n0000ff\nnot a colour\n";
    assert_eq!(parse_palette(gpl), vec![[255, 0, 0], [12, 34, 56], [0, 255, 0], [0, 0, 255]], "header and junk lines are skipped");
    assert_eq!(parse_palette("#FF8000 orange\n"), vec![[255, 128, 0]], "hex is read in either case, with a name after it");
}

/// Drags with `tool` from `from` to `to` through the same entry points the canvas uses.
#[cfg(feature = "m-engine")]
fn drag_with(paint: &mut Paint, doc: &mut Doc, tool: Tool, from: (i32, i32), to: (i32, i32)) {
    paint.tool = tool;
    paint.begin_draw(doc, from.0, from.1, 1, false, false);
    paint.move_draw(doc, to.0, to.1, false);
    paint.end_draw(doc);
}

/// QA-0032: a moved selection lifts once; moving it again does not cut a new hole where it was.
/// A Select or Lasso drag inside the selection moves its outline and leaves the pixels where they are.
/// QA-0033, QA-0035: Ctrl+D, Esc and a click away clear a selection made by any selection tool.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn selections_move_without_new_holes_and_clear_from_every_tool() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let blue = [0u8, 0, 255, 255];
    let id = paint.add_tex(&mut cx, "t", 64, 64, blue.repeat(64 * 64));
    let mut doc = paint.load_doc(&cx, id).unwrap();
    // A red patch, then the rectangle selection around it.
    doc.buf.begin();
    for y in 10..14 {
        for x in 10..14 {
            doc.buf.put(x, y, [255, 0, 0, 255]);
        }
    }
    doc.buf.end();
    paint.pick.sel = Some(Rect::new(10, 10, 4, 4));
    drag_with(&mut paint, &mut doc, Tool::Select, (11, 11), (13, 11));
    assert_eq!(paint.pick.sel, Some(Rect::new(12, 10, 4, 4)), "the outline moved");
    assert_eq!(doc.buf.get(10, 11), [255, 0, 0, 255], "the pixels did not");
    drag_with(&mut paint, &mut doc, Tool::Select, (13, 11), (11, 11));
    assert_eq!(paint.pick.sel, Some(Rect::new(10, 10, 4, 4)));
    drag_with(&mut paint, &mut doc, Tool::Move, (11, 11), (31, 11));
    assert_eq!(doc.buf.get(31, 11), [255, 0, 0, 255], "the patch moved");
    assert_eq!(doc.buf.get(11, 11)[3], 0, "the first move cuts the source");
    drag_with(&mut paint, &mut doc, Tool::Move, (31, 11), (51, 11));
    assert_eq!(doc.buf.get(51, 11), [255, 0, 0, 255]);
    assert_eq!(doc.buf.get(31, 11), blue, "the second move puts back what was under it");
    assert_eq!(doc.buf.get(11, 11)[3], 0, "and does not cut again");
    // Undo takes the last move back: the patch is where it was before.
    paint.undo(&mut doc);
    assert_eq!(doc.buf.get(31, 11), [255, 0, 0, 255]);

    // Lasso: a loop selects, a drag inside moves the outline, a click away clears it.
    paint.deselect();
    paint.tool = Tool::Lasso;
    paint.begin_draw(&mut doc, 28, 8, 1, false, false);
    for p in [(36, 8), (36, 16), (28, 16)] {
        paint.move_draw(&mut doc, p.0, p.1, false);
    }
    paint.end_draw(&mut doc);
    assert!(paint.pick.sel.is_some(), "the lasso made a selection");
    let before = paint.pick.sel.expect("a lasso selection");
    drag_with(&mut paint, &mut doc, Tool::Lasso, (31, 11), (31, 31));
    assert_eq!(paint.pick.sel, Some(Rect::new(before.x, before.y + 20, before.w, before.h)), "the lasso moved its outline");
    assert!(paint.pick.shape.as_ref().is_some_and(|s| s.holds(31, 31)), "with its shape");
    assert_ne!(doc.buf.get(31, 31), [255, 0, 0, 255], "and left the pixels");
    drag_with(&mut paint, &mut doc, Tool::Lasso, (2, 60), (2, 60));
    assert!(paint.pick.sel.is_none(), "a click away clears a lasso selection");

    // Ctrl+D and Esc (a fixed key, read by handle_keys).
    let ctx = egui::Context::default();
    let press = |paint: &mut Paint, doc: &mut Doc, mods: egui::Modifiers, key: egui::Key| {
        let raw = egui::RawInput {
            events: vec![
                egui::Event::ModifiersChanged(mods),
                egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods },
            ],
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| paint.handle_keys(ui, doc));
    };
    paint.pick.sel = Some(Rect::new(1, 1, 5, 5));
    // Ctrl+D is a shell action since QA-0119: the shell queues it, Paint runs it.
    paint.queued.push(actions::DESELECT.id);
    paint.run_queued(Some(&mut doc));
    assert!(paint.pick.sel.is_none() && paint.pick.shape.is_none(), "Ctrl+D deselects");
    paint.pick.sel = Some(Rect::new(1, 1, 5, 5));
    press(&mut paint, &mut doc, egui::Modifiers::NONE, egui::Key::Escape);
    assert!(paint.pick.sel.is_none(), "Esc deselects");

    // Ctrl+V with only a picture on the clipboard is a PasteImage event, with no text and no key (QA-0293).
    paint.pick.sel = Some(Rect::new(1, 1, 5, 5));
    paint.copy_sel(&doc);
    let layers = doc.stack.list.len();
    let image = std::sync::Arc::new(egui::ColorImage::filled([5, 5], egui::Color32::RED));
    let raw = egui::RawInput { events: vec![egui::Event::PasteImage(image)], ..Default::default() };
    let _ = ctx.run_ui(raw, |ui| paint.handle_keys(ui, &mut doc));
    assert_eq!(doc.stack.list.len(), layers + 1, "the picture is pasted as a layer");
    paint.xform_cancel(&mut doc);
    paint.deselect();

    // Fill selection's keys (Alt+Delete, Alt+Backspace) fill, and Backspace does not also erase.
    paint.pick.sel = Some(Rect::new(1, 1, 5, 5));
    paint.queued.push(actions::FILL.id);
    paint.run_queued(Some(&mut doc));
    let filled = doc.buf.get(3, 3);
    assert_eq!(filled[..3], paint.col.c1[..3], "filled with the main colour");
    press(&mut paint, &mut doc, egui::Modifiers::ALT, egui::Key::Backspace);
    assert_eq!(doc.buf.get(3, 3), filled);
}
#[test]
fn tool_buttons_show_their_name_and_hint_on_hover() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let mut h = Harness::builder().with_size(egui::vec2(300.0, 300.0)).with_step_dt(0.05).build_ui(|ui| {
        crate::theme::apply(ui.ctx());
        egui::Panel::left("tools_t").exact_size(48.0).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for (n, spec) in SPECS.iter().enumerate() {
                    let t = spec.tool;
                    let items = [crate::ui::dock::flyout::Item {
                        name: t.name().to_string(),
                        keys: String::new(),
                        hint: t.spec().hint.to_string(),
                    }];
                    let mut icon = |p: &egui::Painter, _: usize, c: Pos2, col: Color32| tool_icon(p, t, c, col);
                    crate::ui::dock::flyout::group(ui, "tools_t", n, crate::theme::GROUP_2, &items, None, None, &mut icon);
                }
            });
        });
    });
    h.run_steps(3);
    let tip = SPECS[0].hint;
    assert!(h.query_by_label_contains(tip).is_none());
    h.hover_at(egui::pos2(24.0, 20.0));
    h.run_steps(30);
    assert!(h.query_by_label_contains(tip).is_some(), "no tooltip for the first tool after hovering it");
}

/// QA-0122: on a 4K canvas with layers, lifting the pen publishes the picture from the all-layers view the canvas
/// already keeps (no full composite of every layer), and the unsaved check reads a revision instead of encoding
/// the layers.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn lifting_the_pen_on_a_4k_canvas_with_layers_stays_fast() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let (w, h) = (3840, 2160);
    let id = paint.add_tex(&mut cx, "4k", w, h, vec![255; (w * h * 4) as usize]);
    let (mut stack, mut live) = layers::Stack::with_background(w, h, vec![255; (w * h * 4) as usize]);
    stack.add(&mut live, None, None);
    let mut doc = paint.doc_from(id, 1, stack, live);
    assert!(doc.refresh_view(), "three layers draw through the view");
    paint.canvases.docs.insert(id, doc);
    let before = paint.revision();
    let mut doc = paint.canvases.docs.remove(&id).unwrap();
    paint.tool = Tool::Brush;
    paint.pick_brush(soft::Soft { size: 40.0, steady: 0.0, ..soft::Soft::default() }.brush("test"));
    paint.set_color(1, [20, 60, 200]);
    paint.begin_draw(&mut doc, 100, 100, 1, false, false);
    paint.move_draw(&mut doc, 900, 400, false);
    doc.refresh_view();
    paint.move_draw(&mut doc, 1800, 1200, false);
    paint.end_draw(&mut doc);
    // A pixel far from the stroke that no layer has: it stays only when nothing but the stroke is composed again.
    let mark = [1, 2, 3, 255];
    let corner = doc.buf.px.len() - mark.len();
    doc.view.as_mut().unwrap().px[corner..].copy_from_slice(&mark);
    Paint::publish(&mut doc, &mut cx);
    let full = doc.stack.flat(&doc.buf);
    let published = &cx.shared.texture(id).unwrap().rgba;
    assert!(published[..corner] == full[..corner], "the published picture is every layer");
    assert_eq!(published[corner..], mark, "publishing composed the whole canvas again");
    paint.canvases.docs.insert(id, doc);
    let t = std::time::Instant::now();
    let after = paint.revision();
    assert!(t.elapsed() < std::time::Duration::from_millis(20), "the revision took {:?}", t.elapsed());
    assert_ne!(before, after, "a stroke changes the revision");
    assert_eq!(after, paint.revision(), "nothing changed, same revision");
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn hidden_layers_take_no_paint_and_tile_selections_start_in_the_middle_copy() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 32, 16, vec![0; 32 * 16 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    paint.tool = Tool::Pencil;
    paint.set_color(1, [200, 20, 20]);
    doc.stack.list[doc.stack.active].shown = false;
    paint.begin_draw(&mut doc, 5, 5, 1, false, false);
    paint.end_draw(&mut doc);
    assert_eq!(doc.buf.get(5, 5)[3], 0, "QA-0071: a hidden layer takes no paint");
    doc.stack.list[doc.stack.active].shown = true;
    paint.begin_draw(&mut doc, 5, 5, 1, false, false);
    paint.end_draw(&mut doc);
    assert!(doc.buf.get(5, 5)[3] > 0, "a shown layer does");
    paint.tool = Tool::Select;
    assert_eq!(paint.tile_origin(&doc, -3, 20), (0, 0), "without the 3x3 preview nothing moves");
    paint.opts.tile = true;
    assert_eq!(paint.tile_origin(&doc, -3, 20), (-32, 16), "QA-0072: a click in a neighbouring copy counts in the middle one");
    assert_eq!(paint.tile_origin(&doc, 10, 4), (0, 0));
    paint.tool = Tool::Pencil;
    assert_eq!(paint.tile_origin(&doc, -3, 20), (0, 0), "only selections are folded");
}

/// QA-0163, QA-0158: Ctrl+T puts a box on the drawing, dragging a handle resizes it in one undo step, Esc puts it back,
/// and an imported picture waits in the box centred on the canvas.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn the_transform_box_resizes_cancels_and_places_imports() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 64, 64, vec![0; 64 * 64 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    let red = [255u8, 0, 0, 255];
    doc.buf.begin();
    for y in 10..14 {
        for x in 10..14 {
            doc.buf.put(x, y, red);
        }
    }
    doc.buf.end();
    paint.queued.push(actions::TRANSFORM.id);
    paint.run_queued(Some(&mut doc));
    assert!(paint.pick.xform.is_some(), "Ctrl+T opens the box on the drawn part of the layer");
    let ctx = egui::Context::default();
    let key = |paint: &mut Paint, doc: &mut Doc, key: egui::Key| {
        let raw = egui::RawInput {
            events: vec![egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| paint.handle_keys(ui, doc));
    };
    // Pull the bottom right handle from (14, 14) to (22, 22): the patch becomes twice as big, same top left.
    let x = paint.pick.xform.as_mut().unwrap();
    x.pull_for_test((1, 1), (22.0, 22.0));
    paint.xform_paint(&mut doc);
    assert_eq!(doc.buf.get(20, 20), red, "the patch grew");
    assert_eq!(doc.buf.get(25, 25)[3], 0);
    key(&mut paint, &mut doc, egui::Key::Escape);
    assert!(paint.pick.xform.is_none());
    assert_eq!(doc.buf.get(20, 20)[3], 0, "Esc puts the layer back");
    assert_eq!(doc.buf.get(11, 11), red);
    paint.queued.push(actions::TRANSFORM.id);
    paint.run_queued(Some(&mut doc));
    let x = paint.pick.xform.as_mut().unwrap();
    x.pull_for_test((1, 1), (22.0, 22.0));
    key(&mut paint, &mut doc, egui::Key::Enter);
    assert!(paint.pick.xform.is_none() && paint.pick.sel.is_some());
    assert_eq!(doc.buf.get(20, 20), red);
    paint.undo(&mut doc);
    assert_eq!(doc.buf.get(20, 20)[3], 0, "one undo step takes the whole transform back");
    assert_eq!(doc.buf.get(11, 11), red);
    // An imported picture sits centred, on its own layer, until it is applied.
    doc.stack.add(&mut doc.buf, None, Some("pic".into()));
    paint.place_import(&mut doc, Img { w: 8, h: 8, d: [0u8, 255, 0, 255].repeat(64) });
    assert_eq!(doc.buf.get(32, 32), [0, 255, 0, 255]);
    assert_eq!(doc.buf.get(2, 2)[3], 0, "not at the top left");
    paint.xform_commit(&mut doc);
    assert_eq!(doc.buf.get(32, 32), [0, 255, 0, 255]);
}

/// Ctrl+T then Enter with no change leaves a soft-edged selection's pixels as they were, and a moved selection keeps
/// its shape rather than becoming its bounding rectangle.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn the_transform_box_keeps_soft_pixels_and_the_selection_shape() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let red = [255u8, 0, 0, 255];
    let id = paint.add_tex(&mut cx, "t", 64, 64, red.repeat(64 * 64));
    let mut doc = paint.load_doc(&cx, id).unwrap();
    let soft = lasso::Shape::from_ellipse(Rect::new(10, 10, 20, 20)).and_then(|s| s.feathered(4, 64, 64)).unwrap();
    paint.pick.sel = Some(soft.area);
    paint.pick.shape = Some(soft);
    paint.start_transform(&mut doc);
    paint.xform_commit(&mut doc);
    assert!((0..64).all(|y| (0..64).all(|x| doc.buf.get(x, y) == red)), "nothing changed");
    let shape = paint.pick.shape.clone().expect("the selection keeps its shape");
    assert!(shape.cover(20, 20) > 200 && shape.cover(10, 10) < 64, "still round");
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "screenshots: set KILN_SHOTS and VK_ICD_FILENAMES (lavapipe) to run"]
fn paint_canvas_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    {
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        paint.add_tex(&mut cx, "t", 256, 256, vec![200; 256 * 256 * 4]);
    }
    for (name, size) in [("paint-canvas-1600", (1600, 900)), ("paint-canvas-1920", (1920, 1080)), ("paint-canvas-1100", (1100, 760))] {
        crate::modules::forge::tabs::forge::shots::png(&rs, &ctx, size, &std::path::Path::new(&dir).join(format!("{name}.png")), |ui| {
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
            paint.ui(ui, &mut cx);
        });
    }
}
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn snap_to_palette_moves_colours_or_says_why_not() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let mut px = vec![0u8; 8 * 8 * 4];
    for p in px.chunks_mut(4) {
        p.copy_from_slice(&[200, 30, 40, 255]);
    }
    let id = paint.add_tex(&mut cx, "t", 8, 8, px);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    paint.col.palette = vec![[255, 0, 0], [0, 0, 255]];
    paint.snap_to_palette(&mut doc);
    assert_eq!(&doc.buf.get(3, 3)[..3], &[255, 0, 0]);
    paint.snap_to_palette(&mut doc);
    assert!(paint.status.contains("already"), "{}", paint.status);
    paint.col.palette.clear();
    paint.snap_to_palette(&mut doc);
    assert!(paint.status.contains("empty"), "{}", paint.status);
}
/// Audit A2-A6: filters keep the canvas size, a marquee off the canvas is cut to it, Rotate turns every layer as
/// one undo step, undo mid-stroke does nothing, and cancelling a transform leaves no empty undo step.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn canvas_changes_keep_every_layer_and_one_undo_step() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let red = [255u8, 0, 0, 255];
    let id = paint.add_tex(&mut cx, "t", 64, 32, red.repeat(64 * 32));
    let mut doc = paint.load_doc(&cx, id).unwrap();
    // A selection hanging off the canvas: Invert works on the part inside and the canvas keeps its size.
    paint.pick.sel = Some(Rect::new(55, -10, 20, 30));
    paint.filter(&mut doc, false, |i| adjust::run(adjust::Kind::Invert, &adjust::Params::default(), i, 0, [0, 0]));
    assert_eq!((doc.buf.w, doc.buf.h), (64, 32));
    assert_eq!(doc.buf.get(60, 5), [0, 255, 255, 255]);
    assert_eq!(doc.buf.get(10, 5), red);
    // A marquee dragged from off one corner to off the same corner selects nothing.
    drag_with(&mut paint, &mut doc, Tool::Select, (-5, -5), (-2, -9));
    assert!(paint.pick.sel.is_none_or(|s| s.w > 0 && s.h > 0 && s.x >= 0 && s.y >= 0), "{:?}", paint.pick.sel);
    drag_with(&mut paint, &mut doc, Tool::Select, (70, 40), (60, 28));
    assert_eq!(paint.pick.sel, Some(Rect::new(60, 28, 4, 4)), "corners in either order, cut to the canvas");
    paint.deselect();
    // Rotate turns both layers and the canvas; one undo puts all of it back.
    doc.stack.add(&mut doc.buf, None, None);
    doc.buf.begin();
    doc.buf.put(1, 0, [0, 0, 255, 255]);
    doc.buf.end();
    doc.stack.wrote();
    let turn = layers::Remap::quarter(doc.buf.h);
    paint.reshape_canvas(&mut doc, ("rotate", "Rotate 90°"), turn, ops::rot90);
    assert_eq!((doc.buf.w, doc.buf.h), (32, 64));
    assert!(doc.stack.list.iter().all(|l| l.buf.as_ref().is_none_or(|b| (b.w, b.h) == (32, 64))));
    assert_eq!(doc.buf.get(31, 1), [0, 0, 255, 255], "the current layer turned");
    paint.undo(&mut doc);
    assert_eq!((doc.buf.w, doc.buf.h), (64, 32));
    assert_eq!(doc.buf.get(1, 0), [0, 0, 255, 255]);
    assert!(doc.stack.list.iter().all(|l| l.buf.as_ref().is_none_or(|b| (b.w, b.h) == (64, 32))));
    paint.redo(&mut doc);
    assert_eq!((doc.buf.w, doc.buf.h), (32, 64));
    paint.undo(&mut doc);
    // Undo while a stroke is under way waits for it.
    paint.tool = Tool::Pencil;
    paint.begin_draw(&mut doc, 5, 5, 1, false, false);
    let rows = doc.stack.steps().0.len();
    paint.undo(&mut doc);
    assert_eq!(doc.stack.steps().0.len(), rows);
    paint.end_draw(&mut doc);
    assert_eq!(doc.stack.steps().0.len(), rows + 1);
    // Esc on a transform leaves the history as it was.
    paint.queued.push(actions::TRANSFORM.id);
    paint.run_queued(Some(&mut doc));
    assert!(paint.pick.xform.is_some());
    paint.xform_cancel(&mut doc);
    paint.undo(&mut doc);
    assert_eq!(doc.stack.steps().0.len(), rows, "the undo took the stroke, not an empty transform step");
}
#[test]
fn palette_files_skip_comments_and_odd_text() {
    assert_eq!(parse_palette("; paint.net palette\nFF102030\n"), vec![[0x10, 0x20, 0x30]]);
    assert!(parse_palette("ééééééé\n# Faded colours\nabcdef12345\n").is_empty(), "no panic and no colours from words");
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn new_file_opens_the_new_canvas_window() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    assert!(paint.dialog.is_none());
    paint.started_new(&mut cx);
    assert!(matches!(paint.dialog, Some(Dialog::New(_))), "Ctrl+N in Paint ends in the New canvas window");
}

/// A pen pressure makes the brush smaller, never below one pixel; no pressure leaves it as set.
#[test]
fn pen_pressure_scales_the_size() {
    assert_eq!(pressed(12, None), 12);
    assert_eq!(pressed(12, Some(1.0)), 12);
    assert_eq!(pressed(12, Some(0.0)), 3);
    assert_eq!(pressed(1, Some(0.0)), 1);
}

/// A stroke keeps the tool and size it started with; a polygon's corners keep the mode of its first click; Delete
/// leaves a Keep alpha layer alone; only tools that lay colour add it to the recent colours.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn strokes_keep_their_start_and_erasing_respects_keep_alpha() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 32, 32, vec![0; 32 * 32 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    paint.set_color(1, [255, 0, 0]);
    paint.kit.tip_mut(Tool::Pencil).size = 1;
    paint.tool = Tool::Pencil;
    paint.begin_draw(&mut doc, 2, 2, 1, false, false);
    paint.tool = Tool::Eraser;
    paint.kit.tip_mut(Tool::Pencil).size = 9;
    paint.kit.tip_mut(Tool::Eraser).size = 9;
    paint.move_draw(&mut doc, 10, 2, false);
    paint.end_draw(&mut doc);
    assert!(doc.buf.get(10, 2)[3] > 0, "still the pencil");
    assert_eq!(doc.buf.get(10, 6)[3], 0, "at the size it started with");
    assert_eq!(paint.col.recent.first(), Some(&[255, 0, 0]));

    paint.set_color(1, [0, 255, 0]);
    paint.tool = Tool::Select;
    paint.begin_draw(&mut doc, 20, 20, 1, false, false);
    paint.end_draw(&mut doc);
    assert_eq!(paint.col.recent.first(), Some(&[255, 0, 0]), "a selection lays no colour");

    paint.deselect();
    paint.pick.sel = Some(Rect::new(25, 25, 4, 4));
    paint.tool = Tool::Lasso;
    paint.opts.lasso_poly = true;
    paint.opts.lasso_fill = false;
    for (k, p) in [(2, 4), (20, 4), (20, 20), (2, 20)].into_iter().enumerate() {
        paint.shift_held = k == 0;
        paint.begin_draw(&mut doc, p.0, p.1, 1, false, false);
        paint.end_draw(&mut doc);
    }
    paint.poly_close(&mut doc);
    let sel = paint.pick.sel.expect("a selection");
    assert!(sel.contains(26, 26) && sel.contains(10, 10), "Shift on the first corner adds the whole polygon");
    paint.opts.lasso_poly = false;

    doc.stack.list[doc.stack.active].keep_alpha = true;
    paint.deselect();
    paint.pick.sel = Some(Rect::new(0, 0, 4, 4));
    paint.col.c2 = [10, 200, 30];
    let alpha = doc.buf.get(2, 2)[3];
    paint.clear_sel(&mut doc);
    let px = doc.buf.get(2, 2);
    assert_eq!(px[3], alpha, "Keep alpha keeps the pixels");
    assert_eq!(&px[..3], &[10, 200, 30], "and fills them with the second colour, as in Photoshop");
    doc.stack.list[doc.stack.active].keep_alpha = false;
    paint.clear_sel(&mut doc);
    assert_eq!(doc.buf.get(2, 2)[3], 0, "without it they are erased");
}

/// The canvas picked in the middle of a frame was fitted with the size of the one it replaced.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn switching_canvas_fits_the_new_one() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    for (name, side) in [("large", 2048), ("small", 16)] {
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        paint.add_tex(&mut cx, name, side, side, vec![0; (side * side * 4) as usize]);
    }
    let mut zoom_after = |key: Option<egui::Key>| {
        let press = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        for events in [key.map(press).into_iter().collect(), vec![], vec![]] {
            let size = egui::vec2(1280.0, 800.0);
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), events, ..Default::default() };
            let _ = ctx.run_ui(input, |ui| show_tab(&mut paint, ui, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }));
        }
        paint.view.zoom
    };
    let small = zoom_after(None);
    let large = zoom_after(Some(egui::Key::PageUp));
    assert!(large < 1.0 && small > 1.0, "large {large}, small {small}");
    assert_eq!(zoom_after(Some(egui::Key::PageDown)), small);
}

/// New canvas and Import put the open canvas away themselves, and its selection once stayed over the new one.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn a_new_canvas_leaves_the_selection_on_the_one_before() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let first = paint.add_tex(&mut cx, "first", 32, 32, vec![0; 32 * 32 * 4]);
    let mut doc = paint.load_doc(&cx, first);
    // As in a frame of `ui`: the canvas is out drawing while the window makes the next one.
    paint.pick.doc_open = Some(first);
    paint.pick.sel = Some(Rect::new(0, 0, 32, 32));
    let second = paint.add_tex(&mut cx, "second", 8, 8, vec![0; 8 * 8 * 4]);
    paint.park(&mut doc);
    paint.pick.doc_open = None;
    assert_eq!((paint.pick.sel, paint.pick.sel_of), (None, Some(second)));
    paint.select_tex(first);
    assert_eq!(paint.pick.sel, Some(Rect::new(0, 0, 32, 32)));
}
/// PA-01 and PA-02: every filter's settings and buttons are in a panel that leaves the picture free.
#[cfg(feature = "m-engine")]
#[test]
fn every_adjustment_panel_shows_its_buttons_beside_the_picture() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let id = paint.add_tex(&mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }, "t", 64, 64, vec![128; 64 * 64 * 4]);
    let cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    for size in [egui::vec2(1024.0, 700.0), egui::vec2(1600.0, 900.0)] {
        // The picture fills the canvas, or leaves room beside it.
        for zoom in [12.0, 2.0] {
            let mut h = Harness::builder().with_size(size).build_ui_state(
                |ui, (paint, doc): &mut (&mut Paint, Option<Doc>)| {
                    crate::theme::apply(ui.ctx());
                    paint.view.canvas_rect = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(size.x - 344.0, size.y));
                    paint.view.page_px = egui::vec2(64.0, 64.0);
                    (paint.view.zoom, paint.view.pan) = (zoom, egui::vec2(20.0, 20.0));
                    paint.docks_ui(ui, &cx, doc, false);
                    paint.adjust_tick(ui.ctx(), doc);
                },
                (&mut paint, None),
            );
            let doc = h.state_mut().0.load_doc(&cx, id);
            h.state_mut().1 = doc;
            let picture = egui::Rect::from_min_size(pos2(20.0, 20.0), egui::Vec2::splat(64.0 * zoom));
            for kind in adjust::ADJUSTMENTS.into_iter().chain(adjust::FILTERS) {
                let (paint, doc) = h.state_mut();
                paint.adjust_open(doc.as_mut().expect("a canvas"), kind);
                h.run_steps(4);
                for label in ["Reset", "Cancel", "Apply"] {
                    let r = h.get_by_label_contains(label).rect();
                    let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), size);
                    assert!(screen.contains_rect(r), "{} at {size}: {label} is off the window at {r:?}", kind.name());
                    // A narrow window shuts the docks to icons and leaves it no other room.
                    let free = size.x < 1600.0 || !picture.intersects(r);
                    assert!(free, "{} at {size}: {label} covers the picture at {r:?}", kind.name());
                }
            }
        }
    }
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_templates() {
    for preset in docks::presets() {
        let name = format!("paint_template_{}", crate::test_support::shots::slug(&preset.name));
        crate::test_support::shots::window(&name, |gpu, rs| {
            let mut paint = Paint::new(gpu, rs);
            let mut shared = Shared::default();
            paint.add_tex(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, "t", 256, 256, vec![200; 256 * 256 * 4]);
            let layout = preset.layout.clone();
            let mut applied = false;
            move |ui, gpu, rs| {
                if !std::mem::replace(&mut applied, true) {
                    paint.apply_layout(ui.ctx(), &layout);
                }
                paint.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
            }
        });
    }
}

/// A save or autosave right after a stroke publishes it: Paint must know that change as its own, or the next frame
/// reads the canvas again and its undo history is gone.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn a_save_right_after_a_stroke_keeps_the_undo_history() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 64, 64, vec![0; 64 * 64 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    drag_with(&mut paint, &mut doc, Tool::Pencil, (8, 8), (20, 8));
    assert!(doc.push_at.get().is_some() && doc.stack.has_history());
    paint.canvases.docs.insert(id, doc);
    paint.save_entries(&mut cx);
    let doc = paint.sync(&mut cx).unwrap();
    assert!(doc.stack.has_history());
}

/// Opening a file can empty the shared pictures first: that reset is about the canvases before it, not the ones read.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn a_reset_logged_before_a_file_opened_leaves_its_layers() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 16, 16, vec![0; 16 * 16 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    doc.stack.add(&mut doc.buf, None, None);
    paint.canvases.docs.insert(id, doc);
    let saved: HashMap<String, Vec<u8>> = paint.save_entries(&mut cx).into_iter().collect();
    cx.shared.reset_textures();
    let mut opened = Paint::new(&gpu, &rs);
    opened.load_entries(&saved, &mut cx);
    opened.consume_shared_events(&mut cx);
    assert!(opened.canvases.kept.contains_key(&id), "the layers just read are still there");
    assert_eq!(opened.pick.sel_of, Some(id), "the selection belongs to the canvas that is open");
}

/// A file with several canvases once wrote the one in front over the picture of the others.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn every_open_canvas_has_its_own_picture_in_the_game() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let names =
        |paint: &mut Paint, cx: &mut TabCtx| -> Vec<String> { paint.game_pictures("hero", cx).into_iter().map(|f| f.name).collect() };
    let body = paint.add_tex(&mut cx, "body", 16, 16, vec![0; 16 * 16 * 4]);
    assert_eq!(names(&mut paint, &mut cx), ["hero.png"]);
    for name in ["sword/1", "Sword/1"] {
        paint.add_tex(&mut cx, name, 8, 8, vec![0; 8 * 8 * 4]);
    }
    let after = names(&mut paint, &mut cx);
    assert_eq!(after[0], "hero.png", "the first canvas keeps its picture whichever is in front");
    assert_eq!(after.len(), 3);
    assert!(after[1] == "hero sword_1.png" && after[1].to_lowercase() != after[2].to_lowercase(), "{after:?}");
    let saved: HashMap<String, Vec<u8>> = paint.save_entries(&mut cx).into_iter().collect();
    let mut opened = Paint::new(&gpu, &rs);
    opened.load_entries(&saved, &mut cx);
    assert_eq!(opened.main_canvas(), Some(body), "also after opening the file again");
}
