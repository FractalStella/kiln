use super::*;
#[test]
fn each_project_keeps_its_own_people_and_recognises_you() {
    let project = std::env::temp_dir().join(format!("kiln-own-team-{}", std::process::id()));
    assert_eq!(file_for(Some(&project)), Some(own_file(&project)));
    let mut team = Team::default();
    team.add(Member { name: "Rae".into(), github: "@raeito".into(), ..Default::default() });
    team.recognise(Some(Member { name: "Rae Ito".into(), github: "raeito".into(), email: "rae@example.com".into(), ..Default::default() }));
    assert_eq!((team.members.len(), team.me.as_str()), (1, "Rae"));
    assert_eq!(team.members[0].email, "rae@example.com");
}
#[test]
fn people_are_found_by_name_mail_or_handle() {
    let t = Team {
        members: vec![
            Member { name: "Rae Ito".into(), email: "rae@example.com".into(), github: "@raeito".into(), ..Default::default() },
            Member::default(),
        ],
        me: String::new(),
    };
    let mine = Team { me: "Rae Ito".into(), ..t.clone() };
    assert!(mine.mine().is_some() && t.mine().is_none());
    for text in ["rae ito", "RAE@example.com", "raeito", "@RaeIto"] {
        assert_eq!(t.who(text).map(|m| m.name.as_str()), Some("Rae Ito"), "{text}");
    }
    assert!(t.who("").is_none() && t.who("dee").is_none());
    assert_eq!(t.names(), ["Rae Ito"]);
}
#[test]
fn a_damaged_list_of_people_is_not_saved_over() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("team.json");
    assert!(check(&file).is_ok());
    for (text, fine) in [("", true), ("{\"members\":[]}", true), ("{\"members\":[", false)] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(check(&file).is_ok(), fine, "{text}");
    }
}
#[test]
fn a_person_goes_to_the_team_of_a_project_that_is_not_open() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path();
    let dee = || Member { name: "dee".into(), github: "@dee".into(), ..Default::default() };
    add_to(project, dee()).unwrap();
    assert!(!own_file(project).exists(), "a folder that is no Kiln project stays as it is");
    std::fs::write(project.join(crate::workspace::MARK), "{}").unwrap();
    add_to(project, dee()).unwrap();
    add_to(project, dee()).unwrap();
    assert_eq!(read(Some(&own_file(project))).names(), ["dee"]);
    std::fs::write(own_file(project), "{\"members\":[").unwrap();
    assert!(add_to(project, dee()).is_err());
}
