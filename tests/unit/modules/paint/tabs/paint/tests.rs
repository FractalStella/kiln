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
#[ignore]
fn brush_and_layers_work_through_the_real_tab() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 64, 64, vec![0; 64 * 64 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    paint.tool = Tool::Brush;
    paint.opts.brush = soft::Soft { size: 9.0, steady: 0.6, ..soft::Soft::default() };
    paint.set_color(1, [200, 20, 20]);
    paint.begin_draw(&mut doc, 8, 20, 1, false, false);
    paint.move_draw(&mut doc, 50, 20, false);
    paint.end_draw(&mut doc);
    assert!(doc.buf.get(50, 20)[3] > 200, "the steadied brush still reaches where you let go");
    assert!(doc.buf.px.chunks(4).any(|p| p[3] > 10 && p[3] < 240), "smooth edge");
    paint.opts.sym_x = true;
    paint.begin_draw(&mut doc, 10, 40, 1, false, false);
    paint.end_draw(&mut doc);
    paint.opts.sym_x = false;
    assert!(doc.buf.get(10, 40)[3] > 0 && doc.buf.get(53, 40)[3] > 0, "mirrored");
    doc.stack.add(&mut doc.buf, None, None);
    paint.set_color(1, [20, 200, 20]);
    paint.begin_draw(&mut doc, 30, 20, 1, false, false);
    paint.end_draw(&mut doc);
    Paint::publish(&mut doc, &mut cx);
    let flat = cx.shared.texture(id).unwrap().rgba.to_vec();
    assert_eq!(&flat[(20 * 64 + 30) * 4..(20 * 64 + 30) * 4 + 3], &[20, 200, 20]);
    paint.docs.insert(id, doc);
    let saved: HashMap<String, Vec<u8>> = paint.save_entries(&mut cx).into_iter().collect();
    assert!(saved.contains_key(&format!("layers/{id}.json")) && saved.contains_key(&format!("layers/{id}_1.png")));
    let mut again = Paint::new(&gpu, &rs);
    again.load_entries(&saved, &mut cx);
    let mut back = again.load_doc(&cx, id).unwrap();
    assert_eq!(back.stack.list.len(), 2);
    back.stack.remove(&mut back.buf);
    assert_eq!(&back.stack.flat(&back.buf)[(20 * 64 + 30) * 4..(20 * 64 + 30) * 4 + 3], &[200, 20, 20]);
    let mut doc = paint.docs.remove(&id).unwrap();
    paint.undo(&mut doc);
    assert_eq!(doc.buf.get(30, 20)[3], 0);
}
#[test]
fn palette_parsing() {
    assert_eq!(parse_palette("GIMP Palette\n255 0 0 red\n#00ff00\n0000ff\n").len(), 3);
}

/// QA-0029: Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y through the real key handler, as the shell delivers them.
#[cfg(feature = "m-engine")]
#[test]
#[ignore]
fn ctrl_z_undoes_and_ctrl_y_redoes_through_the_key_handler() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 64, 64, vec![0; 64 * 64 * 4]);
    let mut doc = paint.load_doc(&cx, id).unwrap();
    paint.tool = Tool::Pencil;
    paint.set_color(1, [200, 20, 20]);
    paint.begin_draw(&mut doc, 8, 20, 1, false, false);
    paint.move_draw(&mut doc, 30, 20, false);
    paint.end_draw(&mut doc);
    assert!(doc.buf.get(20, 20)[3] > 0);
    let ctx = egui::Context::default();
    let press = |paint: &mut Paint, doc: &mut Doc, mods: egui::Modifiers, key: egui::Key| {
        let raw = egui::RawInput {
            events: vec![egui::Event::ModifiersChanged(mods), egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods }],
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| paint.handle_keys(ui, doc));
    };
    let ctrl = egui::Modifiers::COMMAND;
    press(&mut paint, &mut doc, ctrl, egui::Key::Z);
    assert_eq!(doc.buf.get(20, 20)[3], 0, "Ctrl+Z undoes the stroke");
    press(&mut paint, &mut doc, ctrl, egui::Key::Y);
    assert!(doc.buf.get(20, 20)[3] > 0, "Ctrl+Y redoes it");
    press(&mut paint, &mut doc, ctrl, egui::Key::Z);
    press(&mut paint, &mut doc, ctrl | egui::Modifiers::SHIFT, egui::Key::Z);
    assert!(doc.buf.get(20, 20)[3] > 0, "Ctrl+Shift+Z redoes it");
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
/// QA-0034: the lasso carries its selection the way the rectangle does.
/// QA-0033, QA-0035: Ctrl+D, Esc and a click away clear a selection made by any selection tool.
#[cfg(feature = "m-engine")]
#[test]
#[ignore]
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
    paint.sel = Some(Rect::new(10, 10, 4, 4));
    drag_with(&mut paint, &mut doc, Tool::Select, (11, 11), (31, 11));
    assert_eq!(doc.buf.get(31, 11), [255, 0, 0, 255], "the patch moved");
    assert_eq!(doc.buf.get(11, 11)[3], 0, "the first move cuts the source");
    drag_with(&mut paint, &mut doc, Tool::Select, (31, 11), (51, 11));
    assert_eq!(doc.buf.get(51, 11), [255, 0, 0, 255]);
    assert_eq!(doc.buf.get(31, 11), blue, "the second move puts back what was under it");
    assert_eq!(doc.buf.get(11, 11)[3], 0, "and does not cut again");
    // Undo takes the last move back: the patch is where it was before.
    paint.undo(&mut doc);
    assert_eq!(doc.buf.get(31, 11), [255, 0, 0, 255]);

    // Lasso: a loop selects, a drag inside carries it, a click away clears it.
    paint.deselect();
    paint.tool = Tool::Lasso;
    paint.begin_draw(&mut doc, 28, 8, 1, false, false);
    for p in [(36, 8), (36, 16), (28, 16)] {
        paint.move_draw(&mut doc, p.0, p.1, false);
    }
    paint.end_draw(&mut doc);
    assert!(paint.sel.is_some(), "the lasso made a selection");
    drag_with(&mut paint, &mut doc, Tool::Lasso, (31, 11), (31, 31));
    assert_eq!(doc.buf.get(31, 31), [255, 0, 0, 255], "the lasso moved its selection");
    assert!(paint.sel.is_some());
    drag_with(&mut paint, &mut doc, Tool::Lasso, (2, 60), (2, 60));
    assert!(paint.sel.is_none(), "a click away clears a lasso selection");

    // Ctrl+D and Esc.
    let ctx = egui::Context::default();
    let press = |paint: &mut Paint, doc: &mut Doc, mods: egui::Modifiers, key: egui::Key| {
        let raw = egui::RawInput {
            events: vec![egui::Event::ModifiersChanged(mods), egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods }],
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| paint.handle_keys(ui, doc));
    };
    paint.sel = Some(Rect::new(1, 1, 5, 5));
    press(&mut paint, &mut doc, egui::Modifiers::COMMAND, egui::Key::D);
    assert!(paint.sel.is_none() && paint.shape.is_none(), "Ctrl+D deselects");
    paint.sel = Some(Rect::new(1, 1, 5, 5));
    press(&mut paint, &mut doc, egui::Modifiers::NONE, egui::Key::Escape);
    assert!(paint.sel.is_none(), "Esc deselects");
}
