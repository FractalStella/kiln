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
                T::Objs(sub) | T::Obj(sub) | T::ObjMap(_, sub) => check(sub),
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

#[test]
fn a_picture_moment_keeps_its_first_picture_as_its_path() {
    let mut moment = json!({"kind": "image", "path": "res://a.png"});
    assert_eq!(pages_of(&moment), ["res://a.png"]);
    set_pages(&mut moment, &["res://b.png".to_string(), "res://a.png".to_string()]);
    assert_eq!(moment, json!({"kind": "image", "path": "res://b.png", "pages": ["res://b.png", "res://a.png"]}));
    set_pages(&mut moment, &[]);
    assert_eq!(moment, json!({"kind": "image", "path": ""}));
}

#[test]
fn a_comma_can_be_typed_between_names() {
    let ctx = egui::Context::default();
    let id = egui::Id::unique("names");
    let mut data = json!({});
    let mut frame = |events: Vec<egui::Event>| {
        crate::theme::run_headless(&ctx, egui::RawInput { events, ..Default::default() }, |ui| {
            names_field(ui, id, &mut data, "tags", 200.0, "weapon, rare");
        });
    };
    frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(id.with("edit")));
    frame(vec![]);
    for key in ["a", ",", " ", "b"] {
        frame(vec![egui::Event::Text(key.into())]);
    }
    assert_eq!(data["tags"], json!(["a", "b"]));
}

#[test]
fn a_field_of_the_games_own_is_shown_and_can_be_changed() {
    let ctx = egui::Context::default();
    let fields = [Fl { key: "path", label: "Picture", ty: T::Path }];
    let mut data = json!({"path": "res://a.png", "steam": "b"});
    let mut id = None;
    let mut frame = |events: Vec<egui::Event>| {
        crate::theme::run_headless(&ctx, egui::RawInput { events, ..Default::default() }, |ui| {
            id = Some(ui.scope_id().with(("unknown", "steam")));
            unknown_fields(ui, &mut data, &fields, &[]);
        });
        id.unwrap()
    };
    let field = frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(field.with("edit")));
    frame(vec![]);
    frame(vec![egui::Event::Text("c".into())]);
    assert_eq!(data["path"], json!("res://a.png"));
    assert!(data["steam"].as_str().is_some_and(|text| text.contains('c')), "{data}");
}
