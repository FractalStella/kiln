use super::docks::{ACCESS, PERSON, default_tree};
use super::table::columns;
use super::*;
use crate::ui::avatar::initials;

fn someone(name: &str) -> Member {
    Member { name: name.into(), ..Default::default() }
}

fn tab(names: &[&str]) -> TeamTab {
    let mut t = TeamTab::of(Team { members: names.iter().map(|n| someone(n)).collect(), me: String::new() });
    t.earlier.clear();
    t.slug.1 = None;
    t
}

#[test]
fn a_new_person_is_in_the_list_only_once_something_is_typed() {
    let mut t = tab(&["Ada Quill"]);
    t.add_person();
    t.keep_named_draft();
    assert_eq!(t.team.members.len(), 1, "a blank person is not saved");
    t.choose(0);
    assert!(t.draft.is_none() && t.team.members.len() == 1, "and is dropped when another is picked");
    t.add_person();
    t.draft.as_mut().unwrap().name = "Bo Reed".into();
    t.keep_named_draft();
    assert!(t.draft.is_none() && t.team.members.len() == 2 && t.sel == 1);
    t.add_person();
    t.draft.as_mut().unwrap().role = "Sound".into();
    t.choose(0);
    assert_eq!(t.team.members.len(), 3, "something typed is kept");
}

#[test]
fn an_empty_list_has_no_panels() {
    let mut t = tab(&[]);
    assert!(!t.relevant(PERSON) && !t.relevant(ACCESS));
    t.add_person();
    assert!(t.relevant(PERSON));
    t.slug.1 = Some("harbour-game/harbour".into());
    assert!(t.relevant(ACCESS));
}

#[test]
fn people_saved_before_are_offered_until_they_are_in_the_team() {
    let mut t = tab(&["Ada Quill"]);
    t.earlier = vec![someone("ada quill"), someone("Cy Marsh")];
    assert_eq!(t.not_brought().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Cy Marsh"]);
    assert!(t.relevant(ACCESS));
}

#[test]
fn the_person_stands_at_the_right_and_access_below() {
    let tree = default_tree();
    assert_eq!(tree.edge(Side::Right).unwrap().names(), [PERSON]);
    assert_eq!(tree.edge(Side::Bottom).unwrap().names(), [ACCESS]);
}

#[test]
fn columns_fill_the_row_and_a_narrow_one_drops_a_column() {
    for (w, n) in [(1200.0, 4), (480.0, 3)] {
        let c = columns(w);
        assert_eq!(c.len(), n);
        for pair in c.windows(2) {
            assert!((pair[0].0 + pair[0].1 - pair[1].0).abs() < 0.01);
        }
        assert!((c[n - 1].0 + c[n - 1].1 - w).abs() < 0.01);
    }
}

#[test]
fn names_and_counts_read_well() {
    assert_eq!(initials("ada quill reed"), "AQ");
    assert_eq!(initials(""), "");
    assert_eq!(head_count(1), "1 person");
    assert_eq!(head_count(0), "0 people");
}

#[test]
fn emptying_your_own_name_and_typing_a_new_one_keeps_you_marked() {
    let mut t = tab(&["Ada", "Bo"]);
    t.team.me = "Ada".into();
    t.follow_rename("Ada", String::new());
    t.follow_rename("", "A".into());
    t.follow_rename("A", "Ada Q".into());
    assert_eq!(t.team.me, "Ada Q");
    t.follow_rename("Ada Q", String::new());
    t.choose(1);
    t.follow_rename("", "Bo R".into());
    assert_eq!(t.team.me, "Ada Q", "somebody else's new name is not yours");
}

/// Four made-up people with work in a project.
fn sample() -> TeamTab {
    let person = |name: &str, role: &str, colour: usize| Member {
        role: role.into(),
        email: format!("{}@harbour.example", name.split(' ').next().unwrap_or(name).to_lowercase()),
        github: name.to_lowercase().replace(' ', "-"),
        colour: team::COLOURS[colour % team::COLOURS.len()],
        ..someone(name)
    };
    let mut t = tab(&[]);
    t.team.members = vec![
        person("Ada Quill", "Art", 0),
        person("Bo Reed", "Code", 1),
        person("Cleo Marsh", "Sound", 2),
        person("Dov Hale", "Levels", 3),
    ];
    t.team.me = "Ada Quill".into();
    t.team.members[0].notes = "Props and key art. Away until Monday".into();
    let now = crate::util::time::unix_now();
    let task = |title: &str, who: &str, state: u8, due: &str| crate::overview::Task {
        title: title.into(),
        who: who.into(),
        state,
        due: due.into(),
        column: "Doing".into(),
        ..Default::default()
    };
    let commit = |summary: &str, who: &str, hours: i64| crate::overview::Commit {
        summary: summary.into(),
        who: who.into(),
        at: now - hours * 3600,
        ..Default::default()
    };
    t.work.folder = Some("harbour".into());
    t.work.data.tasks = vec![
        task("Generator model and textures", "Ada Quill", 2, "2027-01-08"),
        task("Key art for the store page", "Ada Quill", 1, ""),
        task("Refuel the generator", "Bo Reed", 2, ""),
        task("Foreman radio lines, first take", "Cleo Marsh", 1, ""),
    ];
    t.work.data.git = Some(crate::overview::Git {
        commits: vec![
            commit("Rust and dirt on the generator", "Ada Quill", 2),
            commit("Refuel: pour, start and stop", "Bo Reed", 26),
            commit("Generator door is its own part", "Ada Quill", 30),
        ],
        ..Default::default()
    });
    t.slug.1 = Some("harbour-game/harbour".into());
    t.access = Some(vec![t.team.members[0].clone(), t.team.members[1].clone(), person("Eli Stone", "", 4)]);
    t
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_team() {
    crate::test_support::shots::window("team", |_, _| {
        let mut t = sample();
        move |ui, _, _| t.page(ui)
    });
}
