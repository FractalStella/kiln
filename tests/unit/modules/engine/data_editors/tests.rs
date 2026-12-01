use super::*;

fn doc(id: &str) -> &'static Doc {
    DOCS.iter().find(|d| d.id == id).unwrap()
}

#[test]
fn number_parsing_keeps_whole_numbers_whole_and_rejects_text() {
    assert_eq!(number("12", true), Ok(Some(json!(12))));
    assert_eq!(number("", true), Ok(None));
    assert!(number("1.5", true).is_err());
    assert_eq!(number("0.5", false), Ok(Some(json!(0.5))));
    assert!(number("abc", false).is_err());
}

#[test]
fn duplicate_and_missing_ids_are_reported() {
    let data = json!([{"id": "a"}, {"id": "a"}, {"name": "x"}]);
    let list = problems(doc("items"), &data, Path::new("/nonexistent"));
    assert!(list.iter().any(|l| l.contains("used twice")));
    assert!(list.iter().any(|l| l.contains("no id")));
}

#[test]
fn battle_references_are_checked() {
    let data = json!({
        "actors": {"hero": {"skills": ["fire", "nope"]}},
        "skills": {"fire": {}},
        "enemies": {"slime": {"actions": [{"skill": "attack"}, {"skill": "ghost"}]}},
        "troops": {"t": {"enemies": ["slime", "bat"]}}
    });
    let list = problems(doc("battle"), &data, Path::new("/nonexistent"));
    assert!(list.iter().any(|l| l.contains("'nope'")));
    assert!(list.iter().any(|l| l.contains("'ghost'")));
    assert!(list.iter().any(|l| l.contains("'bat'")));
    assert!(!list.iter().any(|l| l.contains("skill 'fire'") || l.contains("skill 'attack'") || l.contains("enemy 'slime'")));
}

#[test]
fn every_schema_field_key_is_unique_within_its_form() {
    fn check(fields: &[Fl]) {
        let mut seen = std::collections::HashSet::new();
        for f in fields {
            assert!(seen.insert(f.key), "duplicate field {}", f.key);
            match f.ty {
                T::Objs(sub) | T::Obj(sub) | T::ListMap(sub) | T::ObjMap(_, sub) => check(sub),
                _ => {}
            }
        }
    }
    for d in DOCS {
        for (_, _, shape) in d.sections {
            match shape {
                Shape::List(f) | Shape::Keyed(f) | Shape::Single(f) => check(f),
            }
        }
    }
}
