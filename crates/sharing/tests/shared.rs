//! Tests of people who share a project, on real repositories.

mod common;

use kiln_auth::github::GitHub;
use kiln_git::merge::{Merged, Side};
use kiln_git::rewrite::{Action, steps};
use kiln_project::people::Person;
use kiln_project::project::Project;
use kiln_sharing::shared::Shared;

use common::{alone, clone, team};

#[test]
fn work_on_different_layers_comes_together() {
    let (at, ben, ana) = team(|ben| ben.draw("a.kpaint", &[(1, 10), (2, 20)]));
    ana.assert_drawn("a.kpaint", &[(1, 10), (2, 20)]);
    ben.draw("a.kpaint", &[(1, 11), (2, 20), (3, 30)]);
    ben.commit("Of Ben");
    ben.shared().git().push().unwrap();
    // Ana adds a layer too, which gets the same number.
    ana.draw("a.kpaint", &[(1, 10), (2, 21), (3, 31)]);
    assert_eq!(ana.shared().git().pull(), Ok(Merged::CommitFirst(vec!["a.kpaint".into()])));
    ana.assert_drawn("a.kpaint", &[(1, 10), (2, 21), (3, 31)]);
    ana.commit("Of Ana");
    let pulled = ana.shared().git().pull().unwrap();
    let Merged::Done { commits, combined } = pulled else { panic!("{pulled:?}") };
    assert_eq!((commits[0].author.as_str(), combined), ("Ben", vec!["a.kpaint".into()]));
    ana.shared().git().push().unwrap();
    // Ben's new layer has another number now, and its own picture.
    let opened = kiln_documents::document::open(&ana.at("a.kpaint")).unwrap();
    assert_eq!(opened.missing, []);
    let layers = &opened.document.entries;
    assert_eq!(layers.bytes("layers.json"), Some(&br#"{"layers":[{"id":1},{"id":2},{"id":3},{"id":4}]}"#[..]));
    let colours = [1, 2, 3, 4].map(|id| layers.picture(&format!("layers/{id}.png")).unwrap().2[0]);
    assert_eq!(colours, [11, 21, 31, 30]);
    ben.shared().git().pull().unwrap();
    for mate in [&ben, &clone(at.path(), "Cleo")] {
        assert_eq!(kiln_documents::document::open(&mate.at("a.kpaint")).unwrap(), opened);
    }
}

#[test]
fn a_layer_that_both_painted_is_asked_about() {
    let (_at, ben, ana) = team(|ben| ben.draw("a.kpaint", &[(1, 10), (2, 20)]));
    ben.draw("a.kpaint", &[(1, 11), (2, 21)]);
    ben.commit("Of Ben");
    ben.shared().git().push().unwrap();
    ana.draw("a.kpaint", &[(1, 12), (2, 20)]);
    ana.commit("Of Ana");
    let shared = ana.shared();
    let git = shared.git();
    assert_eq!(git.pull(), Ok(Merged::Clashes(vec!["a.kpaint".into()])));
    ana.assert_drawn("a.kpaint", &[(1, 12), (2, 20)]);
    assert_eq!(git.clashes_in("a.kpaint").unwrap(), ["layers/1.png"]);
    // Giving up and pulling again works: the packs that the merge brought went away with it.
    git.cancel_merge().unwrap();
    assert_eq!(git.pull(), Ok(Merged::Clashes(vec!["a.kpaint".into()])));
    git.choose("a.kpaint", Side::Mine).unwrap();
    ana.assert_drawn("a.kpaint", &[(1, 12), (2, 21)]);
    git.cancel_merge().unwrap();
    git.pull().unwrap();
    git.choose("a.kpaint", Side::Theirs).unwrap();
    git.finish_merge("Both").unwrap();
    git.push().unwrap();
    ben.shared().git().pull().unwrap();
    ben.assert_drawn("a.kpaint", &[(1, 11), (2, 21)]);
}

#[test]
fn a_commit_from_a_terminal_does_not_lose_its_drawing() {
    let (at, ben, _ana) = team(|ben| ben.draw("a.kpaint", &[(1, 10)]));
    ben.terminal(&["switch", "-qc", "side"]);
    ben.draw("a.kpaint", &[(1, 11)]);
    // It leaves out the new pack.
    ben.terminal(&["commit", "-qam", "From a terminal"]);
    ben.shared().git().switch("main").unwrap();
    ben.draw("b.kpaint", &[(1, 12)]);
    ben.commit("From Kiln");
    ben.shared().git().switch("side").unwrap();
    ben.assert_drawn("a.kpaint", &[(1, 11)]);

    ben.draw("a.kpaint", &[(1, 13)]);
    ben.terminal(&["commit", "-qam", "From a terminal again"]);
    ben.draw("new.kpaint", &[(1, 14)]);
    ben.write("open.txt", "x");
    ben.terminal(&["add", "open.txt"]);
    ben.shared().git().push().unwrap();
    assert_eq!(ben.terminal(&["log", "-1", "--format=%an %s"]), "Ben Add the data of drawings\n");
    assert_eq!(ben.terminal(&["status", "--short"]), "A  open.txt\n?? new.kpaint\n", "only the data went along");
    let cleo = clone(at.path(), "Cleo");
    cleo.shared().git().switch("side").unwrap();
    cleo.assert_drawn("a.kpaint", &[(1, 13)]);
    // Nothing is lacking any more.
    let last = ben.terminal(&["rev-parse", "HEAD"]);
    ben.shared().git().push().unwrap();
    assert_eq!(ben.terminal(&["rev-parse", "HEAD"]), last);
}

#[test]
fn a_pack_that_a_terminal_committed_can_still_grow() {
    let (_at, ben, _ana) = team(|_| ());
    ben.draw("a.kpaint", &[(1, 10)]);
    ben.terminal(&["add", "-A"]);
    ben.terminal(&["commit", "-qm", "Everything"]);
    ben.draw("b.kpaint", &[(1, 11)]);
    ben.shared().git().new_branch("side").unwrap();
    ben.shared().git().go_back_to("main").unwrap();
    ben.assert_drawn("a.kpaint", &[(1, 10)]);
    // The new drawing was discarded, and its safety copy still has its data.
    let copy = kiln_base::files::files_in(&ben.at(".kiln/backups"), |_| false, |file| file.ends_with("b.kpaint")).remove(0);
    std::fs::copy(copy, ben.at("back.kpaint")).unwrap();
    ben.assert_drawn("back.kpaint", &[(1, 11)]);
}

#[test]
fn a_commit_that_is_left_out_leaves_its_data() {
    let (at, ben, _ana) = team(|_| ());
    ben.draw("a.kpaint", &[(1, 10)]);
    ben.commit("First drawing");
    ben.draw("b.kpaint", &[(1, 10)]);
    ben.commit("The same picture");
    let mut list = steps(&ben.project.folder, 2).unwrap();
    list[0].action = Action::Drop;
    ben.shared().git().rewrite(&list).unwrap();
    ben.shared().git().push().unwrap();
    let cleo = clone(at.path(), "Cleo");
    assert!(!cleo.at("a.kpaint").exists());
    cleo.assert_drawn("b.kpaint", &[(1, 10)]);
}

#[test]
fn stored_work_keeps_its_data() {
    let at = tempfile::tempdir().unwrap();
    let ben = alone(at.path());
    ben.draw("a.kpaint", &[(1, 10)]);
    ben.commit("Drawing");
    ben.draw("a.kpaint", &[(1, 11)]);
    ben.draw("new.kpaint", &[(1, 12)]);
    let shared = ben.shared();
    let git = shared.git();
    git.store("Later").unwrap();
    ben.assert_drawn("a.kpaint", &[(1, 10)]);
    for colour in [13, 14] {
        ben.draw("b.kpaint", &[(1, colour)]);
        ben.commit("Another one");
    }
    let id = git.stored().unwrap()[0].id.clone();
    assert_eq!(git.take_back(&id), Ok(vec![]));
    ben.assert_drawn("a.kpaint", &[(1, 11)]);
    ben.assert_drawn("new.kpaint", &[(1, 12)]);
}

#[test]
fn data_that_was_deleted_by_hand_comes_back_with_a_commit() {
    let (_at, ben, _ana) = team(|ben| ben.draw("a.kpaint", &[(1, 10)]));
    std::fs::remove_dir_all(ben.at("project-data")).unwrap();
    ben.write("a.txt", "1");
    ben.commit("Text");
    assert_eq!(ben.terminal(&["show", "--format=", "--name-only", "HEAD"]), "a.txt\n");
    ben.assert_drawn("a.kpaint", &[(1, 10)]);
}

#[test]
fn two_people_can_each_add_someone() {
    let named = |name: &str| {
        let mut person = Person::default();
        person.name = name.into();
        person
    };
    let (_at, ben, ana) = team(|ben| _ = ben.project.change_people(|people| _ = people.add(named("Ben"))).unwrap());
    for (mate, new) in [(&ben, "Dee"), (&ana, "Eli")] {
        mate.project.change_people(|people| _ = people.add(named(new))).unwrap();
        mate.commit(new);
    }
    ben.shared().git().push().unwrap();
    assert!(matches!(ana.shared().git().pull(), Ok(Merged::Done { .. })));
    let mut names: Vec<_> = ana.project.people().unwrap().0.into_iter().map(|person| person.name).collect();
    names.sort();
    assert_eq!(names, ["Ben", "Dee", "Eli"]);
}

#[test]
fn a_scene_that_clashes_never_gets_marks() {
    let scene = |x: u8, y: u8| format!("[gd_scene format=3]\n\n[node name=\"A\" type=\"Node2D\"]\nz_index = {x}\ny_sort = {y}\n");
    let (_at, ben, ana) = team(|ben| ben.write("a.tscn", &scene(1, 1)));
    ben.write("a.tscn", &scene(2, 2));
    ben.commit("Of Ben");
    ben.shared().git().push().unwrap();
    ana.write("a.tscn", &scene(3, 1));
    ana.commit("Of Ana");
    assert_eq!(ana.shared().git().pull(), Ok(Merged::Clashes(vec!["a.tscn".into()])));
    assert_eq!(ana.read("a.tscn"), scene(3, 1));
    ana.shared().git().choose("a.tscn", Side::Mine).unwrap();
    assert_eq!(ana.read("a.tscn"), scene(3, 2));
}

#[test]
fn commits_carry_the_name_of_the_user() {
    let at = tempfile::tempdir().unwrap();
    let mut ben = alone(at.path());
    ben.me.email = String::new();
    assert_eq!(ben.shared().git().author().unwrap(), ("Ben".into(), "git@x".into()));
    let shared = Shared { me: None, ..ben.shared() };
    assert_eq!(shared.git().author().unwrap(), ("Git".into(), "git@x".into()));
}

#[test]
fn a_project_is_not_published_when_it_cannot_be() {
    let at = tempfile::tempdir().unwrap();
    // Nobody answers there: GitHub must not even be asked.
    let nowhere = "http://127.0.0.1:1".to_string();
    let github = GitHub { client: String::new(), site: nowhere.clone(), api: nowhere, key: format!("test sharing {}", std::process::id()) };
    let ben = alone(at.path());
    let publish = |shared: &Shared| shared.publish(&github, "game", true).unwrap_err().to_string();
    assert!(publish(&ben.shared()).contains("sign-in"), "it gets as far as the login");
    let inner = Project::create(&ben.at("inner"), "Inner").unwrap();
    ben.commit("Inner");
    assert!(publish(&Shared { project: &inner, ..ben.shared() }).contains("larger repository"));
    ben.terminal(&["remote", "add", "origin", "nowhere"]);
    assert!(publish(&ben.shared()).contains("on a server already"));
}

#[test]
fn a_staged_drawing_keeps_its_data() {
    let at = tempfile::tempdir().unwrap();
    let ben = alone(at.path());
    ben.draw("a.kpaint", &[(1, 10)]);
    ben.terminal(&["add", "a.kpaint"]);
    ben.draw("a.kpaint", &[(1, 11)]);
    kiln_documents::in_git::before_commit(&ben.project).unwrap();
    // No safety copy may be what keeps it.
    ben.terminal(&["checkout", "--", "a.kpaint"]);
    ben.assert_drawn("a.kpaint", &[(1, 10)]);
}

#[test]
fn a_job_that_gives_up_keeps_the_data_of_stored_work() {
    let (_at, ben, _ana) = team(|ben| {
        ben.draw("a.kpaint", &[(1, 10), (2, 20)]);
        ben.write("a.txt", "1\n");
    });
    let shared = ben.shared();
    let git = shared.git();
    git.new_branch("side").unwrap();
    // The first commit can be put together, and the second one clashes.
    ben.draw("a.kpaint", &[(1, 11), (2, 20)]);
    ben.commit("Drawing");
    ben.write("a.txt", "side\n");
    ben.commit("Text");
    git.switch("main").unwrap();
    ben.draw("a.kpaint", &[(1, 10), (2, 21)]);
    ben.write("a.txt", "main\n");
    ben.commit("Main");
    git.switch("side").unwrap();
    ben.draw("stored.kpaint", &[(7, 70)]);
    git.store("Later").unwrap();
    let packs = || kiln_base::files::files_in(&ben.at("project-data"), |_| false, |_| true);
    let before = packs();

    assert!(git.rebase("main").is_err());
    assert_eq!(packs(), before);
    ben.write("a.txt", "again\n");
    ben.commit("Again");
    let mut list = steps(&ben.project.folder, 3).unwrap();
    list.swap(1, 2);
    assert!(git.rewrite(&list).is_err());
    assert_eq!(packs().len(), before.len());
    // A program of the user that refuses every commit.
    ben.write(".git/hooks/commit-msg", "#!/bin/sh\nexit 1\n");
    #[cfg(unix)]
    std::fs::set_permissions(ben.at(".git/hooks/commit-msg"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert!(git.revert("HEAD").is_err());
    assert!(!ben.at(".kiln/state/project/packs").exists());
    std::fs::remove_file(ben.at(".git/hooks/commit-msg")).unwrap();
    // git forgets commits that nothing leads to one day.
    ben.terminal(&["reflog", "expire", "--expire=now", "refs/heads/side", "HEAD"]);
    ben.terminal(&["gc", "-q", "--prune=now"]);
    let id = git.stored().unwrap()[0].id.clone();
    git.take_back(&id).unwrap();
    ben.assert_drawn("stored.kpaint", &[(7, 70)]);
}

#[test]
fn data_comes_back_from_a_commit_that_nothing_leads_to() {
    let at = tempfile::tempdir().unwrap();
    let ben = alone(at.path());
    ben.draw("a.kpaint", &[(1, 10)]);
    ben.commit("Drawing");
    ben.terminal(&["reset", "-q", "--hard", "HEAD~1"]);
    ben.terminal(&["checkout", "HEAD@{1}", "--", "a.kpaint"]);
    ben.commit("The drawing again");
    ben.assert_drawn("a.kpaint", &[(1, 10)]);
}
