//! One colour per kind of thing (`docs/design.md`, Kinds): the only table of them. A list, a tree, a badge, a tile and the
//! 3D view all ask here, so a sound looks like a sound everywhere. States (saved, wrong) are never a kind, and a tool is
//! not a thing: its icon is `TOOL`, or ACCENT while it is the current one.
use crate::colours::*;
use egui::Color32;

/// A tool or action icon at rest.
pub const TOOL: Color32 = TEXT_SECONDARY;

/// What a file, a node or a layer is. Text, scripts, scenes and folders stay neutral: there are many of them, and the
/// coloured ones stand out between them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Picture,
    Model,
    Material,
    Light,
    Sound,
    /// A place in the world: colliders, areas, spawn points, paths.
    Zone,
    /// Shaders and particles.
    Effect,
    /// Cameras, films and animations.
    Film,
    Scene,
    Script,
    Text,
    Data,
    Folder,
    Other,
}

impl Thing {
    /// Its colour.
    pub const fn colour(self) -> Color32 {
        match self {
            Thing::Film => GROUP_1,
            Thing::Material => GROUP_2,
            Thing::Light => GROUP_3,
            Thing::Zone => GROUP_4,
            Thing::Effect => GROUP_5,
            Thing::Model => GROUP_6,
            Thing::Sound => GROUP_7,
            Thing::Picture => GROUP_8,
            Thing::Scene | Thing::Script | Thing::Text | Thing::Data | Thing::Folder | Thing::Other => TEXT_SECONDARY,
        }
    }

    /// The kind of a file, from its extension in lower case.
    pub fn of_extension(extension: &str) -> Thing {
        match extension {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tga" | "exr" | "hdr" | "tif" | "tiff" => Thing::Picture,
            "psd" | "psb" | "clip" => Thing::Picture,
            "glb" | "gltf" | "fbx" | "vrm" | "obj" | "stl" | "ply" | "dae" | "usd" | "usda" | "usdc" | "usdz" | "abc" => Thing::Model,
            "blend" => Thing::Model,
            "wav" | "mp3" | "ogg" | "opus" | "flac" | "m4a" => Thing::Sound,
            "mp4" | "mov" | "mkv" | "webm" | "avi" => Thing::Film,
            "gdshader" | "gdshaderinc" | "shader" => Thing::Effect,
            "material" => Thing::Material,
            "tscn" | "scn" => Thing::Scene,
            "gd" | "ember" | "cs" => Thing::Script,
            "md" | "markdown" | "txt" | "ink" => Thing::Text,
            "tres" | "res" | "json" | "csv" | "tsv" => Thing::Data,
            _ => Thing::Other,
        }
    }
}

/// What happened to a file or a line since the last commit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Added,
    Changed,
    Removed,
    Renamed,
    Conflict,
}

impl Change {
    /// From git's status letter ('!' is a conflict).
    pub fn of_letter(letter: char) -> Change {
        match letter {
            'A' | '?' => Change::Added,
            'D' => Change::Removed,
            'R' => Change::Renamed,
            '!' | 'U' => Change::Conflict,
            _ => Change::Changed,
        }
    }

    /// Its colour.
    pub const fn colour(self) -> Color32 {
        match self {
            Change::Added => SUCCESS,
            Change::Changed => DECORATION,
            Change::Renamed => INFO,
            Change::Removed | Change::Conflict => DANGER,
        }
    }
}

/// What a row of a timeline moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    /// A number or a position.
    Value,
    Animation,
    Line,
    Sound,
    /// An event, or a picture swapped for another.
    Event,
    /// A call, or a screen effect.
    Call,
    Camera,
    /// The points of a mesh.
    Shape,
}

impl Track {
    /// Its colour.
    pub const fn colour(self) -> Color32 {
        match self {
            Track::Value => GROUP_6,
            Track::Animation => GROUP_4,
            Track::Line => TEXT_SECONDARY,
            Track::Sound => Thing::Sound.colour(),
            Track::Event => GROUP_3,
            Track::Call => GROUP_2,
            Track::Camera => Thing::Film.colour(),
            Track::Shape => GROUP_8,
        }
    }
}

/// What a wire of a node graph carries, in every graph.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Port {
    Number,
    Whole,
    /// A whole number that is never below zero.
    Count,
    Pair,
    Vector,
    Quad,
    Switch,
    /// A mesh or a transform.
    Shape,
    Picture,
    Colour,
}

impl Port {
    /// Its colour.
    pub const fn colour(self) -> Color32 {
        match self {
            Port::Number => TEXT_MUTED,
            Port::Whole => GROUP_4,
            Port::Count => GROUP_6,
            Port::Pair => GROUP_8,
            Port::Vector => GROUP_7,
            Port::Quad => GROUP_2,
            Port::Switch => GROUP_1,
            Port::Shape => GROUP_5,
            Port::Picture => TEXT,
            Port::Colour => GROUP_3,
        }
    }
}
