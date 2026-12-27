use super::*;

#[test]
fn addresses_and_paths_round_trip() {
    let path = Path::new(if cfg!(windows) { "C:/My Game/été/a b.gd" } else { "/home/My Game/été/a b.gd" });
    let uri = of_path(path);
    assert!(uri.starts_with("file:///"), "{uri}");
    assert!(uri.ends_with("/My%20Game/%C3%A9t%C3%A9/a%20b.gd"), "{uri}");
    assert_eq!(to_path(&uri).as_deref(), Some(path));
    assert_eq!(to_path("untitled:1"), None);
    assert_eq!(to_path("file:///a%2"), Some(PathBuf::from("/a%2")));
}

#[test]
fn a_percent_sign_before_other_text_stays() {
    assert_eq!(decode("50%é.png").as_deref(), Some("50%é.png"));
    assert_eq!(decode("stone%20wall.png").as_deref(), Some("stone wall.png"));
    assert_eq!(decode("%FF"), None);
}

#[test]
#[cfg(windows)]
fn a_windows_address_loses_the_slash_before_the_drive() {
    assert_eq!(to_path("file:///c%3A/games/a.gd"), Some(PathBuf::from("c:/games/a.gd")));
}
