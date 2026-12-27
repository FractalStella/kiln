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

/// The scene Play starts from, as its res:// path. Godot writes it by path or, since 4.4, by the scene's uid://.
pub fn main_scene(game: &Path) -> Option<String> {
    let value = super::kgame::get(&settings_text(game), "application/run/main_scene")?;
    let scene = value.trim().trim_matches('"');
    if scene.starts_with("uid://") {
        return scene_by_uid(game, scene);
    }
    (!scene.is_empty()).then(|| scene.to_string())
}

/// Godot's text for the number of a file: "uid://b7k...".
pub fn uid_text(id: u64) -> String {
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxy012345678";
    let mut left: u64 = id & 0x7FFF_FFFF_FFFF_FFFF;
    let mut reversed: Vec<char> = vec![];
    loop {
        reversed.push(DIGITS[(left % DIGITS.len() as u64) as usize] as char);
        left /= DIGITS.len() as u64;
        if left == 0 {
            break;
        }
    }
    format!("uid://{}", reversed.into_iter().rev().collect::<String>())
}

/// The file `uid` stands for in the engine's own list, written at each import: a compressed binary scene can only be read by the engine.
fn listed_by_engine(game: &Path, uid: &str) -> Option<PathBuf> {
    fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
        let (first, after) = rest.split_first_chunk::<N>()?;
        *rest = after;
        Some(*first)
    }
    let bytes = std::fs::read(game.join(".godot").join("uid_cache.bin")).ok()?;
    let mut rest = bytes.get(4..)?;
    let mut found = None;
    // The number, then the length of the path and the path. New places are added at the end, so the last one counts.
    while let (Some(id), Some(len)) = (take::<8>(&mut rest), take::<4>(&mut rest)) {
        let Some((path, after)) = rest.split_at_checked(u32::from_le_bytes(len) as usize) else { break };
        rest = after;
        if uid_text(u64::from_le_bytes(id)) == uid {
            found = std::str::from_utf8(path).ok().and_then(|path| path.strip_prefix("res://")).map(|path| game.join(path));
        }
    }
    found.filter(|file| file.is_file())
}

/// What `scene_by_uid` found last, or that there was nothing: menus ask every frame, and looking reads every scene.
struct Looked {
    game: PathBuf,
    uid: String,
    scene: Option<PathBuf>,
    at: std::time::Instant,
}
static LOOKED: std::sync::Mutex<Option<Looked>> = std::sync::Mutex::new(None);
/// How long what was found, or that no scene has the uid, holds without a look at the files.
const HOLDS_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// The scene whose first line holds `uid`, or the binary one that the engine knows by it.
fn scene_by_uid(game: &Path, uid: &str) -> Option<String> {
    let has_uid = |file: &Path| super::auto_export::file_uid(file).is_some_and(|found| found == uid);
    let res = |file: &Path| crate::lang::gdscript::project::res_path(game, file);
    let mut last = LOOKED.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some(looked) = last.as_ref().filter(|looked| looked.game == game && looked.uid == uid) {
        let recent = looked.at.elapsed() < HOLDS_FOR;
        match &looked.scene {
            Some(file) if has_uid(file) || (recent && file.is_file()) => return Some(res(file)),
            None if recent => return None,
            _ => {}
        }
    }
    let scene =
        crate::util::files::source_files(game, &["tscn"]).into_iter().find(|file| has_uid(file)).or_else(|| listed_by_engine(game, uid));
    let found = scene.as_deref().map(res);
    *last = Some(Looked { game: game.to_path_buf(), uid: uid.to_string(), scene, at: std::time::Instant::now() });
    found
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

/// None of Kiln's packages is an editor plugin any more. A game from before keeps the plugin.cfg and the switch in
/// game.kgame, and the engine would go on loading it: this takes both away.
pub fn retire_plugin(game: &Path, dir: &str) -> std::io::Result<()> {
    let cfg = game.join("addons").join(dir).join("plugin.cfg");
    if cfg.is_file() {
        std::fs::remove_file(cfg)?;
    }
    let entry = format!("\"res://addons/{dir}/plugin.cfg\"");
    let without = |line: &str| {
        let Some(list) = line.trim().strip_prefix("enabled=PackedStringArray(").and_then(|l| l.strip_suffix(')')) else {
            return line.to_string();
        };
        let kept: Vec<&str> = list.split(',').map(str::trim).filter(|e| *e != entry).collect();
        format!("enabled=PackedStringArray({})", kept.join(", "))
    };
    edit_settings(game, |text| {
        if text.contains(&entry) { text.lines().map(without).collect::<Vec<_>>().join("\n") + "\n" } else { text.to_string() }
    })
    .map(|_| ())
}

#[cfg(test)]
#[path = "../../tests/unit/project/godot/tests.rs"]
mod tests;
