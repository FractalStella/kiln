use super::*;
#[test]
fn pasted_plain_text_becomes_a_note() {
    let mut b = RefBoard::fresh();
    b.paste_text("remember the red scarf");
    assert_eq!(b.doc.items[0].text, "remember the red scarf");
}
fn picture(px: &[[u8; 4]]) -> coming::New {
    let png = crate::imgfmt::png(px.len() as u32, 1, &px.concat(), image::ExtendedColorType::Rgba8).unwrap();
    coming::New::read(png, String::new(), String::new()).unwrap()
}

#[test]
fn the_part_of_a_picture_under_a_point_follows_its_turn_and_mirror() {
    let it = Item { id: 1, w: 2, h: 1, ..Item::default() };
    let r = it.rect();
    let left = pos2(r.left() + 0.2, r.center().y);
    let near = |p: Option<Pos2>, x: f32| assert!((p.unwrap().x - x).abs() < 0.01, "{p:?} is not {x}");
    near(it.part_at(left), 0.1);
    near(Item { flip: true, ..it.clone() }.part_at(left), 0.9);
    let turned = Item { turn: 1, ..it.clone() };
    assert_eq!(turned.size(), vec2(1.0, 2.0));
    near(turned.part_at(pos2(turned.rect().center().x, turned.rect().top() + 0.2)), 0.1);
    assert_eq!(it.part_at(pos2(9.0, 9.0)), None);
}

#[test]
fn undo_gives_back_a_removed_picture_and_keeps_the_view() {
    let mut b = RefBoard::fresh();
    b.place(vec![picture(&[[1, 2, 3, 255]])], None);
    b.keep_step();
    let whole = b.doc.clone();
    b.zoom = 2.0;
    b.tool = Tool::Hand;
    b.doc.items.clear();
    let before = b.rev;
    assert_eq!(b.undo_next(false), UndoNext::Step("remove".into()), "also before the step is made");
    assert!(b.undo_step(false));
    assert_eq!(b.doc, whole);
    assert!(b.doc.items[0].file.is_some());
    assert_eq!((b.zoom, b.tool), (2.0, Tool::Hand));
    assert_ne!(b.rev, before);
    assert_eq!(b.undo_next(false), UndoNext::Step("add picture".into()));
    b.undo_step(true);
    assert!(b.doc.items.is_empty());
    assert_eq!(b.undo_next(true), UndoNext::Nothing);
}

#[test]
fn each_change_has_a_name_for_undo() {
    let mut b = RefBoard::fresh();
    b.place(vec![picture(&[[1, 2, 3, 255]])], None);
    b.note("a", pos2(0.0, 0.0));
    let name = |change: &dyn Fn(&mut Doc)| {
        let mut after = b.doc.clone();
        change(&mut after);
        step_name(&b.doc, &after)
    };
    assert_eq!(name(&|d| d.items[0].x += 5.0), "move");
    assert_eq!(name(&|d| d.items[1].text.push('b')), "write");
    assert_eq!(name(&|d| d.items.reverse()), "change order");
    assert_eq!(name(&|d| d.items[0].grey = true), "change");
    assert_eq!(name(&|d| d.picks.push([1, 2, 3])), "palette");
}

#[test]
fn a_locked_item_stays_when_the_board_is_arranged_or_it_is_turned() {
    let ctx = egui::Context::default();
    let view = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
    let mut b = RefBoard::fresh();
    b.place(vec![picture(&[[1, 2, 3, 255]]), picture(&[[1, 2, 3, 255]])], Some(pos2(500.0, 500.0)));
    b.doc.items[1].locked = true;
    let locked = b.doc.items[1].clone();
    for what in ["arrange", "turn"] {
        b.run(what, &ctx, view);
    }
    assert_eq!(b.doc.items[1], locked);
    assert_eq!((b.doc.items[0].x, b.doc.items[0].y), (0.0, 0.0));
}

#[test]
fn a_note_has_no_greys_and_no_mirror() {
    let ctx = egui::Context::default();
    let mut b = RefBoard::fresh();
    b.note("a", pos2(0.0, 0.0));
    let before = b.doc.clone();
    for what in ["grey", "flip"] {
        b.run(what, &ctx, Rect::EVERYTHING);
    }
    assert_eq!(b.doc, before);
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
fn the_bar_status_and_docks_draw_with_a_picture_a_note_and_nothing() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut b = RefBoard::fresh();
    for stage in 0..3 {
        match stage {
            1 => b.place(vec![picture(&[[255; 4]; 2])], None),
            2 => {
                let id = b.note("remember the red scarf, and everything else that does not fit on one line of a note", pos2(0.0, 0.0));
                b.edit(id);
            }
            _ => {}
        }
        b.todo.clear();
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
