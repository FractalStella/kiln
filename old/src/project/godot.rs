//! The version of the engine, for the piece that brings the engine. The game itself is in `game/` now.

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

#[cfg(test)]
#[path = "../../tests/unit/project/godot/tests.rs"]
mod tests;
