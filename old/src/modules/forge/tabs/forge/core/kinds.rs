use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

const CLASS_LIST: &str = include_str!(concat!(env!("OUT_DIR"), "/godot_api/classes.txt"));

/// What a node is for: the pages of Add a node and the submenus of "Add here".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Shapes,
    Physics,
    Light,
    Sound,
    Motion,
    Screen,
    Helpers,
}

/// Each purpose with its name, its one line and its picture.
pub const GROUPS: [(Group, &str, &str, Glyph); 7] = [
    (Group::Shapes, "Shapes and pictures", "What the player sees: models, blocks, sprites and tiles", Glyph::Mesh),
    (Group::Physics, "Characters and physics", "What moves, falls, blocks or notices", Glyph::Mover),
    (Group::Light, "Light and cameras", "Lights, the sky and what the player looks through", Glyph::Sun),
    (Group::Sound, "Sound", "Music and sounds, with or without a place", Glyph::Sound),
    (Group::Motion, "Animation and effects", "Animations, particles and paths", Glyph::Particles),
    (Group::Screen, "Interface", "Text, buttons and layout for menus", Glyph::Button),
    (Group::Helpers, "Groups and helpers", "Nodes that hold others, mark a place or wait", Glyph::Empty),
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
    kind("Empty", "Node3D", Group::Helpers, Glyph::Empty, "A transform that groups other nodes", &[]),
    kind("Mesh", "MeshInstance3D", Group::Shapes, Glyph::Mesh, "A visible 3D model", &[]),
    kind("Solid", "StaticBody3D", Group::Physics, Glyph::Solid, "Static collider", &[]),
    kind("Mover", "CharacterBody3D", Group::Physics, Glyph::Mover, "Moved by script, collides with solids", &[]),
    kind("Physical", "RigidBody3D", Group::Physics, Glyph::Physical, "Simulated by physics", &[]),
    kind("Zone", "Area3D", Group::Physics, Glyph::Zone, "Detects bodies entering and leaving", &[]),
    kind(
        "Collision",
        "CollisionShape3D",
        Group::Physics,
        Glyph::Shape,
        "The collision shape of a solid, mover or zone",
        &[("shape", "new:BoxShape3D")],
    ),
    kind("Sun", "DirectionalLight3D", Group::Light, Glyph::Sun, "Directional light, such as sunlight", &[]),
    kind("Lamp", "OmniLight3D", Group::Light, Glyph::Lamp, "Point light", &[]),
    kind("Spotlight", "SpotLight3D", Group::Light, Glyph::Spot, "Cone-shaped light", &[]),
    kind("Camera", "Camera3D", Group::Light, Glyph::Camera, "Defines the rendered view", &[]),
    kind("Sound", "AudioStreamPlayer3D", Group::Sound, Glyph::Sound, "Positional sound", &[]),
    kind(
        "Sky and fog",
        "WorldEnvironment",
        Group::Light,
        Glyph::Sky,
        "Sky, fog, glow and colour grading",
        &[("environment", "new:Environment")],
    ),
    kind("Particles", "CPUParticles3D", Group::Motion, Glyph::Particles, "Particle emitter", &[]),
    kind("Path", "Path3D", Group::Motion, Glyph::Path, "A curve for paths and movement", &[("curve", "new:Curve3D")]),
    kind("Marker", "Marker3D", Group::Helpers, Glyph::Marker, "A named reference point", &[]),
    kind("Cube", "MeshInstance3D", Group::Shapes, Glyph::Mesh, "Box", &[("mesh", "new:BoxMesh")]),
    kind("Sphere", "MeshInstance3D", Group::Shapes, Glyph::Sphere, "Sphere", &[("mesh", "new:SphereMesh")]),
    kind("Cylinder", "MeshInstance3D", Group::Shapes, Glyph::Cylinder, "Cylinder", &[("mesh", "new:CylinderMesh")]),
    kind("Capsule", "MeshInstance3D", Group::Shapes, Glyph::Capsule, "Capsule", &[("mesh", "new:CapsuleMesh")]),
    kind("Plane", "MeshInstance3D", Group::Shapes, Glyph::Plane, "Flat plane", &[("mesh", "new:PlaneMesh")]),
    kind("Empty 2D", "Node2D", Group::Helpers, Glyph::Empty, "A transform that groups other nodes", &[]),
    kind("Sprite", "Sprite2D", Group::Shapes, Glyph::Sprite, "A 2D image", &[]),
    kind("Animated sprite", "AnimatedSprite2D", Group::Shapes, Glyph::Sprite, "An image that plays frame animations", &[]),
    kind("Solid 2D", "StaticBody2D", Group::Physics, Glyph::Solid, "Static collider", &[]),
    kind("Mover 2D", "CharacterBody2D", Group::Physics, Glyph::Mover, "Moved by script", &[]),
    kind("Physical 2D", "RigidBody2D", Group::Physics, Glyph::Physical, "Simulated by physics", &[]),
    kind("Zone 2D", "Area2D", Group::Physics, Glyph::Zone, "Detects bodies entering and leaving", &[]),
    kind(
        "Collision 2D",
        "CollisionShape2D",
        Group::Physics,
        Glyph::Shape,
        "The collision shape of a solid, mover or zone",
        &[("shape", "new:RectangleShape2D")],
    ),
    kind("Tile layer", "TileMapLayer", Group::Shapes, Glyph::Tiles, "A grid of tiles", &[]),
    kind("Light 2D", "PointLight2D", Group::Light, Glyph::Lamp, "A 2D point light", &[]),
    kind("Camera 2D", "Camera2D", Group::Light, Glyph::Camera, "Defines the rendered view", &[]),
    kind("Sound 2D", "AudioStreamPlayer2D", Group::Sound, Glyph::Sound, "Positional sound", &[]),
    kind("Particles 2D", "CPUParticles2D", Group::Motion, Glyph::Particles, "Particle emitter", &[]),
    kind("Path 2D", "Path2D", Group::Motion, Glyph::Path, "A curve for paths and movement", &[("curve", "new:Curve2D")]),
    kind("Marker 2D", "Marker2D", Group::Helpers, Glyph::Marker, "A named reference point", &[]),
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
    kind("Group", "Node", Group::Helpers, Glyph::Empty, "A plain node without a transform", &[]),
    kind("Animator", "AnimationPlayer", Group::Motion, Glyph::Animator, "Plays keyed animations", &[]),
    kind("Timer", "Timer", Group::Helpers, Glyph::Timer, "Fires after a delay", &[]),
    kind("Sound player", "AudioStreamPlayer", Group::Sound, Glyph::Sound, "Non-positional sound", &[]),
];

/// Pictures of classes that are no kind of their own, for them and for what comes from them. They follow the colours of the gizmos
/// (GIZMO_COLOURS in godot/host/lines.gd).
const MORE_GLYPHS: &[(&str, Glyph)] = &[
    ("Light3D", Glyph::Lamp),
    ("Light2D", Glyph::Lamp),
    ("RayCast3D", Glyph::Shape),
    ("RayCast2D", Glyph::Shape),
    ("ShapeCast3D", Glyph::Shape),
    ("ShapeCast2D", Glyph::Shape),
    ("Joint3D", Glyph::Shape),
    ("Joint2D", Glyph::Shape),
    ("CollisionPolygon3D", Glyph::Shape),
    ("CollisionPolygon2D", Glyph::Shape),
    ("VisibleOnScreenNotifier3D", Glyph::Shape),
    ("VisibleOnScreenNotifier2D", Glyph::Shape),
    ("NavigationRegion3D", Glyph::Path),
    ("NavigationRegion2D", Glyph::Path),
    ("NavigationLink3D", Glyph::Path),
    ("NavigationLink2D", Glyph::Path),
    ("NavigationObstacle3D", Glyph::Path),
    ("NavigationObstacle2D", Glyph::Path),
    ("PathFollow3D", Glyph::Path),
    ("PathFollow2D", Glyph::Path),
    ("GPUParticles3D", Glyph::Particles),
    ("GPUParticles2D", Glyph::Particles),
    ("GPUParticlesAttractor3D", Glyph::Particles),
    ("GPUParticlesCollision3D", Glyph::Particles),
    ("ReflectionProbe", Glyph::Particles),
    ("VoxelGI", Glyph::Particles),
    ("Decal", Glyph::Particles),
    ("FogVolume", Glyph::Particles),
    ("Label3D", Glyph::Text),
    ("SpriteBase3D", Glyph::Sprite),
    ("GeometryInstance3D", Glyph::Mesh),
    ("AnimationMixer", Glyph::Animator),
];

fn parent_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| CLASS_LIST.lines().filter_map(|line| line.split_once(':')).collect())
}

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

/// The classes `class` comes from, from Node down to itself. Empty for a class that is not a node.
pub fn ancestry(class: &str) -> Vec<&str> {
    let map: &HashMap<&'static str, &'static str> = parent_map();
    let mut out: Vec<&str> = vec![class];
    while let Some(last) = out.last().filter(|last| **last != "Node") {
        match map.get(last) {
            Some(parent) => out.push(parent),
            None => return vec![],
        }
    }
    out.reverse();
    out
}

/// Whether `kind` goes in a scene of this kind. What is neither 2D nor 3D goes in both.
pub fn fits(kind: &Kind, scene3: bool) -> bool {
    match family(kind.class) {
        Family::ThreeD => scene3,
        Family::TwoD => !scene3,
        Family::Screen | Family::Other => true,
    }
}

/// The kinds of one purpose, those that fit the scene first.
pub fn of_group(group: Group, scene3: bool) -> Vec<&'static Kind> {
    let mut out: Vec<&'static Kind> = KINDS.iter().filter(|kind| kind.group == group).collect();
    out.sort_by_key(|kind| !fits(kind, scene3));
    out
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

/// The words of a class name. Capitals next to each other are one word: "HTTPRequest" is "HTTP" and "Request".
pub fn class_words(class: &str) -> Vec<String> {
    let letters: Vec<char> = class.chars().collect();
    let mut words: Vec<String> = vec![];
    for (index, letter) in letters.iter().enumerate() {
        let after_capital: bool = index > 0 && letters[index - 1].is_uppercase();
        let before_small: bool = letters.get(index + 1).is_some_and(|next| next.is_lowercase());
        match words.last_mut() {
            Some(word) if !letter.is_uppercase() || (after_capital && !before_small) => word.push(*letter),
            _ => words.push(letter.to_string()),
        }
    }
    words
}

pub fn pretty(class: &str) -> String {
    let out: String = class_words(class.trim_end_matches("2D").trim_end_matches("3D")).join(" ");
    if out.is_empty() { class.to_string() } else { out }
}

pub fn label(class: &str) -> String {
    match kind_of(class) {
        Some(known) => known.name.to_string(),
        None => pretty(class),
    }
}

/// The picture of a class: its own, else that of the nearest class it comes from.
pub fn glyph_of(class: &str) -> Glyph {
    let own = |class: &str| {
        let more = || MORE_GLYPHS.iter().find(|(known, _)| *known == class).map(|(_, glyph)| *glyph);
        kind_of(class).map(|known| known.glyph).or_else(more)
    };
    // Everything comes from these: they say only the family.
    let bare = |class: &str| matches!(class, "Node" | "Node2D" | "Node3D" | "Control");
    if let Some(glyph) = own(class).or_else(|| ancestry(class).into_iter().rev().filter(|above| !bare(above)).find_map(own)) {
        return glyph;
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

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/kinds/tests.rs"]
mod tests;
