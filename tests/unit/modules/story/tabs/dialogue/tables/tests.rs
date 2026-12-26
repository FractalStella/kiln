use super::*;

#[test]
fn the_cells_fill_the_row_beside_the_bin() {
    let room = 328.0;
    let w = cells(room, [0.0, TYPE_W, 0.0]);
    assert_eq!(w[1], TYPE_W);
    assert_eq!(w[0], w[2]);
    assert_eq!(w.iter().sum::<f32>() + 3.0 * size::GAP_S + size::ICON_BUTTON, room);
    assert!(cells(10.0, [0.0, 0.0]).iter().all(|w| *w == LEAST_CELL), "never a negative width");
}

#[test]
fn names_can_stand_in_code() {
    assert_eq!(identifier("my gold-2"), "my_gold_2");
    assert_eq!(identifier("größe"), "gr__e", "a text reads plain letters only");
    assert_eq!(identifier("2nd"), "_2nd");
    assert_eq!(crate::util::text::names(" sound, volume ,"), ["sound", "volume"]);
}

#[test]
fn a_name_that_is_missing_or_taken_is_told() {
    let names = ["gold".to_string(), String::new(), "gold".to_string()];
    assert!(name_trouble(&names, 0).is_none());
    assert!(name_trouble(&names, 1).is_some() && name_trouble(&names, 2).is_some());
}

#[test]
fn a_function_with_fewer_arguments_leaves_none_behind() {
    let mut d = Dialogue::default();
    let mut g = Graph::new("g");
    g.nodes.push(Node { func: "play".into(), args: vec!["1".into(), "2".into()], ..Node::new(Ty::Call, 0.0, 0.0) });
    d.graphs.push(g);
    assert!(drop_arguments(&mut d, "play", 1));
    assert_eq!(d.graphs[0].nodes[1].args, ["1"]);
    assert!(!drop_arguments(&mut d, "play", 1));
}
