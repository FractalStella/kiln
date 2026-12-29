//! Tests of the server, of branches, and of changing old commits. A folder stands in for the server.

mod common;

use std::path::{Path, PathBuf};

use kiln_git::branches::{branches, on_server};
use kiln_git::graph::graph;
use kiln_git::merge::Merged;
use kiln_git::nested::{ASIDE, Choice, histories, settle, submodules};
use kiln_git::rewrite::{Action, steps};
use kiln_git::run::Git;
use tempfile::TempDir;

use common::{Words, git, place, read, said, save, start, state, subjects, write};

/// Two people with the same project, and the server between them.
fn team(files: &[(&str, &str)]) -> (TempDir, [PathBuf; 2]) {
    let (folder, at) = place();
    let (server, ben, ana) = (at.join("server"), at.join("ben"), at.join("ana"));
    Git::new(["init", "-q", "--bare", "--"]).args([&server]).bytes().unwrap();
    std::fs::create_dir(&ben).unwrap();
    kiln_git::folder::track(&ben).unwrap();
    save(&ben, files, "First");
    let words = Words::default();
    words.repo(&ben).publish(server.to_str().unwrap()).unwrap();
    Git::new(["clone", "-q"]).args([&server, &ana]).bytes().unwrap();
    (folder, [ben, ana])
}

#[test]
fn work_goes_from_one_to_the_other() {
    let (_folder, [ben, ana]) = team(&[("a.txt", "1\n2\n3\n4\n5\n"), ("w.list", "a\n"), (".gitattributes", "*.list merge=kiln\n")]);
    let words = Words::default();
    let (at_ben, at_ana) = (words.repo(&ben), words.repo(&ana));
    assert_eq!(at_ana.pull(), Ok(Merged::UpToDate));
    save(&ben, &[("a.txt", "one\n2\n3\n4\n5\n"), ("w.list", "a\nben\n")], "Of Ben");
    at_ben.push().unwrap();
    write(ana.join("a.txt"), "open\n");
    assert_eq!(at_ana.pull(), Ok(Merged::CommitFirst(vec!["a.txt".into()])));
    save(&ana, &[("a.txt", "1\n2\n3\n4\nfive\n"), ("w.list", "a\nana\n")], "Of Ana");
    assert_eq!(said(at_ana.push()), "Your team pushed first. Pull, then push again");
    let Merged::Done { commits, combined } = at_ana.pull().unwrap() else { panic!() };
    assert_eq!((commits[0].subject.as_str(), combined), ("Of Ben", vec!["w.list".into()]));
    assert_eq!([read(&ana, "a.txt"), read(&ana, "w.list")], ["one\n2\n3\n4\nfive\n", "a\nana\nben\n"]);
    at_ana.push().unwrap();
    let Merged::Done { commits, .. } = at_ben.pull().unwrap() else { panic!() };
    assert_eq!((commits.len(), read(&ben, "w.list")), (2, "a\nana\nben\n".into()));

    at_ben.amend(&[], "Changed after the push").unwrap();
    assert!(said(at_ben.push()).contains("pushed before were changed here"));
}

#[test]
fn a_project_without_a_server_or_a_branch_says_so() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1")]);
    let repo = words.repo(&at);
    assert!(!said(repo.publish("--mirror=push")).contains("usage"), "an address is never an option");
    git(&at, &["remote", "remove", "origin"]);
    assert_eq!(said(repo.pull()), "This project is not on a server yet");
    git(&at, &["switch", "-q", "--detach"]);
    git(&at, &["remote", "add", "origin", "nowhere"]);
    assert_eq!(said(repo.push()), "Switch to a branch first");
}

#[test]
fn a_folder_of_a_larger_repository_pulls_only_without_a_merge() {
    let (_folder, [ben, ana]) = team(&[("game/a.txt", "1"), ("b.txt", "1")]);
    let words = Words::default();
    let game = ana.join("game");
    save(&ben, &[("game/a.txt", "2"), ("b.txt", "2")], "Second");
    words.repo(&ben).push().unwrap();
    assert!(matches!(words.repo(&game).pull(), Ok(Merged::Done { .. })));
    assert_eq!([read(&ana, "game/a.txt"), read(&ana, "b.txt")], ["2", "2"]);
    save(&ben, &[("b.txt", "3")], "Third");
    words.repo(&ben).push().unwrap();
    save(&ana, &[("game/a.txt", "3")], "Of Ana");
    assert!(said(words.repo(&game).pull()).contains("only one folder of it"));
    assert_eq!(state(&ana), "");
}

#[test]
fn branches_are_made_renamed_and_found_on_the_server() {
    let (_folder, [ben, ana]) = team(&[("a.txt", "1")]);
    let words = Words::default();
    let (at_ben, at_ana) = (words.repo(&ben), words.repo(&ana));
    at_ben.new_branch("art/new").unwrap();
    save(&ben, &[("b.txt", "1")], "Art");
    at_ben.push().unwrap();
    at_ana.fetch().unwrap();
    assert_eq!((branches(&ana).unwrap(), on_server(&ana).unwrap()), (vec!["main".into()], vec!["art/new".into()]));
    at_ana.switch("art/new").unwrap();
    assert_eq!(read(&ana, "b.txt"), "1");
    at_ana.rename_branch("art/new", "art/old").unwrap();
    assert!(said(at_ana.delete_branch("art/old")).contains("another branch"));
    at_ana.switch("main").unwrap();
    at_ana.delete_branch("art/old").unwrap();
    assert_eq!(branches(&ana).unwrap(), ["main"]);
}

#[test]
fn a_rebase_puts_files_together_or_changes_nothing() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1\n"), ("w.list", "a\n"), (".gitattributes", "*.list merge=kiln\n")]);
    let repo = words.repo(&at);
    repo.new_branch("other").unwrap();
    save(&at, &[("w.list", "a\nother\n")], "One");
    save(&at, &[("w.list", "a\nother\nmore\n")], "Two");
    repo.switch("main").unwrap();
    save(&at, &[("w.list", "a\nmain\n")], "Main");
    repo.switch("other").unwrap();
    assert_eq!(repo.rebase("main"), Ok(2));
    assert_eq!(
        (subjects(&at), read(&at, "w.list")),
        (["Two", "One", "Main", "First"].map(String::from).into(), "a\nmain\nother\nmore\n".into())
    );
    assert_eq!(git(&at, &["log", "-1", "--format=%an|%cn"]), "Ana|Ben\n");

    save(&at, &[("a.txt", "other\n")], "Clash");
    let before = git(&at, &["rev-parse", "HEAD"]);
    git(&at, &["switch", "-q", "main"]);
    save(&at, &[("a.txt", "main\n")], "Clash too");
    git(&at, &["switch", "-q", "other"]);
    assert!(said(repo.rebase("main")).contains("nothing was changed"));
    assert_eq!((git(&at, &["rev-parse", "HEAD"]), state(&at)), (before, String::new()));
    repo.ready().unwrap();
}

#[test]
fn old_commits_are_moved_renamed_joined_and_dropped() {
    let words = Words::default();
    let (_place, at) = start(&[("base", "0")]);
    for name in ["a", "b", "c", "d"] {
        save(&at, &[(name, name)], &format!("Add {name}\n\nWhy {name}"));
    }
    let repo = words.repo(&at);
    assert_eq!(steps(&at, 20).unwrap().len(), 4, "the first commit stays");
    let mut list = steps(&at, 4).unwrap();
    list.swap(0, 1);
    list[1].action = Action::Rename;
    list[1].message = "Better a".into();
    list[2].action = Action::Join;
    list[3].action = Action::Drop;
    repo.rewrite(&list).unwrap();
    let messages: Vec<_> = steps(&at, 20).unwrap().into_iter().map(|step| step.message).collect();
    assert_eq!(messages, ["Add b\n\nWhy b", "Better a\n\nAdd c\n\nWhy c"]);
    assert_eq!((["a", "b", "c", "d"].map(|name| at.join(name).exists()), state(&at)), ([true, true, true, false], String::new()));
    assert_eq!(git(&at, &["log", "-1", "--format=%an|%cn"]), "Ana|Ben\n");
    assert!(said(repo.rewrite(&list)).contains("changed since"));
}

#[test]
fn a_new_order_that_clashes_changes_nothing() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1\n")]);
    save(&at, &[("a.txt", "2\n")], "Two");
    save(&at, &[("a.txt", "3\n")], "Three");
    let repo = words.repo(&at);
    let before = git(&at, &["rev-parse", "HEAD"]);
    let mut list = steps(&at, 2).unwrap();
    list.swap(0, 1);
    assert!(said(repo.rewrite(&list)).contains("“Three” clashes"));
    let mut list = steps(&at, 2).unwrap();
    list[0].action = Action::Join;
    assert!(said(repo.rewrite(&list)).contains("no commit before"));
    assert_eq!(
        (git(&at, &["rev-parse", "HEAD"]), kiln_git::folder::branch(&at).as_deref(), state(&at)),
        (before, Some("main"), String::new())
    );
    repo.ready().unwrap();
}

#[test]
fn the_graph_has_a_line_for_each_branch() {
    let (_place, at) = start(&[("a", "1"), ("sub/b", "1")]);
    git(&at, &["switch", "-qc", "side"]);
    save(&at, &[("sub/b", "2")], "Side");
    git(&at, &["switch", "-q", "main"]);
    save(&at, &[("a", "2")], "Main");
    git(&at, &["merge", "-q", "--no-ff", "-m", "Both", "side"]);
    git(&at, &["tag", "-a", "-m", "x", "v1"]);
    let rows = graph(&at, 10).unwrap();
    assert_eq!((rows.len(), rows[0].names.clone(), rows[0].column), (4, vec!["main".to_string(), "v1".into()], 0));
    assert_eq!((rows[0].parents.clone(), rows[0].above.len(), rows[0].below.clone()), (vec![0, 1], 0, vec![0, 1]));
    let last = &rows[3];
    assert_eq!(
        (last.commit.subject.as_str(), last.above.clone(), last.joining.clone(), last.below.len()),
        ("First", vec![0, 1], vec![1], 0)
    );
    let inside: Vec<_> = graph(&at.join("sub"), 10).unwrap().into_iter().map(|row| row.commit.subject).collect();
    assert_eq!(inside, ["Side", "First"]);
}

/// Makes a repository with a commit.
fn history(at: &Path) {
    write(at.join("game.txt"), "x");
    Git::new(["init", "-q", "--"]).args([at]).bytes().unwrap();
    common::commit(at, "Old");
}

#[test]
fn a_history_inside_another_is_kept_apart_or_put_aside() {
    let (_place, at) = place();
    let (project, game) = (at.join("project"), at.join("project/my [game]"));
    history(&game);
    history(&game.join("addons/tool"));
    history(&project.join("elsewhere"));
    assert_eq!(histories(&game, &project), [game.clone(), game.join("addons/tool")]);
    settle(&game, &project, Choice::Keep).unwrap();
    settle(&game, &project, Choice::Keep).unwrap();
    assert_eq!((read(&project, ".gitignore"), read(&game, ".gitignore")), ("/my \\[game]/\n".into(), "/addons/tool/\n".into()));
    kiln_git::folder::track(&project).unwrap();
    assert!(!state(&project).contains("my [game]"));

    std::fs::remove_file(project.join(".gitignore")).unwrap();
    std::fs::remove_file(game.join(".gitignore")).unwrap();
    settle(&game, &project, Choice::Fresh).unwrap();
    assert!(game.join(ASIDE).is_dir() && histories(&game, &project).is_empty());
    let state = state(&project);
    assert!(state.contains("game.txt") && !state.contains(ASIDE), "{state}");
}

#[test]
fn a_submodule_that_clashes_is_settled_in_its_own_folder() {
    let (_place, at) = place();
    let (tool, project) = (at.join("tool"), at.join("project"));
    history(&tool);
    history(&project);
    git(&project, &["-c", "protocol.file.allow=always", "submodule", "--quiet", "add", tool.to_str().unwrap(), "tool"]);
    common::commit(&project, "Tool");
    let inside = project.join("tool");
    for side in ["theirs", "mine"] {
        git(&inside, &["switch", "-qc", side, "main"]);
        save(&inside, &[("game.txt", side)], side);
        git(&project, &["switch", "-qc", side, "main"]);
        common::commit(&project, side);
    }
    let words = Words::default();
    let repo = words.repo(&project);
    assert_eq!(repo.merge("theirs"), Ok(Merged::Clashes(vec!["tool".into()])));
    assert!(said(repo.choose("tool", kiln_git::merge::Side::Mine)).contains("repository of its own"));
    repo.is_fixed("tool").unwrap();
    repo.finish_merge("Done").unwrap();
    assert_eq!((state(&project), git(&project, &["diff", "HEAD^", "--name-only"])), (String::new(), String::new()));
}

#[test]
fn a_submodule_is_fetched_and_is_not_a_history_of_its_own() {
    let (_place, at) = place();
    let (tool, project, copy) = (at.join("tool"), at.join("project"), at.join("copy"));
    history(&tool);
    history(&project);
    // git takes a submodule from a folder only when it is told to.
    git(&at, &["config", "--file", std::env::var("GIT_CONFIG_GLOBAL").unwrap().as_str(), "protocol.file.allow", "always"]);
    git(&project, &["submodule", "--quiet", "add", tool.to_str().unwrap(), "addons/tool"]);
    common::commit(&project, "Tool");
    assert_eq!((submodules(&project), histories(&project, &project).len()), (vec![("addons/tool".into(), true)], 0));
    Git::new(["clone", "-q"]).args([&project, &copy]).bytes().unwrap();
    assert_eq!(submodules(&copy), [("addons/tool".into(), false)]);
    Words::default().repo(&copy).update_submodules().unwrap();
    assert_eq!((submodules(&copy), read(&copy, "addons/tool/game.txt")), (vec![("addons/tool".into(), true)], "x".into()));
    assert!(submodules(&tool).is_empty());
}
