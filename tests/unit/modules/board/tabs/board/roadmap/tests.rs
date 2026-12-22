use super::*;
#[test]
fn bars_move_and_stretch_without_turning_inside_out() {
    assert_eq!(dragged(Grab::Move, 10, 12, 3), (13, 15));
    assert_eq!(dragged(Grab::Start, 10, 12, 9), (12, 12));
    assert_eq!(dragged(Grab::End, 10, 12, -9), (10, 10));
    assert_eq!(dragged(Grab::End, 10, 12, 4), (10, 16));
    assert_eq!(span_of("2026-11-05", ""), span_of("", "2026-11-05"));
    assert_eq!(span_of("2026-11-09", "2026-11-05").map(|(a, z)| z - a), Some(4));
    assert_eq!(span_of("soon", ""), None);
}
#[test]
fn dragging_a_bar_by_hand_moves_the_card() {
    use egui_kittest::Harness;
    let mut board = Board::fresh();
    let today = today_s();
    let col = &mut board.doc.boards[0].columns[0];
    col.cards.clear();
    col.cards.push(Card {
        id: 900,
        title: "Drag me".into(),
        start: today.clone(),
        due: ymd(days(&today).unwrap() + 3),
        ..Default::default()
    });
    let f = Flt { text: String::new(), q: Default::default(), today: today.clone(), soon: today.clone() };
    let mut h = Harness::builder().with_size(vec2(1100.0, 500.0)).with_step_dt(0.02).build_ui_state(
        move |ui, board: &mut Board| {
            crate::theme::apply(ui.ctx());
            let mut acts = vec![];
            board.roadmap_view(ui, 0, 0, &f, &mut acts);
        },
        board,
    );
    h.run_steps(4);
    let start = days(&today).unwrap();
    let day = h.state().roadmap.day;
    let bar = h.ctx.read_response(egui::Id::unique(("roadmap_bar", 0usize, 0usize, 900u32))).expect("the card has a bar").rect;
    let from = bar.center();
    let to = from + vec2(day * 5.0, 0.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    h.hover_at(from + vec2(day * 2.0, 0.0));
    h.run_steps(1);
    h.hover_at(to);
    h.run_steps(1);
    h.drop_at(to);
    h.run_steps(2);
    let c = card(&h.state().doc.boards[0], 900).unwrap();
    assert_eq!((days(&c.start).unwrap() - start, days(&c.due).unwrap() - start), (5, 8), "{} to {}", c.start, c.due);
}
#[test]
fn waiting_cards_name_their_open_blockers() {
    let mut bd = Bd::default();
    bd.key = "K".into();
    bd.columns = vec![
        Column {
            state: 1,
            cards: vec![Card { id: 1, blocks: vec![3], ..Default::default() }, Card { id: 3, ..Default::default() }],
            ..Default::default()
        },
        Column { state: 3, cards: vec![Card { id: 2, blocks: vec![3], ..Default::default() }], ..Default::default() },
    ];
    assert_eq!(waits_for(&bd, 3).as_deref(), Some("K-1"), "finished blockers no longer count");
    assert_eq!(waits_for(&bd, 1), None);
}
#[test]
fn the_roadmap_opens_on_the_dated_cards() {
    use egui_kittest::Harness;
    let mut board = Board::fresh();
    let today = today_s();
    let now = days(&today).unwrap();
    let col = &mut board.doc.boards[0].columns[0];
    col.cards.clear();
    for (k, ago) in [36, 34, 32, 30, 24, 20].into_iter().enumerate() {
        col.cards.push(Card { id: 900 + k as u32, title: "Late".into(), due: ymd(now - ago), ..Default::default() });
    }
    let f = Flt { text: String::new(), q: Default::default(), today: today.clone(), soon: today };
    let mut h = Harness::builder().with_size(vec2(1024.0, 500.0)).build_ui_state(
        move |ui, board: &mut Board| {
            crate::theme::apply(ui.ctx());
            board.roadmap_view(ui, 0, 0, &f, &mut vec![]);
        },
        board,
    );
    h.run_steps(4);
    for id in 900u32..906 {
        let bar = h.ctx.read_response(egui::Id::unique(("roadmap_bar", 0usize, 0usize, id))).expect("a bar").rect;
        assert!(bar.left() > LABEL && bar.right() < 1024.0, "{id}: {bar:?}");
    }
    assert_eq!(h.state().roadmap.late_unseen, 0);
    let zoom = h.state().roadmap.day;
    h.state_mut().roadmap.to_today = true;
    h.run_steps(4);
    assert_eq!(h.state().roadmap.day, zoom, "Today keeps the zoom");
    let first = h.ctx.read_response(egui::Id::unique(("roadmap_bar", 0usize, 0usize, 900u32))).expect("a bar").rect;
    assert!(first.right() < LABEL, "Today scrolls past the old cards: {first:?}");
    assert!(h.state().roadmap.late_unseen > 0);
    assert_eq!(opening(Some((0, 4000)), 100, 24.0, 700.0), (95, 24.0), "too long to fit: open on today");
}
