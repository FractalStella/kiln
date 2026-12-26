use super::*;

fn q(text: &str) -> Query {
    Query { text: text.into(), ..Default::default() }
}

#[test]
fn plain_find_is_case_blind_and_counts_chars() {
    assert_eq!(find_all("é Foo foo", &q("foo")), vec![(2, 5), (6, 9)]);
    let case = Query { case: true, ..q("foo") };
    assert_eq!(find_all("Foo foo", &case), vec![(4, 7)]);
    assert!(find_all("x", &q("")).is_empty());
}

#[test]
fn whole_words_and_patterns() {
    let w = Query { word: true, ..q("in") };
    assert_eq!(find_all("in inside in", &w).len(), 2);
    let r = Query { regex: true, ..q(r"\d+") };
    assert_eq!(find_all("a1 b22", &r), vec![(1, 2), (4, 6)]);
    let bad = Query { regex: true, ..q("(") };
    assert!(pattern(&bad).is_err());
    assert!(find_all("((", &bad).is_empty());
}

#[test]
fn replace_keeps_dollars_unless_regex() {
    let plain = Query { with: "$1".into(), ..q("a") };
    assert_eq!(replace_all("aXa", &plain), ("$1X$1".to_string(), 2));
    let re = Query { regex: true, with: "<$1>".into(), ..q(r"(\w)x") };
    assert_eq!(replace_all("ax bx", &re).0, "<a> <b>");
}

#[test]
fn names_cannot_escape_the_folder() {
    assert!(valid_name("Day1.cs"));
    assert!(!valid_name("../x"));
    assert!(!valid_name(" "));
    assert!(!valid_name(".."));
    assert!(valid_place("enemies/bat.gd"));
    assert!(!valid_place("../bat.gd"));
    assert!(!valid_place("/etc/bat.gd"));
}

#[test]
fn new_cs_files_get_a_class_in_the_folder_namespace() {
    let root = PathBuf::from("/w/my-tool");
    let t = template_for(&root, &root.join("Parsing").join("Lexer.cs"));
    assert!(t.starts_with("namespace MyTool.Parsing;"), "{t}");
    assert!(t.contains("public class Lexer"));
    assert!(template_for(&root, &root.join("IShape.cs")).contains("public interface IShape"));
    assert_eq!(template_for(&root, &root.join("a.txt")), "");
}

#[test]
fn only_the_ticked_lines_are_replaced() {
    let with = Query { with: "b".into(), ..q("a") };
    let (text, n) = replace_in_lines("a a\na\na\n", &HashSet::from([0, 2]), &with);
    assert_eq!((text.as_str(), n), ("b b\na\nb\n", 3));
}

#[test]
fn a_search_says_how_many_kiln_files_it_left_out() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "speed\n").unwrap();
    let mut code = Code::new();
    code.open_folder(dir.path().to_path_buf());
    code.folder.q.text = "speed".into();
    code.find_in_folder();
    assert_eq!(code.folder.note, "1 line");
    std::fs::write(dir.path().join("b.kiln"), "speed\n").unwrap();
    code.refresh_tree();
    code.find_in_folder();
    assert_eq!(code.folder.note, "1 line. 1 Kiln project file left out");
    assert_eq!(code.folder.rows.len(), 1);
}
