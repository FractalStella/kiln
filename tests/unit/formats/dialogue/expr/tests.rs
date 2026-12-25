use super::*;
fn vars() -> Vars {
    Vars(vec![
        ("gold".into(), V::Int(10)),
        ("has_pass".into(), V::Bool(false)),
        ("name".into(), V::Str("Brom".into())),
        ("x".into(), V::Float(1.5)),
    ])
}
fn ev(s: &str) -> V {
    eval(s, &vars()).unwrap()
}
#[test]
fn arithmetic_and_precedence() {
    assert_eq!(ev("1 + 2 * 3"), V::Int(7));
    assert_eq!(ev("(1 + 2) * 3"), V::Int(9));
    assert_eq!(ev("7 / 2"), V::Int(3));
    assert_eq!(ev("7 / 2.0"), V::Float(3.5));
    assert_eq!(ev("-gold + 4"), V::Int(-6));
    assert_eq!(ev("7 % 4"), V::Int(3));
}
#[test]
fn logic() {
    assert_eq!(ev("gold >= 5 and not has_pass"), V::Bool(true));
    assert_eq!(ev("gold < 5 or has_pass"), V::Bool(false));
    assert_eq!(ev("gold >= 5 && !has_pass"), V::Bool(true));
    assert!(eval("true or 1/0", &vars()).is_err());
    assert!(eval("gold == 0 or 10 / (gold - 10) > 2", &vars()).is_err());
}
#[test]
fn strings() {
    assert_eq!(ev("name + '!'"), V::Str("Brom!".into()));
    assert_eq!(ev("name == \"Brom\""), V::Bool(true));
    assert_eq!(ev("\"a\\\"b\""), V::Str("a\"b".into()));
    assert_eq!(ev("'x' + str(gold)"), V::Str("x10".into()));
}
#[test]
fn godot_type_rules() {
    for e in [
        "'x' + gold",
        "name + 1",
        "has_pass == 1",
        "has_pass > 0",
        "1 + has_pass",
        "name == 1",
        "name != 1",
        "-has_pass",
        "gold % 2.0",
        "x % 2",
        "len(name)",
        "abs(has_pass)",
        "min(name, 1)",
    ] {
        assert!(eval(e, &vars()).is_err(), "{e}");
        assert!(!check_typed(e, &vars()).is_empty(), "{e}");
    }
    for e in
        ["has_pass == true", "true < false", "gold == 10.0", "name + '!'", "str(x) + name", "int(has_pass) + 1", "not name", "gold / 0"]
    {
        assert_eq!(check_typed(e, &vars()), "", "{e}");
    }
}
#[test]
fn functions() {
    assert_eq!(ev("max(gold, 20)"), V::Int(20));
    assert_eq!(ev("clamp(gold, 0, 5)"), V::Int(5));
    assert_eq!(ev("round(x)"), V::Int(2));
    assert_eq!(ev("int(\"42\")"), V::Int(42));
}
#[test]
fn errors() {
    assert!(eval("1 +", &vars()).is_err());
    assert!(eval("1/0", &vars()).is_err());
    assert!(eval("nope", &vars()).is_err());
    assert!(eval("foo(1)", &vars()).is_err());
    assert!(eval("1 2", &vars()).is_err());
}
#[test]
fn checking() {
    let n = vec!["gold".to_string()];
    assert_eq!(check("gold > 1", &n), "");
    assert_eq!(check("", &n), "empty");
    assert!(check("zzz > 1", &n).contains("unknown variable"));
    assert!(!check("gold >", &n).is_empty());
    assert_eq!(check("\"coins\"", &n), "");
}
#[test]
fn display() {
    assert_eq!(V::Float(2.0).display(), "2.0");
    assert_eq!(V::Float(2.5).display(), "2.5");
    assert_eq!(V::Str("a".into()).json(), "\"a\"");
}

#[test]
fn numbers_past_the_end_are_a_mistake_not_a_crash() {
    let mut v = vars();
    v.set("least", V::Int(i64::MIN));
    for src in ["least / -1", "least % -1", "-least"] {
        assert!(eval(src, &v).is_err(), "{src}");
    }
    assert!(eval("clamp(1, 0.0 / 0.0, 2)", &v).is_ok());
}
