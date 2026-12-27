use super::tabs_that_fit;
#[test]
fn every_tab_shows_when_there_is_room() {
    assert_eq!(tabs_that_fit(&[90.0, 90.0, 90.0], Some(1), 400.0, 58.0), vec![0, 1, 2]);
}
#[test]
fn the_open_module_always_stays_on_the_bar() {
    assert_eq!(tabs_that_fit(&[90.0, 90.0, 90.0, 90.0], Some(3), 260.0, 58.0), vec![0, 3]);
    assert_eq!(tabs_that_fit(&[90.0, 120.0], Some(1), 60.0, 58.0), vec![1]);
    assert_eq!(tabs_that_fit(&[200.0, 90.0], None, 100.0, 58.0), vec![0]);
}
