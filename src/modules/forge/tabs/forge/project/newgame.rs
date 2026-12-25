use super::kinds::Glyph;
use super::*;
use crate::project::repo::private_files;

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
        (".gitignore".into(), private_files::KILN_IGNORED.map(|path| format!("{path}\n")).concat()),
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
