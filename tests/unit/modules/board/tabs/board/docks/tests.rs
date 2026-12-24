use super::*;

fn frame(ctx: &egui::Context, board: &mut Board, width: f32) {
    let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 900.0)));
    theme::run_headless(ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| board.docks_ui(ui, &mut vec![]));
}

fn shown(ctx: &egui::Context) -> bool {
    host(false).load(ctx, Tree::default).shown(CARD)
}

fn start() -> (egui::Context, Board) {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let mut board = Board::fresh();
    let id = board.new_card(0, 0, "Crane", 0, None);
    board.picked = vec![id];
    (ctx, board)
}

#[test]
fn the_panel_comes_and_goes_with_the_picked_card() {
    let (ctx, mut board) = start();
    frame(&ctx, &mut board, 1600.0);
    assert!(shown(&ctx));
    board.picked.clear();
    frame(&ctx, &mut board, 1600.0);
    assert!(!shown(&ctx));
}

#[test]
fn closing_the_panel_lets_go_of_the_card() {
    let (ctx, mut board) = start();
    frame(&ctx, &mut board, 1600.0);
    host(false).put_away(&ctx, Tree::default, CARD);
    frame(&ctx, &mut board, 1600.0);
    assert!(board.picked.is_empty() && !shown(&ctx));
}

#[test]
fn large_and_back_to_the_side() {
    let (ctx, mut board) = start();
    frame(&ctx, &mut board, 1600.0);
    toggle_large(&ctx);
    assert!(floats(&host(false).load(&ctx, Tree::default)));
    frame(&ctx, &mut board, 1600.0);
    toggle_large(&ctx);
    assert!(!floats(&host(false).load(&ctx, Tree::default)) && shown(&ctx));
}

#[test]
fn a_narrow_window_keeps_the_card_beside_the_columns() {
    let (ctx, mut board) = start();
    let mut left = 0.0;
    for _ in 0..2 {
        let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024.0, 700.0)));
        theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
            let before = ui.available_width();
            board.docks_ui(ui, &mut vec![]);
            left = before - ui.available_width();
        });
    }
    assert!(left >= size::DOCK_SIDE.min, "the panel takes its own room: {left}");
}
