use super::folder::{Kind, Project};
use crate::platform::{
    git_address,
    github::{self, Repo},
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

/// GitHub does not tell upper from lower case in a repository's name.
fn lowercase_slug(remote: &str) -> Option<String> {
    github::github_slug(remote).map(|slug| slug.to_lowercase())
}

pub fn not_cloned(repos: &[Repo], local_projects: &[Project], projects_folder: &Path, elsewhere: &HashMap<String, PathBuf>) -> Vec<Repo> {
    let cloned_slugs: HashSet<String> = local_projects.iter().filter_map(|project| lowercase_slug(&project.remote)).collect();
    repos
        .iter()
        .filter(|repo| {
            let is_cloned: bool = cloned_slugs.contains(&repo.full.to_lowercase());
            let folder_taken: bool = projects_folder.join(git_address::repo_name(&repo.url)).exists();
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
    let urls = crate::platform::git::run(folder, &["config", "--get-regexp", r"^remote\..*\.url$"]).unwrap_or_default();
    urls.lines().filter_map(|l| l.split_once(' ')).any(|(_, url)| lowercase_slug(url).is_some_and(|slug| slug == full.to_lowercase()))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/cloud/tests.rs"]
mod tests;
