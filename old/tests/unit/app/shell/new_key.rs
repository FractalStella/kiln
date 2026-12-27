use super::shell_takes_new_key;

#[test]
fn a_tab_that_claims_ctrl_n_keeps_it_from_the_shell() {
    assert!(shell_takes_new_key(true, false));
    assert!(!shell_takes_new_key(true, true));
    assert!(!shell_takes_new_key(false, false));
}
