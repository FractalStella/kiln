use super::*;
#[test]
fn only_sign_in_failures_bring_up_the_window() {
    for m in [
        "Authentication failed (no working ssh key or token)",
        "GitHub rejected the token",
        "unexpected http status code: 401",
        "https://api.github.com/user: status code 403",
        "remote authentication required but no callback set",
    ] {
        assert!(is_auth_error(m), "{m}");
    }
    for m in [
        "Already up to date",
        "failed to resolve address for github.com",
        "Both sides changed a.txt",
        "Could not read level_401.png",
        "The server asked for a login. Set up git's own login on this computer (could not read username)",
    ] {
        assert!(!is_auth_error(m), "{m}");
    }
}
