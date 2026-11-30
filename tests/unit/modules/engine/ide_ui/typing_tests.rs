use super::*;
#[test]
fn brackets_stay_in_pairs() {
    assert_eq!(completed("print(", None), ("print()".to_string(), 6));
    assert_eq!(completed("print(", Some('(')), ("print".to_string(), 5));
    assert_eq!(completed("print(", Some('x')), ("print(".to_string(), 6));
    assert_eq!(completed("speed", None), ("speed".to_string(), 5));
    assert!(empty_pair("f()", 2) && empty_pair("a[]", 2) && !empty_pair("f(x)", 2) && !empty_pair("()", 0));
}
#[test]
fn a_new_ember_script_has_no_stray_semicolons_and_still_compiles() {
    let kn = ember::convert(
        "extends Node2D\n\n\nfunc _ready() -> void:\n\tpass\n\n\nfunc _process(delta: float) -> void:\n\tpass\n",
        Style::Gd,
        "Player",
    )
    .unwrap();
    assert!(!kn.lines().any(|l| l.trim() == ";"), "{kn}");
    let (gd, _) = ember::compile(&kn, ember::detect(&kn)).unwrap_or_else(|d| panic!("{d:?}\n{kn}"));
    assert_eq!(gd.matches("pass").count(), 2, "{gd}");
}
#[test]
fn ember_suggests_names_inside_a_method() {
    let db = ide::Db::new();
    let src = "public partial class A : Node2D {\n    private int speed = 2;\n    public void Ready() {\n        spe\n    }\n}\n";
    let (start, items) = ide::complete(src, Style::Cs, 3, 11, &db, &[]);
    assert_eq!(start, 8);
    assert!(items.iter().any(|i| i.label == "speed"), "{:?}", items.iter().map(|i| &i.label).collect::<Vec<_>>());
}
