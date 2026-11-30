use super::*;
#[test]
fn only_sign_in_failures_bring_up_the_window() {
    for m in [
        "Authentication failed (no working ssh key or token)",
        "GitHub rejected the token",
        "unexpected http status code: 401",
        "remote authentication required but no callback set",
    ] {
        assert!(is_auth_error(m), "{m}");
    }
    for m in ["Already up to date", "failed to resolve address for github.com", "Both sides changed a.txt"] {
        assert!(!is_auth_error(m), "{m}");
    }
}
