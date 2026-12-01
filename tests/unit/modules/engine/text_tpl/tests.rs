use super::*;

fn ctx(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

#[test]
fn renders_like_the_kit() {
    let c = ctx(&[("hero", json!("she")), ("gold", json!(12)), ("met", json!(true))]);
    assert_eq!(render("{They:hero} drop{s:hero} {their:hero} sword and {is:hero} done.", &c).0, "She drops her sword and is done.");
    assert_eq!(render("{if gold >= 10}rich{elif gold > 0}poor{else}broke{end}", &c).0, "rich");
    assert_eq!(render("{#gold:coin|coins}", &c).0, "coins");
    assert_eq!(render("\\{x\\}", &c).0, "{x}");
    assert_eq!(render("{if not met}a{else}b{end}", &c).0, "b");
}

#[test]
fn block_mistakes_match_the_kit_lint() {
    assert_eq!(parse("{if a}b").1.len(), 1);
    assert!(parse("{if a}b{end}").1.is_empty());
    assert_eq!(parse("b{end}").1.len(), 1);
}

#[test]
fn dead_branches_are_found() {
    let found = |t: &str| dead_branches(&parse(t).0);
    assert!(found("{if true}a{else}b{end}").iter().any(|p| p.contains("can never run")));
    assert!(found("{if a}x{elif a}y{end}").iter().any(|p| p.contains("repeats")));
    assert!(found("{if a}x{elif b}y{else}z{end}").is_empty());
}

#[test]
fn unknown_names_are_reported_by_lint() {
    let problems = lint("{gold} and {mystery}", &|n: &str| n == "gold");
    assert!(problems.iter().any(|p| p.contains("mystery")));
    assert!(!problems.iter().any(|p| p.contains("gold")));
}

#[test]
fn highlight_covers_all_text() {
    let job = highlight("a {if x}b{end}", 12.0);
    assert_eq!(job.text, "a {if x}b{end}");
}

#[test]
fn line_numbers_point_at_the_json_line() {
    let file = "{\n \"list\": [\n  {\"text\": \"Hi {name}\"}\n ]\n}";
    assert_eq!(line_of(file, "Hi {name}"), 3);
}
