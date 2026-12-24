use super::*;

/// Three frames of `add` in a window of `size`; the first only measures the text.
fn frames(size: egui::Vec2, mut add: impl FnMut(&mut egui::Ui)) {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    for _ in 0..3 {
        let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, size));
        let _ = ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, &mut add);
    }
}

fn with_cards() -> Board {
    let mut b = Board::fresh();
    for col in 0..3 {
        b.new_card(0, col, "a card", 0, None);
    }
    b
}

#[test]
fn the_first_card_starts_high_with_room_above_the_heads() {
    let mut b = with_cards();
    let mut top = 0.0;
    frames(vec2(1024.0, 700.0), |ui| {
        let window = ui.cursor().top();
        b.top_bars(ui, &mut vec![]);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let mut zones = vec![];
            let f = b.flt();
            b.board_view(ui, 0, 0, &f, &mut vec![], &mut zones);
            top = size::TOP_BAR + zones[0].rect.top() - window;
        });
    });
    assert!(top > size::TOP_BAR && top < 125.0, "{top}");
}

#[test]
fn columns_and_lanes_place_every_card_once() {
    let mut b = with_cards();
    b.doc.boards[0].columns[4].folded = true;
    for group in 0..GROUPS.len() as u8 {
        b.group = group;
        let mut zones = vec![];
        frames(vec2(1600.0, 900.0), |ui| {
            zones.clear();
            let f = b.flt();
            b.board_view(ui, 0, 0, &f, &mut vec![], &mut zones);
        });
        assert_eq!(zones.iter().map(|z| z.cards.len()).sum::<usize>(), 3, "{}", GROUPS[group as usize]);
        let tops: Vec<f32> = zones.iter().take(5).map(|z| z.rect.top()).collect();
        assert!(tops.iter().all(|t| *t == tops[0]), "the columns line up: {tops:?}");
    }
}

#[test]
fn a_count_explains_itself() {
    let mut col = Column { wip: 3, state: 3, ..Column::default() };
    for points in [2, 5] {
        col.cards.push(Card { points, ..Card::default() });
    }
    col.cards.push(Card { points: 9, archived: true, ..Card::default() });
    assert_eq!(tally(&col), (2, 7));
    assert_eq!(count_tip(&col, 2, 7), "2 cards, 7 points in all. The limit is 3. Done: its cards count as finished");
    assert_eq!(count_tip(&Column::default(), 1, 0), "1 card");
}

#[test]
fn the_new_card_button_asks_for_a_title_in_the_board() {
    let mut b = with_cards();
    let id = b.doc.boards[0].columns[1].cards[0].id;
    b.pb = 0;
    b.picked = vec![id];
    b.doc.boards[0].columns[1].folded = true;
    b.run(actions::NEW_CARD.id);
    assert_eq!(b.quick_add, Some((0, 1, None, String::new())), "in the column of the picked card");
    assert!(!b.doc.boards[0].columns[1].folded);
    assert_eq!(b.doc.boards[0].columns[1].cards.len(), 1);
}

#[test]
fn open_columns_share_the_width_until_they_are_at_their_least() {
    let wide = |room: f32, folded: &[bool]| column_widths(room, folded);
    let all = |w: &[f32]| w.iter().sum::<f32>() + size::GAP_M * (w.len() - 1) as f32;
    let shared = wide(1240.0, &[false; 5]);
    assert!(shared[0] > OPEN_MIN && shared[0] < OPEN_MAX && all(&shared) <= 1240.0, "{shared:?}");
    assert_eq!(wide(3000.0, &[false; 5]), [OPEN_MAX; 5]);
    assert_eq!(wide(600.0, &[false; 5]), [OPEN_MIN; 5], "then the view scrolls");
    let one_shut = wide(1240.0, &[false, true, false, false, false]);
    assert_eq!(one_shut[1], FOLDED_W);
    assert!(one_shut[0] > shared[0] && all(&one_shut) <= 1240.0);
    assert_eq!(wide(500.0, &[true; 2]), [FOLDED_W; 2]);
}

#[test]
fn the_name_of_a_column_stands_on_the_line_of_its_count() {
    let mut b = with_cards();
    b.doc.boards[0].columns[0].name = "Ideas".into();
    let mut out = None;
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    for _ in 0..3 {
        let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 900.0)));
        out = Some(ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, |ui| {
            let f = b.flt();
            b.board_view(ui, 0, 0, &f, &mut vec![], &mut vec![]);
        }));
    }
    let shapes = out.unwrap().shapes;
    let middle = |words: &str| {
        let text = shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == words => Some(t.visual_bounding_rect().center().y),
            _ => None,
        });
        text.unwrap_or_else(|| panic!("no {words}"))
    };
    let first = middle("Ideas");
    assert!((first - middle("1")).abs() < 2.0, "{first} and {}", middle("1"));
}
