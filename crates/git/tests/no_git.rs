//! Alone in its file, because it changes which git every test of the file runs.

use kiln_git::run::{Error, Git, use_program};

#[test]
fn a_computer_without_git_says_so() {
    use_program("kiln-has-no-such-git".into());
    assert_eq!(Git::new(["version"]).text(), Err(Error::NotInstalled));
    assert_eq!(Git::new(["version"]).log(|_| {}), Err(Error::NotInstalled));
    assert!(Error::NotInstalled.to_string().contains("not installed"));
}
