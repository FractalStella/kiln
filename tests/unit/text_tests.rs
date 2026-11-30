#[test]
fn plurals() {
    assert_eq!(super::pl("1 key(s) selected".into()), "1 key selected");
    assert_eq!(super::pl("3 key(s)".into()), "3 keys");
    assert_eq!(super::pl("Imported 1 image(s) and 2 other file(s)".into()), "Imported 1 image and 2 other files");
    assert_eq!(super::pl("tail (s)".into()), "tail (s)");
    assert_eq!(super::pl("1 option layer(s) to 11 bone(s)".into()), "1 option layer to 11 bones");
}
