//! Shared code for the user's Godot game project (both editions export into it).

use std::path::{Path, PathBuf};

/// A game's settings file: Godot's project.godot under Kiln's own name (Kiln's engine reads only this one).
pub const GAME_FILE: &str = "game.kgame";
/// The Godot version Kiln's engine is built from ("4.8", or "4.8.1" for a patch release): godot/patches/VERSION, read
/// by build/godot.rs. Change Godot there, not here.
pub const VERSION: &str = env!("KILN_GODOT_VERSION");

/// Major and minor ("4.8"): what a game lists in config/features and what the asset library is asked for.
pub fn minor() -> &'static str {
    minor_of(VERSION)
}

fn minor_of(version: &str) -> &str {
    version.match_indices('.').nth(1).map_or(version, |(i, _)| &version[..i])
}

/// `minor()` as numbers, to compare with the version a game was made with.
pub fn minor_numbers() -> (u32, u32) {
    numbers_of(minor())
}

fn numbers_of(minor: &str) -> (u32, u32) {
    let (major, minor) = minor.split_once('.').unwrap_or_default();
    (major.parse().unwrap_or(0), minor.parse().unwrap_or(0))
}

/// Godot's name for this version's export templates folder ("4.8.stable", "4.8.1.stable").
pub fn templates_name() -> String {
    format!("{VERSION}.stable")
}
/// The settings file of a game made in stock Godot. Import from Godot renames it to `GAME_FILE`.
pub const GODOT_FILE: &str = "project.godot";

/// The game's settings file.
pub fn settings_file(game: &Path) -> PathBuf {
    game.join(GAME_FILE)
}

/// The text of the game's settings file ("" when it has none).
pub fn settings_text(game: &Path) -> String {
    std::fs::read_to_string(settings_file(game)).unwrap_or_default()
}

/// Changes the game's settings file with `change`; says whether anything changed. Never written when it cannot be read.
pub fn edit_settings(game: &Path, change: impl FnOnce(&str) -> String) -> std::io::Result<bool> {
    crate::util::files::edit_text(settings_file(game), change)
}

pub fn is_game(folder: &Path) -> bool {
    settings_file(folder).is_file()
}

/// The game `path` is in: the nearest folder holding a settings file, `path` itself included.
pub fn game_of(path: &Path) -> Option<PathBuf> {
    path.ancestors().find(|folder| is_game(folder)).map(Path::to_path_buf)
}

/// The Godot project `path` is in, a Kiln game or a stock Godot one: exports can go into either.
pub fn godot_root(path: &Path) -> Option<PathBuf> {
    path.ancestors().find(|folder| is_game(folder) || folder.join(GODOT_FILE).is_file()).map(Path::to_path_buf)
}

/// True for a name that is a game's settings file, whatever its case (Windows names ignore case).
pub fn is_game_file(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().eq_ignore_ascii_case(GAME_FILE)
}

/// Makes a stock Godot game a Kiln game: renames its project.godot to game.kgame. A game that already has
/// game.kgame is left as it is.
pub fn adopt_godot_game(game: &Path) -> anyhow::Result<()> {
    let godot = game.join(GODOT_FILE);
    if is_game(game) || !godot.is_file() {
        return Ok(());
    }
    std::fs::rename(&godot, settings_file(game)).map_err(|e| anyhow::anyhow!("Could not rename {}: {e}", godot.display()))?;
    // Godot's own header becomes Kiln's, so the file says it is a Kiln game.
    super::kgame::write(game, &settings_text(game))
}

pub fn plugin_cfg(dir: &str) -> String {
    format!("res://addons/{dir}/plugin.cfg")
}

/// The plugin's name as its `plugin.cfg` gives it, or its folder name made readable
/// ("kiln_dialogue" becomes "Dialogue").
pub fn plugin_name(game: &Path, dir: &str) -> String {
    let cfg = std::fs::read_to_string(game.join("addons").join(dir).join("plugin.cfg")).unwrap_or_default();
    let named = cfg.lines().find_map(|l| l.trim().strip_prefix("name=")).map(|v| v.trim().trim_matches('"').to_string());
    named.filter(|n| !n.is_empty()).unwrap_or_else(|| {
        let words = dir.trim_start_matches("kiln_").replace('_', " ");
        let mut c = words.chars();
        c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
    })
}

/// True when the plugin is in the game but not switched on in game.kgame.
pub fn plugin_is_off(game: &Path, dir: &str) -> bool {
    game.join("addons").join(dir).join("plugin.cfg").is_file() && !settings_text(game).contains(&plugin_cfg(dir))
}

/// Switches a plugin on in game.kgame (the person asked for it).
pub fn enable_plugin(game: &Path, dir: &str) -> bool {
    let file = settings_file(game);
    let Ok(text) = std::fs::read_to_string(&file) else { return false };
    let entry = format!("\"{}\"", plugin_cfg(dir));
    if text.contains(&plugin_cfg(dir)) {
        return true;
    }
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    if let Some(at) = lines.iter().position(|l| l.trim_start().starts_with("enabled=PackedStringArray(")) {
        let line = lines[at].trim_end().trim_end_matches(')').to_string();
        lines[at] = if line.ends_with('(') { format!("{line}{entry})") } else { format!("{line}, {entry})") };
    } else if let Some(at) = lines.iter().position(|l| l.trim() == "[editor_plugins]") {
        lines.insert(at + 1, String::new());
        lines.insert(at + 2, format!("enabled=PackedStringArray({entry})"));
    } else {
        lines.push(String::new());
        lines.push("[editor_plugins]".into());
        lines.push(String::new());
        lines.push(format!("enabled=PackedStringArray({entry})"));
    }
    crate::util::files::save_file(&file, lines.join("\n") + "\n").is_ok()
}

#[cfg(test)]
#[path = "../../tests/unit/project/godot/tests.rs"]
mod tests;
