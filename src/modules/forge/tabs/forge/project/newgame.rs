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
    pub short: &'static str,
    pub starter: Starter,
    pub size: (u32, u32),
    pub glyph: Glyph,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        #[cfg(test)]
        id: "two_d",
        title: "2D project",
        short: "Sprites, tile maps, menus",
        starter: Starter::TwoD,
        size: (1280, 720),
        glyph: Glyph::Sprite,
    },
    Template {
        #[cfg(test)]
        id: "three_d",
        title: "3D project",
        short: "Models, lights, camera",
        starter: Starter::ThreeD,
        size: (1280, 720),
        glyph: Glyph::Mesh,
    },
    Template {
        #[cfg(test)]
        id: "empty",
        title: "Empty project",
        short: "A blank project",
        starter: Starter::Empty,
        size: (1280, 720),
        glyph: Glyph::Empty,
    },
];

/// The picture every project gets until its owner picks another. Replace assets/icons/kiln.svg to change it.
pub const KILN_LOGO: &str = include_str!("../../../../../../assets/icons/kiln.svg");

/// Writes the Kiln logo into the project and points the project icon at it. Never overwrites a file.
pub fn use_kiln_icon(project: &Path) -> Option<String> {
    let target: PathBuf = project.join("kiln_icon.svg");
    if !target.exists() {
        crate::util::files::save_file(&target, KILN_LOGO).ok()?;
    }
    Some("res://kiln_icon.svg".to_string())
}

/// Whether the game still has the logo it started with, as its project setting `icon` names it.
pub fn is_kiln_icon(project: &Path, icon: &str) -> bool {
    std::fs::read_to_string(project.join(icon.trim_start_matches("res://"))).is_ok_and(|picture| picture.lines().eq(KILN_LOGO.lines()))
}

/// Projects without any icon setting get the Kiln logo (Godot would show its own robot).
pub fn ensure_default_icon(project: &Path) {
    let file: PathBuf = project.join(crate::project::godot::GAME_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    if super::refs::ini_get(&text, "application", "config/icon").is_some() {
        return;
    }
    if let Some(res) = use_kiln_icon(project) {
        let _ = crate::util::files::save_file(&file, super::pcfg::set(&text, "application/config/icon", &format!("\"{res}\"")));
    }
}

/// A folder-safe name: letters, digits, `-` and `_` stay; spaces collapse; anything else (dots, slashes, colons...)
/// becomes `-` so "Game 1.3" reads "Game 1-3" and not "Game 1 3".
pub fn clean_name(name: &str) -> String {
    let swapped: String = name
        .trim()
        .chars()
        .map(|letter| if letter.is_alphanumeric() || letter == ' ' || letter == '-' || letter == '_' { letter } else { '-' })
        .collect();
    let mut out = String::new();
    for letter in swapped.split_whitespace().collect::<Vec<&str>>().join(" ").chars() {
        if letter == '-' && out.ends_with('-') {
            continue;
        }
        out.push(letter);
    }
    out.trim_matches(|c| c == '-' || c == ' ').to_string()
}

pub fn project_file(name: &str, template: &Template) -> String {
    let stretch: &str = if template.starter == Starter::TwoD { "window/stretch/mode=\"canvas_items\"\n" } else { "" };
    let crisp: &str = if template.starter == Starter::TwoD {
        "\n[rendering]\n\n2d/snap/snap_2d_transforms_to_pixel=true\n2d/snap/snap_2d_vertices_to_pixel=true\ntextures/canvas_textures/default_texture_filter=0\n"
    } else {
        ""
    };
    format!(
        "{}\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"{name}\"\nrun/main_scene=\"res://scenes/main.tscn\"\nconfig/features=PackedStringArray(\"{godot}\", \"Forward Plus\")\nconfig/icon=\"res://icon.svg\"\n\n[display]\n\nwindow/size/viewport_width={}\nwindow/size/viewport_height={}\n{stretch}{crisp}",
        crate::project::kgame::HEADER,
        template.size.0,
        template.size.1,
        godot = crate::project::godot::minor()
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
            let _ = crate::util::files::save_file(file, text);
        }
    }
}

/// What Kiln installs or makes in a game folder: it belongs to Kiln, not to the game, so it stays out of git. Of the
/// add-ons only Kiln's own packages, which Forge offers to install again: the user's plugins and other people's add-ons
/// are part of the game.
pub const KILN_IGNORED: [&str; 11] = [
    ".godot/",
    "builds/",
    ".kiln/",
    ".kiln_preview/",
    "addons/kiln_*/",
    "kiln_samples/",
    "kiln/builds.json",
    "kiln/thumbs/",
    "kiln/web/",
    "kiln/stage.json",
    "kiln/played",
];
const IGNORE_MARK: &str = "# Kiln: installed or generated by Kiln, not part of your game (Forge offers to install packages again)";

/// The line Kiln wrote until 25 December 2026. It kept the user's plugins and other people's add-ons out of git too, so it
/// gives way to the one for Kiln's packages (the user's choice). Written as `/addons/` it stays.
const OLD_LINE: &str = "addons/";

/// Whether a .gitignore line keeps out `path`, by its own name or as the name of a folder it is in.
fn covers(line: &str, path: &str) -> bool {
    let bare = |s: &str| s.trim().trim_matches('/').to_string();
    let (line, path) = (bare(line), bare(path));
    path.strip_prefix(&line).is_some_and(|rest| rest.is_empty() || !line.is_empty() && rest.starts_with('/'))
}

/// Adds the Kiln lines to the game's .gitignore when git tracks the game and a line is missing, and takes out the
/// old one for all add-ons. Returns true when it wrote, and tells the user, whoever asked: other files are committed now.
pub fn keep_generated_out_of_git(game: &Path) -> bool {
    if !crate::platform::git::tracked(game) {
        return false;
    }
    let file = game.join(".gitignore");
    let Ok(old) = crate::util::files::read_or_empty(&file) else { return false };
    let mut text: String = old.split_inclusive('\n').filter(|line| line.trim() != OLD_LINE).collect();
    let missing: Vec<&str> = KILN_IGNORED.iter().copied().filter(|path| !text.lines().any(|line| covers(line, path))).collect();
    untrack(game);
    let add_ons_are_in = text != old;
    if missing.is_empty() && !add_ons_are_in {
        return false;
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if !missing.is_empty() && !text.contains(IGNORE_MARK) {
        text.push_str(IGNORE_MARK);
        text.push('\n');
    }
    for line in missing {
        text.push_str(line);
        text.push('\n');
    }
    if crate::util::files::save_file(&file, text).is_err() {
        return false;
    }
    let say = if add_ons_are_in {
        "Git now keeps your own plugins and add-ons. Kiln's packages stay out"
    } else {
        "Git now skips Kiln's own files (packages, samples, builds), so they are not pushed"
    };
    notify(Level::Info, say);
    true
}

/// Takes what Kiln installs or makes out of the index where git tracks it (the files stay on disk), so ignoring it works
/// for old projects too.
fn untrack(game: &Path) {
    use crate::platform::git;
    let packages: Vec<String> = crate::project::packages::PACKAGES.iter().map(|p| format!("addons/{}", p.dir)).collect();
    let made = ["kiln_samples", "kiln/builds.json", "kiln/thumbs", "kiln/web", "kiln/stage.json", "kiln/played", ".kiln_preview"];
    let on_all = |args: &[&'static str]| {
        let args = args.iter().copied().chain(["--"]).chain(made).chain(packages.iter().map(String::as_str));
        git::run(game, &args.collect::<Vec<_>>())
    };
    if on_all(&["ls-files"]).is_ok_and(|tracked| !tracked.is_empty()) {
        // -f: git refuses all of them when one is staged with other text than the disk has. The files stay either way.
        let _ = on_all(&["rm", "-r", "-f", "-q", "--cached", "--ignore-unmatch"]);
    }
}

/// Kiln packages the project uses but this computer does not have (they are not in git): (name, where to install).
pub fn missing_packages(game: &Path) -> Vec<(&'static str, &'static str)> {
    use crate::project::packages::PACKAGES;
    let text = crate::project::godot::settings_text(game);
    let named = PACKAGES.iter().filter(|p| text.contains(&format!("addons/{}/", p.dir))).map(|p| p.id).collect();
    // With what they need: a package without an autoload is not in game.kgame.
    let used = super::hub::with_deps(&named);
    let missing = |p: &&crate::project::packages::Package| used.contains(p.id) && !game.join("addons").join(p.dir).is_dir();
    PACKAGES.iter().filter(missing).map(|p| (p.name, "Project > Packages")).collect()
}

pub fn files_for(name: &str, template: &Template) -> Vec<(String, String)> {
    vec![
        (crate::project::godot::GAME_FILE.into(), project_file(name, template)),
        ("scenes/main.tscn".into(), scene_text(template.starter)),
        ("icon.svg".into(), KILN_LOGO.into()),
        (".gitignore".into(), KILN_IGNORED.map(|path| format!("{path}\n")).concat()),
        ("README.md".into(), format!("# {name}\n\nMade with Kiln.\n")),
    ]
}

pub fn create(parent: &Path, raw_name: &str, template: &Template, git: bool) -> anyhow::Result<PathBuf> {
    let name: String = clean_name(raw_name);
    if name.is_empty() {
        return Err(anyhow::anyhow!("Enter a project name"));
    }
    if !parent.is_dir() {
        std::fs::create_dir_all(parent).map_err(|error| anyhow::anyhow!("Could not create the folder: {error}"))?;
    }
    let dest: PathBuf = parent.join(&name);
    if dest.exists() && std::fs::read_dir(&dest).map(|mut entries| entries.next().is_some()).unwrap_or(false) {
        return Err(anyhow::anyhow!("The folder already exists and is not empty. Choose another name"));
    }
    for (relative, text) in files_for(&name, template) {
        let file: PathBuf = dest.join(&relative);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        crate::util::files::save_file(&file, text)?;
    }
    if git {
        let _ = crate::platform::git::track(&dest);
    }
    Ok(dest)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/newgame/tests.rs"]
mod tests;

static TIDIED: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Once per run, for any Godot project whose git status is read: keep Kiln's own and personal files out of git, so they never show up as changes.
pub fn tidy_git_once(game: &Path) {
    if !game.join(crate::project::godot::GAME_FILE).is_file() {
        return;
    }
    let Ok(mut done) = TIDIED.lock() else { return };
    if done.iter().any(|p| p == game) || !crate::platform::git::tracked(game) {
        return;
    }
    done.push(game.to_path_buf());
    drop(done);
    keep_generated_out_of_git(game);
}
