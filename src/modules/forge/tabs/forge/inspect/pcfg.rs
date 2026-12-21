// The settings file itself is read and written by project::kgame; this is Forge's own use of it.
pub(super) use crate::project::kgame::*;

pub fn version_warning(project: &std::path::Path) -> Option<String> {
    let text: String = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).ok()?;
    let config: u32 = text.lines().find_map(|line| line.trim().strip_prefix("config_version=")?.trim().parse().ok()).unwrap_or(5);
    let made_with: Option<(u32, u32)> = text.lines().find(|line| line.trim_start().starts_with("config/features=")).and_then(|line| {
        line.split('"')
            .filter_map(|part| {
                let (major, minor) = part.split_once('.')?;
                Some((major.parse().ok()?, minor.parse().ok()?))
            })
            .next()
    });
    let ours = crate::project::godot::minor();
    if config > 5 {
        return Some(format!(
            "This project was made with a newer Godot (config_version {config}). Kiln runs Godot {ours}, so some of it may not load. Back it up before saving."
        ));
    }
    match made_with {
        Some((major, minor)) if (major, minor) > crate::project::godot::minor_numbers() => Some(format!(
            "This project was made with Godot {major}.{minor}, newer than Kiln's {ours}. Some of it may not load; back it up before saving."
        )),
        Some((major, minor)) if (major, minor) < crate::project::godot::minor_numbers() => Some(format!(
            "This project was made with Godot {major}.{minor}. Kiln runs {ours}, so saving scenes can update their files (more changes in git). Commit or back up first."
        )),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/pcfg/tests.rs"]
mod tests;
