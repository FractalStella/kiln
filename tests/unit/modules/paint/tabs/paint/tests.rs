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
