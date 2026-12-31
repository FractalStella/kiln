use super::*;

/// What is left for the body of a dock in a window 900 high, under Kiln's bar, Board's bars and the dock's header and
/// over the status bar.
const ROOM: f32 = 748.0;

fn height(board: &mut Board, id: u32) -> f32 {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let mut height = 0.0;
    // The first frames only measure the text and the rows.
    for _ in 0..4 {
        let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(size::DOCK_SIDE.default - 2.0 * size::INSET, 2000.0)));
        theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
            let bd = &board.doc.boards[0];
            let (col, i) = find(bd, id).expect("the card is there");
            let around = Around::of(bd, id);
            ui.spacing_mut().item_spacing.y = size::GAP_S;
            let top = ui.cursor().top();
            board.card_rows(ui, At { b: 0, col, i, id }, &around, &mut vec![]);
            height = ui.min_rect().bottom() - top;
        });
    }
    height
}

#[test]
fn a_plain_card_fits_a_low_window() {
    let mut board = Board::fresh();
    let id = board.new_card(0, 1, "Paint the crane", 0, None);
    let c = card_mut(&mut board.doc.boards[0], id).unwrap();
    c.who = "Ash".into();
    c.due = "2026-12-23".into();
    c.priority = 2;
    c.labels = vec![0];
    c.text = "Red, with rust at the joints.".into();
    let height = height(&mut board, id);
    assert!(height > 200.0 && height < ROOM, "{height}");
}

#[test]
fn only_what_is_set_has_a_row_and_a_cleared_one_stays() {
    let mut props = Props::default();
    let mut c = Card { id: 1, who: "Ash".into(), ..Card::default() };
    props.follow(0, &c);
    assert_eq!(props.rows, [Prop::Owner]);
    c.who.clear();
    c.due = "2026-12-23".into();
    props.follow(0, &c);
    assert_eq!(props.rows, [Prop::Owner, Prop::Due]);
    props.follow(0, &Card { id: 2, ..Card::default() });
    assert!(props.rows.is_empty(), "another card starts with its own");
}

#[test]
fn a_card_is_never_part_of_its_own_sub_task() {
    let mut board = Board::fresh();
    let id = board.new_card(0, 0, "Crane", 0, None);
    let kid = board.new_card(0, 0, "Cabin", id, None);
    let other = board.new_card(0, 0, "Dock", 0, None);
    let ids: Vec<u32> = fields::parents(&board.doc.boards[0], &[id]).iter().map(|o| o.id).collect();
    assert!(!ids.contains(&kid));
    assert_eq!(ids, [other]);
}

#[test]
fn a_section_that_is_emptied_stays_open() {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let at = |id| At { b: 0, col: 0, i: 0, id };
    let drawn = |id: u32, some: bool| {
        let mut open = false;
        for _ in 0..3 {
            let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 400.0)));
            theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
                open = section(ui, at(id), "Checklist", "", some, |_| ()).is_some();
            });
        }
        open
    };
    assert!(drawn(1, true));
    assert!(drawn(1, false), "the last step went");
    assert!(!drawn(2, false), "an empty one starts shut");
}

#[test]
fn a_file_of_the_project_is_kept_from_its_folder() {
    let folder = Path::new("/work/game");
    let inside = folder.join("art").join("crane.png");
    assert_eq!(link_to(Some(folder), &inside), "art/crane.png");
    assert_eq!(linked_path(Some(folder), "art/crane.png"), inside);
    let outside = Path::new("/work/notes.txt");
    assert_eq!(link_to(Some(folder), outside), outside.display().to_string());
    assert_eq!(link_to(None, &inside), inside.display().to_string());
}

/// QA-0275: a label goes with the x on it.
#[test]
fn the_x_on_a_label_takes_it_off_the_card() {
    use egui_kittest::{Harness, kittest::Queryable};
    let mut board = Board::fresh();
    let id = board.new_card(0, 0, "Crane", 0, None);
    card_mut(&mut board.doc.boards[0], id).unwrap().labels = vec![1];
    let mut h = Harness::builder().with_size(vec2(400.0, 300.0)).build_ui_state(
        |ui, board: &mut Board| {
            theme::apply(ui.ctx());
            let (col, i) = find(&board.doc.boards[0], id).expect("the card is there");
            board.labels(ui, At { b: 0, col, i, id }, "Labels");
        },
        board,
    );
    h.run_steps(3);
    let x = format!("Take {} off the card", h.state().doc.boards[0].labels[1].0);
    h.get_by_label(&x).click();
    h.run_steps(3);
    let bd = &h.state().doc.boards[0];
    let (col, i) = find(bd, id).unwrap();
    assert!(bd.columns[col].cards[i].labels.is_empty());
    assert!(bd.labels.len() > 1, "the board keeps the label");
    assert!(h.query_by_label(&x).is_none());
}
