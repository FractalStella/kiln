use super::*;
use crate::gdscript::{self, Style, ide};
use crate::ui::code::text::{completed, empty_pair};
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
    let kn = gdscript::convert(
        "extends Node2D\n\n\nfunc _ready() -> void:\n\tpass\n\n\nfunc _process(delta: float) -> void:\n\tpass\n",
        Style::Gd,
        "Player",
    )
    .unwrap();
    assert!(!kn.lines().any(|l| l.trim() == ";"), "{kn}");
    let (gd, _) = gdscript::compile(&kn, gdscript::detect(&kn)).unwrap_or_else(|d| panic!("{d:?}\n{kn}"));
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

#[test]
fn no_completion_while_naming_something_new() {
    for (line, cs) in [
        ("    private float variabl", true),
        ("    float speed", true),
        ("    public void Jum", true),
        ("    void F(int cou", true),
        ("    void F(int a, Vector2 dir", true),
        ("        var it", true),
        ("    List<int> item", true),
        ("    int[] value", true),
        ("    [Export] private Label lab", true),
        ("var spe", false),
        ("const MA", false),
        ("func jum", false),
        ("func f(a, cou", false),
        ("for i", false),
    ] {
        assert!(naming_spot(line, cs), "should be quiet: {line}");
    }
    for (line, cs) in [
        ("        return spe", true),
        ("        _rng = new Random", true),
        ("        Print(valu", true),
        ("        if (x > lim", true),
        ("        speed = spe", true),
        ("        foo.ba", true),
        ("    private float ", true),
        ("\tvar x = spe", false),
        ("\tprint(valu", false),
        ("func f(a: Vec", false),
    ] {
        assert!(!naming_spot(line, cs), "should complete: {line}");
    }
}
