use super::*;

#[test]
fn the_import_tells_how_far_it_is() {
    assert_eq!(import_percent("[  38% ] \u{1b}[90m[1mreimport[22m | tree.png[39m[0m"), Some(38));
    assert_eq!(import_percent("[ 100% ] reimport | tree.png"), Some(100));
    assert_eq!(import_percent("[  38% ] update_scripts_classes | tree.gd"), None, "another step, which starts from 0 again");
    assert_eq!(import_percent("ERROR: Failed loading resource: 50% reimport"), None);
}
