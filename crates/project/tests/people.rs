//! Tests of the people in a project.

use std::fs;

use kiln_project::people::{FILE, People, Person, me, set_me};
use kiln_project::project::{Error, Project};

fn person(name: &str, email: &str, github: &str) -> Person {
    let mut person = Person::default();
    (person.name, person.email, person.github) = (name.into(), email.into(), github.into());
    person
}

#[test]
fn someone_is_found_by_name_mail_or_github() {
    let people = People(vec![Person::default(), person("Rae Ito", "rae@example.com", "@raeito")]);
    for text in ["rae ito", " RAE@example.com", "raeito", "@RaeIto"] {
        assert_eq!(people.who(text).map(|person| person.name.as_str()), Some("Rae Ito"), "{text}");
    }
    assert!(people.who("").is_none() && people.who("@").is_none() && people.who("dee").is_none());
}

#[test]
fn adding_someone_who_is_there_fills_in_what_is_missing() {
    let mut people = People::default();
    assert_eq!(people.add(person("Rae", "", "@raeito")), 0);
    assert_eq!(people.add(person("Dee", "", "")), 1);
    assert_eq!(people.add(person("Rae Ito", "rae@example.com", "raeito")), 0);
    let rae = &people.0[0];
    assert_eq!((rae.name.as_str(), rae.email.as_str(), rae.github.as_str()), ("Rae", "rae@example.com", "@raeito"));
    assert_ne!(rae.colour, people.0[1].colour);
    // Two people with one name.
    people.add(person("Sam", "a@x", ""));
    assert_eq!((people.add(person("Sam", "b@x", "")), people.add(person("sam", "", "sam"))), (3, 2));
}

#[test]
fn commits_carry_the_best_address_there_is() {
    let author = |email: &str, github: &str, from_git: Option<&str>| person(" Rae ", email, github).author(from_git).map(|author| author.1);
    assert_eq!(author("a@x", "rae", Some("b@x")).as_deref(), Some("a@x"));
    assert_eq!(author("", "rae", Some("b@x")).as_deref(), Some("b@x"));
    assert_eq!(author("", "@Rae", Some(" ")).as_deref(), Some("rae@users.noreply.github.com"));
    assert_eq!(author("", "", None), None);
    assert_eq!(person(" Rae ", "a@x", "").author(None).unwrap().0, "Rae");
    assert_eq!(person(" ", "a@x", "").author(None), None);
}

#[test]
fn the_list_has_one_person_on_each_line() {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    assert_eq!(project.people().unwrap(), People::default());
    project.change_people(|_| ()).unwrap();
    assert!(!project.folder.join(FILE).exists());
    let people = project.change_people(|people| ["Rae", "Dee"].iter().for_each(|name| _ = people.add(person(name, "", "")))).unwrap();
    assert_eq!(project.people().unwrap(), people);
    let text = fs::read_to_string(project.folder.join(FILE)).unwrap();
    assert!(text.lines().count() == 2 && text.lines().all(|line| line.starts_with('{') && line.ends_with('}')), "{text}");
    assert_eq!(fs::read_to_string(project.folder.join(".gitattributes")).unwrap(), "/people.jsonl merge=union\n");
    project.change_people(|people| people.0.truncate(1)).unwrap();
    assert_eq!(project.people().unwrap().0.len(), 1);

    // What git leaves when two teammates changed the same person, and what a newer Kiln wrote.
    let twice = "{\"name\": \"Rae\", \"role\": \"Art\", \"newer\": 1}\n\n{\"name\": \"rae\", \"email\": \"rae@x\", \"role\": \"Music\"}\n";
    fs::write(project.folder.join(FILE), twice).unwrap();
    let people = project.change_people(|people| people.0[0].notes = "x".into()).unwrap();
    assert_eq!((people.0.len(), people.0[0].role.as_str(), people.0[0].email.as_str()), (1, "Art", "rae@x"));
    assert!(fs::read_to_string(project.folder.join(FILE)).unwrap().contains("\"newer\":1"));
}

#[test]
fn a_damaged_list_is_never_saved_over() {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    fs::write(project.folder.join(FILE), "{\"name\":").unwrap();
    let why = project.change_people(|people| _ = people.add(person("Rae", "", ""))).unwrap_err();
    assert!(matches!(why, Error::Damaged(..)), "{why}");
    assert_eq!(fs::read_to_string(project.folder.join(FILE)).unwrap(), "{\"name\":");
}

#[test]
fn who_the_user_is_stays_on_this_computer() {
    let at = tempfile::tempdir().unwrap();
    let settings = at.path().join("settings");
    assert_eq!(me(&settings), Ok(None));
    set_me(&settings, None).unwrap();
    let rae = person("Rae", "rae@x", "");
    set_me(&settings, Some(&rae)).unwrap();
    assert_eq!(me(&settings), Ok(Some(rae)));
    set_me(&settings, None).unwrap();
    assert_eq!(me(&settings), Ok(None));
    fs::write(settings.join("me.json"), "{").unwrap();
    assert!(me(&settings).is_err());
}
