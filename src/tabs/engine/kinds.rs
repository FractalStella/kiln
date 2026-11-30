use eframe::egui::Color32;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

const CLASS_LIST: &str = include_str!("../../../assets/engine/classes.txt");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    World,
    Shapes,
    Flat,
    Screen,
    Logic,
}

pub const GROUPS: [(Group, &str, &str); 5] = [
    (Group::World, "World", "Things in a 3D world"),
    (Group::Shapes, "Shapes", "Quick blocks to build with"),
    (Group::Flat, "Flat", "Things in a 2D world"),
    (Group::Screen, "Screen", "Text, buttons and layout for menus"),
    (Group::Logic, "Logic", "Timers, animation and grouping"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    ThreeD,
    TwoD,
    Screen,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Empty,
    Mesh,
    Sphere,
    Cylinder,
    Capsule,
    Plane,
    Solid,
    Mover,
    Physical,
    Zone,
    Shape,
    Lamp,
    Sun,
    Spot,
    Camera,
    Sprite,
    Animator,
    Text,
    Button,
    Panel,
    Row,
    Sound,
    Marker,
    Path,
    Particles,
    Timer,
    Tiles,
    Sky,
    Generic3D,
    Generic2D,
    GenericScreen,
    Generic,
    Scene,
    Script,
    Folder,
    Document,
}

pub struct Kind {
    pub name: &'static str,
    pub class: &'static str,
    pub group: Group,
    pub glyph: Glyph,
    pub blurb: &'static str,
    pub preset: &'static [(&'static str, &'static str)],
}

const fn kind(name: &'static str, class: &'static str, group: Group, glyph: Glyph, blurb: &'static str, preset: &'static [(&'static str, &'static str)]) -> Kind {
    Kind { name, class, group, glyph, blurb, preset }
}

pub const KINDS: &[Kind] = &[
    kind("Empty", "Node3D", Group::World, Glyph::Empty, "A transform that groups other nodes", &[]),
    kind("Mesh", "MeshInstance3D", Group::World, Glyph::Mesh, "A visible 3D model", &[]),
    kind("Solid", "StaticBody3D", Group::World, Glyph::Solid, "Static collider", &[]),
    kind("Mover", "CharacterBody3D", Group::World, Glyph::Mover, "Moved by script, collides with solids", &[]),
    kind("Physical", "RigidBody3D", Group::World, Glyph::Physical, "Simulated by physics", &[]),
    kind("Zone", "Area3D", Group::World, Glyph::Zone, "Detects bodies entering and leaving", &[]),
    kind("Collision", "CollisionShape3D", Group::World, Glyph::Shape, "The collision shape of a solid, mover or zone", &[("shape", "new:BoxShape3D")]),
    kind("Sun", "DirectionalLight3D", Group::World, Glyph::Sun, "Directional light, such as sunlight", &[]),
    kind("Lamp", "OmniLight3D", Group::World, Glyph::Lamp, "Point light", &[]),
    kind("Spotlight", "SpotLight3D", Group::World, Glyph::Spot, "Cone-shaped light", &[]),
    kind("Camera", "Camera3D", Group::World, Glyph::Camera, "Defines the rendered view", &[]),
    kind("Sound", "AudioStreamPlayer3D", Group::World, Glyph::Sound, "Positional sound", &[]),
    kind("Sky and fog", "WorldEnvironment", Group::World, Glyph::Sky, "Sky, fog, glow and colour grading", &[("environment", "new:Environment")]),
    kind("Particles", "CPUParticles3D", Group::World, Glyph::Particles, "Particle emitter", &[]),
    kind("Trail", "Trail3D", Group::World, Glyph::Path, "A ribbon that follows a moving node", &[]),
    kind("Path", "Path3D", Group::World, Glyph::Path, "A curve for paths and movement", &[("curve", "new:Curve3D")]),
    kind("Marker", "Marker3D", Group::World, Glyph::Marker, "A named reference point", &[]),
    kind("Cube", "MeshInstance3D", Group::Shapes, Glyph::Mesh, "Box", &[("mesh", "new:BoxMesh")]),
    kind("Sphere", "MeshInstance3D", Group::Shapes, Glyph::Sphere, "Sphere", &[("mesh", "new:SphereMesh")]),
    kind("Cylinder", "MeshInstance3D", Group::Shapes, Glyph::Cylinder, "Cylinder", &[("mesh", "new:CylinderMesh")]),
    kind("Capsule", "MeshInstance3D", Group::Shapes, Glyph::Capsule, "Capsule", &[("mesh", "new:CapsuleMesh")]),
    kind("Plane", "MeshInstance3D", Group::Shapes, Glyph::Plane, "Flat plane", &[("mesh", "new:PlaneMesh")]),
    kind("Empty 2D", "Node2D", Group::Flat, Glyph::Empty, "A transform that groups other nodes", &[]),
    kind("Sprite", "Sprite2D", Group::Flat, Glyph::Sprite, "A 2D image", &[]),
    kind("Animated sprite", "AnimatedSprite2D", Group::Flat, Glyph::Sprite, "An image that plays frame animations", &[]),
    kind("Solid 2D", "StaticBody2D", Group::Flat, Glyph::Solid, "Static collider", &[]),
    kind("Mover 2D", "CharacterBody2D", Group::Flat, Glyph::Mover, "Moved by script", &[]),
    kind("Physical 2D", "RigidBody2D", Group::Flat, Glyph::Physical, "Simulated by physics", &[]),
    kind("Zone 2D", "Area2D", Group::Flat, Glyph::Zone, "Detects bodies entering and leaving", &[]),
    kind("Collision 2D", "CollisionShape2D", Group::Flat, Glyph::Shape, "The collision shape of a solid, mover or zone", &[("shape", "new:RectangleShape2D")]),
    kind("Tile layer", "TileMapLayer", Group::Flat, Glyph::Tiles, "A grid of tiles", &[]),
    kind("Light 2D", "PointLight2D", Group::Flat, Glyph::Lamp, "A 2D point light", &[]),
    kind("Camera 2D", "Camera2D", Group::Flat, Glyph::Camera, "Defines the rendered view", &[]),
    kind("Sound 2D", "AudioStreamPlayer2D", Group::Flat, Glyph::Sound, "Positional sound", &[]),
    kind("Particles 2D", "CPUParticles2D", Group::Flat, Glyph::Particles, "Particle emitter", &[]),
    kind("Path 2D", "Path2D", Group::Flat, Glyph::Path, "A curve for paths and movement", &[("curve", "new:Curve2D")]),
    kind("Marker 2D", "Marker2D", Group::Flat, Glyph::Marker, "A named reference point", &[]),
    kind("Screen", "Control", Group::Screen, Glyph::GenericScreen, "A blank UI area", &[]),
    kind("Text", "Label", Group::Screen, Glyph::Text, "A text label", &[("text", "Text")]),
    kind("Rich text", "RichTextLabel", Group::Screen, Glyph::Text, "Formatted text", &[]),
    kind("Button", "Button", Group::Screen, Glyph::Button, "A pressable button", &[("text", "Button")]),
    kind("Picture", "TextureRect", Group::Screen, Glyph::Sprite, "An image in the UI", &[]),
    kind("Colour block", "ColorRect", Group::Screen, Glyph::Panel, "A filled rectangle", &[]),
    kind("Panel", "Panel", Group::Screen, Glyph::Panel, "A panel background", &[]),
    kind("Row", "HBoxContainer", Group::Screen, Glyph::Row, "Arranges children horizontally", &[]),
    kind("Column", "VBoxContainer", Group::Screen, Glyph::Row, "Arranges children vertically", &[]),
    kind("Grid", "GridContainer", Group::Screen, Glyph::Tiles, "Arranges children in a grid", &[]),
    kind("Margin", "MarginContainer", Group::Screen, Glyph::Panel, "Adds margins around a child", &[]),
    kind("Scroll area", "ScrollContainer", Group::Screen, Glyph::Panel, "Scrolls oversized content", &[]),
    kind("Text field", "LineEdit", Group::Screen, Glyph::Text, "A single-line text input", &[]),
    kind("Slider", "HSlider", Group::Screen, Glyph::Button, "A horizontal slider", &[]),
    kind("Bar", "ProgressBar", Group::Screen, Glyph::Button, "A progress bar", &[]),
    kind("Tick box", "CheckBox", Group::Screen, Glyph::Button, "A toggle", &[("text", "Option")]),
    kind("Choice list", "OptionButton", Group::Screen, Glyph::Button, "A drop-down list", &[]),
    kind("Group", "Node", Group::Logic, Glyph::Empty, "A plain node without a transform", &[]),
    kind("Animator", "AnimationPlayer", Group::Logic, Glyph::Animator, "Plays keyed animations", &[]),
    kind("Timer", "Timer", Group::Logic, Glyph::Timer, "Fires after a delay", &[]),
    kind("Sound player", "AudioStreamPlayer", Group::Logic, Glyph::Sound, "Non-positional sound", &[]),
];

fn parent_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| CLASS_LIST.lines().filter_map(|line| line.split_once(':')).collect())
}

#[cfg(test)] pub fn class_exists(class: &str) -> bool {
    parent_map().contains_key(class)
}

pub fn is_a(class: &str, ancestor: &str) -> bool {
    let map: &HashMap<&'static str, &'static str> = parent_map();
    let mut current: &str = class;
    for _ in 0..32 {
        if current == ancestor {
            return true;
        }
        match map.get(current) {
            Some(parent) => current = parent,
            None => return false,
        }
    }
    false
}

pub fn family(class: &str) -> Family {
    let map: &HashMap<&'static str, &'static str> = parent_map();
    let mut current: &str = class;
    for _ in 0..24 {
        match current {
            "Node3D" => return Family::ThreeD,
            "Node2D" => return Family::TwoD,
            "Control" => return Family::Screen,
            _ => {}
        }
        match map.get(current) {
            Some(parent) => current = parent,
            None => return Family::Other,
        }
    }
    Family::Other
}

pub fn family_color(family: Family) -> Color32 {
    match family {
        Family::ThreeD => Color32::from_rgb(228, 150, 96),
        Family::TwoD => Color32::from_rgb(108, 196, 196),
        Family::Screen => Color32::from_rgb(160, 196, 116),
        Family::Other => Color32::from_rgb(190, 184, 178),
    }
}

pub fn kind_of(class: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|candidate| candidate.class == class)
}

pub fn pretty(class: &str) -> String {
    let trimmed: &str = class.trim_end_matches("2D").trim_end_matches("3D");
    let mut out: String = String::new();
    for (index, letter) in trimmed.chars().enumerate() {
        if index > 0 && letter.is_uppercase() {
            out.push(' ');
        }
        out.push(letter);
    }
    if out.is_empty() { class.to_string() } else { out }
}

pub fn label(class: &str) -> String {
    match kind_of(class) {
        Some(known) => known.name.to_string(),
        None => pretty(class),
    }
}

pub fn glyph_of(class: &str) -> Glyph {
    if let Some(known) = kind_of(class) {
        return known.glyph;
    }
    match family(class) {
        Family::ThreeD => Glyph::Generic3D,
        Family::TwoD => Glyph::Generic2D,
        Family::Screen => Glyph::GenericScreen,
        Family::Other => Glyph::Generic,
    }
}

pub fn node_name(kind: &Kind) -> String {
    kind.name
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
        })
        .collect()
}

pub fn preset_json(kind: &Kind) -> Value {
    let mut map: serde_json::Map<String, Value> = serde_json::Map::new();
    for (property, value) in kind.preset {
        map.insert((*property).to_string(), json!(value));
    }
    Value::Object(map)
}

pub fn search(query: &str) -> Vec<&'static Kind> {
    let needle: String = query.trim().to_lowercase();
    KINDS
        .iter()
        .filter(|candidate| needle.is_empty() || candidate.name.to_lowercase().contains(&needle) || candidate.class.to_lowercase().contains(&needle) || candidate.blurb.to_lowercase().contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_uses_a_real_class_and_real_presets() {
        for known in KINDS {
            assert!(class_exists(known.class), "{} uses {}", known.name, known.class);
            for (_, value) in known.preset {
                if let Some(resource) = value.strip_prefix("new:") {
                    assert!(class_exists(resource), "{} makes {}", known.name, resource);
                }
            }
        }
    }

    #[test]
    fn ancestry_answers_is_a() {
        assert!(is_a("OmniLight3D", "Light3D"));
        assert!(is_a("RigidBody2D", "CollisionObject2D"));
        assert!(!is_a("Label", "Light3D"));
        assert!(is_a("Node3D", "Node3D"));
    }

    #[test]
    fn kind_names_are_unique() {
        for (index, known) in KINDS.iter().enumerate() {
            assert!(KINDS.iter().skip(index + 1).all(|other| other.name != known.name), "{}", known.name);
        }
    }

    #[test]
    fn families_follow_the_class_tree() {
        assert_eq!(family("MeshInstance3D"), Family::ThreeD);
        assert_eq!(family("CharacterBody2D"), Family::TwoD);
        assert_eq!(family("HBoxContainer"), Family::Screen);
        assert_eq!(family("Timer"), Family::Other);
        assert_eq!(family("NoSuchThing"), Family::Other);
    }

    #[test]
    fn labels_hide_class_names() {
        assert_eq!(label("MeshInstance3D"), "Mesh");
        assert_eq!(label("CharacterBody3D"), "Mover");
        assert_eq!(label("NavigationRegion3D"), "Navigation Region");
        assert_eq!(pretty("VisibleOnScreenNotifier2D"), "Visible On Screen Notifier");
    }

    #[test]
    fn node_names_are_plain_words() {
        assert_eq!(node_name(kind_of("AnimatedSprite2D").unwrap()), "AnimatedSprite");
        assert_eq!(node_name(kind_of("WorldEnvironment").unwrap()), "SkyAndFog");
    }

    #[test]
    fn presets_become_json() {
        let cube: &Kind = KINDS.iter().find(|candidate| candidate.name == "Cube").unwrap();
        assert_eq!(preset_json(cube)["mesh"], "new:BoxMesh");
        assert!(search("light").iter().any(|candidate| candidate.name == "Lamp"));
        assert!(search("zzzz").is_empty());
    }

    #[test]
    fn the_catalog_covers_each_group() {
        for (group, _, _) in GROUPS {
            assert!(KINDS.iter().any(|candidate| candidate.group == group));
        }
        assert!(KINDS.len() >= 50);
    }
}
