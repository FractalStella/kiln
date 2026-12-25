use super::*;
#[test]
fn pasted_or_dropped_text_is_recognised() {
    assert_eq!(picture_link(" https://a.test/x.png?w=1&amp;h=2 \n"), Some(Link::Web("https://a.test/x.png?w=1&h=2".into())));
    assert_eq!(picture_link("<meta><img alt=\"a\" src=\"https://a.test/y.jpg\">"), Some(Link::Web("https://a.test/y.jpg".into())));
    assert_eq!(picture_link("data:image/png;base64,AAAA"), Some(Link::Data("AAAA".into())));
    let f = std::env::temp_dir().join(format!("kiln ref {}.png", std::process::id()));
    std::fs::write(&f, b"x").unwrap();
    assert_eq!(picture_link(&format!("file://{}", f.display().to_string().replace(' ', "%20"))), Some(Link::File(f.clone())));
    let _ = std::fs::remove_file(f);
    assert_eq!(picture_link("just a thought"), None);
    assert_eq!(picture_link("https://a.test has the rules"), None);
}

#[test]
fn a_path_copied_with_its_quotes_is_a_file() {
    let file = std::env::temp_dir().join(format!("kiln-quoted-{}.png", std::process::id()));
    std::fs::write(&file, [0]).unwrap();
    let found = picture_link(&format!("\"{}\"", file.display()));
    let _ = std::fs::remove_file(&file);
    assert_eq!(found, Some(Link::File(file)));
}
