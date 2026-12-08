use super::*;
#[test]
fn formulas_csv_and_sorting() {
    let mut s = sheet_from_csv("t", "name;price;qty\nnail;0,5;10\n\"bolt; big\";2;3\nnote;x;\n");
    assert_eq!(s.cols, vec!["name", "price", "qty"]);
    assert_eq!(s.cell(1, 0), "bolt; big");
    s.rows.push(vec!["=SUM(B1:B3)".into(), "=B1*C1+B2*C2".into(), "=AVG(C1:C2) - (1+1)/4".into()]);
    s.rows.push(vec!["=A5".into(), "=A1+1".into(), "=NOPE(1)".into()]);
    s.rows.push(vec!["=A6".into(), "=1/0".into(), "=COUNT(A1:C3)".into()]);
    assert_eq!(s.shown(3, 0), "2.5");
    assert_eq!(s.shown(3, 1), "11");
    assert_eq!(s.shown(3, 2), "6");
    assert_eq!(s.shown(4, 1), "#TEXT");
    assert_eq!(s.shown(4, 2), "#NAME");
    assert_eq!(s.shown(5, 0), "#LOOP");
    assert_eq!(s.shown(5, 1), "#DIV");
    assert_eq!(s.shown(5, 2), "4");
    assert_eq!((col_name(0), col_name(25), col_name(26), col_name(27)), ("A".into(), "Z".into(), "AA".into(), "AB".into()));
    let rows = vec![vec!["a,b".to_string(), "say \"hi\"".to_string()], vec!["1".to_string(), String::new()]];
    assert_eq!(parse_csv(&write_csv(&rows), ','), rows);
    let mut d = Database::fresh();
    d.book.sheets[0] = sheet_from_csv("t", "n\n10\n9\n\nb\n100\n");
    d.sel = (0, 0);
    d.run("az");
    assert_eq!(d.book.sheets[0].rows.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), vec!["9", "10", "100", "b", ""]);
    d.run("col");
    d.run("row");
    assert_eq!((d.book.sheets[0].cols.len(), d.book.sheets[0].rows.len(), d.sel), (2, 6, (1, 1)));
    d.run("delcol");
    d.run("delrow");
    assert_eq!((d.book.sheets[0].cols.len(), d.book.sheets[0].rows.len()), (1, 5));
}
#[test]
fn typing_filling_pasting_and_undo() {
    let mut d = Database::fresh();
    d.begin(Some("1".into()), false);
    d.commit_and_move(1, 0);
    assert_eq!(d.sel, (1, 0));
    d.remember();
    d.begin(Some("2".into()), false);
    d.commit_and_move(1, 0);
    d.remember();
    d.sh().fill(((0, 0), (1, 0)), (4, 0));
    d.remember();
    assert_eq!((0..5).map(|r| d.book.sheets[0].shown(r, 0)).collect::<Vec<_>>(), ["1", "2", "3", "4", "5"]);
    let text = d.sh().copy_text(((0, 0), (1, 0)));
    assert_eq!(text, "1\n2");
    let pasted = d.sh().paste((29, 5), "a\tb\r\nc\td\n");
    assert_eq!(pasted, ((29, 5), (30, 6)));
    assert_eq!((d.book.sheets[0].rows.len(), d.book.sheets[0].cols.len()), (31, 7));
    d.remember();
    d.run("undo");
    assert_eq!(d.book.sheets[0].rows.len(), 30);
    d.run("redo");
    assert_eq!(d.book.sheets[0].cell(30, 6), "d");
    d.sel = (29, 0);
    d.anchor = d.sel;
    d.sh().grow(30, 7);
    let rows = d.sh().rows.len();
    d.sel = (rows - 1, 0);
    d.begin(Some("last".into()), false);
    d.commit_and_move(1, 0);
    assert_eq!((d.sh().rows.len(), d.sel.0), (rows + 1, rows), "Enter on the last row adds one");
    d.anchor = (0, 0);
    d.sel = (4, 0);
    d.run("chart");
    assert_eq!(d.book.sheets[0].charts[0].area, ((0, 0), (4, 0)));
}

mod by_hand {
    use super::*;
    use egui_kittest::Harness;
    type H = Harness<'static, Database>;
    fn at(h: &H, r: usize, c: usize) -> egui::Pos2 {
        let cells: Vec<((usize, usize), egui::Rect)> = h.ctx.data(|d| d.get_temp(egui::Id::unique("db_cells_for_tests"))).unwrap();
        cells.iter().find(|x| x.0 == (r, c)).unwrap().1.center()
    }
    fn press(h: &mut H, p: egui::Pos2, down: bool) {
        h.event(egui::Event::PointerMoved(p));
        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() });
        h.run_steps(2);
    }
    fn click(h: &mut H, r: usize, c: usize) {
        let p = at(h, r, c);
        press(h, p, true);
        press(h, p, false);
        h.run_steps(2);
    }
    fn typed(h: &mut H, t: &str) {
        h.event(egui::Event::Text(t.to_string()));
        h.run_steps(3);
    }
    fn key(h: &mut H, k: egui::Key) {
        h.key_press(k);
        h.run_steps(3);
    }
    fn cell(h: &H, r: usize, c: usize) -> String {
        h.state().book.sheets[0].cell(r, c).to_string()
    }
    #[test]
    fn type_point_drag_a_range_fill_and_undo() {
        let mut h: H = Harness::builder()
            .with_size(egui::vec2(1100.0, 700.0))
            .with_context_setup(|c| theme::apply(c))
            .build_ui_state(|ui, d: &mut Database| d.view(ui), Database::fresh());
        h.run_steps(4);
        click(&mut h, 0, 0);
        typed(&mut h, "4");
        key(&mut h, egui::Key::Enter);
        typed(&mut h, "6");
        key(&mut h, egui::Key::Enter);
        assert_eq!((cell(&h, 0, 0), cell(&h, 1, 0), h.state().sel), ("4".into(), "6".into(), (2, 0)));
        typed(&mut h, "=");
        click(&mut h, 0, 0);
        typed(&mut h, "+");
        click(&mut h, 1, 0);
        key(&mut h, egui::Key::Enter);
        assert_eq!((cell(&h, 2, 0), h.state().book.sheets[0].shown(2, 0)), ("=A1+A2".into(), "10".into()));
        click(&mut h, 0, 2);
        typed(&mut h, "=SUM(");
        let (from, to) = (at(&h, 0, 0), at(&h, 2, 0));
        press(&mut h, from, true);
        h.event(egui::Event::PointerMoved(to));
        h.run_steps(3);
        press(&mut h, to, false);
        typed(&mut h, ")");
        key(&mut h, egui::Key::Enter);
        assert_eq!((cell(&h, 0, 2), h.state().book.sheets[0].shown(0, 2)), ("=SUM(A1:A3)".into(), "20".into()));
        click(&mut h, 0, 0);
        let (from, to) = (at(&h, 0, 0), at(&h, 1, 0));
        press(&mut h, from, true);
        h.event(egui::Event::PointerMoved(to));
        h.run_steps(3);
        press(&mut h, to, false);
        assert_eq!(h.state().selection(), ((0, 0), (1, 0)));
        click(&mut h, 5, 3);
        typed(&mut h, "x");
        click(&mut h, 6, 3);
        assert_eq!(cell(&h, 5, 3), "x", "clicking away keeps what was typed");
        typed(&mut h, "y");
        key(&mut h, egui::Key::Escape);
        assert_eq!(cell(&h, 6, 3), "");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(3);
        assert_eq!(cell(&h, 5, 3), "");
    }
}
