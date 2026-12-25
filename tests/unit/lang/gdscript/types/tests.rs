use super::*;
fn run(src: &str) -> Vec<String> {
    let (mut s, _) = crate::gdscript::parse_lenient(src, Style::Gd);
    let _ = &mut s;
    let syms = symbols(&s);
    let db = Db::new();
    check(&s, Style::Gd, &syms, &db).into_iter().map(|d| d.msg).collect()
}
#[test]
fn indexing_a_packed_string_array_gives_a_string() {
    let m = run(
        "extends Control\nvar lines: PackedStringArray = []\nvar label: Label\nfunc f(i: int) -> void:\n\tlabel.text = lines[i]\n\tvar n: int = PackedInt32Array([1])[0]\n",
    );
    assert!(!m.iter().any(|x| x.contains("float")), "{m:?}");
}
#[test]
fn a_type_check_narrows_what_follows() {
    let src = "extends Node\nvar thing: Node\nfunc f(n: Node) -> void:\n\tif n is Node3D:\n\t\tvar a := n.transform\n\tif thing is Node3D and thing.transform == null:\n\t\tpass\n\tif not n is Node2D:\n\t\treturn\n\tvar b := n.position\n";
    let (s, _) = crate::gdscript::parse_lenient(src, Style::Gd);
    let syms = symbols(&s);
    let mut db = Db::new();
    db.parents.extend([
        ("Node3D".to_string(), "Node".to_string()),
        ("Node2D".to_string(), "Node".to_string()),
        ("Node".to_string(), "Object".to_string()),
        ("Object".to_string(), String::new()),
    ]);
    for (class, prop) in [("Node3D", "transform"), ("Node2D", "position"), ("Node", "owner"), ("Object", "script")] {
        db.info.insert(class.to_string(), ClassInfo { props: vec![(prop.to_string(), "Variant".to_string())], ..Default::default() });
    }
    let said = |code: &Script| {
        check(code, Style::Gd, &syms, &db)
            .into_iter()
            .map(|d| d.msg)
            .filter(|m| m.contains("transform") || m.contains("position"))
            .collect::<Vec<_>>()
    };
    assert_eq!(said(&s), Vec::<String>::new());
    let (plain, _) = crate::gdscript::parse_lenient("extends Node\nfunc f(n: Node) -> void:\n\tvar a := n.transform\n", Style::Gd);
    assert_eq!(said(&plain).len(), 1, "without a check it still warns");
}
#[test]
fn finds_type_mismatches() {
    let m = run(
        "extends Node\nfunc f(a: int) -> int:\n\tvar x: int = \"hi\"\n\tvar y: String = 3\n\tvar z := 2.5\n\tz = \"no\"\n\treturn \"s\"\n\nfunc g() -> void:\n\treturn 1\n\nfunc h():\n\tf(\"x\")\n\tvar q = \"a\" + 1\n",
    );
    assert!(m.iter().any(|x| x.contains("'x' which is int")), "{m:?}");
    assert!(m.iter().any(|x| x.contains("'y' which is String")));
    assert!(m.iter().any(|x| x.contains("assign a String")), "{m:?}");
    assert!(m.iter().any(|x| x.contains("Returns a String but the function says int")));
    assert!(m.iter().any(|x| x.contains("-> void")));
    assert!(m.iter().any(|x| x.contains("expects int but gets String")));
    assert!(m.iter().any(|x| x.contains("Cannot use '+'")), "{m:?}");
}
#[test]
fn accepts_valid_code() {
    let m = run(
        "extends Node2D\nvar speed: float = 1\nfunc f(a: int, b: float = 1.0) -> float:\n\tvar v: Vector2 = Vector2(1, 2)\n\tvar n: Node = self\n\tvar t: Node2D = null\n\tvar s := \"a\" + str(a)\n\treturn a + b\n\nfunc g() -> void:\n\treturn\n",
    );
    assert!(m.is_empty(), "{m:?}");
}
