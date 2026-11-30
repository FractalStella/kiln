use super::{
    core::Project,
    net::{self, Repo},
};
use std::{collections::HashSet, path::Path};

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

pub fn not_cloned(repos: &[Repo], local_projects: &[Project], projects_folder: &Path) -> Vec<Repo> {
    let cloned_slugs: HashSet<String> = local_projects.iter().filter_map(|project| remote_slug(&project.remote)).collect();
    repos
        .iter()
        .filter(|repo| {
            let is_cloned: bool = cloned_slugs.contains(&repo.full.to_lowercase());
            let folder_taken: bool = projects_folder.join(net::repo_name(&repo.url)).exists();
            !is_cloned && !folder_taken
        })
        .cloned()
        .collect()
}

pub fn matches_search(repo: &Repo, lowercase_query: &str) -> bool {
    lowercase_query.is_empty() || repo.full.to_lowercase().contains(lowercase_query) || repo.desc.to_lowercase().contains(lowercase_query)
}

pub fn visibility_label(repo: &Repo) -> &'static str {
    if repo.private { "Private" } else { "Public" }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/cloud/tests.rs"]
mod tests;
