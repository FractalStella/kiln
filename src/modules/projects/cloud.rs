use super::{
    core::{Kind, Project},
    net::{self, Repo},
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

pub fn remote_slug(remote_url: &str) -> Option<String> {
    let trimmed: &str = remote_url.trim();
    let without_scheme: &str = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let without_user: &str = without_scheme.split_once('@').map_or(without_scheme, |(_, rest)| rest);
    let (host, path): (&str, &str) = without_user.split_once([':', '/'])?;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let slug: &str = path.trim_matches('/').trim_end_matches(".git");
    let well_formed: bool = slug.matches('/').count() == 1 && !slug.starts_with('/') && !slug.ends_with('/');
    well_formed.then(|| slug.to_lowercase())
}

pub fn not_cloned(repos: &[Repo], local_projects: &[Project], projects_folder: &Path, elsewhere: &HashMap<String, PathBuf>) -> Vec<Repo> {
    let cloned_slugs: HashSet<String> = local_projects.iter().filter_map(|project| remote_slug(&project.remote)).collect();
    repos
        .iter()
        .filter(|repo| {
            let is_cloned: bool = cloned_slugs.contains(&repo.full.to_lowercase());
            let folder_taken: bool = projects_folder.join(net::repo_name(&repo.url)).exists();
            let known_elsewhere: bool = elsewhere.get(&repo.full.to_lowercase()).is_some_and(|path| path.is_dir());
            !is_cloned && !folder_taken && !known_elsewhere
        })
        .cloned()
        .collect()
}

pub fn matches_search(repo: &Repo, lowercase_query: &str) -> bool {
    lowercase_query.is_empty() || repo.full.to_lowercase().contains(lowercase_query) || repo.desc.to_lowercase().contains(lowercase_query)
}

pub fn visibility_label(repo: &Repo) -> String {
    let mut label: String = if repo.private { "Private" } else { "Public" }.to_string();
    for (set, word) in [(repo.fork, "Fork"), (repo.archived, "Archived")] {
        if set {
            label.push_str(" · ");
            label.push_str(word);
        }
    }
    label
}

pub fn likely_kind(repo: &Repo) -> Kind {
    match repo.language.as_str() {
        "GDScript" => Kind::Godot,
        "HTML" | "CSS" | "SCSS" | "JavaScript" | "TypeScript" | "PHP" | "Svelte" | "Vue" | "Astro" => Kind::Web,
        "" => Kind::Other,
        _ => Kind::Software,
    }
}

pub fn folder_has_remote(folder: &Path, full: &str) -> bool {
    git2::Repository::open(folder).is_ok_and(|repository| {
        repository.remotes().is_ok_and(|names| {
            names
                .iter()
                .filter_map(|name| name)
                .filter_map(|name| repository.find_remote(name).ok())
                .any(|remote| remote.url().and_then(remote_slug).is_some_and(|slug| slug == full.to_lowercase()))
        })
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/cloud/tests.rs"]
mod tests;
