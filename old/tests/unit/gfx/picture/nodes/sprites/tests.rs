use super::*;

#[test]
fn the_list_beside_a_sheet_is_as_large_as_the_saved_one() {
    let place =
        Place { name: "hero".into(), at: [1, 1], size: [10, 12], off: [4, 6], whole: [20, 20], pivot: [5.0, 12.0] };
    let twice: serde_json::Value = serde_json::from_str(&Places(vec![place]).json(2)).unwrap();
    assert_eq!((&twice["frames"][0]["w"], &twice["frames"][0]["pivot_y"]), (&20.into(), &24.0.into()));
}
