use super::*;
fn sheet(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
}
#[test]
fn money_percent_and_dates_keep_their_unit() {
    let s = sheet(&[
        &["$1,200.50", "$3", "=A1+B1", "=SUM(A1:B1)", "=A1*10%", "€4", "=A1+F1", "=A1*B1", "=A1/B1"],
        &["2026-11-28", "=A2+3", "=B2-A2", "28/02/2027", "12%", "=A1*E2", "=1234,5", "=TODAY()>A2", ""],
    ]);
    let b = Book::new(&s);
    let out: Vec<String> = (2..9).map(|c| b.shown(0, c)).collect();
    assert_eq!(out, ["$1,203.50", "$1,203.50", "$120.05", "€4", "#UNIT", "#UNIT", "400.166667"]);
    assert_eq!(
        (b.shown(1, 1), b.shown(1, 2), b.value(1, 3).map(|v| show(&v)), b.shown(1, 5)),
        ("2026-12-01".into(), "3".into(), Ok("2027-02-28".into()), "$144.06".into())
    );
    assert_eq!(literal("0,5"), Val::Num(0.5, Unit::Plain));
    assert_eq!(literal("1,234"), Val::Num(1234.0, Unit::Plain));
    assert_eq!(literal("-€5"), Val::Num(-5.0, Unit::Money('€')));
    assert!(matches!(literal("2026-02-31"), Val::Text(_)));
    assert!(matches!(literal("1.2.3"), Val::Text(_)));
}
#[test]
fn logic_text_and_lookups() {
    let s = sheet(&[
        &["sword", "5", "done"],
        &["bow", "12", "open"],
        &["axe", "7", "done"],
        &["=IF(SUM(B1:B3)>20, \"over\", \"ok\")", "=SUMIF(C1:C3, \"done\", B1:B3)", "=COUNTIF(B1:B3, \">6\")"],
        &["=VLOOKUP(\"BOW\", A1:C3, 2)", "=UPPER(A1)&\" x\"&B1", "=2^3+ROUND(2.345, 2)"],
    ]);
    let b = Book::new(&s);
    assert_eq!(
        [b.shown(3, 0), b.shown(3, 1), b.shown(3, 2), b.shown(4, 0), b.shown(4, 1), b.shown(4, 2)],
        ["over", "12", "2", "12", "SWORD x5", "10.35"]
    );
}
#[test]
fn loops_and_long_chains_end() {
    let mut rows = vec![vec!["1".to_string()]];
    for k in 1..150 {
        rows.push(vec![format!("=A{k}+A{k}")]);
    }
    rows.push(vec!["=A152".into()]);
    rows.push(vec!["=A151".into()]);
    let b = Book::new(&rows);
    assert!(b.shown(149, 0).len() > 10);
    assert_eq!(b.shown(150, 0), "#LOOP");
    assert_eq!(Book::new(&[vec!["=((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((1))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))".to_string()]]).shown(0, 0), "#SYNTAX");
}
#[test]
fn filling_and_references() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(extend(&s(&["2", "4"]), 3, true), s(&["6", "8", "10"]));
    assert_eq!(extend(&s(&["7"]), 2, true), s(&["7", "7"]));
    assert_eq!(extend(&s(&["2026-12-30"]), 2, true), s(&["2026-12-31", "2027-01-01"]));
    assert_eq!(extend(&s(&["Level 1"]), 2, true), s(&["Level 2", "Level 3"]));
    assert_eq!(extend(&s(&["Nov"]), 2, true), s(&["Dec", "Jan"]));
    assert_eq!(extend(&s(&["a", "b"]), 3, true), s(&["a", "b", "a"]));
    assert_eq!(extend(&s(&["$5", "$10"]), 1, true), s(&["$15.00"]));
    assert_eq!(extend(&s(&["=A1*$B$1"]), 2, true), s(&["=A2*$B$1", "=A3*$B$1"]));
    assert_eq!(extend(&s(&["=SUM(A1:A3)"]), 1, false), s(&["=SUM(B1:B3)"]));
    assert_eq!(shifted("=A1+\"A1\"", 1, 1), "=B2+\"A1\"");
    assert_eq!(shifted("=A1", -1, 0), "=#REF");
    assert_eq!(references("=SUM(B3:A1)+$C$2"), vec![((0, 0), (2, 1)), ((1, 2), (1, 2))]);
    assert!(
        wants_reference("=")
            && wants_reference("=SUM(")
            && wants_reference("=A1 + ")
            && !wants_reference("=A1")
            && !wants_reference("hello (")
    );
}
