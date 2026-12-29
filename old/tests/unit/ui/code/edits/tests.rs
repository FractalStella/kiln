use super::refactor::*;

#[test]
fn callers_and_definitions_are_told_apart() {
    assert!(calls("\tvar x = heal(3)", "heal"));
    assert!(calls("\tcallback.call(heal(1))", "heal"));
    assert!(!calls("func heal(amount):", "heal"));
    assert!(!calls("\tvar healer = 1", "heal"));
    assert!(!calls("# heal(3) later", "heal"));
    assert!(defines("func heal(amount: int) -> void:", "heal"));
    assert!(defines("static func heal():", "heal"));
    assert!(defines("public void Heal(int amount)", "Heal"));
    assert!(!defines("\theal(3)", "heal"));
}

#[test]
fn a_selection_becomes_a_function_with_the_locals_it_uses() {
    let text = "extends Node\n\nfunc f(speed: int) -> void:\n\tvar boost = 2\n\tvar total = speed * boost\n\tprint(total)\n\tprint(\"done\")\n\nfunc g() -> void:\n\tpass\n";
    let from = text.find("\tvar total").unwrap();
    let to = text.find("\tprint(\"done\")").unwrap();
    let made = extract_function(text, from, to, "show_total").unwrap();
    assert!(made.contains("\tshow_total(speed, boost)\n\tprint(\"done\")"), "{made}");
    assert!(made.contains("func show_total(speed, boost) -> void:\n\tvar total = speed * boost\n\tprint(total)\n"), "{made}");
    assert!(made.contains("func g() -> void:"), "{made}");
    let used_after = text.find("\tvar total").unwrap();
    let end = text.find("\tprint(total)").unwrap();
    assert!(extract_function(text, used_after, end, "x").is_err());
    assert!(extract_function(text, 0, 5, "x").is_err());
}
