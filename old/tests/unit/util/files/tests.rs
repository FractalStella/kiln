use super::*;

#[test]
fn a_file_that_unpacks_to_too_much_is_refused() {
    assert_eq!(read_up_to(&b"12345"[..], 5).unwrap(), b"12345");
    assert!(read_up_to(std::io::repeat(0), 1000).is_err());
}

#[test]
fn a_new_folder_never_is_one_that_is_there() {
    let root = tempfile::tempdir().unwrap();
    let names: Vec<_> = (0..3).map(|_| new_folder(root.path(), "pages").unwrap()).collect();
    assert_eq!(names, ["pages", "pages 2", "pages 3"].map(|n| root.path().join(n)));
    assert!(names.iter().all(|n| n.is_dir()));
    assert!(new_folder(&root.path().join("gone"), "pages").is_err());
}
