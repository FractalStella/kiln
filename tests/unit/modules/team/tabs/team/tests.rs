use super::docks::{ACCESS, PERSON, WHO, default_tree, home};
use super::free::{busy, free_runs, is_free, per_block};
use super::table::columns;
use super::*;
use crate::ui::avatar::initials;
use crate::ui::dock::tree::{Drop, Node, Tree};

fn someone(name: &str) -> Member {
    Member { name: name.into(), ..Default::default() }
}

fn tab(names: &[&str]) -> TeamTab {
    let mut t = TeamTab::of(Team { members: names.iter().map(|n| someone(n)).collect(), me: String::new() });
    t.earlier.clear();
    t
}

/// A project on GitHub.
fn git() -> crate::overview::Git {
    crate::overview::Git { remote: "git@github.com:harbour-game/harbour.git".into(), ..Default::default() }
}

#[test]
fn a_new_person_is_in_the_list_only_once_something_is_typed() {
    let mut t = tab(&["Ada Quill"]);
    t.add_person();
    t.keep_typed_draft();
    assert_eq!(t.team.members.len(), 1, "a blank person is not saved");
    t.choose(0);
    assert!(t.draft.is_none() && t.team.members.len() == 1, "and is dropped when another is picked");
    t.add_person();
    t.draft.as_mut().unwrap().name = "Bo Reed".into();
    t.keep_typed_draft();
    assert!(t.draft.is_none() && t.team.members.len() == 2 && t.sel == 1);
    t.add_person();
    t.draft.as_mut().unwrap().role = "Sound".into();
    t.choose(0);
    assert_eq!(t.team.members.len(), 3, "something typed is kept");
    t.add_person();
    t.draft.as_mut().unwrap().email = "cy@harbour.example".into();
    t.keep_typed_draft();
    assert!(t.draft.is_none() && t.team.members.len() == 4 && t.sel == 3, "also before there is a name");
}

#[test]
fn an_empty_list_has_no_panels() {
    let mut t = tab(&[]);
    assert!(!t.relevant(PERSON) && !t.relevant(ACCESS));
    t.add_person();
    assert!(t.relevant(PERSON));
    t.work.data.git = Some(git());
    assert_eq!(t.slug().as_deref(), Some("harbour-game/harbour"));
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
    assert_eq!(tree.edge(Side::Bottom).unwrap().names(), [WHO, ACCESS]);
}

#[test]
fn a_saved_layout_without_who_is_free_gets_it_beside_the_access_list() {
    let mut old = Tree::default();
    old.set_edge(Side::Right, Node::tabs(&[PERSON]), 300.0);
    old.set_edge(Side::Bottom, Node::tabs(&[ACCESS]), 200.0);
    let to = home(&old, WHO);
    assert_eq!(to, Drop::beside(ACCESS, Side::Left));
    old.move_panel(WHO, to, 200.0);
    assert_eq!(old.edge(Side::Bottom).unwrap().names(), [WHO, ACCESS]);
}

#[test]
fn columns_fill_the_row_and_a_narrow_one_drops_a_column() {
    for (w, dated, n) in [(1200.0, true, 5), (480.0, true, 4), (1200.0, false, 4), (480.0, false, 3)] {
        let c = columns(w, dated);
        assert_eq!(c.len(), n);
        for pair in c.windows(2) {
            assert!((pair[0].0 + pair[0].1 - pair[1].0).abs() < 0.01);
        }
        assert!((c[n - 1].0 + c[n - 1].1 - w).abs() < 0.01);
    }
}

#[test]
fn a_day_with_a_dated_card_is_not_free() {
    let card = |start: &str, due: &str| crate::overview::Task { start: start.into(), due: due.into(), ..Default::default() };
    let cards = [card("2026-12-22", "2026-12-23"), card("", "2026-12-26"), card("", "")];
    let taken = busy(&cards.iter().collect::<Vec<_>>());
    let monday = crate::util::time::days("2026-12-21").unwrap();
    assert!(is_free(&taken, monday) && !is_free(&taken, monday + 1) && !is_free(&taken, monday + 5));
    assert_eq!(free_runs(&taken, monday, 7), [(0, 1), (3, 5), (6, 7)]);
    assert_eq!(per_block(600.0), 14);
    assert_eq!(per_block(300.0), 7);
}

#[test]
fn the_search_finds_by_name_role_and_address() {
    let mut t = tab(&["Ada Quill"]);
    t.team.members[0].role = "Sound".into();
    for (typed, shown) in [("", true), (" ada ", true), ("sou", true), ("bo", false)] {
        t.find = typed.into();
        assert_eq!(t.found(&t.team.members[0]), shown, "{typed}");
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
    t.follow_rename(true, String::new());
    t.follow_rename(false, "A".into());
    t.follow_rename(true, "Ada Q".into());
    assert_eq!(t.team.me, "Ada Q");
    t.follow_rename(true, String::new());
    t.choose(1);
    t.follow_rename(false, "Bo R".into());
    assert_eq!(t.team.me, "Ada Q", "somebody else's new name is not yours");
}

#[test]
fn you_stay_the_same_person_while_somebody_gets_your_name() {
    let mut t = tab(&["Alan", "Al"]);
    t.team.me = "Al".into();
    t.you = t.me_at();
    assert_eq!(t.you, Some(1));
    // Typing "Alan" anew passes through your name.
    t.team.members[0].name = "Al".into();
    assert_eq!(t.me_at(), Some(1));
    t.sel = 0;
    t.follow_rename(false, "Al".into());
    assert_eq!(t.myself().map(|m| m.name.as_str()), Some("Al"));
    assert_eq!(t.me_at(), Some(1));
}

#[test]
fn a_list_that_cannot_be_read_is_told_apart_from_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("team.json");
    assert_eq!(unreadable(&file), None, "there is none yet");
    std::fs::write(&file, "{ \"members\": [").unwrap();
    assert!(unreadable(&file).is_some());
    for fine in ["", "{}"] {
        std::fs::write(&file, fine).unwrap();
        assert_eq!(unreadable(&file), None, "{fine}");
    }
}

#[test]
fn only_cards_count_and_a_late_one_says_so() {
    let today = crate::util::time::ymd(super::free::today());
    let mut t = crate::overview::Task { who: "Ada".into(), ..Default::default() };
    assert_eq!(super::person::late(&t), None);
    t.due = today;
    assert_eq!(super::person::late(&t), None, "its last day is not over");
    t.due = crate::util::time::ymd(super::free::today() - 1);
    assert_eq!(super::person::late(&t).as_deref(), Some("1 day late"));
    let todo = crate::overview::Task { line: 12, ..t.clone() };
    let data = crate::overview::Data { tasks: vec![t, todo], ..Default::default() };
    assert_eq!(super::person::cards_of(&data, &someone("Ada")).len(), 1);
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
    t.work.data.folder = "harbour".into();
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
        ..git()
    });
    let list = vec![t.team.members[0].clone(), t.team.members[1].clone(), person("Eli Stone", "", 4)];
    t.access = Some(remote::People { list, only_committed: false });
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
