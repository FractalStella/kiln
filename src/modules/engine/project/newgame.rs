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

/// The picture every project gets until its owner picks another. Replace assets/kiln-logo.svg to change it.
pub const KILN_LOGO: &str = include_str!("../../../../assets/kiln-logo.svg");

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
        let _ = crate::util::save_file(&file, super::pcfg::set(&text, "application/config/icon", &format!("\"{res}\"")));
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

pub fn files_for(name: &str, template: &Template) -> Vec<(String, String)> {
    vec![
        ("project.godot".into(), project_file(name, template)),
        ("scenes/main.tscn".into(), scene_text(template.starter)),
        ("icon.svg".into(), KILN_LOGO.into()),
        (".gitignore".into(), ".godot/\nbuilds/\n.kiln/\n".into()),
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
