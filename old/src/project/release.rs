//! What to check before `build` of `publish/`, for the piece with the script languages.

use std::path::Path;

/// Whether the scripts of this game can go to this platform, with what they need made ready.
pub fn check_export(project: &Path, platform: &str, debug: bool) -> anyhow::Result<()> {
    crate::csharp::check_export(project, platform, debug)?;
    crate::lang::dot_ember::check_export(project)
}
