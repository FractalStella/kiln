use super::*;
#[test]
fn a_stuck_password_store_is_given_up_on() {
    let started = Instant::now();
    let slow = within(Duration::from_millis(150), || {
        std::thread::sleep(Duration::from_secs(20));
        Some(1)
    });
    assert!(slow.is_none() && started.elapsed() < Duration::from_secs(3));
    assert_eq!(within(Duration::from_secs(3), || Some(2)), Some(2));
}
#[test]
fn plain_values_pass_through_and_hex_round_trips() {
    assert_eq!(open("ghp_plain"), "ghp_plain");
    assert_eq!(seal("t", "", ""), "");
    assert_eq!(crate::util::text::unhex_bytes(&crate::util::text::hex_bytes(b"abc\x00\xff")).unwrap(), b"abc\x00\xff");
    assert!(crate::util::text::unhex_bytes("zz").is_none() && !is_sealed("ghp_x"));
    assert!(is_sealed("store:github") && is_sealed("keyring:github") && is_sealed("dpapi:00"));
}
#[test]
fn a_value_no_store_took_is_known_until_kiln_closes() {
    let marker = hold("held-test", "ghp_secret");
    assert!(only_this_session(&marker) && !marker.contains("ghp_secret"));
    assert_eq!(open(&marker), "ghp_secret");
    assert_eq!(seal("held-test", "ghp_secret", &marker), marker);
    assert_eq!(seal("held-test", "", &marker), "");
    assert_eq!(open(&marker), "", "signed out, or a later run");
}
