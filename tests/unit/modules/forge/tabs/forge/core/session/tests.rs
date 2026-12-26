use super::*;

#[test]
fn the_warning_names_the_files_and_says_what_to_do() {
    let files = |n: usize| (1..=n).map(|i| format!("art/{i}.png")).collect::<Vec<_>>();
    assert_eq!(
        missing_words("res://scenes/main.tscn", &files(1), "missing file(s)", "put them back"),
        "main.tscn uses 1 missing file: art/1.png. Saving the scene would remove it: put it back and open the scene again first."
    );
    assert_eq!(
        missing_words("res://main.tscn", &files(5), "file(s) that could not be imported", "replace them"),
        "main.tscn uses 5 files that could not be imported: art/1.png, art/2.png, art/3.png and 2 more. \
         Saving the scene would remove them: replace them and open the scene again first."
    );
}
