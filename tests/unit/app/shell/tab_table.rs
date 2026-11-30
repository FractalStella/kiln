use super::*;

#[test]
#[cfg(all(feature = "m-engine", not(feature = "plugins")))]
fn every_tab_has_one_row() {
    for id in crate::suite::ALL_TABS {
        assert_eq!(TABS.iter().filter(|t| t.id == *id).count(), 1, "{id}");
    }
}
