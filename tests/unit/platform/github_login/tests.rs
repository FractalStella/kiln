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
#[test]
fn a_question_gives_its_answer_once_and_says_when_it_stopped() {
    let mut q = Question::<u8>::default();
    assert!(!q.busy() && q.answer().is_none());
    let (tx, rx) = mpsc::channel();
    q.0 = Some(rx);
    assert!(q.answer().is_none() && q.busy());
    tx.send(Ok(3)).unwrap();
    assert_eq!(q.answer().unwrap().unwrap(), 3);
    assert!(!q.busy() && q.answer().is_none());
    q.0 = Some(mpsc::channel().1);
    assert!(q.answer().unwrap().is_err() && !q.busy());
}
