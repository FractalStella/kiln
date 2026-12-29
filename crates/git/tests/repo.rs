//! Tests that run git on real repositories, in folders of their own.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};

use kiln_git::address::Address;
use kiln_git::run::{Error, Git};
use kiln_git::{changes, folder, history, merge};

use common::{commit, git, place, write};

#[test]
fn a_command_gives_its_answer_or_the_reason_it_failed() {
    let (_place, at) = place();
    folder::track(&at).unwrap();
    assert_eq!(Git::at(&at, ["hash-object", "--stdin"]).input("a\n").line().unwrap(), "78981922613b2afb6025042ff6bd878ac1994e85");
    assert_eq!(Git::at(&at, ["config", "--get", "kiln.none"]).line(), None);
    assert!(Git::at(&at, ["rev-parse", "--git-dir"]).works() && !Git::at(&at, ["log"]).works());
    let Err(Error::Failed(said)) = Git::at(&at, ["checkout", "nowhere"]).text() else { panic!("there is no such branch") };
    assert_eq!(said, "pathspec 'nowhere' did not match any file(s) known to git");
}

#[test]
fn git_reads_much_while_it_answers() {
    let (_place, at) = place();
    folder::track(&at).unwrap();
    let names: String = (0..60_000).map(|n| format!("some/long/enough/folder/{n}.txt\n")).collect();
    let ignored = Git::at(&at, ["check-ignore", "-v", "-n", "--no-index", "--stdin"]).env("GIT_LITERAL_PATHSPECS", "0");
    let output = ignored.input(names).output().unwrap();
    assert_eq!(output.stdout.split(|b| *b == b'\n').count(), 60_001);
}

#[test]
fn a_server_that_is_not_there_is_offline() {
    let (_place, at) = place();
    let clone = Git::new(["clone", "https://127.0.0.1:1/a/b.git"]).args([at.join("b")]);
    let mut said = vec![];
    let failed = clone.log(|line| said.push(line));
    assert!(matches!(failed, Err(Error::Offline(_))), "{failed:?}");
    assert!(!said.is_empty());
}

#[test]
fn a_name_with_a_percent_is_not_a_count() {
    let (_place, at) = place();
    write(at.join("at 50% done/a.txt"), "a");
    folder::track(&at).unwrap();
    let mut said = vec![];
    let failed = Git::new(["clone", "--progress"]).args([&at, &at.join("at 50% done")]).log(|line| said.push(line));
    assert!(matches!(&failed, Err(Error::Failed(why)) if why.contains("at 50% done")), "{failed:?}");
    assert_eq!(said.len(), 1, "{said:?}");
}

#[test]
fn a_login_never_shows_in_what_git_says() {
    let (_place, at) = place();
    // A server that wants a login, and takes none. `insteadOf` leads the safe address there.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for client in server.incoming() {
            let mut client = client.unwrap();
            let asked = BufReader::new(client.try_clone().unwrap());
            let _ = asked.lines().map_while(Result::ok).find(|line| line.is_empty());
            let _ = client
                .write_all(b"HTTP/1.1 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    for login in ["SECRET", "ana:SECRET", "SECRET:x-oauth-basic"] {
        let settings = std::env::var("GIT_CONFIG_GLOBAL").unwrap();
        let rule = format!("url.http://{login}@127.0.0.1:{port}/.insteadOf");
        Git::new(["config", "--file", &settings, &rule, &format!("https://{login}@kiln.invalid/")]).bytes().unwrap();
        let mut said = String::new();
        let address = Address::read(&format!("https://{login}@kiln.invalid/a/b.git")).unwrap();
        let failed = address.clone_into(&at.join("b"), |line| said += &line).unwrap_err();
        assert!(matches!(failed, Error::Login(_)), "{failed:?}");
        assert!(!said.is_empty() && !format!("{said}{failed:?}").contains("SECRET"), "{said} {failed:?}");
    }
}

#[test]
fn a_long_job_tells_how_far_it_is() {
    let (_place, at) = place();
    let from = at.join("from");
    for n in 0..150 {
        write(from.join(format!("{n}.txt")), &n.to_string());
    }
    folder::track(&from).unwrap();
    commit(&from, "Many files");
    let mut said = vec![];
    // Over a protocol that sends the objects, as a server does.
    let address = if cfg!(windows) { format!("file:///{}", from.display()) } else { format!("file://{}", from.display()) };
    Git::new(["clone", "--progress", &address]).args([at.join("to")]).log(|line| said.push(line)).unwrap();
    let receiving = said.iter().filter(|line| line.starts_with("Receiving objects")).count();
    assert!((2..=6).contains(&receiving), "{said:?}");
    assert!(at.join("to/149.txt").exists());
}

#[test]
fn a_project_is_a_repository_or_a_folder_of_a_larger_one() {
    let (_place, top) = place();
    let (moss, apart, out) = (top.join("games/moss"), top.join("games/apart"), top.join("out"));
    for folder in [&moss, &apart, &out] {
        fs::create_dir_all(folder).unwrap();
    }
    assert!(!folder::is_repo(&moss) && !folder::tracked(&moss));
    folder::track(&top).unwrap();
    write(top.join(".gitignore"), "out/\n");
    Git::new(["init", "-q"]).args([&apart]).bytes().unwrap();

    assert!(folder::is_repo(&moss) && folder::tracked(&moss) && folder::tracked(&apart));
    assert_eq!(folder::larger(&moss).unwrap().canonicalize().unwrap(), top.canonicalize().unwrap());
    assert_eq!((folder::larger(&top), folder::larger(&apart), folder::larger(&out)), (None, None, None));
    assert_eq!(folder::toplevel(&moss).unwrap().canonicalize().unwrap(), top.canonicalize().unwrap());
    assert!(folder::git_dir(&moss).unwrap().ends_with(".git"));
    assert_eq!((folder::prefix(&moss).unwrap().as_str(), folder::prefix(&top).unwrap().as_str()), ("games/moss/", ""));

    folder::track(&moss).unwrap();
    assert!(!moss.join(".git").exists(), "the larger one keeps its files already");
}

#[test]
fn a_home_folder_repository_keeps_only_projects_it_has_files_of() {
    let _place = place();
    let home = std::env::home_dir().unwrap();
    let moss = home.join("games/moss");
    write(moss.join("a.txt"), "a\n");
    folder::track(&home).unwrap();
    assert_eq!(folder::larger(&moss), None);
    git(&home, &["add", "games/moss/a.txt"]);
    assert!(folder::larger(&moss).is_some());
    fs::remove_dir_all(home.join(".git")).unwrap();
}

#[test]
fn a_repository_knows_its_branch_its_server_and_who_signs() {
    let (_place, at) = place();
    folder::track(&at).unwrap();
    assert_eq!(folder::branch(&at).as_deref(), Some("main"));
    assert_eq!(folder::remote_url(&at, "origin"), None);
    git(&at, &["remote", "add", "origin", "git@github.com:ana/moss.git"]);
    assert_eq!(folder::remote_url(&at, "origin").as_deref(), Some("git@github.com:ana/moss.git"));
    assert_eq!(folder::identity(None), Some(("Ana".into(), "ana@x".into())));
    git(&at, &["config", "user.name", "Bo"]);
    assert_eq!(folder::identity(Some(&at)), Some(("Bo".into(), "ana@x".into())));

    write(at.join("a.txt"), "a\n");
    commit(&at, "First");
    git(&at, &["checkout", "-q", "--detach"]);
    assert_eq!(folder::branch(&at), None);
    assert_eq!(changes::status(&at).unwrap().branch, None);
}

#[test]
fn the_state_holds_every_kind_of_change() {
    let (_place, top) = place();
    let at = top.join("my game");
    let text: String = (0..20).map(|n| format!("line {n}\n")).collect();
    for name in ["staged.txt", "gone file.txt", "same.txt"] {
        write(at.join(name), name);
    }
    write(at.join("old name.txt"), &text);
    write(top.join("other.txt"), "other");
    folder::track(&top).unwrap();
    let first = changes::status(&top).unwrap();
    assert_eq!((first.head, first.branch.as_deref(), first.changes.len()), (None, Some("main"), 5));

    commit(&top, "First");
    write(at.join("staged.txt"), "new");
    git(&at, &["add", "staged.txt"]);
    git(&at, &["mv", "old name.txt", "new name é.txt"]);
    fs::remove_file(at.join("gone file.txt")).unwrap();
    write(at.join("sub/fresh.txt"), "fresh");
    write(top.join("other.txt"), "changed outside the project");

    let status = changes::status(&at).unwrap();
    assert_eq!(status.head, history::commit_id(&at, "HEAD"));
    let mut found: Vec<_> = status.changes.iter().map(|c| (c.path.as_str(), c.staged, c.unstaged, c.conflicted)).collect();
    found.sort();
    let expected = [
        ("gone file.txt", None, Some('D'), false),
        ("new name é.txt", Some('R'), None, false),
        ("staged.txt", Some('M'), None, false),
        ("sub/fresh.txt", None, Some('?'), false),
    ];
    assert_eq!(found, expected);
}

#[test]
fn the_state_counts_the_commits_the_server_does_not_have() {
    let (_place, at) = place();
    let (server, here) = (at.join("server"), at.join("here"));
    write(server.join("a.txt"), "a\n");
    folder::track(&server).unwrap();
    commit(&server, "First");
    Git::new(["clone", "-q"]).args([&server, &here]).bytes().unwrap();
    for name in ["b.txt", "c.txt"] {
        write(here.join(name), name);
        commit(&here, name);
    }
    write(server.join("d.txt"), "d");
    commit(&server, "Theirs");
    git(&here, &["fetch", "-q"]);
    let status = changes::status(&here).unwrap();
    assert_eq!((status.ahead, status.behind), (2, 1));
}

#[test]
fn the_history_keeps_odd_characters() {
    let (_place, at) = place();
    folder::track(&at).unwrap();
    assert!(!history::has_commits(&at));
    assert!(history::log(&at, &[]).is_err());
    write(at.join("a.txt"), "one\n");
    commit(&at, "First");
    write(at.join("b.txt"), "b\n");
    commit(&at, "Fix: a | b ; \"é\"\n\nMore words.");

    let log = history::log(&at, &[]).unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!((log[0].subject.as_str(), log[0].author.as_str(), log[0].email.as_str()), ("Fix: a | b ; \"é\"", "Ana", "ana@x"));
    assert_eq!((&log[0].parents, &log[1].parents), (&vec![log[1].id.clone()], &vec![]));
    assert!(log[0].when > 1_700_000_000);
    assert_eq!(history::log(&at, &["-5", "--", "a.txt"]).unwrap(), log[1..]);

    assert_eq!(history::commit_id(&at, "main").unwrap(), log[0].id);
    assert_eq!(history::commit_id(&at, "--all"), None);
    assert_eq!(history::show(&at, "HEAD:a.txt").unwrap(), b"one\n");
    assert_eq!(history::show(&at, "HEAD~1:b.txt"), None);
}

#[test]
fn blame_tells_who_wrote_each_line() {
    let (_place, at) = place();
    write(at.join("a.txt"), "one\ntwo\n");
    folder::track(&at).unwrap();
    commit(&at, "First");
    write(at.join("a.txt"), "one\n\ttwo and more\n");
    let lines = history::blame(&at, "a.txt").unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!((lines[0].id.clone(), lines[0].summary.as_str()), (history::commit_id(&at, "HEAD"), "First"));
    assert_eq!((lines[0].author.as_str(), lines[0].email.as_str()), ("Ana", "ana@x"));
    assert_eq!(lines[1].id, None, "not in a commit yet");
}

#[test]
fn texts_are_merged_even_when_they_clash() {
    let _place = place();
    let (base, mine, theirs) = ("1\n2\n3\n4\n5\n", "one\n2\n3\n4\n5\n", "1\n2\n3\n4\nfive\n");
    let both = merge::merge_text(base.as_bytes(), mine.as_bytes(), theirs.as_bytes(), merge::OnClash::KeepMine).unwrap();
    assert_eq!(both, (b"one\n2\n3\n4\nfive\n".to_vec(), true));

    let (text, clean) = merge::merge_text(b"a\n", b"b\n", b"c\n", merge::OnClash::Mark(["mine", "before", "theirs"])).unwrap();
    let text = String::from_utf8(text).unwrap();
    assert!(!clean && text.starts_with("<<<<<<< mine\nb\n") && text.ends_with("c\n>>>>>>> theirs\n"), "{text}");
    let kept = merge::merge_text(b"a\n", b"b\n", b"c\n", merge::OnClash::KeepMine).unwrap();
    assert_eq!(kept.0, b"b\n");
    assert!(merge::merge_text(b"a\0", b"b\0", b"c\0", merge::OnClash::KeepMine).is_err(), "not a text");
}

#[test]
fn a_merge_that_stops_can_be_given_up() {
    let (_place, top) = place();
    let at = top.join("my game");
    write(at.join("both é.txt"), "a\n");
    folder::track(&top).unwrap();
    commit(&top, "First");
    git(&top, &["checkout", "-q", "-b", "other"]);
    write(at.join("both é.txt"), "theirs\n");
    commit(&top, "Theirs");
    git(&top, &["checkout", "-q", "main"]);
    write(at.join("both é.txt"), "mine\n");
    commit(&top, "Mine");
    assert!(!merge::busy(&at) && merge::conflicts(&at).is_empty());

    let Err(Error::Failed(said)) = Git::at(&at, ["merge", "other"]).text() else { panic!("they clash") };
    assert!(said.contains("Automatic merge failed"), "{said}");
    assert!(merge::busy(&at));
    assert_eq!(merge::conflicts(&at), ["both é.txt"]);
    assert!(changes::status(&at).unwrap().changes[0].conflicted);

    merge::clear_busy(&at).unwrap();
    assert!(!merge::busy(&at));
}
