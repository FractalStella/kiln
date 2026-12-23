use super::*;
#[test]
fn pasted_plain_text_becomes_a_note() {
    let mut b = RefBoard::fresh();
    b.paste_text("remember the red scarf");
    assert_eq!(b.doc.items[0].text, "remember the red scarf");
}
#[test]
fn pictures_are_placed_turned_and_sampled() {
    let mut b = RefBoard::fresh();
    let mut px = vec![0u8; 4 * 2 * 1];
    px[0..4].copy_from_slice(&[255, 0, 0, 255]);
    px[4..8].copy_from_slice(&[0, 0, 255, 255]);
    b.add_picture(2, 1, px, vec![]);
    let it = b.doc.items[0].clone();
    let r = it.rect();
    assert_eq!(it.scale, 1.0);
    assert_eq!(b.sample(&it, pos2(r.left() + 0.2, r.center().y)), Some([255, 0, 0]));
    assert_eq!(b.sample(&it, pos2(r.right() - 0.2, r.center().y)), Some([0, 0, 255]));
    let mut f = it.clone();
    f.flip = true;
    assert_eq!(b.sample(&f, pos2(r.left() + 0.2, r.center().y)), Some([0, 0, 255]));
    let mut t = it.clone();
    t.turn = 1;
    assert_eq!(t.size(), vec2(1.0, 2.0));
    assert_eq!(b.sample(&t, pos2(t.rect().center().x, t.rect().top() + 0.2)), Some([255, 0, 0]));
    b.add_picture(2, 1, vec![0; 8], vec![]);
    assert!(b.doc.items[1].x > r.right());
}

#[test]
fn a_picture_keeps_its_file_name() {
    let dir = std::env::temp_dir().join(format!("kiln_ref_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("harbour.png");
    std::fs::write(&file, crate::imgfmt::png(1, 1, &[1, 2, 3, 255], image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    let mut b = RefBoard::fresh();
    assert!(b.add_file(&file));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(b.doc.items[0].name, "harbour.png");
}

#[test]
fn a_new_note_is_low_and_grows_with_its_text() {
    let mut b = RefBoard::fresh();
    b.note("", pos2(50.0, 50.0));
    let it = &mut b.doc.items[0];
    assert_eq!(it.rect().center(), pos2(50.0, 50.0));
    assert_eq!(it.size(), vec2(NOTE_SIZE.x, NOTE_SIZE.y * NEW_NOTE));
    it.grow(200.0);
    assert!((it.size().y - 200.0 - 2.0 * NOTE_PAD).abs() < 0.01);
    it.grow(10.0);
    assert!(it.size().y > 200.0, "it never shrinks by itself");
}

#[test]
fn a_turned_note_keeps_the_room_for_its_text() {
    let mut b = RefBoard::fresh();
    b.note("red scarf", pos2(0.0, 0.0));
    let it = &mut b.doc.items[0];
    let before = it.size();
    it.quarter_turn();
    assert_eq!((it.size(), it.angle, it.turn), (before, 90.0, 0));
    for _ in 0..3 {
        it.quarter_turn();
    }
    assert_eq!(it.angle, 0.0);
}

#[test]
fn zooming_keeps_the_point_and_the_limits() {
    let mut b = RefBoard::fresh();
    let at = vec2(120.0, 80.0);
    let under = b.to_board(Pos2::ZERO, at.to_pos2());
    b.zoom_to(2.0, at);
    assert!((b.to_board(Pos2::ZERO, at.to_pos2()) - under).length() < 0.01);
    b.zoom_to(1000.0, at);
    assert_eq!(b.zoom, *ZOOM.end());
}

#[test]
fn every_action_has_its_own_id_and_keys() {
    for (k, a) in actions::ACTIONS.iter().enumerate() {
        for b in &actions::ACTIONS[k + 1..] {
            assert_ne!(a.id, b.id);
            assert!(a.keys.is_none() || a.keys != b.keys, "{} and {} share their keys", a.id, b.id);
        }
        assert!(a.keys.is_none_or(|k| crate::ui::keymap::reserved_for(&k).is_none()), "{} takes a key of Kiln's", a.id);
    }
}

#[test]
fn the_bar_status_and_docks_draw_with_a_picture_a_note_and_nothing() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut b = RefBoard::fresh();
    for stage in 0..3 {
        match stage {
            1 => b.add_picture(2, 1, vec![255; 8], vec![]),
            2 => {
                let id = b.note("remember the red scarf, and everything else that does not fit on one line of a note", pos2(0.0, 0.0));
                b.edit(id);
            }
            _ => {}
        }
        for _ in 0..3 {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 700.0)));
            theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
                b.bar(ui);
                b.status_bar(ui);
                b.docks_ui(ui);
                b.grow_notes(ui);
                b.note_editor(ui, Pos2::ZERO);
            });
        }
    }
    let note = &b.doc.items[1];
    assert!(note.size().y > NOTE_SIZE.y * NEW_NOTE, "two lines need more than one line's height");
    assert!(b.todo.is_empty(), "nothing runs by itself: {:?}", b.todo);
}
