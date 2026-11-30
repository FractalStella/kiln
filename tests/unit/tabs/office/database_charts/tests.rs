use super::*;
#[test]
fn headings_and_names_are_read_from_the_cells() {
    let rows: Vec<Vec<String>> = [["Month", "Savings", "Spent"], ["January", "$250", "$100"], ["February", "$80", "x"], ["", "", ""]]
        .iter()
        .map(|r| r.iter().map(|s| s.to_string()).collect())
        .collect();
    let sheet = Sheet { name: "s".into(), cols: vec![String::new(); 3], rows, charts: vec![] };
    let d = read(&sheet, ((0, 0), (9, 9)));
    assert_eq!(d.labels, ["January", "February"]);
    assert_eq!(d.series, vec![("Savings".to_string(), vec![250.0, 80.0]), ("Spent".to_string(), vec![100.0, 0.0])]);
    let d = read(&sheet, ((1, 1), (2, 1)));
    assert_eq!((d.labels.len(), d.series.len()), (2, 1));
}
