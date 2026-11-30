use super::*;
#[test]
fn signature_for_project_and_builtin_calls() {
    let src = "extends Node\nfunc add(a: int, b: float = 1.0) -> float:\n\treturn a + b\nfunc _ready():\n\tvar x = add(1, \n\tpass\n\nfunc g():\n\tprint(len(\"a\"), 2)\n";
    let db = Db::new();
    let s = signature(src, Style::Gd, 4, 16, &db).unwrap();
    assert_eq!(s.name, "add");
    assert_eq!(s.params, vec!["a: int", "b: float"]);
    assert_eq!(s.active, 1);
    assert_eq!(s.ret, "float");
    let s0 = signature(src, Style::Gd, 4, 13, &db).unwrap();
    assert_eq!(s0.active, 0);
    let p = signature(src, Style::Gd, 8, 11, &db).unwrap();
    assert_eq!(p.name, "len");
    assert!(signature(src, Style::Gd, 3, 4, &db).is_none());
}
