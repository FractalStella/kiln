use super::*;

#[test]
fn an_address_is_shown_without_its_login() {
    assert_eq!(without_login("https://name:key@git.example.com/a/b.git"), "https://git.example.com/a/b.git");
    assert_eq!(without_login("https://git.example.com/a/b@c"), "https://git.example.com/a/b@c");
    assert_eq!(without_login("git@github.com:a/b.git"), "git@github.com:a/b.git");
}

#[test]
fn ssh_urls_are_accepted() {
    assert!(clone_ok("git@github.com:a/b.git"));
    assert!(clone_ok("ssh://git@host/a/b"));
    assert!(!clone_ok("ftp://x"));
    assert_eq!(repo_name("git@github.com:a/b.git"), "b");
}
