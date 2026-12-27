use super::*;

#[test]
fn the_title_takes_the_spare_width() {
    let end = |p: &[(f32, f32)]| p.last().map(|(x, w)| x + w + size::GAP_M).unwrap();
    let (narrow, wide) = (places(600.0), places(1800.0));
    assert_eq!(narrow[TITLE].1, COLUMNS[TITLE].1, "never under its least width");
    assert!(end(&narrow) > 600.0, "a narrow window scrolls sideways");
    assert!((end(&wide) - 1800.0).abs() < 0.5, "a wide one is filled");
    for p in [narrow, wide] {
        assert!(p.windows(2).all(|w| w[0].0 + w[0].1 < w[1].0), "columns never touch: {p:?}");
    }
}

#[test]
fn empty_owners_and_dates_sort_last() {
    let (a, b) = (Card { who: "Zoe".into(), due: "2026-12-01".into(), ..Card::default() }, Card::default());
    for by in [5, 7, 8] {
        assert!(sort_key(&(0, &a), by) <= sort_key(&(0, &b), by), "{by}");
    }
    assert!(sort_key(&(0, &a), 8) < sort_key(&(0, &b), 8));
}

#[test]
fn the_list_draws_at_both_sizes() {
    let mut board = Board::fresh();
    let id = board.new_card(0, 3, "a title that is far too long for its column, whatever the width of the window is", 0, None);
    let c = card_mut(&mut board.doc.boards[0], id).unwrap();
    (c.labels, c.checks, c.who, c.points) = (vec![0, 1, 2, 3, 4], vec![(true, "a".into())], "Ash Lee".into(), 3);
    for width in [1024.0, 1600.0] {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts(true));
        theme::apply(&ctx);
        for _ in 0..3 {
            let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 700.0)));
            let _ = ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, |ui| {
                let f = board.flt();
                board.list_view(ui, 0, 0, &f, &mut vec![]);
            });
        }
    }
}
