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
