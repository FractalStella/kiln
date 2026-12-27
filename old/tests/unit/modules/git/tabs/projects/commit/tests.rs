use super::*;
use crate::platform::git;
use crate::project::repo::net;
use std::path::Path;
/// Runs git in `d` for the test's own setup.
fn g(d: &Path, args: &[&str]) -> String {
    git::run(d, args).unwrap().trim().to_string()
}
/// `git clone` of a folder on disk (git_address::clone_logged only takes server addresses).
fn clone_folder(from: &Path, to: &Path, bare: bool) {
    let mut c = git::bare();
    c.args(["clone", "-q"]);
    if bare {
        c.arg("--bare");
    }
    git::run_command(c.arg(from).arg(to)).unwrap();
}
fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln-commit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git::init(&dir).unwrap();
    g(&dir, &["config", "user.name", "t"]);
    g(&dir, &["config", "user.email", "t@example.com"]);
    dir
}
fn commit(dir: &Path, text: &str, message: &str) -> String {
    std::fs::write(dir.join("a.txt"), text).unwrap();
    vcs::stage_all(dir).unwrap();
    vcs::commit_staged(dir, message, false).unwrap()
}
#[test]
fn nothing_is_staged_until_asked_and_the_message_keeps_its_description() {
    let d = repo("stage");
    std::fs::write(d.join("a.txt"), "one").unwrap();
    std::fs::write(d.join("b.txt"), "two").unwrap();
    let mut c = Commit::default();
    c.open(&d);
    c.wait();
    assert!(c.files.iter().all(|f| f.staged.is_none()) && c.files.len() == 2);
    vcs::stage(&d, "a.txt").unwrap();
    vcs::commit_staged(&d, &full_message(" Add a ", "because\n"), false).unwrap();
    assert_eq!(vcs::amend_message(&d), "Add a\n\nbecause");
    c.open(&d);
    c.wait();
    assert_eq!(c.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), vec!["b.txt"]);
    assert_eq!(full_message("x", "  "), "x");
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn teammates_become_co_authors() {
    let team = crate::team::Team {
        me: String::new(),
        members: vec![crate::team::Member { name: "Dee".into(), email: "dee@example.com".into(), ..Default::default() }],
    };
    assert_eq!(with_people("Fix", &team, &["Dee".into(), "Nobody".into()]), "Fix\n\nCo-authored-by: Dee <dee@example.com>");
    assert_eq!(with_people("Fix", &team, &[]), "Fix");
}
#[test]
fn revert_makes_a_new_commit_and_reset_hard_goes_back() {
    let d = repo("undo");
    let first = commit(&d, "one", "first");
    let second = commit(&d, "two", "second");
    vcs::revert_commit(&d, &second).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one");
    assert!(vcs::amend_message(&d).starts_with("Revert \"second\""));
    assert!(vcs::file_states(&d).is_empty() && !vcs::in_merge(&d));
    std::fs::write(d.join("a.txt"), "dirty").unwrap();
    assert!(vcs::revert_commit(&d, &second).is_err(), "uncommitted work must not be mixed into a revert");
    vcs::reset_hard(&d, &first).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one");
    assert_eq!(vcs::amend_message(&d), "first");
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn pulled_commits_change_the_files_and_leave_nothing_to_commit() {
    let theirs = repo("pull-origin");
    commit(&theirs, "one", "first");
    let mine = std::env::temp_dir().join(format!("kiln-commit-pull-mine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mine);
    clone_folder(&theirs, &mine, false);
    commit(&theirs, "two", "teammate");
    net::pull(&mine).unwrap();
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "two");
    assert!(vcs::file_states(&mine).is_empty(), "{:?}", vcs::file_states(&mine));
    commit(&theirs, "three", "again");
    std::fs::write(mine.join("a.txt"), "my own edit").unwrap();
    let pulled = net::pull(&mine);
    assert!(pulled.as_ref().is_ok_and(|m| m.contains("kept")), "{pulled:?}");
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "my own edit");
    let _ = std::fs::remove_dir_all(theirs);
    let _ = std::fs::remove_dir_all(mine);
}
#[test]
fn shared_github_addresses_become_the_repository() {
    use crate::platform::git_address;
    for url in [
        "https://github.com/dee/game/invitations",
        "https://github.com/dee/game",
        "https://github.com/dee/game.git",
        "https://github.com/dee/game/tree/main/src",
    ] {
        assert_eq!(git_address::tidy_url(url), "https://github.com/dee/game.git", "{url}");
        assert_eq!(git_address::repo_name(url), "game", "{url}");
    }
    assert_eq!(git_address::web_url("git@github.com:dee/game.git").as_deref(), Some("https://github.com/dee/game"));
    assert_eq!(git_address::web_url("https://x-token@github.com/dee/game.git").as_deref(), Some("https://github.com/dee/game"));
}
#[test]
fn a_patch_becomes_numbered_rows_without_the_git_headers() {
    let patch: Vec<String> =
        ["diff --git a/a b/a", "--- a/a", "+++ b/a", "@@ -2,2 +2,2 @@", " same", "-old", "+new"].map(String::from).to_vec();
    let rows = diff_rows(&patch);
    assert_eq!(rows.iter().map(|r| r.kind).collect::<String>(), "@ -+");
    assert_eq!((rows[2].old, rows[2].new, rows[3].new), (Some(3), None, Some(3)));
}
fn clone_of(origin: &Path, name: &str) -> PathBuf {
    let mine = std::env::temp_dir().join(format!("kiln-commit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mine);
    clone_folder(origin, &mine, false);
    g(&mine, &["config", "user.name", "m"]);
    g(&mine, &["config", "user.email", "m@example.com"]);
    mine
}
fn rescued(dir: &Path, file: &str) -> Vec<String> {
    std::fs::read_dir(dir.join(".git").join(vcs::RESCUE))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join(file)).ok())
        .collect()
}
#[test]
fn pull_takes_your_own_branch_not_whichever_the_server_listed_first() {
    let origin = repo("branches-origin");
    commit(&origin, "base", "first");
    let main = vcs::branches(&origin)[0].0.clone();
    net::new_branch(&origin, "aaa-experiment").unwrap();
    commit(&origin, "experiment", "someone else's branch");
    net::checkout(&origin, &main).unwrap();
    let mine = clone_of(&origin, "branches-mine");
    commit(&origin, "team", "team work");
    net::pull(&mine).unwrap();
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "team");
    net::new_branch(&mine, "only-here").unwrap();
    assert!(net::pull(&mine).unwrap_err().to_string().contains("not on the server"));
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
fn work_thrown_away_is_kept_in_the_rescue_folder() {
    let d = repo("rescue");
    commit(&d, "saved", "first");
    std::fs::write(d.join("a.txt"), "edited").unwrap();
    std::fs::write(d.join("new.txt"), "brand new").unwrap();
    std::fs::write(d.join("[1].txt"), "odd name").unwrap();
    vcs::stage(&d, "new.txt").unwrap();
    vcs::discard_all(&d).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "saved");
    assert!(vcs::file_states(&d).is_empty());
    assert_eq!(rescued(&d, "new.txt"), ["brand new"]);
    assert_eq!(rescued(&d, "a.txt"), ["edited"]);
    assert_eq!(rescued(&d, "[1].txt"), ["odd name"]);
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn a_clash_never_loses_work_and_can_be_solved_or_cancelled() {
    let origin = repo("clash-origin");
    commit(&origin, "base", "first");
    let mine = clone_of(&origin, "clash-mine");
    commit(&origin, "theirs", "team");
    std::fs::write(mine.join("a.txt"), "not committed").unwrap();
    let pulled = net::pull(&mine);
    assert!(pulled.is_ok(), "{pulled:?}");
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "not committed");
    commit(&mine, "mine", "my work");
    commit(&origin, "theirs again", "team again");
    // A real clash is never decided for the user: the pull stops and Git Tracker asks.
    let pulled = net::pull(&mine);
    assert!(format!("{:#}", pulled.unwrap_err()).contains("both changed a.txt"));
    assert!(vcs::in_merge(&mine));
    assert!(vcs::has_markers(&std::fs::read_to_string(mine.join("a.txt")).unwrap()));
    let saved: Vec<String> = std::fs::read_dir(mine.join(".git").join(vcs::RESCUE))
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("theirs-a.txt")).ok())
        .collect();
    assert!(saved.iter().any(|s| s == "theirs again"), "their version is saved: {saved:?}");
    vcs::resolve(&mine, "a.txt", "ours").unwrap();
    vcs::finish_merge(&mine, "Merge remote changes").unwrap();
    assert!(!vcs::in_merge(&mine));
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "mine");
    assert!(vcs::file_states(&mine).is_empty());
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
fn work_set_aside_for_a_merge_that_ended_in_a_terminal_comes_back_at_the_next_pull() {
    let origin = repo("terminal-origin");
    std::fs::write(origin.join("notes.txt"), "notes\n").unwrap();
    commit(&origin, "base\n", "first");
    let mine = clone_of(&origin, "terminal-mine");
    commit(&origin, "theirs\n", "team");
    commit(&mine, "mine\n", "my work");
    std::fs::write(mine.join("notes.txt"), "notes\nnot committed\n").unwrap();
    assert!(net::pull(&mine).is_err());
    std::fs::write(mine.join("a.txt"), "both\n").unwrap();
    g(&mine, &["commit", "-q", "-a", "-m", "in a terminal"]);
    assert_eq!(std::fs::read_to_string(mine.join("notes.txt")).unwrap(), "notes\n");
    // Something newer waits as well, and comes along with the next pull.
    std::fs::write(origin.join("more.txt"), "more").unwrap();
    commit(&origin, "theirs\n", "more");
    std::fs::write(mine.join("a.txt"), "newer\n").unwrap();
    net::pull(&mine).unwrap();
    assert!(mine.join("more.txt").exists());
    assert_eq!(std::fs::read_to_string(mine.join("notes.txt")).unwrap(), "notes\nnot committed\n");
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "newer\n");
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
fn a_failed_pull_with_older_work_set_aside_keeps_the_newer_edit() {
    let origin = repo("failed-origin");
    commit(&origin, "base\n", "first");
    let mine = clone_of(&origin, "failed-mine");
    std::fs::write(mine.join("a.txt"), "older\n").unwrap();
    crate::project::repo::shelf::fill(&mine).unwrap();
    std::fs::write(mine.join("a.txt"), "newer\n").unwrap();
    let _ = std::fs::remove_dir_all(&origin);
    assert!(net::pull(&mine).is_err());
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "newer\n");
    assert_eq!(rescued(&mine, "older-a.txt"), ["older\n"]);
    let _ = std::fs::remove_dir_all(mine);
}
#[test]
fn a_pull_stops_before_it_replaces_an_ignored_file_and_gives_the_work_back() {
    let origin = repo("ignored-origin");
    std::fs::write(origin.join(".gitignore"), "*.log\n").unwrap();
    commit(&origin, "base\n", "first");
    let mine = clone_of(&origin, "ignored-mine");
    std::fs::write(origin.join("save.log"), "theirs\n").unwrap();
    g(&origin, &["add", "-f", "save.log"]);
    commit(&origin, "theirs\n", "second");
    std::fs::write(mine.join("save.log"), "mine\n").unwrap();
    std::fs::write(mine.join("a.txt"), "edited\n").unwrap();
    let read = |name: &str| std::fs::read_to_string(mine.join(name)).unwrap();
    let why = format!("{:#}", net::pull(&mine).unwrap_err());
    assert!(why.contains("The pull would replace files that git ignores here: save.log"), "{why}");
    assert_eq!((read("save.log"), read("a.txt")), ("mine\n".to_string(), "edited\n".to_string()));
    assert!(!crate::project::repo::shelf::filled(&mine));
    let _ = std::fs::remove_dir_all(origin);
    let _ = std::fs::remove_dir_all(&mine);
}
#[test]
fn a_push_after_a_teammate_says_so_instead_of_pretending() {
    let bare = std::env::temp_dir().join(format!("kiln-commit-bare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bare);
    let seed = repo("push-seed");
    commit(&seed, "base", "first");
    clone_folder(&seed, &bare, true);
    let (one, two) = (clone_of(&bare, "push-one"), clone_of(&bare, "push-two"));
    commit(&one, "one", "one");
    net::push(&one).unwrap();
    commit(&two, "two", "two");
    assert!(net::push(&two).is_err());
    for d in [bare, seed, one, two] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
#[ignore = "renders pictures into KILN_SHOTS"]
#[cfg(feature = "m-engine")]
fn changes_page_screenshots() {
    let Ok(out) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&out).unwrap();
    let shoot = |name: &str, dir: &Path, w: f32, h: f32| {
        let mut page = Commit::default();
        page.open(dir);
        page.wait();
        page.branch = "main".into();
        let (_gpu, rs) = crate::shell::dogfood::headless_rs();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        crate::modules::forge::tabs::forge::shots::png(
            &rs,
            &ctx,
            (w as u32, h as u32),
            &Path::new(&out).join(format!("{name}.png")),
            |ui| {
                egui::Frame::new().fill(theme::FIELD).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    page.ui(ui);
                });
                page.wait();
            },
        );
    };
    let origin = repo("shot-origin");
    std::fs::create_dir_all(origin.join("scripts")).unwrap();
    std::fs::write(origin.join("scripts/player.gd"), "extends Node\n\nvar speed = 100\n\nfunc _ready():\n\tpass\n").unwrap();
    commit(&origin, "base\n", "first");
    std::fs::write(origin.join("scripts/player.gd"), "extends Node\n\nvar speed = 240\nvar jump = 12\n\nfunc _ready():\n\tprint(\"hi\")\n")
        .unwrap();
    std::fs::write(origin.join("scripts/enemy_with_a_very_long_name.gd"), "extends Node\n").unwrap();
    std::fs::write(origin.join("a.txt"), "changed\n").unwrap();
    shoot("changes_wide", &origin, 1250.0, 640.0);
    shoot("changes_narrow", &origin, 620.0, 760.0);
    vcs::stage_all(&origin).unwrap();
    vcs::commit_staged(&origin, "work", false).unwrap();
    let mine = clone_of(&origin, "shot-clash");
    commit(&origin, "theirs\n", "team");
    commit(&mine, "mine\n", "me");
    let _ = net::pull(&mine);
    shoot("changes_conflict", &mine, 1250.0, 640.0);
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
fn commits_use_who_you_are_in_kiln_even_without_git_setup() {
    use crate::team::Member;
    let rae = |email: &str, github: &str| {
        Some(Member { name: "Rae Ito".into(), email: email.into(), github: github.into(), ..Default::default() })
    };
    assert_eq!(vcs::who_commits(rae("rae@x.dev", ""), None).unwrap(), ("Rae Ito".into(), "rae@x.dev".into()));
    assert_eq!(vcs::who_commits(rae("", "@raeito"), None).unwrap().1, "raeito@users.noreply.github.com");
    assert_eq!(vcs::who_commits(rae("", ""), Some(("git".into(), "g@x.dev".into()))).unwrap(), ("Rae Ito".into(), "g@x.dev".into()));
    assert!(format!("{:#}", vcs::who_commits(rae("", ""), None).unwrap_err()).contains("e-mail"));
    assert!(format!("{:#}", vcs::who_commits(None, None).unwrap_err()).contains("Who are you"));
}
#[test]
fn being_offline_is_said_plainly() {
    assert!(git::friendly("failed to resolve address for github.com: Name or service not known").starts_with("Could not reach the server"));
    assert_eq!(git::friendly("authentication required"), "authentication required");
}

#[test]
fn changed_characters_inside_paired_lines_are_marked() {
    let lines: Vec<String> = ["@@ -1,2 +1,2 @@", "-let speed = 10;", "+let speed = 12;", " same"].iter().map(|s| s.to_string()).collect();
    let rows = diff_rows(&lines);
    let old = rows.iter().find(|r| r.kind == '-').unwrap();
    let new = rows.iter().find(|r| r.kind == '+').unwrap();
    assert_eq!(old.changed, Some((13, 14)));
    assert_eq!(new.changed, Some((13, 14)));
    assert!(rows.iter().find(|r| r.kind == ' ').unwrap().changed.is_none());
}
#[test]
fn side_by_side_pairs_what_went_with_what_came() {
    let lines: Vec<String> =
        ["@@ -4,3 +4,3 @@", " same", "-old one", "-old two", "+new one", " end", "+tail"].iter().map(|s| s.to_string()).collect();
    let rows = diff_rows(&lines);
    let text = |k: Option<usize>| k.map(|k| rows[k].text.as_str());
    let pairs: Vec<_> = side_by_side(&rows).into_iter().map(|(a, b)| (text(a), text(b))).collect();
    let both = |t| (Some(t), Some(t));
    let expected =
        [both("From line 4"), both("same"), (Some("old one"), Some("new one")), (Some("old two"), None), both("end"), (None, Some("tail"))];
    assert_eq!(pairs, expected);
}
#[test]
fn the_message_after_a_commit_names_a_button_that_exists() {
    assert_eq!(committed("abc", false, false), "Committed abc. Press Publish to GitHub to share it");
    assert_eq!(committed("abc", true, false), "Committed abc. Press Push to share it");
    assert_eq!(committed("abc", true, true), "Committed abc. Press Push in Git Tracker to share it");
}
#[test]
fn a_bad_project_name_says_what_is_wrong() {
    use crate::project::repo::folder::valid_name;
    let why = |name: &str| valid_name(name).unwrap_err().to_string();
    assert_eq!(why("Demo game"), "Spaces can't be in a folder name. Try Demo-game");
    assert_eq!(why("a/b"), "“/” can't be in a folder name. Use letters, digits, . _ -");
    assert!(valid_name("Demo-game").is_ok());
}
#[test]
fn commit_stays_on_screen_in_a_small_window() {
    let d = repo("small");
    for i in 0..60 {
        std::fs::write(d.join(format!("file{i}.txt")), "x").unwrap();
    }
    let mut c = Commit::default();
    c.open(&d);
    c.wait();
    // Wide and narrow layouts, at about the room a 1024 x 700 window leaves.
    for size in [vec2(690.0, 430.0), vec2(560.0, 430.0)] {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts(true));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut seen = None;
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let out = ctx.run_ui(input, |ui| {
                c.ui(ui);
            });
            seen = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().contains("Commit 60 files") => {
                    Some(t.visual_bounding_rect().intersect(s.clip_rect))
                }
                _ => None,
            });
        }
        let button = seen.expect("the Commit button is drawn");
        assert!(button.height() > 0.0 && screen.contains_rect(button), "{size}: {button}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn files_are_grouped_by_whether_they_go_in_the_commit() {
    let file = |path: &str| FileState { path: path.into(), unstaged: Some('M'), ..Default::default() };
    let files = [file("a"), file("b"), file("c")];
    let skip = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect();
    let all = [Line::Head { ready: true, count: 3 }, Line::File(0), Line::File(1), Line::File(2)];
    assert_eq!(lines(&files, &skip(&[])), all);
    let two = [Line::Head { ready: true, count: 2 }, Line::File(0), Line::File(2), Line::Head { ready: false, count: 1 }, Line::File(1)];
    assert_eq!(lines(&files, &skip(&["b"])), two);
    assert!(lines(&[], &skip(&[])).is_empty());
}
#[test]
fn a_file_with_conflict_markers_is_never_committed_by_its_tick() {
    let origin = repo("ticked-clash");
    commit(&origin, "base\n", "base");
    let mine = clone_of(&origin, "ticked-clash-mine");
    commit(&origin, "theirs\n", "theirs");
    commit(&mine, "mine\n", "mine");
    let _ = net::pull(&mine);
    let mut c = Commit::default();
    c.open(&mine);
    c.wait();
    assert!(!c.done(|c| c.commit_now(&crate::team::Team::default())));
    assert!(vcs::in_merge(&mine) && c.clashes());
    assert_eq!(g(&mine, &["log", "-1", "--format=%s"]), "mine");
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
fn both_names_of_a_renamed_file_go_in_or_stay_out_together() {
    let d = repo("renamed");
    std::fs::write(d.join("other.txt"), "other").unwrap();
    commit(&d, "some text\n", "base");
    let names = || g(&d, &["ls-tree", "--name-only", "HEAD"]);
    let team = crate::team::Team::default();
    let mut c = Commit::default();
    for ticked in [false, true] {
        g(&d, &["mv", "a.txt", "b.txt"]);
        std::fs::write(d.join("other.txt"), format!("changed {ticked}")).unwrap();
        c.open(&d);
        c.wait();
        let renamed = c.files.iter().find(|f| f.path == "b.txt").unwrap();
        assert_eq!((letter(renamed), c.files.len()), ('R', 2));
        if !ticked {
            c.skip.insert("b.txt".into());
        }
        c.summary = "work".into();
        assert!(c.done(|c| c.commit_now(&team)));
        assert_eq!(names(), if ticked { "b.txt\nother.txt" } else { "a.txt\nother.txt" });
        if !ticked {
            std::fs::rename(d.join("b.txt"), d.join("a.txt")).unwrap();
        }
    }
    assert!(vcs::file_states(&d).is_empty());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn the_last_commit_can_be_changed_with_the_same_form() {
    let d = repo("amend");
    commit(&d, "one", "First\n\nWhy");
    std::fs::write(d.join("a.txt"), "two").unwrap();
    let mut c = Commit::default();
    c.open(&d);
    c.wait();
    c.set_amend(true);
    assert_eq!((c.summary.as_str(), c.body.as_str()), ("First", "Why"));
    // Changing your mind leaves the fields as empty as they were.
    c.set_amend(false);
    assert_eq!((c.summary.as_str(), c.body.as_str()), ("", ""));
    c.set_amend(true);
    c.summary = "Better".into();
    assert!(c.done(|c| c.commit_now(&crate::team::Team::default())));
    assert_eq!(g(&d, &["rev-list", "--count", "HEAD"]), "1");
    assert_eq!(g(&d, &["log", "-1", "--format=%s"]), "Better");
    assert!(!c.amend && vcs::file_states(&d).is_empty());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn changing_the_last_commit_is_off_once_that_is_another_commit() {
    let d = repo("amend-moved");
    commit(&d, "one", "First");
    let mut c = Commit::default();
    c.open(&d);
    c.wait();
    c.set_amend(true);
    commit(&d, "two", "Second");
    assert!(!c.done(|c| c.commit_now(&crate::team::Team::default())));
    assert!(!c.amend && c.summary.is_empty(), "the message of the other commit goes too");
    assert_eq!(g(&d, &["log", "-1", "--format=%s"]), "Second");
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn a_clash_can_be_fixed_by_hand_in_the_git_tracker() {
    let origin = repo("hand");
    commit(&origin, "base\n", "base");
    let mine = clone_of(&origin, "hand-clone");
    commit(&origin, "theirs\n", "theirs");
    commit(&mine, "mine\n", "mine");
    let _ = net::pull(&mine);
    let mut c = Commit::default();
    c.open(&mine);
    c.wait();
    assert!(c.files.iter().any(|f| f.path == "a.txt" && f.conflicted));
    let was = vcs::conflict_text(&mine, "a.txt");
    c.drafts.insert("a.txt".into(), Draft { was: was.clone(), text: "both\n".into() });
    let save = |c: &mut Commit| {
        let was = was.clone();
        c.run("Saving", move |p| conflicts::save_fix(p, "a.txt", &was, "both\n"));
    };
    // Written by another program meanwhile: nothing is lost on either side.
    std::fs::write(mine.join("a.txt"), "from outside\n").unwrap();
    assert!(!c.done(save));
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "from outside\n");
    assert_eq!(c.drafts["a.txt"].text, "both\n");
    std::fs::write(mine.join("a.txt"), &was).unwrap();
    assert!(c.done(save));
    assert_eq!(std::fs::read_to_string(mine.join("a.txt")).unwrap(), "both\n");
    assert!(c.drafts.is_empty() && !c.files.iter().any(|f| f.conflicted));
    for d in [origin, mine] {
        let _ = std::fs::remove_dir_all(d);
    }
}
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_reset_window() {
    crate::test_support::shots::window("git_reset", |_, _| {
        let mut page = Commit::default();
        page.ask = Some(Danger::ResetAll);
        move |ui, _, _| {
            page.confirm_window(ui.ctx());
        }
    });
}
