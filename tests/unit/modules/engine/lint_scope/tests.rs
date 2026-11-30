use super::*;

fn script<'a>(res: &str, stamp: u64, text: &'a str) -> Script<'a> {
    Script { res: res.to_string(), stamp, text }
}

#[test]
fn only_the_changed_script_and_those_leaning_on_it_are_checked_again() {
    let base = "class_name Actor\nfunc a():\n\tpass\n";
    let user = "func f():\n\tvar x: Actor = null\n";
    let far = "const U = preload(\"res://user.gd\")\n";
    let alone = "var ActorLike = 1\n";
    let all = |stamp| {
        vec![
            script("res://base.gd", stamp, base),
            script("res://user.gd", 1, user),
            script("res://far.gd", 1, far),
            script("res://alone.gd", 1, alone),
        ]
    };
    let (first, seen) = to_check(&all(1), &HashMap::new());
    assert_eq!(first, vec![0, 1, 2, 3]);
    assert_eq!(to_check(&all(1), &seen).0, Vec::<usize>::new());
    assert_eq!(to_check(&all(2), &seen).0, vec![0, 1, 2]);
    let without_base: Vec<Script> = all(1).into_iter().skip(1).collect();
    assert_eq!(to_check(&without_base, &seen).0, vec![0, 1]);
}
