use super::{core::Project, net::{self, Repo}};
use std::{collections::HashSet, path::Path};

pub fn remote_slug(remote_url: &str) -> Option<String> {
    let trimmed: &str = remote_url.trim();
    let without_scheme: &str = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let without_user: &str = without_scheme.split_once('@').map_or(without_scheme, |(_, rest)| rest);
    let (host, path): (&str, &str) = without_user.split_once([':', '/'])?;
    if !host.eq_ignore_ascii_case("github.com") { return None; }
    let slug: &str = path.trim_matches('/').trim_end_matches(".git");
    let well_formed: bool = slug.matches('/').count() == 1 && !slug.starts_with('/') && !slug.ends_with('/');
    well_formed.then(|| slug.to_lowercase())
}

pub fn not_cloned(repos: &[Repo], local_projects: &[Project], projects_folder: &Path) -> Vec<Repo> {
    let cloned_slugs: HashSet<String> = local_projects.iter().filter_map(|project| remote_slug(&project.remote)).collect();
    repos.iter().filter(|repo| {
        let is_cloned: bool = cloned_slugs.contains(&repo.full.to_lowercase());
        let folder_taken: bool = projects_folder.join(net::repo_name(&repo.url)).exists();
        !is_cloned && !folder_taken
    }).cloned().collect()
}

pub fn matches_search(repo: &Repo, lowercase_query: &str) -> bool {
    lowercase_query.is_empty() || repo.full.to_lowercase().contains(lowercase_query) || repo.desc.to_lowercase().contains(lowercase_query)
}

pub fn visibility_label(repo: &Repo) -> &'static str { if repo.private { "Private" } else { "Public" } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo(full: &str) -> Repo {
        Repo { full: full.into(), url: format!("https://github.com/{full}.git"), html: format!("https://github.com/{full}"), ..Default::default() }
    }

    fn local(folder: &str, remote: &str) -> Project { Project { path: PathBuf::from(folder), remote: remote.into(), is_git: true, ..Default::default() } }

    #[test] fn slug_reads_every_remote_form() {
        assert_eq!(remote_slug("https://github.com/Owner/Repo.git").as_deref(), Some("owner/repo"));
        assert_eq!(remote_slug("https://github.com/Owner/Repo/").as_deref(), Some("owner/repo"));
        assert_eq!(remote_slug("http://github.com/Owner/Repo").as_deref(), Some("owner/repo"));
        assert_eq!(remote_slug("git@github.com:Owner/Repo.git").as_deref(), Some("owner/repo"));
        assert_eq!(remote_slug("ssh://git@github.com/Owner/Repo.git").as_deref(), Some("owner/repo"));
        assert_eq!(remote_slug("https://user:token@github.com/Owner/Repo.git").as_deref(), Some("owner/repo"));
        assert_eq!(remote_slug("  https://GitHub.com/Owner/Repo.git  ").as_deref(), Some("owner/repo"));
    }

    #[test] fn slug_rejects_other_hosts_and_shapes() {
        assert_eq!(remote_slug(""), None);
        assert_eq!(remote_slug("https://gitlab.com/Owner/Repo.git"), None);
        assert_eq!(remote_slug("https://github.com/Owner"), None);
        assert_eq!(remote_slug("https://github.com/Owner/Repo/extra"), None);
        assert_eq!(remote_slug("/home/user/repo"), None);
        assert_eq!(remote_slug("git@example.com:Owner/Repo.git"), None);
    }

    #[test] fn cloned_repos_are_hidden_by_remote_in_any_url_form() {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloud-a-{}", std::process::id())); let _ = std::fs::remove_dir_all(&folder); std::fs::create_dir_all(&folder).unwrap();
        let repos: Vec<Repo> = vec![repo("Me/alpha"), repo("Me/beta"), repo("Me/gamma"), repo("Org/delta")];
        let locals: Vec<Project> = vec![local("/x/alpha-copy", "https://github.com/me/ALPHA.git"), local("/x/b", "git@github.com:Me/beta.git"), local("/x/other", "")];
        let remaining: Vec<String> = not_cloned(&repos, &locals, &folder).into_iter().map(|r| r.full).collect();
        assert_eq!(remaining, vec!["Me/gamma".to_string(), "Org/delta".to_string()]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn a_folder_with_the_repo_name_counts_as_present() {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloud-b-{}", std::process::id())); let _ = std::fs::remove_dir_all(&folder); std::fs::create_dir_all(folder.join("gamma")).unwrap();
        let repos: Vec<Repo> = vec![repo("Me/gamma"), repo("Me/delta")];
        let remaining: Vec<String> = not_cloned(&repos, &[], &folder).into_iter().map(|r| r.full).collect();
        assert_eq!(remaining, vec!["Me/delta".to_string()]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn nothing_is_hidden_when_nothing_is_local() {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloud-c-{}", std::process::id())); let _ = std::fs::remove_dir_all(&folder); std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(not_cloned(&[repo("Me/a"), repo("Me/b")], &[], &folder).len(), 2);
        assert!(not_cloned(&[], &[], &folder).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn search_matches_name_owner_and_description() {
        let mut documented: Repo = repo("Me/Platformer"); documented.desc = "A small Godot game".into();
        assert!(matches_search(&documented, ""));
        assert!(matches_search(&documented, "platform"));
        assert!(matches_search(&documented, "me/"));
        assert!(matches_search(&documented, "godot"));
        assert!(!matches_search(&documented, "unity"));
    }

    #[test] fn visibility_label_follows_the_flag() {
        let mut one: Repo = repo("Me/a"); assert_eq!(visibility_label(&one), "Public"); one.private = true; assert_eq!(visibility_label(&one), "Private");
    }
}
