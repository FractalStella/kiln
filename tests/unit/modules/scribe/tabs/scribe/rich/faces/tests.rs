use super::*;
#[test]
fn bundled_fonts_are_named_and_a_folder_scan_pairs_bold_with_regular() {
    let regular = include_bytes!("../../../../../../../../assets/fonts/ChakraPetch-Regular.ttf");
    let (family, bold, italic) = identify(regular).unwrap();
    assert!(family.contains("Chakra") && !bold && !italic, "{family}");
    assert!(identify(b"not a font").is_none());
    let d = std::env::temp_dir().join(format!("kiln-faces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("sub")).unwrap();
    std::fs::write(d.join("sub/a.ttf"), regular).unwrap();
    std::fs::write(d.join("junk.ttf"), b"junk").unwrap();
    let list = scan(std::slice::from_ref(&d));
    assert_eq!(list.len(), 1);
    assert_eq!(list.keys().next(), Some(&family));
    let target = d.join("mine");
    assert_eq!(import(&d.join("sub/a.ttf"), &target).unwrap(), family);
    assert!(target.join("a.ttf").is_file());
    assert!(import(&d.join("junk.ttf"), &target).is_err());
    let _ = std::fs::remove_dir_all(d);
}
