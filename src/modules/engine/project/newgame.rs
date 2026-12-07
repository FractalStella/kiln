use super::kinds::Glyph;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Starter {
    TwoD,
    ThreeD,
    Empty,
}

pub struct Template {
    #[cfg(test)]
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub short: &'static str,
    pub gets: &'static [&'static str],
    pub starter: Starter,
    pub size: (u32, u32),
    pub glyph: Glyph,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        #[cfg(test)]
        id: "two_d",
        title: "2D project",
        blurb: "A flat world: sprites, tile maps, screens and menus.",
        short: "Sprites, tile maps, menus",
        gets: &["One scene with a camera", "Canvas-item window scaling", "No other content"],
        starter: Starter::TwoD,
        size: (1280, 720),
        glyph: Glyph::Sprite,
    },
    Template {
        #[cfg(test)]
        id: "three_d",
        title: "3D project",
        blurb: "A 3D world with a camera and a light.",
        short: "Models, lights, camera",
        gets: &["One scene with a camera and a sun", "No other content"],
        starter: Starter::ThreeD,
        size: (1280, 720),
        glyph: Glyph::Mesh,
    },
    Template {
        #[cfg(test)]
        id: "empty",
        title: "Empty project",
        blurb: "A single empty scene.",
        short: "A blank project",
        gets: &["One empty scene"],
        starter: Starter::Empty,
        size: (1280, 720),
        glyph: Glyph::Empty,
    },
];

/// The picture every project gets until its owner picks another. Replace assets/icons/kiln.svg to change it.
pub const KILN_LOGO: &str = include_str!("../../../../assets/icons/kiln.svg");

/// Writes the Kiln logo into the project and points the project icon at it. Never overwrites a file.
pub fn use_kiln_icon(project: &Path) -> Option<String> {
    let target: PathBuf = project.join("kiln_icon.svg");
    if !target.exists() {
        std::fs::write(&target, KILN_LOGO).ok()?;
    }
    Some("res://kiln_icon.svg".to_string())
}

/// Projects without any icon setting get the Kiln logo (Godot would show its own robot).
pub fn ensure_default_icon(project: &Path) {
    let file: PathBuf = project.join("project.godot");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    if super::refs::ini_get(&text, "application", "config/icon").is_some() {
        return;
    }
    if let Some(res) = use_kiln_icon(project) {
        let _ = crate::util::files::save_file(&file, super::pcfg::set(&text, "application/config/icon", &format!("\"{res}\"")));
    }
}

pub fn clean_name(name: &str) -> String {
    let kept: String = name
        .trim()
        .chars()
        .map(|letter| if letter.is_alphanumeric() || letter == ' ' || letter == '-' || letter == '_' { letter } else { ' ' })
        .collect();
    kept.split_whitespace().collect::<Vec<&str>>().join(" ")
}

pub fn project_file(name: &str, template: &Template) -> String {
    let stretch: &str = if template.starter == Starter::TwoD { "window/stretch/mode=\"canvas_items\"\n" } else { "" };
    let crisp: &str = if template.starter == Starter::TwoD {
        "\n[rendering]\n\n2d/snap/snap_2d_transforms_to_pixel=true\n2d/snap/snap_2d_vertices_to_pixel=true\ntextures/canvas_textures/default_texture_filter=0\n"
    } else {
        ""
    };
    format!(
        "; Kiln project file\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"{name}\"\nrun/main_scene=\"res://scenes/main.tscn\"\nconfig/features=PackedStringArray(\"4.7\", \"Forward Plus\")\nconfig/icon=\"res://icon.svg\"\n\n[display]\n\nwindow/size/viewport_width={}\nwindow/size/viewport_height={}\n{stretch}{crisp}",
        template.size.0, template.size.1
    )
}

fn scene_text(starter: Starter) -> String {
    match starter {
        Starter::TwoD => "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Camera\" type=\"Camera2D\" parent=\".\"]\n".to_string(),
        Starter::ThreeD => "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node3D\"]\n\n[node name=\"Sun\" type=\"DirectionalLight3D\" parent=\".\"]\ntransform = Transform3D(0.866, -0.25, 0.433, 0, 0.866, 0.5, -0.5, -0.433, 0.75, 0, 6, 0)\nshadow_enabled = true\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1.6, 4)\n".to_string(),
        Starter::Empty => "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node\"]\n".to_string(),
    }
}

pub fn keep_kiln_folder_private(game: &Path) {
    let folder = game.join(".kiln");
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    for (name, text) in [(".gitignore", "*\n"), (".gdignore", "")] {
        let file = folder.join(name);
        if !file.exists() {
            let _ = std::fs::write(file, text);
        }
    }
}

/// What Kiln installs or makes in a game folder: it belongs to Kiln, not to the game, so it stays out of git.
pub const KILN_IGNORED: [&str; 11] = [
    ".godot/",
    "builds/",
    ".kiln/",
    ".kiln_preview/",
    "addons/",
    "kiln_samples/",
    "kiln/builds.json",
    "kiln/thumbs/",
    "kiln/web/",
    "kiln/stage.json",
    "kiln/played",
];
const IGNORE_MARK: &str = "# Kiln: installed or generated by Kiln, not part of your game (Forge offers to install packages again)";

/// Adds the Kiln lines to the game's .gitignore when it is a git repository and a line is missing. Returns true when it wrote.
pub fn keep_generated_out_of_git(game: &Path) -> bool {
    if !game.join(".git").exists() {
        return false;
    }
    let file = game.join(".gitignore");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let have = |line: &str| {
        old.lines().any(|l| l.trim().trim_start_matches('/') == line.trim_end_matches('/') || l.trim().trim_start_matches('/') == line)
    };
    let missing: Vec<&str> = KILN_IGNORED.iter().copied().filter(|l| !have(l)).collect();
    untrack(
        game,
        &["addons", "kiln_samples", "kiln/builds.json", "kiln/thumbs", "kiln/web", "kiln/stage.json", "kiln/played", ".kiln_preview"],
    );
    if missing.is_empty() {
        return false;
    }
    let mut text = old.clone();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if !text.contains(IGNORE_MARK) {
        text.push_str(IGNORE_MARK);
        text.push('\n');
    }
    for line in missing {
        text.push_str(line);
        text.push('\n');
    }
    crate::util::files::save_file(&file, text).is_ok()
}

/// Takes folders that git already tracks out of the index (the files stay on disk), so ignoring them works for old projects too.
fn untrack(game: &Path, folders: &[&str]) {
    for folder in folders {
        let tracked = crate::quiet_command::quiet_command("git")
            .arg("-C")
            .arg(game)
            .args(["ls-files", "--", folder])
            .output()
            .is_ok_and(|o| !o.stdout.is_empty());
        if tracked {
            let _ =
                crate::quiet_command::quiet_command("git").arg("-C").arg(game).args(["rm", "-r", "-q", "--cached", "--", folder]).output();
        }
    }
}

/// Kiln packages the project uses but this computer does not have (they are not in git): (name, where to install).
pub fn missing_packages(game: &Path) -> Vec<(&'static str, &'static str)> {
    let text = std::fs::read_to_string(game.join("project.godot")).unwrap_or_default();
    let mut out = vec![];
    if text.contains("addons/kiln_kit/") && !game.join("addons/kiln_kit").is_dir() {
        out.push(("Kiln kit (saves, items, quests and the other game packages)", "Project > Packages"));
    }
    if text.contains("kiln_dialogue") && !game.join("addons/kiln_dialogue").is_dir() {
        out.push(("the Story dialogue package", "Story > Export for Godot"));
    }
    out
}

pub fn files_for(name: &str, template: &Template) -> Vec<(String, String)> {
    vec![
        ("project.godot".into(), project_file(name, template)),
        ("scenes/main.tscn".into(), scene_text(template.starter)),
        ("icon.svg".into(), KILN_LOGO.into()),
        (".gitignore".into(), ".godot/\nbuilds/\n.kiln/\n.kiln_preview/\naddons/\nkiln_samples/\nkiln/builds.json\nkiln/thumbs/\nkiln/web/\nkiln/stage.json\nkiln/played\n".into()),
        ("README.md".into(), format!("# {name}\n\nMade with Kiln.\n")),
    ]
}

pub fn create(parent: &Path, raw_name: &str, template: &Template, git: bool) -> Result<PathBuf, String> {
    let name: String = clean_name(raw_name);
    if name.is_empty() {
        return Err("Enter a project name".into());
    }
    if !parent.is_dir() {
        std::fs::create_dir_all(parent).map_err(|error| format!("Could not create the folder: {error}"))?;
    }
    let dest: PathBuf = parent.join(&name);
    if dest.exists() && std::fs::read_dir(&dest).map(|mut entries| entries.next().is_some()).unwrap_or(false) {
        return Err("The folder already exists and is not empty. Choose another name".into());
    }
    for (relative, text) in files_for(&name, template) {
        let file: PathBuf = dest.join(&relative);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        std::fs::write(&file, text).map_err(|error| error.to_string())?;
    }
    if git && !dest.ancestors().skip(1).any(|a| a.join(".git").exists()) {
        let _ = crate::tabs::projects::core::init_repo(&dest);
    }
    Ok(dest)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/newgame/tests.rs"]
mod tests;

fn plugin_cfg(dir: &str) -> String {
    format!("res://addons/{dir}/plugin.cfg")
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

static TIDIED: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Once per run, for any Godot project whose git status is read: keep Kiln's own and personal files out of git, so they never show up as changes.
pub fn tidy_git_once(game: &Path) {
    if !game.join("project.godot").is_file() || !game.join(".git").exists() {
        return;
    }
    let Ok(mut done) = TIDIED.lock() else { return };
    if done.iter().any(|p| p == game) {
        return;
    }
    done.push(game.to_path_buf());
    drop(done);
    keep_generated_out_of_git(game);
}
