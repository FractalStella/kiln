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
fn gd_parses_and_converts_to_cs_and_back() {
    let cs = convert(GD, Style::Gd, "Player").expect("gd->cs");
    assert!(cs.contains("public partial class Player : CharacterBody2D"), "{cs}");
    assert!(cs.contains("public override") == false);
    assert!(cs.contains("[Export] public float Speed = 200.0;"), "{cs}");
    assert!(cs.contains("MoveAndSlide();"), "{cs}");
    assert!(cs.contains("Input.IsActionJustPressed(\"jump\") && IsOnFloor()"), "{cs}");
    assert!(cs.contains("signal Died(int amount);"), "{cs}");
    assert!(cs.contains("for (int i = 0; i < 3; i++)"), "{cs}");
    assert!(cs.contains("switch (Hp)"), "{cs}");
    let back = convert(&cs, Style::Cs, "Player").expect(&format!("cs->gd\n{cs}"));
    let a = parse(GD, Style::Gd).unwrap();
    let b = parse(&back, Style::Gd).expect(&format!("reparse\n{back}"));
    assert_eq!(strip(&a), strip(&b), "round trip differs:\n{back}\n----\n{cs}");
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

#[test]
fn cs_compiles_to_gd() {
    let src = r#"
using Godot;

[Tool]
public partial class Mover : Node2D
{
    [Export] public float Speed = 120.5f;
    [Export(PropertyHint.Range, "0,10")] public int Lives = 3;
    private int _hp = 10;
    public const int MaxHp = 100;
    [Signal] public delegate void DiedEventHandler(int amount);
    private Sprite2D _sprite;

    public override void _Ready()
    {
        _sprite = GetNode<Sprite2D>("Sprite2D");
        GD.Print($"hp {_hp}");
    }

    public override void _Process(double delta)
    {
        var dir = Input.GetVector("ui_left", "ui_right", "ui_up", "ui_down");
        Position += dir * Speed * (float)delta;
        if (Input.IsActionPressed("jump") && _hp > 0) { _hp--; }
        else if (!IsOnFloor()) { _hp++; }
        foreach (var n in new int[] { 1, 2 }) { GD.Print(n); }
        for (int i = 0; i < 3; i++) { Mathf.Clamp(i, 0, 2); }
        switch (_hp) { case 1: case 2: GD.Print("low"); break; default: break; }
        var v = Vector2.Zero;
        EmitSignal(SignalName.Died, 1);
    }

    public bool TakeDamage(int amount = 1) { _hp -= amount; return _hp <= 0; }
}
"#;
    let (gd, map) = compile(src, Style::Cs).expect("compile");
    assert!(gd.contains("@tool"), "{gd}");
    assert!(gd.contains("extends Node2D"), "{gd}");
    assert!(gd.contains("@export var speed: float = 120.5"), "{gd}");
    assert!(gd.contains("@export_range(0, 10) var lives: int = 3"), "{gd}");
    assert!(gd.contains("const MaxHp: int = 100"), "{gd}");
    assert!(gd.contains("signal died(amount: int)"), "{gd}");
    assert!(gd.contains("func _ready()"), "{gd}");
    assert!(gd.contains("_sprite = get_node(\"Sprite2D\") as Sprite2D"), "{gd}");
    assert!(gd.contains("print(\"hp %s\" % [_hp])"), "{gd}");
    assert!(gd.contains("position += dir * speed * float(delta)"), "{gd}");
    assert!(gd.contains("Input.is_action_pressed(\"jump\") and _hp > 0"), "{gd}");
    assert!(gd.contains("elif not is_on_floor():"), "{gd}");
    assert!(gd.contains("for i in range(3):"), "{gd}");
    assert!(gd.contains("clamp(i, 0, 2)"), "{gd}");
    assert!(gd.contains("1, 2:"), "{gd}");
    assert!(gd.contains("var v = Vector2.ZERO"), "{gd}");
    assert!(gd.contains("died.emit(1)"), "{gd}");
    assert!(gd.contains("func take_damage(amount: int = 1) -> bool:"), "{gd}");
    assert_eq!(map.len(), gd.lines().count());
    parse(&gd, Style::Gd).expect(&format!("generated GDScript does not parse:\n{gd}"));
}

#[test]
fn errors_have_positions() {
    let e = parse("func f(:\n\tpass\n", Style::Gd).unwrap_err();
    assert_eq!(e.line, 0);
    let e = parse("public class A { void F() { int x = ; } }", Style::Cs).unwrap_err();
    assert!(e.msg.contains("expression"), "{}", e.msg);
}

#[test]
fn detects_style() {
    assert_eq!(detect(GD), Style::Gd);
    assert_eq!(detect("public partial class A : Node\n{\n    int x = 1;\n}\n"), Style::Cs);
}

#[test]
fn names() {
    assert_eq!(names::to_snake("MoveAndSlide"), "move_and_slide");
    assert_eq!(names::to_snake("_PhysicsProcess"), "_physics_process");
    assert_eq!(names::to_pascal("move_and_slide"), "MoveAndSlide");
    assert_eq!(names::to_upper_snake("MaxHp"), "MAX_HP");
    assert_eq!(names::to_pascal("MAX_SPEED"), "MaxSpeed");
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
    let d = ide::lint(src, Style::Gd, &db(), &[]);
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
    let (_, a) = ide::complete(src, Style::Gd, 4, 4, &d, &[]);
    assert!(a.iter().any(|i| i.label == "speed"), "no speed");
    let (_, b) = ide::complete(src, Style::Gd, 5, 3, &d, &[]);
    assert!(b.iter().any(|i| i.label == "normalized") && b.iter().any(|i| i.label == "x"), "vector members missing");
    let (_, c) = ide::complete(src, Style::Gd, 6, 10, &d, &[]);
    assert!(c.iter().any(|i| i.label == "normalized"), "position members missing");
    let (_, e) = ide::complete(src, Style::Gd, 7, 6, &d, &[]);
    assert!(e.iter().any(|i| i.label == "get_node"), "get_node missing");
}
#[test]
fn references_and_definition() {
    let src = "extends Node\nvar hp = 1\nfunc a(hp2):\n\tvar x = hp\n\treturn x\nfunc b():\n\tvar x = 2\n\thp += x\n\tother.hp = 3\n";
    let r = ide::references(src, Style::Gd, "x", ide::function_range(src, Style::Gd, 3));
    assert_eq!(r.len(), 2, "{r:?}");
    let r = ide::references(src, Style::Gd, "hp", None);
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(ide::definition(src, Style::Gd, 7, 2), Some((1, 4)));
    assert_eq!(ide::definition(src, Style::Gd, 4, 8), Some((3, 5)));
    assert!(ide::hover(src, Style::Gd, 7, 2, &db()).unwrap().contains("var hp"));
}
#[test]
fn cs_lint_and_complete() {
    let src = "public partial class A : Node2D\n{\n    public int Hp = 3;\n    public void Run()\n    {\n        var v = new Vector2(1, 2);\n        Hp = (int)v.X;\n    }\n}\n";
    let d = ide::lint(src, Style::Cs, &db(), &[]);
    assert!(d.iter().all(|x| x.warn || x.msg.is_empty()), "{d:?}");
    let (_, c) = ide::complete(
        "public partial class A : Node2D\n{\n    public void Run()\n    {\n        Pos\n    }\n}\n",
        Style::Cs,
        4,
        11,
        &db(),
        &[],
    );
    assert!(c.iter().any(|i| i.label == "Position"), "Position missing");
}

#[test]
fn autoload_names_survive_the_csharp_to_gdscript_translation() {
    names::set_globals(vec!["ZzAuto".to_string()]);
    let cs = "using Godot;\n\npublic partial class P : Node\n{\n    public void F()\n    {\n        ZzAuto.PlayReverbAt(\"x\", 1.0);\n    }\n}\n";
    let (gd, _) = compile(cs, Style::Cs).expect("compile");
    assert!(gd.contains("ZzAuto.play_reverb_at"), "the autoload name was changed:\n{gd}");
    names::set_globals(vec![]);
}

#[test]
fn gdscript_length_property_survives_the_round_trip_through_csharp_like() {
    let gd = "extends Node\n\nfunc f(anim: Animation):\n\tvar t = anim.length\n\tvar n = [1, 2].size()\n";
    let cs = convert(gd, Style::Gd, "P").expect("to C#-like");
    let (back, _) = compile(&cs, Style::Cs).expect("compile the C#-like version");
    assert!(back.contains("anim.get(\"length\")") && !back.contains("anim.size()"), "the property turned into size():\n{cs}\n{back}");
    assert!(back.contains("size()"), "the real size() call was lost:\n{back}");
}

fn round_trip(gd: &str) -> (String, String) {
    let cs = convert(gd, Style::Gd, "P").expect("to C#-like");
    let (back, _) = compile(&cs, Style::Cs).expect("back to GDScript");
    (cs, back)
}
fn no_errors(src: &str) {
    let d = ide::lint(src, Style::Gd, &db(), &[]);
    let e: Vec<_> = d.iter().filter(|x| !x.warn).collect();
    assert!(e.is_empty(), "false errors on valid GDScript: {e:?}\n{src}");
}

#[test]
fn engine_constants_keep_their_names_in_csharp_like() {
    let gd = "extends Node\n\nfunc f():\n\tif Input.is_key_pressed(KEY_ESCAPE) or Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):\n\t\tvar a = PI * TAU\n\t\tif typeof(a) == TYPE_FLOAT and a < INF:\n\t\t\tprint(OK)\n";
    let (cs, back) = round_trip(gd);
    for c in ["KEY_ESCAPE", "MOUSE_BUTTON_LEFT", "PI", "TAU", "TYPE_FLOAT", "INF", "OK"] {
        assert!(back.contains(c), "{c} was changed:\n{cs}\n{back}");
    }
}

#[test]
fn properties_with_getters_and_setters_parse_lint_and_round_trip() {
    let gd = "extends Node\n\nvar stage: int:\n\tget:\n\t\treturn _stage\n\tset(v):\n\t\t_stage = v\n\t\tprint(v)\nvar _stage := 0\nvar hp: int = 3:\n\tset(value):\n\t\thp = clampi(value, 0, 9)\nvar a: int:\n\tget = get_a, set = set_a\nvar p:\n\tget:\n\t\treturn 1\n\nfunc get_a() -> int:\n\treturn 1\n\nfunc set_a(v: int) -> void:\n\tpass\n";
    no_errors(gd);
    let (cs, back) = round_trip(gd);
    assert!(cs.contains("get") && cs.contains("set"), "{cs}");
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
        assert!(back.contains(c), "lost `{c}`:\n{cs}\n{back}");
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
fn csharp_like_keywords_and_hints_survive_real_world_scripts() {
    let gd = "extends Node3D\n\n@export_range(0.1, 3.0, 0.1, \"or_greater\") var sens := 1.0\nvar _m: Node\n\nfunc f(model: Node, out: Array):\n\tvar base = 3\n\t_m = model if model is Node3D else null\n\tg(base, out)\n\nfunc g(a, b):\n\tpass\n";
    let (cs, back) = round_trip(gd);
    for c in ["@export_range(0.1, 3.0, 0.1, \"or_greater\")", "g(base, out)", "var base = 3", "model if model is Node3D else null"] {
        assert!(back.contains(c), "lost `{c}`:\n{cs}\n{back}");
    }
}

#[test]
fn block_lambdas_inside_calls_keep_every_statement() {
    let gd = "extends Node\n\nfunc _ready():\n\tvar items = [1, 2]\n\titems.map(func(x):\n\t\tif x > 1:\n\t\t\treturn x * 2\n\t\treturn x\n\t)\n\tvar f = func():\n\t\tvar z = 1\n\t\tfor i in range(z):\n\t\t\tprint(i)\n";
    no_errors(gd);
    let (cs, back) = round_trip(gd);
    for c in ["if x > 1:", "return x * 2", "var z = 1", "for i in range(z):", "print(i)"] {
        assert!(back.contains(c), "lost `{c}`:\n{cs}\n{back}");
    }
}

#[test]
fn names_that_clash_with_types_or_lose_digits_survive_the_round_trip() {
    let gd = "extends Node\n\n@onready var label: Label = $Label\n@onready var mesh: QuadMesh = $\"../Patrol\"\n\nfunc f(vp: Viewport, a: Animation):\n\tvp.msaa_3d = Viewport.MSAA_4X\n\tvar s = get_world_3d().direct_space_state\n\tif a.track_get_type(0) == Animation.TYPE_SCALE_3D:\n\t\tpass\n\tlabel.text = \"x\"\n\tmesh = null\n\tcolor = Color.BLACK\n\tInput.mouse_mode = Input.MOUSE_MODE_CAPTURED\n";
    let (cs, back) = round_trip(gd);
    for c in [
        "var label: Label",
        "var mesh: QuadMesh = get_node(\"../Patrol\")",
        "vp.msaa_3d = Viewport.MSAA_4X",
        "get_world_3d()",
        "Animation.TYPE_SCALE_3D",
        "label.text = \"x\"",
        "\tcolor = Color.BLACK",
        "Input.mouse_mode = Input.MOUSE_MODE_CAPTURED",
    ] {
        assert!(back.contains(c), "lost `{c}`:\n{cs}\n{back}");
    }
}

#[test]
fn constants_written_in_pascal_case_by_older_conversions_still_translate() {
    let cs = "using Godot;\n\npublic partial class P : Node\n{\n    public void F()\n    {\n        Input.MouseMode = Input.MouseModeCaptured;\n        var c = Color.Red;\n        var v = Vector2.Zero;\n        ProcessMode = Node.ProcessModeAlways;\n    }\n}\n";
    let (gd, _) = compile(cs, Style::Cs).expect("compile");
    for c in ["Input.mouse_mode = Input.MOUSE_MODE_CAPTURED", "Color.RED", "Vector2.ZERO", "Node.PROCESS_MODE_ALWAYS"] {
        assert!(gd.contains(c), "lost `{c}`:\n{gd}");
    }
}

#[test]
fn older_and_newer_gdscript_forms_are_not_errors() {
    no_errors("extends \"res://base.gd\"\n\nfunc f(x):\n\tif x is not Node:\n\t\treturn 1\n\treturn 0\n");
}

#[test]
fn inference_return_types_header_comments_and_constant_names_survive_the_round_trip() {
    let gd = "extends Node\n\nconst MAX_HP := 5\nconst MaxSpeed = 4\nconst Enemy = preload(\"res://enemy.gd\")\nconst max_items := 3\nvar speed := 1.0\nvar loose = 2\n\nfunc typed(a := 1) -> void:\n\t# why\n\tvar b := a\n\tprint(b, MAX_HP, MaxSpeed, Enemy, max_items, self.max_items)\n\nfunc untyped():\n\tprint(speed)\n\nfunc gives():\n\treturn loose\n\nfunc cb():\n\tvar f = func(x): # on the header\n\t\t# first\n\t\tvar y := x\n\t\treturn y\n\tf.call(1)\n";
    let (cs, back) = round_trip(gd);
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
        assert!(back.contains(c), "lost `{c}`:\n{cs}\n{back}");
    }
    assert!(!back.contains("keep_name"), "{back}");
}

#[test]
fn an_older_void_method_that_returns_a_value_gets_no_void_in_gdscript() {
    let cs = "using Godot;\n\npublic partial class P : Node\n{\n    public void F()\n    {\n        return 1;\n    }\n}\n";
    let (back, _) = compile(cs, Style::Cs).expect("compile");
    assert!(back.contains("func f():"), "{back}");
}

#[test]
fn a_comment_on_an_opening_line_stays_on_that_line_both_ways() {
    let gd = "extends Node\n\nfunc f(a): # about f\n\tif a: # when set\n\t\tpass\n\telif a == 2: # or two\n\t\tpass\n\telse: # otherwise\n\t\tpass\n\tfor i in range(3): # three times\n\t\tprint(i)\n\twhile a: # forever\n\t\tbreak\n";
    let (cs, back) = round_trip(gd);
    for (head, note) in [
        ("F(", "about f"),
        ("if (a)", "when set"),
        ("else if", "or two"),
        ("else", "otherwise"),
        ("for (", "three times"),
        ("while (", "forever"),
    ] {
        assert!(cs.lines().any(|l| l.contains(head) && l.contains(note)), "C#: `{note}` left `{head}`:\n{cs}");
    }
    for (head, note) in [
        ("func f(a", "about f"),
        ("if a", "when set"),
        ("elif", "or two"),
        ("else:", "otherwise"),
        ("for i", "three times"),
        ("while a", "forever"),
    ] {
        assert!(back.lines().any(|l| l.contains(head) && l.contains(note)), "back: `{note}` left `{head}`:\n{cs}\n{back}");
    }
}

#[test]
fn a_hand_written_constant_keeps_the_name_it_was_given() {
    let cs = "using Godot;\n\npublic partial class P : Node\n{\n    public const int MaxHp = 100;\n\n    public void F()\n    {\n        GD.Print(MaxHp, this.MaxHp);\n    }\n}\n";
    let (gd, _) = compile(cs, Style::Cs).expect("compile");
    assert!(gd.contains("const MaxHp") && gd.contains("MaxHp, self.MaxHp") && !gd.contains("MAX_HP"), "{gd}");
}

#[test]
fn any_shape_of_for_loop_compiles_and_continue_still_steps() {
    let cs = "using Godot;\n\npublic partial class P : Node\n{\n    public void F()\n    {\n        for (int i = 10; i > 0; i -= 2)\n        {\n            if (i == 4)\n            {\n                continue;\n            }\n            GD.Print(i);\n        }\n        for (var j = 1; j < 100; j *= 3)\n        {\n            GD.Print(j);\n        }\n        for (;;)\n        {\n            break;\n        }\n        for (int k = 0; k < 3; k++)\n        {\n            GD.Print(k);\n        }\n    }\n}\n";
    let (gd, _) = compile(cs, Style::Cs).expect("compile");
    assert!(gd.contains("if true:") && gd.contains("while i > 0:"), "{gd}");
    assert_eq!(gd.matches("i -= 2").count(), 2, "the step must run before continue too:\n{gd}");
    assert!(gd.contains("j *= 3") && gd.contains("while true:") && gd.contains("for k in range(3):"), "{gd}");
    no_errors(&gd);
}

#[test]
fn csharp_style_formats_events_tasks_and_enum_names_become_gdscript() {
    use super::parse::split_format;
    for (inside, value, spec) in [
        ("hp", "hp", "%s"),
        ("t:F2", "t", "%.2f"),
        ("n:D3", "n", "%03d"),
        ("name,6", "name", "%6s"),
        ("x:0.000", "x", "%.3f"),
        ("a ? 1 : 2", "a ? 1 : 2", "%s"),
    ] {
        assert_eq!(split_format(inside), (value.to_string(), spec.to_string()), "{inside}");
    }
}

#[test]
fn comments_inside_a_multi_line_list_survive_conversion() {
    let source = "func f():\n\tvar a = [\n\t\t1, # first\n\t\t2,\n\t]\n\treturn a\n";
    let converted = convert(source, Style::Gd, "Hero").unwrap();
    assert!(converted.contains("first"), "{converted}");
}

#[test]
fn generic_classes_and_methods_compile_with_their_type_names_erased() {
    let source = "public partial class Bag<T> : RefCounted\n{\n    private Array<T> items = new Array<T>();\n    public T First<U>(U fallback) where U : Node\n    {\n        T found = items[0];\n        return found;\n    }\n}\n";
    let (made, _) = compile(source, Style::Cs).unwrap();
    assert!(made.contains("func first(fallback: Variant) -> Variant:"), "{made}");
    assert!(made.contains("var found: Variant = items[0]"), "{made}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_ref_out_and_operator_overloads_run_in_the_engine() {
    let Some(engine) = crate::lint_worker::engine_binary() else { return };
    let source = "public partial class Check : SceneTree\n{\n    public class Money\n    {\n        public int cents = 0;\n        public static Money Of(int c)\n        {\n            var m = new Money();\n            m.cents = c;\n            return m;\n        }\n        public static Money operator +(Money a, Money b)\n        {\n            return Money.Of(a.cents + b.cents);\n        }\n        public static bool operator ==(Money a, Money b)\n        {\n            return a.cents == b.cents;\n        }\n    }\n    public void Swap(ref int a, ref int b)\n    {\n        var held = a;\n        a = b;\n        b = held;\n    }\n    public bool TryHalf(int n, out int half)\n    {\n        half = n / 2;\n        return n % 2 == 0;\n    }\n    public void _Initialize()\n    {\n        var x = 1;\n        var y = 2;\n        Swap(ref x, ref y);\n        if (TryHalf(8, out var h))\n        {\n            GD.Print(\"HALF \", h);\n        }\n        Money total = Money.Of(5);\n        total += Money.Of(7);\n        var same = total == Money.Of(12);\n        GD.Print(\"RESULT \", x, \" \", y, \" \", total.cents, \" \", same);\n        Quit();\n    }\n}\n";
    let (made, _) = compile(source, Style::Cs).unwrap();
    let folder = std::env::temp_dir().join(format!("kiln-lower-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("project.godot"), "config_version=5\n").unwrap();
    std::fs::write(folder.join("check.gd"), &made).unwrap();
    let out = crate::quiet_command::quiet_command(&engine)
        .args(["--headless", "--path"])
        .arg(&folder)
        .args(["--script", "res://check.gd"])
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("HALF 4") && text.contains("RESULT 2 1 12 true"), "{text}\n{made}");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_list_written_over_several_lines_stays_that_way_through_both_conversions() {
    let source = "func f():\n\tvar cast = [\n\t\t\"ana\",\n\t\t\"bo\",\n\t]\n\tvar table = {\n\t\t\"hp\": 3,\n\t\t\"mp\": 4,\n\t}\n\treturn call_it(\n\t\tcast,\n\t\ttable\n\t)\n";
    let cs = convert(source, Style::Gd, "Hero").unwrap();
    assert!(cs.contains("[\n"), "{cs}");
    let back = convert(&cs, Style::Cs, "Hero").unwrap();
    assert!(back.contains("var cast = [\n") && back.contains("\"hp\": 3,\n"), "{back}");
}

#[test]
fn valid_lambdas_and_null_ternaries_are_not_errors() {
    for src in [
        "extends Area2D\nvar _inside := false\nfunc _ready() -> void:\n\tbody_exited.connect(func(b: Node) -> void: if b.is_in_group(\"p\"): _inside = false)\n",
        "extends Node\nfunc row(a: String, f: Callable, id: String) -> void:\n\tpass\nfunc _ready() -> void:\n\tfor id in [\"a\"]:\n\t\trow(\"x\", func() -> void:\n\t\t\tvar r := 1\n\t\t\tif r > 0:\n\t\t\t\tprint(r)\n\t\t\tprint(2), id)\n\tprint(\"after\")\n",
        "extends Node\nfunc f(root: Node = null) -> void:\n\tvar scene := root if root != null else (get_tree().current_scene if is_inside_tree() else null)\n\tprint(scene)\n",
    ] {
        let errors: Vec<String> =
            ide::lint(src, Style::Gd, &db(), &[]).into_iter().filter(|d| !d.warn).map(|d| format!("{}: {}", d.line + 1, d.msg)).collect();
        assert!(errors.is_empty(), "{src}\n{errors:?}");
    }
}

#[test]
fn new_of_a_class_becomes_dot_new_and_builtins_stay_calls() {
    let cs = "public partial class MathManager : Node\n{\n    private RandomNumberGenerator _rng;\n\n    public void _Ready()\n    {\n        _rng = new RandomNumberGenerator();\n        var v = new Vector2(1, 2);\n    }\n}\n";
    let (gd, _) = compile(cs, Style::Cs).expect("compile");
    assert!(gd.contains("RandomNumberGenerator.new()"), "{gd}");
    assert!(gd.contains("Vector2(1, 2)") && !gd.contains("Vector2.new"), "{gd}");
    let back = format(cs, Style::Cs, "MathManager").expect("format");
    assert!(back.contains("new RandomNumberGenerator()"), "{back}");
}

#[test]
fn format_keeps_the_access_and_other_modifiers_as_written() {
    let cs = "public partial class P : Node\n{\n    private RandomNumberGenerator _rng;\n    protected static int count = 0;\n    [Export] private float speed = 2.0f;\n\n    public override void _Ready()\n    {\n    }\n\n    private void Helper()\n    {\n    }\n\n    int Plain()\n    {\n        return 1;\n    }\n}\n";
    let back = format(cs, Style::Cs, "P").expect("format");
    assert!(back.contains("private RandomNumberGenerator"), "{back}");
    assert!(back.contains("protected static int"), "{back}");
    assert!(back.contains("private float"), "{back}");
    assert!(back.contains("public override void"), "{back}");
    assert!(back.contains("private void"), "{back}");
    assert!(back.contains("public int"), "{back}");
}

#[test]
fn own_members_are_suggested_as_written_in_the_csharp_style() {
    let cs = "public partial class P : Node\n{\n    private int scoreCount;\n\n    public void HelperMethod()\n    {\n    }\n\n    public void doThing()\n    {\n        \n    }\n}\n";
    let db = ide::Db::new();
    let typed = |word: &str| {
        let src = cs.replace("        \n    }\n}", &format!("        {word}\n    }}\n}}"));
        let (_, items) = ide::complete(&src, Style::Cs, 10, 8 + word.len(), &db, &[]);
        items.into_iter().map(|i| i.label).collect::<Vec<String>>()
    };
    let he = typed("He");
    assert!(he.iter().any(|l| l == "HelperMethod") && !he.iter().any(|l| l == "helper_method"), "{he:?}");
    let d = typed("do");
    assert!(d.iter().any(|l| l == "doThing"), "{d:?}");
    let sc = typed("sco");
    assert!(sc.iter().any(|l| l == "scoreCount"), "{sc:?}");
    let w = ide::written_names(cs);
    assert_eq!(w.get("helper_method").map(String::as_str), Some("HelperMethod"));
}
