//! Shared code for the user's Godot game project (both editions export into it).

use std::path::Path;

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

/// True when the plugin is in the game but not switched on in project.godot.
pub fn plugin_is_off(game: &Path, dir: &str) -> bool {
    game.join("addons").join(dir).join("plugin.cfg").is_file()
        && !std::fs::read_to_string(game.join("project.godot")).unwrap_or_default().contains(&plugin_cfg(dir))
}

/// Switches a plugin on in project.godot (the person asked for it).
pub fn enable_plugin(game: &Path, dir: &str) -> bool {
    let file = game.join("project.godot");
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
