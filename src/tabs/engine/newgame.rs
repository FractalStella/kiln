use super::hub;
use super::kinds::Glyph;
use super::*;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Starter {
    Story,
    Map,
    Explore3d,
    Collection,
    Blank,
}

pub struct Template {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub gets: &'static [&'static str],
    pub kits: &'static [&'static str],
    pub starter: Starter,
    pub size: (u32, u32),
    pub glyph: Glyph,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "visual_novel",
        title: "Visual novel",
        blurb: "Characters talk, you choose, the player collects scenes.",
        gets: &["Characters with expressions and voices", "Backgrounds, choices, rollback and saves", "A gallery of unlocked scenes", "Translation ready"],
        kits: &["vn", "hub", "i18n"],
        starter: Starter::Story,
        size: (1920, 1080),
        glyph: Glyph::Text,
    },
    Template {
        id: "dating_sim",
        title: "Dating sim",
        blurb: "A visual novel with relationships, unlockable scenes and goals.",
        gets: &["Everything in the visual novel", "Goals that unlock by themselves", "Variables for affection and choices"],
        kits: &["vn", "hub", "achievements", "i18n"],
        starter: Starter::Story,
        size: (1920, 1080),
        glyph: Glyph::Mover,
    },
    Template {
        id: "story_rpg",
        title: "Story RPG",
        blurb: "Walk around maps, talk to people, trigger events.",
        gets: &["Maps with warps and spawn points", "Events written as simple lists", "Dialogue, saves and a cast"],
        kits: &["maps", "hub"],
        starter: Starter::Map,
        size: (1280, 720),
        glyph: Glyph::Tiles,
    },
    Template {
        id: "explorer_3d",
        title: "3D explorer",
        blurb: "A small 3D room you can walk around, ready to fill.",
        gets: &["A lit 3D room with a floor and a block", "Walk with W A S D, turn with Q and E", "Saves and dialogue boxes"],
        kits: &["save", "ui"],
        starter: Starter::Explore3d,
        size: (1920, 1080),
        glyph: Glyph::Mesh,
    },
    Template {
        id: "collection",
        title: "Collection game",
        blurb: "Pull from banners, collect things, earn goals.",
        gets: &["Banners with published rates and pity", "Daily login and stamina", "Goals and a gallery"],
        kits: &["gacha", "achievements", "hub"],
        starter: Starter::Collection,
        size: (1280, 720),
        glyph: Glyph::Sprite,
    },
    Template {
        id: "blank",
        title: "Blank game",
        blurb: "Just an empty scene. Add parts and systems as you go.",
        gets: &["One empty scene to start from"],
        kits: &[],
        starter: Starter::Blank,
        size: (1280, 720),
        glyph: Glyph::Empty,
    },
];

pub fn clean_name(name: &str) -> String {
    let kept: String = name.trim().chars().map(|letter| if letter.is_alphanumeric() || letter == ' ' || letter == '-' || letter == '_' { letter } else { ' ' }).collect();
    kept.split_whitespace().collect::<Vec<&str>>().join(" ")
}

pub fn project_file(name: &str, template: &Template) -> String {
    format!(
        "; Kiln game file\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"{name}\"\nrun/main_scene=\"res://scenes/main.tscn\"\nconfig/features=PackedStringArray(\"4.7\", \"Forward Plus\")\n\n[display]\n\nwindow/size/viewport_width={}\nwindow/size/viewport_height={}\nwindow/stretch/mode=\"canvas_items\"\n",
        template.size.0, template.size.1
    )
}

fn scene_text(starter: Starter) -> String {
    match starter {
        Starter::Explore3d => "[gd_scene load_steps=6 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scenes/walk.gd\" id=\"1\"]\n\n[sub_resource type=\"PlaneMesh\" id=\"1\"]\nsize = Vector2(40, 40)\n\n[sub_resource type=\"BoxMesh\" id=\"2\"]\n\n[sub_resource type=\"StandardMaterial3D\" id=\"3\"]\nalbedo_color = Color(0.35, 0.3, 0.28, 1)\n\n[node name=\"Main\" type=\"Node3D\"]\n\n[node name=\"Floor\" type=\"MeshInstance3D\" parent=\".\"]\nmesh = SubResource(\"1\")\nsurface_material_override/0 = SubResource(\"3\")\n\n[node name=\"Block\" type=\"MeshInstance3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, -4)\nmesh = SubResource(\"2\")\n\n[node name=\"Sun\" type=\"DirectionalLight3D\" parent=\".\"]\ntransform = Transform3D(0.866, -0.25, 0.433, 0, 0.866, 0.5, -0.5, -0.433, 0.75, 0, 6, 0)\nshadow_enabled = true\n\n[node name=\"Eyes\" type=\"Camera3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1.7, 4)\nscript = ExtResource(\"1\")\n".to_string(),
        Starter::Blank => "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n".to_string(),
        Starter::Map => "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scenes/main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Eyes\" type=\"Camera2D\" parent=\".\"]\n\n[node name=\"Hint\" type=\"Label\" parent=\".\"]\noffset_left = -220.0\noffset_top = -20.0\noffset_right = 220.0\noffset_bottom = 20.0\ntext = \"Your map goes here. Paint one in Tiles and place it.\"\nhorizontal_alignment = 1\n".to_string(),
        Starter::Story | Starter::Collection => "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scenes/main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\nscript = ExtResource(\"1\")\n".to_string(),
    }
}

fn script_text(starter: Starter) -> Option<String> {
    match starter {
        Starter::Story | Starter::Map => Some("extends Node\n\nfunc _ready() -> void:\n\tawait get_tree().process_frame\n\tif has_node(\"/root/KilnEvents\"):\n\t\tget_node(\"/root/KilnEvents\").run_file(\"res://events/intro.json\")\n".to_string()),
        Starter::Collection => Some("extends Control\n\nfunc _ready() -> void:\n\tvar note: Label = Label.new()\n\tnote.text = \"Design your banners in Systems, then show them here.\"\n\tnote.set_anchors_preset(Control.PRESET_CENTER)\n\tadd_child(note)\n".to_string()),
        Starter::Explore3d => None,
        Starter::Blank => None,
    }
}

const WALK_SCRIPT: &str = "extends Camera3D\n\n@export var speed: float = 4.0\n@export var turn_speed: float = 1.8\n\nfunc _process(delta: float) -> void:\n\tvar move: Vector3 = Vector3.ZERO\n\tif Input.is_key_pressed(KEY_W):\n\t\tmove -= global_transform.basis.z\n\tif Input.is_key_pressed(KEY_S):\n\t\tmove += global_transform.basis.z\n\tif Input.is_key_pressed(KEY_A):\n\t\tmove -= global_transform.basis.x\n\tif Input.is_key_pressed(KEY_D):\n\t\tmove += global_transform.basis.x\n\tmove.y = 0.0\n\tif move.length() > 0.0:\n\t\tglobal_position += move.normalized() * speed * delta\n\tif Input.is_key_pressed(KEY_Q):\n\t\trotate_y(turn_speed * delta)\n\tif Input.is_key_pressed(KEY_E):\n\t\trotate_y(-turn_speed * delta)\n";

fn story_files(template: &Template) -> Vec<(String, String)> {
    let dating: bool = template.id == "dating_sim";
    let mut commands: Vec<Value> = vec![
        json!({"c": "text", "who": "hero", "text": "This is the start of your game."}),
        json!({"c": "text", "who": "friend", "text": "Open Cast, Moments and Flow on the left to make it yours."}),
    ];
    if dating {
        commands.push(json!({"c": "set_var", "name": "affection_friend", "op": "+=", "value": 1}));
    }
    commands.push(json!({"c": "choice", "prompt": "Ready to begin?", "options": [{"text": "Yes"}, {"text": "Not yet"}]}));
    commands.push(json!({"c": "unlock", "moment": "opening"}));
    vec![
        ("kiln/cast.json".into(), json!([{"id": "hero", "name": "Hero", "color": "#ff7a2e"}, {"id": "friend", "name": "Friend", "color": "#7ab8ff"}]).to_string()),
        ("kiln/moments.json".into(), json!([{"id": "opening", "title": "Opening", "kind": "events", "path": "res://events/intro.json", "tags": []}]).to_string()),
        ("events/intro.json".into(), json!({"commands": commands}).to_string()),
    ]
}

pub fn files_for(name: &str, template: &Template) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = vec![
        ("project.godot".into(), project_file(name, template)),
        ("scenes/main.tscn".into(), scene_text(template.starter)),
        (".gitignore".into(), ".godot/\nbuilds/\n".into()),
        ("README.md".into(), format!("# {name}\n\nMade with Kiln. Open this folder from the Kiln Engine start page.\n")),
    ];
    if let Some(script) = script_text(template.starter) {
        files.push(("scenes/main.gd".into(), script));
    }
    if template.starter == Starter::Explore3d {
        files.push(("scenes/walk.gd".into(), WALK_SCRIPT.to_string()));
    }
    match template.starter {
        Starter::Story => files.extend(story_files(template)),
        Starter::Map => {
            files.push(("kiln/cast.json".into(), "[]".into()));
            files.push(("kiln/moments.json".into(), "[]".into()));
            files.push(("events/intro.json".into(), json!({"commands": [{"c": "text", "who": "", "text": "Welcome. Paint a map in Tiles to begin."}]}).to_string()));
        }
        Starter::Collection => {
            files.push(("kiln/cast.json".into(), "[]".into()));
            files.push(("kiln/moments.json".into(), "[]".into()));
        }
        Starter::Explore3d | Starter::Blank => {}
    }
    files
}

pub fn create(parent: &Path, raw_name: &str, template: &Template, git: bool) -> Result<PathBuf, String> {
    let name: String = clean_name(raw_name);
    if name.is_empty() {
        return Err("Give the game a name".into());
    }
    if !parent.is_dir() {
        std::fs::create_dir_all(parent).map_err(|error| format!("Could not make the folder: {error}"))?;
    }
    let dest: PathBuf = parent.join(&name);
    if dest.exists() && std::fs::read_dir(&dest).map(|mut entries| entries.next().is_some()).unwrap_or(false) {
        return Err("That folder already has something in it. Pick another name".into());
    }
    for (relative, text) in files_for(&name, template) {
        let file: PathBuf = dest.join(&relative);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        std::fs::write(&file, text).map_err(|error| error.to_string())?;
    }
    for folder in ["art", "audio", "events", "kiln"] {
        let _ = std::fs::create_dir_all(dest.join(folder));
    }
    if !template.kits.is_empty() {
        let wanted: HashSet<&'static str> = template.kits.iter().copied().collect();
        let with_deps: HashSet<&'static str> = hub::with_deps(&wanted);
        hub::install_kits(&dest, &with_deps)?;
    }
    if git {
        let _ = crate::tabs::projects::core::init_repo(&dest);
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(label: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-newgame-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn names_become_folder_safe() {
        assert_eq!(clean_name("  My  Game: part/1 "), "My Game part 1");
        assert_eq!(clean_name("///"), "");
    }

    #[test]
    fn template_ids_are_unique_and_kits_exist() {
        for (index, template) in TEMPLATES.iter().enumerate() {
            assert!(TEMPLATES.iter().skip(index + 1).all(|other| other.id != template.id));
            for kit in template.kits {
                assert!(hub::KITS.iter().any(|entry| entry.0 == *kit), "{} wants {}", template.id, kit);
            }
        }
    }

    #[test]
    fn every_template_makes_a_playable_folder() {
        let root: PathBuf = temp("all");
        for template in TEMPLATES {
            let dest: PathBuf = create(&root, template.title, template, false).unwrap();
            assert!(dest.join("project.godot").is_file() && dest.join("scenes/main.tscn").is_file(), "{}", template.id);
            let text: String = std::fs::read_to_string(dest.join("project.godot")).unwrap();
            assert!(text.contains(&format!("config/name=\"{}\"", template.title)));
            for file in ["kiln/cast.json", "kiln/moments.json", "events/intro.json"] {
                if let Ok(body) = std::fs::read_to_string(dest.join(file)) {
                    assert!(serde_json::from_str::<Value>(&body).is_ok(), "{file} in {}", template.id);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn systems_are_installed_with_what_they_need() {
        let root: PathBuf = temp("kits");
        let novel: &Template = TEMPLATES.iter().find(|template| template.id == "visual_novel").unwrap();
        let dest: PathBuf = create(&root, "Novel", novel, false).unwrap();
        let text: String = std::fs::read_to_string(dest.join("project.godot")).unwrap();
        for autoload in ["KilnVN", "KilnSave", "KilnUI", "KilnEvents", "KilnHub", "KilnI18n"] {
            assert!(text.contains(autoload), "{autoload} missing");
        }
        assert!(dest.join("addons/kiln_kit/vn.gd").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_new_story_game_starts_with_nothing_wrong() {
        let root: PathBuf = temp("ledger");
        for id in ["visual_novel", "dating_sim"] {
            let template: &Template = TEMPLATES.iter().find(|candidate| candidate.id == id).unwrap();
            let dest: PathBuf = create(&root, template.title, template, false).unwrap();
            let moments: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(dest.join("kiln/moments.json")).unwrap()).unwrap();
            let (rows, problems): (Vec<(String, String, Vec<String>, Vec<String>)>, Vec<String>) = hub::build_ledger(&dest, &moments);
            assert_eq!(rows.len(), 1);
            assert!(!rows[0].3.is_empty(), "{id}: the opening is unlocked by the intro event");
            assert!(problems.is_empty(), "{id}: {problems:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn existing_games_are_not_overwritten() {
        let root: PathBuf = temp("clash");
        let blank: &Template = TEMPLATES.last().unwrap();
        create(&root, "Same", blank, false).unwrap();
        assert!(create(&root, "Same", blank, false).is_err());
        assert!(create(&root, "   ", blank, false).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
