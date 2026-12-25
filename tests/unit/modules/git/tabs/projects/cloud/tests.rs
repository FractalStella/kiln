use super::*;
use std::path::PathBuf;

fn repo(full: &str) -> Repo {
    Repo {
        full: full.into(),
        url: format!("https://github.com/{full}.git"),
        html: format!("https://github.com/{full}"),
        ..Default::default()
    }
}

fn local(folder: &str, remote: &str) -> Project {
    Project { path: PathBuf::from(folder), remote: remote.into(), is_git: true, ..Default::default() }
}

#[test]
fn slug_reads_every_remote_form() {
    assert_eq!(github::github_slug("https://github.com/Owner/Repo.git").as_deref(), Some("Owner/Repo"));
    assert_eq!(github::github_slug("https://github.com/Owner/Repo/").as_deref(), Some("Owner/Repo"));
    assert_eq!(github::github_slug("http://github.com/Owner/Repo").as_deref(), Some("Owner/Repo"));
    assert_eq!(github::github_slug("git@github.com:Owner/Repo.git").as_deref(), Some("Owner/Repo"));
    assert_eq!(github::github_slug("ssh://git@github.com/Owner/Repo.git").as_deref(), Some("Owner/Repo"));
    assert_eq!(github::github_slug("https://user:token@github.com/Owner/Repo.git").as_deref(), Some("Owner/Repo"));
    assert_eq!(github::github_slug("  https://GitHub.com/Owner/Repo.git  ").as_deref(), Some("Owner/Repo"));
}

#[test]
fn slug_rejects_other_hosts_and_shapes() {
    assert_eq!(github::github_slug(""), None);
    assert_eq!(github::github_slug("https://gitlab.com/Owner/Repo.git"), None);
    assert_eq!(github::github_slug("https://github.com/Owner"), None);
    assert_eq!(github::github_slug("https://github.com/Owner/Repo/extra"), None);
    assert_eq!(github::github_slug("/home/user/repo"), None);
    assert_eq!(github::github_slug("git@example.com:Owner/Repo.git"), None);
}

#[test]
fn cloned_repos_are_hidden_by_remote_in_any_url_form() {
    let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloud-a-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let repos: Vec<Repo> = vec![repo("Me/alpha"), repo("Me/beta"), repo("Me/gamma"), repo("Org/delta")];
    let locals: Vec<Project> =
        vec![local("/x/alpha-copy", "https://github.com/me/ALPHA.git"), local("/x/b", "git@github.com:Me/beta.git"), local("/x/other", "")];
    let remaining: Vec<String> = not_cloned(&repos, &locals, &folder, &Default::default()).into_iter().map(|r| r.full).collect();
    assert_eq!(remaining, vec!["Me/gamma".to_string(), "Org/delta".to_string()]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_folder_with_the_repo_name_counts_as_present() {
    let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloud-b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("gamma")).unwrap();
    let repos: Vec<Repo> = vec![repo("Me/gamma"), repo("Me/delta")];
    let remaining: Vec<String> = not_cloned(&repos, &[], &folder, &Default::default()).into_iter().map(|r| r.full).collect();
    assert_eq!(remaining, vec!["Me/delta".to_string()]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn nothing_is_hidden_when_nothing_is_local() {
    let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloud-c-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(not_cloned(&[repo("Me/a"), repo("Me/b")], &[], &folder, &Default::default()).len(), 2);
    assert!(not_cloned(&[], &[], &folder, &Default::default()).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn search_matches_name_owner_and_description() {
    let mut documented: Repo = repo("Me/Platformer");
    documented.desc = "A small Godot game".into();
    assert!(matches_search(&documented, ""));
    assert!(matches_search(&documented, "platform"));
    assert!(matches_search(&documented, "me/"));
    assert!(matches_search(&documented, "godot"));
    assert!(!matches_search(&documented, "unity"));
}

#[test]
fn visibility_label_follows_the_flag() {
    let mut one: Repo = repo("Me/a");
    assert_eq!(visibility_label(&one), "Public");
    one.private = true;
    assert_eq!(visibility_label(&one), "Private");
}

#[test]
fn archived_forks_and_the_kind_are_read_from_github() {
    let value = serde_json::json!({"full_name":"Me/game","private":false,"clone_url":"https://github.com/Me/game.git","language":"GDScript","archived":true,"fork":true,"updated_at":"2026-11-02T10:00:00Z"});
    let read = crate::platform::github::repo_from(&value);
    assert_eq!(visibility_label(&read), "Public · Fork · Archived");
    assert_eq!(read.updated, "2026-11-02");
    assert!(likely_kind(&read) == Kind::Godot);
    for (language, kind) in [("TypeScript", Kind::Web), ("Rust", Kind::Software), ("", Kind::Other)] {
        let mut other = read.clone();
        other.language = language.into();
        assert!(likely_kind(&other) == kind, "{language}");
    }
}

#[test]
fn a_clone_kept_elsewhere_is_not_listed_again() {
    let base = std::env::temp_dir().join(format!("kiln-elsewhere-{}", std::process::id()));
    let folder = base.join("another-name");
    std::fs::create_dir_all(&folder).unwrap();
    crate::platform::git::init(&folder).unwrap();
    crate::platform::git::run(&folder, &["remote", "add", "origin", "git@github.com:Me/Game.git"]).unwrap();
    assert!(folder_has_remote(&folder, "me/game"));
    assert!(!folder_has_remote(&folder, "me/other"));
    assert!(!folder_has_remote(&base, "me/game"));
    let list = [repo("Me/Game")];
    assert_eq!(not_cloned(&list, &[], &base, &Default::default()).len(), 1);
    let known = std::collections::HashMap::from([("me/game".to_string(), folder.clone())]);
    assert!(not_cloned(&list, &[], &base, &known).is_empty());
    std::fs::remove_dir_all(&base).ok();
}
