use super::*;

const SAMPLE: &str = "using Godot;\n#nullable enable\nnamespace Game;\n\n[GlobalClass]\npublic partial class Player : CharacterBody2D\n{\n    [Signal] public delegate void HitEventHandler(int damage);\n    [Export] public float Speed = 220.0f, Jump = 3f;\n    private const int Max = 3;\n    public string Name2 { get; set; } = \"a { b\";\n    public int Twice => Max * 2;\n    private Dictionary<string, int> _bag = new() { { \"x\", 1 } };\n\n    public Player() : base() { }\n\n    // public void Hidden() {}\n    public override void _Ready()\n    {\n        var s = $\"{Max} }}\";\n        if (true) { GD.Print(@\"c:\\\"); }\n    }\n    public T Get<T>(string key) where T : class => default!;\n    public enum Mood { Calm, Angry = 4, Gone }\n    public event System.Action? Done;\n}\n";

#[test]
fn a_script_outline_lists_its_members_with_their_lines() {
    let found = symbols(SAMPLE);
    let seen: Vec<(&str, SymKind, u32)> = found.members.iter().map(|m| (m.name.as_str(), m.kind, m.line)).collect();
    assert_eq!(
        seen,
        vec![
            ("Player", SymKind::Class, 5),
            ("HitEventHandler", SymKind::Signal, 7),
            ("Speed", SymKind::Var, 8),
            ("Jump", SymKind::Var, 8),
            ("Max", SymKind::Const, 9),
            ("Name2", SymKind::Var, 10),
            ("Twice", SymKind::Var, 11),
            ("_bag", SymKind::Var, 12),
            ("Player", SymKind::Func, 14),
            ("_Ready", SymKind::Func, 17),
            ("Get", SymKind::Func, 22),
            ("Mood", SymKind::Enum, 23),
            ("Calm", SymKind::EnumVal, 23),
            ("Angry", SymKind::EnumVal, 23),
            ("Gone", SymKind::EnumVal, 23),
            ("Done", SymKind::Signal, 24),
        ]
    );
    assert!(found.funcs.contains(&("_Ready".to_string(), 17, 21)), "{:?}", found.funcs);
}

#[test]
fn half_typed_code_does_not_panic() {
    for end in 0..SAMPLE.chars().count() {
        let cut: String = SAMPLE.chars().take(end).collect();
        let _ = symbols(&cut);
    }
    let _ = symbols("}}}} ) ] class");
}

#[test]
fn outline_stays_quick_on_a_very_long_file() {
    let method = "    public void Step{N}(int amount)\n    {\n        var total = amount * 2;\n        if (total > 3) { GD.Print($\"step {total}\"); }\n    }\n\n";
    let body: String = (0..1500).map(|n| method.replace("{N}", &n.to_string())).collect();
    let text = format!("using Godot;\n\npublic partial class Big : Node\n{{\n{body}}}\n");
    let lines = text.lines().count();
    let start = std::time::Instant::now();
    let found = symbols(&text);
    let took = start.elapsed();
    println!("CSTYPING outline of {lines} lines: {took:?}");
    assert!(lines > 8000 && found.members.len() >= 1500, "{lines} lines, {} members", found.members.len());
    assert!(took < std::time::Duration::from_millis(700), "outline took {took:?}");
}

#[test]
fn loops_and_calls_are_not_listed() {
    let text = "var total = 0;\nforeach (var n in numbers)\n{\n    total += n;\n}\nfor (;;) { }\nif (total > 1) Go();\ntotal += 1;\nbox.Size = 2;\nConsole.WriteLine(total);\nRun();\nnew Thread(Work).Start();\nint Twice(int a) => a * 2;\n";
    let found = symbols(text);
    let names: Vec<&str> = found.members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["total", "Twice"]);
}
