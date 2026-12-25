use super::pictures::picture_size;
use super::*;
fn titles(b: &Board, bd: usize, col: usize) -> Vec<String> {
    b.doc.boards[bd].columns[col].cards.iter().map(|c| c.title.clone()).collect()
}
#[test]
fn cards_move_and_export() {
    let mut b = Board::fresh();
    let ids: Vec<u32> = ["a", "b", "c"].iter().map(|t| b.new_card(0, 0, t, 0, None)).collect();
    b.move_cards(0, &[ids[0]], 0, 0, None, None);
    assert_eq!(titles(&b, 0, 0), vec!["b", "c", "a"]);
    b.move_cards(0, &[ids[2]], 0, 0, Some(ids[1]), None);
    assert_eq!(titles(&b, 0, 0), vec!["c", "b", "a"]);
    b.move_cards(0, &[ids[2]], 0, 3, None, None);
    assert_eq!(titles(&b, 0, 3), vec!["c"]);
    assert_eq!(b.picked, vec![ids[2]]);
    assert!(card(&b.doc.boards[0], ids[2]).unwrap().log.iter().any(|l| l.1 == "Backlog → Review"));
    {
        let c = card_mut(&mut b.doc.boards[0], ids[2]).unwrap();
        c.labels = vec![4];
        c.checks = vec![(true, "x".into()), (false, "y, z".into())];
        c.priority = 3;
    }
    let csv = b.csv(0);
    assert!(csv.contains("KLN-3,Task,c,Review,High,,Bug,,,,1/2,,,"), "{csv}");
    b.filter = "bug".into();
    let f = b.flt();
    let bd = &b.doc.boards[0];
    let bl = blocked_set(bd);
    assert!(shows(&f, bd, &bd.columns[3], &bd.columns[3].cards[0], &bl) && !shows(&f, bd, &bd.columns[0], &bd.columns[0].cards[0], &bl));
    b.picked = vec![ids[2]];
    b.run("delete");
    assert!(b.doc.boards[0].columns[3].cards.is_empty());
    let mut b = Board::fresh();
    let ids: Vec<u32> = (0..4).map(|i| b.new_card(0, 0, &i.to_string(), 0, None)).collect();
    b.click(0, ids[0], egui::Modifiers::NONE, &ids);
    b.click(0, ids[2], egui::Modifiers::SHIFT, &ids);
    assert_eq!(b.picked.len(), 3);
    b.click(0, ids[1], egui::Modifiers::COMMAND, &ids);
    assert_eq!(b.picked.len(), 2);
    b.add_image(2, 2, vec![255; 16]);
    assert!(b.imgs.is_empty());
    b.move_cards(0, &b.picked_ids(), 0, 2, None, None);
    assert_eq!(titles(&b, 0, 2), vec!["0", "2"]);
    b.picked = vec![ids[1]];
    b.add_image(2, 2, vec![255; 16]);
    assert_eq!(card(&b.doc.boards[0], ids[1]).unwrap().images.len(), 1);
}
#[test]
fn boards_tabs_and_transfer() {
    let mut b = Board::fresh();
    let a = b.new_card(0, 1, "art", 0, None);
    let kid = b.new_card(0, 1, "kid", a, None);
    card_mut(&mut b.doc.boards[0], a).unwrap().labels = vec![0];
    b.run("board");
    assert_eq!((b.doc.boards.len(), b.open.clone(), b.active), (2, vec![0, 1], 1));
    b.doc.boards[1].labels.clear();
    b.move_cards(0, &[a], 1, 0, None, None);
    let moved = &b.doc.boards[1].columns[0].cards[0];
    assert_eq!((moved.id, moved.title.as_str(), moved.labels.clone()), (1, "art", vec![0]));
    assert_eq!(b.doc.boards[1].labels[0].0, "Art");
    assert_eq!(card(&b.doc.boards[0], kid).unwrap().parent, 0, "link to a card on another board is dropped");
    b.delete_board(0);
    assert_eq!((b.doc.boards.len(), b.open.clone(), b.active), (1, vec![0], 0));
    let mut b = Board::fresh();
    b.run("board");
    b.new_card(1, 0, "x", 0, None);
    let e: HashMap<String, Vec<u8>> = b
        .all_entries()
        .into_iter()
        .chain([("view.json".to_string(), serde_json::to_vec(&Open { open: vec![1, 0], active: 1, split: Some(0) }).unwrap())])
        .collect();
    let mut c = Board::fresh();
    let n = c.import(files::read_boards(&e, &c.imgs).unwrap());
    assert_eq!((n, c.doc.boards.len()), (2, 3));
    let mut d = Board::fresh();
    d.doc = Doc::default();
    let e2 = e.clone();
    {
        let mut doc: Doc = serde_json::from_slice(&e2["boards.json"]).unwrap();
        repair(&mut doc);
        d.doc = doc;
    }
    assert_eq!(titles(&d, 1, 0), vec!["x"]);
}
#[test]
fn old_files_migrate() {
    let old = r#"{"columns":[{"name":"Backlog","cards":[{"title":"a","priority":2},{"title":"b"}]},{"name":"Done","cards":[{"title":"c"}]}],"labels":[["Art",[1,2,3]]],"next_img":0}"#;
    let doc = migrate(serde_json::from_str(old).unwrap());
    let bd = &doc.boards[0];
    assert_eq!(bd.columns[0].cards.iter().map(|c| (c.id, c.priority)).collect::<Vec<_>>(), vec![(1, 3), (2, 1)]);
    assert_eq!((bd.columns[1].state, bd.next_id), (3, 3));
    assert_eq!(days("2026-11-16"), Some(20773));
    assert_eq!(ymd(20773), "2026-11-16");
    assert_eq!(shift("2026-12-30", 3), "2027-01-02");
}
#[test]
fn lanes_set_values() {
    let mut c = Card::default();
    set_lane(&mut c, 1, "Kit");
    set_lane(&mut c, 2, "4");
    set_lane(&mut c, 3, "1");
    set_lane(&mut c, 5, "2");
    assert_eq!((c.who.as_str(), c.priority, c.kind, c.labels.clone()), ("Kit", 4, 1, vec![2]));
    assert_eq!(lane_val(&c, 1), "Kit");
    let mut v = vec!["".to_string(), "b".into(), "A".into()];
    v.sort_by_key(|x| lane_sort(1, x));
    assert_eq!(v, vec!["A", "b", ""]);
}
#[test]
fn a_new_card_shows_under_filters() {
    let mut b = Board::fresh();
    // The Board view asks for a title first.
    b.view = View::List;
    b.quick.who = "Ash".into();
    b.run("card");
    let id = b.picked[0];
    assert_eq!(card(&b.doc.boards[0], id).unwrap().who, "Ash");
    assert_eq!(b.quick.who, "Ash", "the card fits the owner filter");
    b.filter = "no such text".into();
    b.run("card");
    assert!(b.filter.is_empty() && b.quick.who.is_empty(), "filters that would hide it go off");
}
#[test]
fn a_delete_offers_undo_through_the_shell_history() {
    let mut b = Board::fresh();
    let id = b.new_card(0, 0, "keep me", 0, None);
    b.picked = vec![id];
    b.run("delete");
    assert!(card(&b.doc.boards[0], id).is_none());
    let d = b.deleted.as_ref().unwrap();
    assert_eq!(d.what, "Deleted “keep me”");
    assert!(d.after == b.doc);
    b.run("board");
    b.new_card(1, 0, "elsewhere", 0, None);
    assert!(b.deleted.as_ref().unwrap().after != b.doc, "a change on another board withdraws the offer");
}
#[test]
fn empty_columns_and_archive_say_why() {
    let mut b = Board::fresh();
    let id = b.new_card(0, 0, "art", 0, None);
    b.filter = "zzz".into();
    let f = b.flt();
    let bd = &b.doc.boards[0];
    assert_eq!(hidden_note(&f, bd, &bd.columns[0], None, &blocked_set(bd)).as_deref(), Some("1 hidden by filters"));
    card_mut(&mut b.doc.boards[0], id).unwrap().archived = true;
    let (rows, hidden) = archived_rows(&f, &b.doc.boards[0]);
    assert_eq!((rows.len(), hidden), (0, 1));
}
#[test]
fn settings_stay_on_screen_and_close_with_esc() {
    let mut b = Board::fresh();
    b.settings = Some(0);
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 700.0));
    let frame = |b: &mut Board, events| {
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            crate::theme::apply(ui.ctx());
            b.settings_window(ui.ctx());
        });
    };
    for _ in 0..4 {
        frame(&mut b, vec![]);
    }
    let window = ctx.memory(|m| m.area_rect(egui::Id::unique(("kiln_dialog", "Board settings")))).expect("the window is open");
    assert!(screen.contains_rect(window), "{window:?}");
    let esc = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    frame(&mut b, vec![esc]);
    assert_eq!(b.settings, None);
}
#[test]
fn opening_the_settings_does_not_change_the_board() {
    let mut b = Board::fresh();
    let bd = &mut b.doc.boards[0];
    (bd.kinds, bd.prios, bd.key) = (vec![], vec![], "own-key".into());
    let before = b.doc.clone();
    b.settings = Some(0);
    let ctx = egui::Context::default();
    for _ in 0..3 {
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::theme::apply(ui.ctx());
            b.settings_window(ui.ctx());
        });
    }
    assert!(b.settings == Some(0) && b.doc == before);
}
#[test]
fn a_card_added_by_a_click_elsewhere_is_not_picked() {
    let mut b = Board::fresh();
    let ctx = egui::Context::default();
    let add = |pick| Act::New { b: 0, col: 0, title: "new".into(), parent: 0, lane: None, pick };
    let clicked = b.new_card(0, 0, "clicked", 0, None);
    b.apply(vec![Act::Pick(0, clicked, Default::default(), vec![clicked])], &ctx);
    b.apply(vec![add(false)], &ctx);
    assert_eq!(b.picked, [clicked]);
    b.apply(vec![add(true)], &ctx);
    assert!(b.picked.len() == 1 && b.picked[0] > clicked, "Enter picks the new card");
}
#[test]
fn a_draft_stays_with_its_card_through_undo() {
    let mut b = Board::fresh();
    b.commit_now();
    let id = b.new_card(0, 0, "first", 0, None);
    b.drafts.insert((0, id), Default::default());
    b.step_board(false);
    assert_eq!(b.new_card(0, 0, "second", 0, None), id, "the number is given out again");
    assert!(!b.drafts.contains_key(&(0, id)), "without what was written on the first card");
    b.commit_now();
    // A deleted card comes back with its draft.
    b.drafts.insert((0, id), Default::default());
    b.picked = vec![id];
    b.run("delete");
    b.step_board(false);
    assert!(b.drafts.contains_key(&(0, id)));
    // Boards move when one before them goes and comes back.
    b.run("board");
    b.commit_now();
    b.drafts.clear();
    b.drafts.insert((1, 1), Default::default());
    b.delete_board(0);
    assert!(b.drafts.contains_key(&(0, 1)));
    b.step_board(false);
    assert!(b.drafts.contains_key(&(1, 1)));
    b.step_board(true);
    assert!(b.drafts.contains_key(&(0, 1)));
}
#[test]
fn closing_a_tab_keeps_the_board_and_a_valid_one_open() {
    let mut b = Board::fresh();
    b.run("board");
    b.run("board");
    b.run("split");
    assert_eq!((b.active, b.split), (2, Some(0)));
    let close = |b: &mut Board, k: usize| {
        let next = crate::ui::open_items::close(&mut b.open, &k, Some(&b.active));
        b.tabs_changed(next);
    };
    close(&mut b, 2);
    assert_eq!((b.open.clone(), b.active, b.split), (vec![0, 1], 1, Some(0)));
    close(&mut b, 1);
    assert_eq!((b.open.clone(), b.active, b.split, b.doc.boards.len()), (vec![0], 0, None, 3));
}
#[test]
fn only_a_late_open_card_has_a_red_date() {
    assert_eq!(due_ink("2026-12-01", "2026-12-02", false), theme::DANGER);
    for due in ["2026-12-02", "", "soon"] {
        assert_eq!(due_ink(due, "2026-12-02", false), theme::TEXT_SECONDARY, "{due}");
    }
    assert_eq!(due_ink("2026-12-01", "2026-12-02", true), theme::TEXT_MUTED);
}
#[test]
fn a_picture_opens_inside_the_board() {
    let room = vec2(700.0, 500.0);
    for picture in [vec2(4000.0, 300.0), vec2(300.0, 4000.0), vec2(40.0, 40.0)] {
        let size = picture_size(picture, room);
        assert!(size.x <= room.x && size.y <= room.y, "{picture:?} opens at {size:?}");
    }
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_picture_window() {
    crate::test_support::shots::window("board_picture", |_, _| {
        let mut board = Board::fresh();
        let rgba: Vec<u8> = [90, 120, 160, 255].repeat(320 * 200);
        board.imgs.insert(1, Img { png: Default::default(), rgba: std::sync::Arc::new(rgba), w: 320, h: 200, tex: None });
        board.pic = Some(1);
        let mut shared = crate::modules::Shared::default();
        move |ui, gpu, rs| {
            board.tex(ui.ctx(), 1);
            board.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
        }
    });
}

#[test]
fn the_status_a_card_has_does_not_move_it() {
    let mut b = Board::fresh();
    let ids: Vec<u32> = ["a", "b", "c"].iter().map(|t| b.new_card(0, 0, t, 0, None)).collect();
    b.move_cards(0, &[ids[2]], 0, 1, None, None);
    b.picked = vec![ids[0]];
    b.set_status(0);
    assert_eq!(titles(&b, 0, 0), ["a", "b"]);
    b.picked = vec![ids[0], ids[2]];
    b.set_status(0);
    assert_eq!(titles(&b, 0, 0), ["a", "b", "c"]);
    assert_eq!(b.picked, [ids[0], ids[2]], "all stay picked");
    b.set_status(3);
    assert_eq!((titles(&b, 0, 0), titles(&b, 0, 3)), (vec!["b".to_string()], vec!["a".to_string(), "c".to_string()]));
}

#[test]
fn undo_keeps_what_is_open_and_brings_pictures_back() {
    let mut b = Board::fresh();
    let id = b.new_card(0, 0, "crane", 0, None);
    b.picked = vec![id];
    b.add_image(2, 2, vec![255; 16]);
    b.commit_now();
    b.filter = "cr".into();
    b.view = View::List;
    b.picked = vec![id];
    let im = b.doc.boards[0].columns[0].cards[0].images[0];
    b.run("delete");
    b.step_board(false);
    assert_eq!(card(&b.doc.boards[0], id).unwrap().images, [im]);
    assert!(b.imgs.contains_key(&im) && b.view == View::List && b.filter == "cr");
    assert_eq!(b.past.next(false), crate::modules::UndoNext::Step(String::new()));
    b.step_board(true);
    assert!(card(&b.doc.boards[0], id).is_none());
    assert_eq!(b.past.next(true), crate::modules::UndoNext::Nothing);
}
#[test]
fn select_all_picks_what_the_view_shows() {
    let mut b = Board::fresh();
    let ids: Vec<u32> = (0..3).map(|k| b.new_card(0, k, "x", 0, None)).collect();
    card_mut(&mut b.doc.boards[0], ids[0]).unwrap().archived = true;
    b.doc.boards[0].columns[1].folded = true;
    b.run("selall");
    assert_eq!(b.picked, [ids[2]], "not the archived one, nor the one in a folded column");
    b.view = View::Archive;
    b.run("selall");
    assert_eq!(b.picked, [ids[0]]);
    b.view = View::List;
    b.run("selall");
    assert_eq!(b.picked, ids[1..]);
}
#[test]
fn a_lane_of_another_board_gives_its_own_label() {
    let mut b = Board::fresh();
    let id = b.new_card(0, 0, "x", 0, None);
    card_mut(&mut b.doc.boards[0], id).unwrap().labels = vec![0];
    b.run("board");
    b.doc.boards[1].labels = vec![("Late".into(), PALETTE[0]), ("Early".into(), PALETTE[1])];
    b.group = 5;
    b.move_cards(0, &[id], 1, 0, None, Some("1"));
    let bd = &b.doc.boards[1];
    let names: Vec<&str> = bd.columns[0].cards[0].labels.iter().map(|l| bd.labels[*l].0.as_str()).collect();
    assert_eq!(names, ["Early", "Art"]);
}
#[test]
fn a_picture_that_cannot_be_read_is_kept() {
    let mut b = Board::fresh();
    let id = b.new_card(0, 0, "x", 0, None);
    card_mut(&mut b.doc.boards[0], id).unwrap().images = vec![7];
    let mut e: HashMap<String, Vec<u8>> = b.all_entries().into_iter().collect();
    e.insert("img/7.png".into(), b"broken".to_vec());
    let mut c = Board::fresh();
    c.import(files::read_boards(&e, &c.imgs).unwrap());
    assert_eq!(files::own_file(c.doc.boards[1].clone(), 0, &c.imgs)[1].1, b"broken");
}
#[test]
fn a_copied_board_keeps_its_pictures_and_has_its_own_name() {
    let mut b = Board::fresh();
    let id = b.new_card(0, 0, "x", 0, None);
    b.picked = vec![id];
    b.add_image(2, 2, vec![255; 16]);
    b.run("dupboard");
    b.active = 0;
    b.run("dupboard");
    let names: Vec<(&str, &str)> = b.doc.boards.iter().map(|b| (b.name.as_str(), b.key.as_str())).collect();
    assert_eq!(names, [("Board", "KLN"), ("Board copy", "KLN2"), ("Board copy 2", "KLN3")]);
    assert_eq!(files::own_file(b.doc.boards[1].clone(), 0, &b.imgs).len(), 2);
}
#[test]
fn a_day_moves_both_dates_of_a_card() {
    let mut c = Card { start: "2026-12-01".into(), due: "2026-12-05".into(), ..Card::default() };
    move_dates(&mut c, Some(2), "2026-12-05");
    assert_eq!((c.start.as_str(), c.due.as_str()), ("2026-12-03", "2026-12-07"));
    let mut c = Card::default();
    move_dates(&mut c, Some(2), "2026-12-05");
    assert_eq!((c.start.as_str(), c.due.as_str()), ("", "2026-12-05"));
}
#[test]
fn a_file_edited_by_hand_is_put_right() {
    let mut doc: Doc =
        serde_json::from_str(r#"{"boards":[{"columns":[]},{"columns":[{"state":9,"cards":[{"priority":200,"kind":80}]}]}]}"#).unwrap();
    repair(&mut doc);
    assert_eq!(doc.boards[0].columns.len(), 1);
    let col = &doc.boards[1].columns[0];
    assert_eq!((col.state, col.cards[0].priority, col.cards[0].kind, col.cards[0].id), (4, 4, 5, 1));
}
