use crate::gdscript::ide::{ClassInfo, Db, Method};

fn db() -> Db {
    let mut db = Db::new();
    let method = |n: &str, args: &[&str]| Method {
        n: n.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        r: String::new(),
        stat: false,
        virt: false,
    };
    db.info.insert(
        "Node".into(),
        ClassInfo {
            parent: "Object".into(),
            methods: vec![method("add_child", &["node:Node", "force_readable_name:bool"]), method("get_node", &["path:NodePath"])],
            ..Default::default()
        },
    );
    db.info.insert("Object".into(), ClassInfo::default());
    db.info.insert(
        "Label".into(),
        ClassInfo { parent: "Control".into(), props: vec![("text".into(), "String".into())], ..Default::default() },
    );
    db.info.insert("Control".into(), ClassInfo { parent: "CanvasItem".into(), ..Default::default() });
    db.info.insert("CanvasItem".into(), ClassInfo { parent: "Node".into(), ..Default::default() });
    db
}

fn errors(src: &str) -> Vec<(u32, String)> {
    crate::gdscript::lint::lint(src, crate::gdscript::ast::Style::Gd, &db(), &[])
        .into_iter()
        .filter(|d| !d.warn)
        .map(|d| (d.line, d.msg))
        .collect()
}

#[test]
fn the_quick_checker_catches_engine_arguments_typed_collections_and_narrowed_types() {
    let wrong_arg = errors("extends Node\nfunc f() -> void:\n\tadd_child(5)\n");
    assert!(wrong_arg.iter().any(|e| e.0 == 2 && e.1.contains("add_child()") && e.1.contains("\"Node\" but is \"int\"")), "{wrong_arg:?}");
    assert!(errors("extends Node\nfunc f() -> void:\n\tadd_child(Node.new())\n").is_empty());
    let typed = errors(
        "extends Node\nfunc f() -> void:\n\tvar names: Array[String] = []\n\tnames.append(3)\n\tnames.insert(0, 4)\n\tnames.append(\"ok\")\n",
    );
    assert_eq!(typed.iter().map(|e| e.0).collect::<Vec<_>>(), vec![3, 4], "{typed:?}");
    let dict =
        errors("extends Node\nfunc f() -> void:\n\tvar d: Dictionary[String, int] = {}\n\td[\"a\"] = \"b\"\n\td[1] = 2\n\td[\"c\"] = 3\n");
    assert_eq!(dict.iter().map(|e| e.0).collect::<Vec<_>>(), vec![3, 4], "{dict:?}");
    let narrowed = errors("extends Node\nfunc f() -> void:\n\tvar x = get_node(\"a\")\n\tif x is Label:\n\t\tx.text = 4\n");
    assert!(narrowed.iter().any(|e| e.0 == 4), "{narrowed:?}");
}
