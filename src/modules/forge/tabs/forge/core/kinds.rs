use eframe::egui::Color32;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

const CLASS_LIST: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/classes.txt"));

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

const fn kind(
    name: &'static str,
    class: &'static str,
    group: Group,
    glyph: Glyph,
    blurb: &'static str,
    preset: &'static [(&'static str, &'static str)],
) -> Kind {
    Kind { name, class, group, glyph, blurb, preset }
}

pub const KINDS: &[Kind] = &[
    kind("Empty", "Node3D", Group::World, Glyph::Empty, "A transform that groups other nodes", &[]),
    kind("Mesh", "MeshInstance3D", Group::World, Glyph::Mesh, "A visible 3D model", &[]),
    kind("Solid", "StaticBody3D", Group::World, Glyph::Solid, "Static collider", &[]),
    kind("Mover", "CharacterBody3D", Group::World, Glyph::Mover, "Moved by script, collides with solids", &[]),
    kind("Physical", "RigidBody3D", Group::World, Glyph::Physical, "Simulated by physics", &[]),
    kind("Zone", "Area3D", Group::World, Glyph::Zone, "Detects bodies entering and leaving", &[]),
    kind(
        "Collision",
        "CollisionShape3D",
        Group::World,
        Glyph::Shape,
        "The collision shape of a solid, mover or zone",
        &[("shape", "new:BoxShape3D")],
    ),
    kind("Sun", "DirectionalLight3D", Group::World, Glyph::Sun, "Directional light, such as sunlight", &[]),
    kind("Lamp", "OmniLight3D", Group::World, Glyph::Lamp, "Point light", &[]),
    kind("Spotlight", "SpotLight3D", Group::World, Glyph::Spot, "Cone-shaped light", &[]),
    kind("Camera", "Camera3D", Group::World, Glyph::Camera, "Defines the rendered view", &[]),
    kind("Sound", "AudioStreamPlayer3D", Group::World, Glyph::Sound, "Positional sound", &[]),
    kind(
        "Sky and fog",
        "WorldEnvironment",
        Group::World,
        Glyph::Sky,
        "Sky, fog, glow and colour grading",
        &[("environment", "new:Environment")],
    ),
    kind("Particles", "CPUParticles3D", Group::World, Glyph::Particles, "Particle emitter", &[]),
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
    kind(
        "Collision 2D",
        "CollisionShape2D",
        Group::Flat,
        Glyph::Shape,
        "The collision shape of a solid, mover or zone",
        &[("shape", "new:RectangleShape2D")],
    ),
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

#[cfg(test)]
pub fn class_exists(class: &str) -> bool {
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

/// What a node is, for its colour (`theme::Thing`). Nodes that only hold or arrange others stay neutral.
pub fn thing_of(class: &str) -> crate::theme::Thing {
    use crate::theme::Thing;
    match glyph_of(class) {
        Glyph::Mesh | Glyph::Sphere | Glyph::Cylinder | Glyph::Capsule | Glyph::Plane | Glyph::Solid => Thing::Model,
        Glyph::Lamp | Glyph::Sun | Glyph::Spot | Glyph::Sky => Thing::Light,
        Glyph::Zone | Glyph::Shape | Glyph::Marker | Glyph::Path => Thing::Zone,
        Glyph::Sprite | Glyph::Tiles => Thing::Picture,
        Glyph::Camera | Glyph::Animator => Thing::Film,
        Glyph::Sound => Thing::Sound,
        Glyph::Particles => Thing::Effect,
        Glyph::Folder => Thing::Folder,
        Glyph::Script => Thing::Script,
        _ => Thing::Scene,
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
        .filter(|candidate| {
            needle.is_empty()
                || candidate.name.to_lowercase().contains(&needle)
                || candidate.class.to_lowercase().contains(&needle)
                || candidate.blurb.to_lowercase().contains(&needle)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/kinds/tests.rs"]
mod tests;
