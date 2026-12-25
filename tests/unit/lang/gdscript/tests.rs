use super::*;

const GD: &str = "@tool
class_name Player
extends CharacterBody2D

signal died(amount: int)
signal healed

enum State { IDLE, RUN = 5 }

const MAX_SPEED = 300.0
@export var speed: float = 200.0
@export_range(0, 10) var lives: int = 3
@onready var sprite: Sprite2D = $Sprite2D
var hp := 10
var names: Array[String] = []

# movement
func _physics_process(delta: float) -> void:
\tvar dir := Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")
\tvelocity = dir * speed
\tif Input.is_action_just_pressed(\"jump\") and is_on_floor():
\t\tvelocity.y = -MAX_SPEED  # jump
\telif dir.x != 0:
\t\tsprite.flip_h = dir.x < 0
\telse:
\t\tpass
\tfor i in range(3):
\t\thp += i
\tfor n in names:
\t\tprint(n)
\twhile hp > 100:
\t\thp -= 1
\tmove_and_slide()
\tmatch hp:
\t\t1, 2:
\t\t\tprint(\"low\")
\t\t_:
\t\t\tprint(\"ok\")

func take_damage(amount: int = 1) -> bool:
\thp -= amount
\tif hp <= 0:
\t\tdied.emit(amount)
\t\treturn true
\treturn false

static func helper(x) -> int:
\treturn x * 2 if x > 0 else -x

class Inner extends Node:
\tvar a = 1
";

#[test]
fn a_whole_script_parses_and_means_the_same_after_formatting() {
    let formatted = format(GD).expect("formats");
    let (before, after) = (parse(GD).unwrap(), parse(&formatted).unwrap());
    assert_eq!(strip(&before), strip(&after), "{formatted}");
}

#[test]
fn a_syntax_error_has_its_line() {
    assert_eq!(parse("func f(:\n\tpass\n").unwrap_err().line, 0);
}

#[test]
fn names_change_case() {
    assert_eq!(names::to_snake("MoveAndSlide"), "move_and_slide");
    assert_eq!(names::to_snake("_PhysicsProcess"), "_physics_process");
    assert_eq!(names::to_pascal("move_and_slide"), "MoveAndSlide");
    assert_eq!(names::to_pascal("MAX_SPEED"), "MaxSpeed");
}

#[test]
fn formatting_keeps_comments_and_lists_over_several_lines() {
    let source = "func f(a): # about f\n\tif a: # when set\n\t\tpass\n\telif a == 2: # or two\n\t\tpass\n\telse: # otherwise\n\t\tpass\n\tfor i in range(3): # three times\n\t\tprint(i)\n\twhile a: # forever\n\t\tbreak\n\tvar ages = {\n\t\t\"ana\": 1,\n\t\t\"bo\": 2,\n\t}\n\tvar cast = [\n\t\t\"ana\",\n\t\t\"bo\",\n\t]\n\treturn call_it(\n\t\tcast,\n\t\ta\n\t)\n";
    let formatted = format(source).unwrap();
    for (head, note) in [
        ("func f(a", "about f"),
        ("if a", "when set"),
        ("elif a", "or two"),
        ("else:", "otherwise"),
        ("for i", "three times"),
        ("while a", "forever"),
    ] {
        assert!(formatted.lines().any(|l| l.contains(head) && l.contains(note)), "`{note}` left `{head}`:\n{formatted}");
    }
    assert!(
        formatted.contains("var ages = {\n") && formatted.contains("var cast = [\n") && formatted.contains("return call_it(\n"),
        "{formatted}"
    );
}

fn strip(s: &Script) -> String {
    let mut t = s.clone();
    fn clean(items: &mut Vec<ast::Item>) {
        items.retain(|i| !matches!(i, ast::Item::Blank | ast::Item::Comment(_)));
        for i in items.iter_mut() {
            if let ast::Item::Inner(x) = i {
                clean(&mut x.items);
            }
        }
    }
    clean(&mut t.items);
    let mut d = format!("{:?}", t);
    for key in ["end_line: ", "line: ", "col: "] {
        while let Some(i) = d.find(key) {
            let mut j = i + key.len();
            while d[j..].starts_with(|c: char| c.is_ascii_digit()) {
                j += 1;
            }
            let tail = if d[j..].starts_with(", ") { 2 } else { 0 };
            d.replace_range(i..j + tail, "");
        }
    }
    d.replace("Some(\" jump\")", "Some(\"jump\")")
}

fn db() -> ide::Db {
    let mut d = ide::Db::new();
    d.info.insert(
        "Node2D".into(),
        ide::ClassInfo {
            parent: "CanvasItem".into(),
            methods: vec![ide::Method { n: "rotate".into(), args: vec!["radians:float".into()], r: String::new(), ..Default::default() }],
            props: vec![("position".into(), "Vector2".into())],
            ..Default::default()
        },
    );
    for c in ["CanvasItem", "Node", "Object"] {
        d.info.insert(c.into(), Default::default());
    }
    d.info.insert(
        "Node".into(),
        ide::ClassInfo {
            methods: vec![
                ide::Method { n: "get_node".into(), args: vec!["path:NodePath".into()], r: "Node".into(), ..Default::default() },
                ide::Method { n: "queue_free".into(), ..Default::default() },
            ],
            ..Default::default()
        },
    );
    d
}

#[test]
fn lint_finds_problems() {
    let src = "extends Node2D\nconst MAX = 3\nfunc f(a, b = 1) -> int:\n\tvar unused = 1\n\tMAX = 4\n\treturn 1\n\tprint(\"dead\")\nfunc g():\n\tf()\n\tundefined_thing()\n\tvar x = f(1, 2, 3)\n\trotate(1.0)\n";
    let d = ide::lint(src, &db(), &[]);
    let msgs: Vec<String> = d.iter().map(|x| format!("{}:{}", x.line, x.msg)).collect();
    assert!(msgs.iter().any(|m| m.contains("The local variable \"unused\" is declared but never used")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("Cannot assign to the constant")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("Unreachable")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("takes") && m.starts_with("8:")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("Unknown identifier 'undefined_thing'")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("takes") && m.starts_with("10:")), "{msgs:?}");
    assert!(!msgs.iter().any(|m| m.contains("rotate")), "{msgs:?}");
}
#[test]
fn completes_members_and_locals() {
    let src = "extends Node2D\nvar speed := 1.0\nfunc f():\n\tvar v: Vector2 = Vector2(1, 2)\n\tspe\n\tv.\n\tposition.\n\tget_n\n";
    let mut d = db();
    d.info.insert(
        "Vector2".into(),
        ide::ClassInfo {
            methods: vec![
                ide::Method { n: "normalized".into(), r: "Vector2".into(), ..Default::default() },
                ide::Method { n: "length".into(), r: "float".into(), ..Default::default() },
            ],
            ..Default::default()
        },
    );
    d.parents.insert("Vector2".into(), String::new());
    let (_, a) = ide::complete(src, 4, 4, &d, &[]);
    assert!(a.iter().any(|i| i.label == "speed"), "no speed");
    let (_, b) = ide::complete(src, 5, 3, &d, &[]);
    assert!(b.iter().any(|i| i.label == "normalized") && b.iter().any(|i| i.label == "x"), "vector members missing");
    let (_, c) = ide::complete(src, 6, 10, &d, &[]);
    assert!(c.iter().any(|i| i.label == "normalized"), "position members missing");
    let (_, e) = ide::complete(src, 7, 6, &d, &[]);
    assert!(e.iter().any(|i| i.label == "get_node"), "get_node missing");
}
#[test]
fn references_and_definition() {
    let src = "extends Node\nvar hp = 1\nfunc a(hp2):\n\tvar x = hp\n\treturn x\nfunc b():\n\tvar x = 2\n\thp += x\n\tother.hp = 3\n";
    let r = ide::references(src, "x", ide::function_range(src, 3));
    assert_eq!(r.len(), 2, "{r:?}");
    let r = ide::references(src, "hp", None);
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(ide::definition(src, 7, 2), Some((1, 4)));
    assert_eq!(ide::definition(src, 4, 8), Some((3, 5)));
    assert!(ide::hover(src, 7, 2, &db()).unwrap().contains("var hp"));
}
fn no_errors(src: &str) {
    let d = ide::lint(src, &db(), &[]);
    let e: Vec<_> = d.iter().filter(|x| !x.warn).collect();
    assert!(e.is_empty(), "false errors on valid GDScript: {e:?}\n{src}");
}

#[test]
fn properties_with_getters_and_setters_have_no_errors_and_survive_formatting() {
    let gd = "extends Node\n\nvar stage: int:\n\tget:\n\t\treturn _stage\n\tset(v):\n\t\t_stage = v\n\t\tprint(v)\nvar _stage := 0\nvar hp: int = 3:\n\tset(value):\n\t\thp = clampi(value, 0, 9)\nvar a: int:\n\tget = get_a, set = set_a\nvar p:\n\tget:\n\t\treturn 1\n\nfunc get_a() -> int:\n\treturn 1\n\nfunc set_a(v: int) -> void:\n\tpass\n";
    no_errors(gd);
    let back = format(gd).expect("formats");
    for c in [
        "var stage: int:",
        "get:",
        "return _stage",
        "set(v):",
        "_stage = v",
        "var hp: int = 3:",
        "set(value):",
        "hp = clampi(value, 0, 9)",
        "get = get_a, set = set_a",
    ] {
        assert!(back.contains(c), "lost `{c}`:\n{back}");
    }
}

#[test]
fn gdscript_syntax_that_games_use_is_not_an_error() {
    no_errors(
        "extends Node\n\n@export_group(\"Speaker anchors\")\n# a note\n@export var a: int\n@export_subgroup(\"Inner\")\n@export var b := 2\n@warning_ignore_start(\"unused_variable\")\nfunc f(p := 10, q: int = 3) -> void:\n\t@warning_ignore(\"return_value_discarded\")\n\tg()\n\tvar x = 1; var y = 2\n\tprint(x, y); print(x)\n\nfunc g(): print(\"a\"); print(\"b\")\n",
    );
    no_errors(
        "extends Node\n\nvar cb = func(x):\n\tprint(x)\n\treturn x\n\nfunc _ready():\n\tvar h = func():\n\t\tprint(1)\n\t\tprint(2)\n\th.call()\n\tconnect(\"x\", func(): a = 1; b = 2)\n\tvar l = func named(x): return x\n",
    );
}

#[test]
fn words_of_other_languages_and_export_hints_survive_formatting() {
    let gd = "extends Node3D\n\n@export_range(0.1, 3.0, 0.1, \"or_greater\") var sens := 1.0\nvar _m: Node\n\nfunc f(model: Node, out: Array):\n\tvar base = 3\n\t_m = model if model is Node3D else null\n\tg(base, out)\n\nfunc g(a, b):\n\tpass\n";
    let back = format(gd).expect("formats");
    for c in ["@export_range(0.1, 3.0, 0.1, \"or_greater\")", "g(base, out)", "var base = 3", "model if model is Node3D else null"] {
        assert!(back.contains(c), "lost `{c}`:\n{back}");
    }
}

#[test]
fn block_lambdas_inside_calls_keep_every_statement() {
    let gd = "extends Node\n\nfunc _ready():\n\tvar items = [1, 2]\n\titems.map(func(x):\n\t\tif x > 1:\n\t\t\treturn x * 2\n\t\treturn x\n\t)\n\tvar f = func():\n\t\tvar z = 1\n\t\tfor i in range(z):\n\t\t\tprint(i)\n";
    no_errors(gd);
    let back = format(gd).expect("formats");
    for c in ["if x > 1:", "return x * 2", "var z = 1", "for i in range(z):", "print(i)"] {
        assert!(back.contains(c), "lost `{c}`:\n{back}");
    }
}

#[test]
fn older_and_newer_gdscript_forms_are_not_errors() {
    no_errors("extends \"res://base.gd\"\n\nfunc f(x):\n\tif x is not Node:\n\t\treturn 1\n\treturn 0\n");
}

#[test]
fn inference_return_types_header_comments_and_constant_names_survive_formatting() {
    let gd = "extends Node\n\nconst MAX_HP := 5\nconst MaxSpeed = 4\nconst Enemy = preload(\"res://enemy.gd\")\nconst max_items := 3\nvar speed := 1.0\nvar loose = 2\n\nfunc typed(a := 1) -> void:\n\t# why\n\tvar b := a\n\tprint(b, MAX_HP, MaxSpeed, Enemy, max_items, self.max_items)\n\nfunc untyped():\n\tprint(speed)\n\nfunc gives():\n\treturn loose\n\nfunc cb():\n\tvar f = func(x): # on the header\n\t\t# first\n\t\tvar y := x\n\t\treturn y\n\tf.call(1)\n";
    let back = format(gd).expect("formats");
    for c in [
        "const MAX_HP := 5",
        "const MaxSpeed = 4",
        "const Enemy = preload(\"res://enemy.gd\")",
        "const max_items := 3",
        "var speed := 1.0",
        "var loose = 2",
        "func typed(a := 1) -> void:",
        "# why",
        "var b := a",
        "print(b, MAX_HP, MaxSpeed, Enemy, max_items, self.max_items)",
        "func untyped():",
        "func gives():",
        "# on the header",
        "# first",
        "var y := x",
    ] {
        assert!(back.contains(c), "lost `{c}`:\n{back}");
    }
}

#[test]
fn valid_lambdas_and_null_ternaries_are_not_errors() {
    for src in [
        "extends Area2D\nvar _inside := false\nfunc _ready() -> void:\n\tbody_exited.connect(func(b: Node) -> void: if b.is_in_group(\"p\"): _inside = false)\n",
        "extends Node\nfunc row(a: String, f: Callable, id: String) -> void:\n\tpass\nfunc _ready() -> void:\n\tfor id in [\"a\"]:\n\t\trow(\"x\", func() -> void:\n\t\t\tvar r := 1\n\t\t\tif r > 0:\n\t\t\t\tprint(r)\n\t\t\tprint(2), id)\n\tprint(\"after\")\n",
        "extends Node\nfunc f(root: Node = null) -> void:\n\tvar scene := root if root != null else (get_tree().current_scene if is_inside_tree() else null)\n\tprint(scene)\n",
    ] {
        let errors: Vec<String> =
            ide::lint(src, &db(), &[]).into_iter().filter(|d| !d.warn).map(|d| format!("{}: {}", d.line + 1, d.msg)).collect();
        assert!(errors.is_empty(), "{src}\n{errors:?}");
    }
}
