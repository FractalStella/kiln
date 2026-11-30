use super::*;
#[test]
fn a_project_can_keep_its_own_team_and_give_it_back_later() {
    let project = std::env::temp_dir().join(format!("kiln-own-team-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(&project).unwrap();
    assert_eq!(file_for(Some(&project)), shared_file(), "off by default");
    set_own(&project, true).unwrap();
    assert_eq!(file_for(Some(&project)), Some(own_file(&project)));
    write(&own_file(&project), &Team { members: vec![Member { name: "Only here".into(), ..Default::default() }], me: String::new() })
        .unwrap();
    set_own(&project, false).unwrap();
    assert_eq!(file_for(Some(&project)), shared_file());
    assert!(!own_file(&project).exists());
    set_own(&project, true).unwrap();
    assert_eq!(read(Some(&own_file(&project))).members[0].name, "Only here", "turning it back on brings the same people");
    let _ = std::fs::remove_dir_all(project);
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
