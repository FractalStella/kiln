//! The programs that end with Kiln.
use kiln_system::shutdown::{end_with_kiln, programs};

#[test]
fn a_program_is_known_until_it_is_let_go() {
    let game = end_with_kiln(4_000_001);
    let same = end_with_kiln(4_000_001);
    let other = end_with_kiln(4_000_002);
    assert_eq!(programs().len(), 3);
    drop(same);
    drop(other);
    assert_eq!(programs(), [4_000_001]);
    drop(game);
    assert!(programs().is_empty());
}
