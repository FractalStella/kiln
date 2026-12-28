//! Tests of the addresses of repositories.

use kiln_git::address::Address;

fn read(text: &str) -> Address {
    Address::read(text).unwrap_or_else(|| panic!("{text} is an address"))
}

#[test]
fn any_page_on_github_is_its_repository() {
    for text in [
        "https://github.com/ana/moss",
        " https://github.com/ana/moss/ ",
        "github.com/ana/moss",
        "www.github.com/ana/moss.git",
        "http://github.com/ana/moss",
        "https://github.com/ana/moss/tree/main/art?tab=code#top",
    ] {
        assert_eq!(read(text).full(), "https://github.com/ana/moss.git", "{text}");
    }
    assert_eq!(Address::read("https://github.com/ana"), None, "a person is not a repository");
}

#[test]
fn only_addresses_on_a_server_are_read() {
    for text in [
        "",
        "moss",
        "../moss.git",
        r"C:\games\moss",
        "C:/games/moss",
        "/games/moss",
        "ftp://host/a",
        "https://",
        "not an address",
        "--help",
    ] {
        assert_eq!(Address::read(text), None, "{text}");
    }
    let open = read("http://git.example.com/a/b");
    let into = std::env::temp_dir().join("kiln-never-cloned");
    assert!(!open.is_safe() && open.clone_into(&into, |_| {}).is_err() && !into.exists());
    assert!(read("https://git.example.com/a/b").is_safe() && read("git@host.org:a/b").is_safe());
}

#[test]
fn an_address_is_shown_without_its_login() {
    assert_eq!(read("https://name:key@git.example.com/a/b.git").to_show(), "https://git.example.com/a/b.git");
    assert_eq!(read("https://key@git.example.com/a/b.git").to_show(), "https://git.example.com/a/b.git");
    assert_eq!(read("https://git.example.com/a/b@c").to_show(), "https://git.example.com/a/b@c");
    assert_eq!(read("git@github.com:a/b.git").to_show(), "git@github.com:a/b.git", "the name is part of an SSH address");
    assert_eq!(read("https://name:key@git.example.com/a/b.git").full(), "https://name:key@git.example.com/a/b.git");
}

#[test]
fn the_page_and_the_name_come_from_the_address() {
    let pages = [
        ("git@github.com:ana/moss.git", "https://github.com/ana/moss", "moss"),
        ("ssh://git@host.org:2222/group/sub/moss.git", "https://host.org/group/sub/moss", "moss"),
        ("https://name:key@host.org:8443/ana/moss.git", "https://host.org:8443/ana/moss", "moss"),
        ("http://host.org:3000/ana/a:b", "http://host.org:3000/ana/a:b", "a_b"),
        ("https://host.org/a%23b/my%20moss.git", "https://host.org/a%23b/my%20moss", "my moss"),
        ("ssh://git@host.org/ana/c%23.git/", "https://host.org/ana/c%23", "c#"),
        ("https://host.org/", "https://host.org", "repository"),
    ];
    for (text, page, name) in pages {
        assert_eq!((read(text).web_page().as_str(), read(text).name().as_str()), (page, name), "{text}");
    }
}

#[test]
fn a_repository_on_github_has_an_owner_and_a_name() {
    for text in [
        "git@github.com:ana/moss.git",
        "ssh://git@github.com/ana/moss",
        "https://key@github.com/ana/moss.git",
        " https://GitHub.com/ana/moss/ ",
    ] {
        assert_eq!(read(text).github().as_deref(), Some("ana/moss"), "{text}");
    }
    assert_eq!(read("git@gitlab.com:ana/moss.git").github(), None);
}
