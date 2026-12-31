//! One colour per kind of thing (docs/design.md, Kinds): the only table of them. A list, a tree, a badge, a tile and the
//! 3D view all ask here, so a sound looks like a sound everywhere. States (saved, wrong) are never a kind, and a tool is
//! not a thing: its icon is `TOOL`, or ACCENT while it is the current one.
use super::colours::*;
use eframe::egui::Color32;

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
    pub fn of_ext(ext: &str) -> Thing {
        use crate::formats::{AUDIO, LAYERED, MESHES, MORE_MESHES, TEXT, VIDEO};
        if AUDIO.contains(&ext) {
            return Thing::Sound;
        }
        if VIDEO.contains(&ext) {
            return Thing::Film;
        }
        if MESHES.contains(&ext) || MORE_MESHES.contains(&ext) {
            return Thing::Model;
        }
        if LAYERED.contains(&ext) {
            return Thing::Picture;
        }
        if TEXT.contains(&ext) {
            return Thing::Text;
        }
        match ext {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tga" | "exr" | "hdr" | "tif" | "tiff" => Thing::Picture,
            "blend" => Thing::Model,
            "opus" => Thing::Sound,
            "gdshader" | "gdshaderinc" | "shader" => Thing::Effect,
            "material" => Thing::Material,
            "tscn" | "scn" => Thing::Scene,
            "gd" | "ember" | "cs" => Thing::Script,
            "ink" => Thing::Text,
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
    pub fn of(letter: char) -> Change {
        match letter {
            'A' | '?' => Change::Added,
            'D' => Change::Removed,
            'R' => Change::Renamed,
            '!' | 'U' => Change::Conflict,
            _ => Change::Changed,
        }
    }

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
    /// Which page of a booklet comes next.
    Page,
    /// Where something shows, one number a pixel.
    Mask,
    /// A change of colours that is not a picture yet.
    Correction,
    Frames,
}

impl Port {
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
            Port::Page => DECORATION,
            Port::Mask => GROUP_6,
            Port::Correction => GROUP_1,
            Port::Frames => GROUP_7,
        }
    }
}

/// What a node of Paint's board is for: the colour of its title.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeUse {
    /// It takes a canvas apart.
    Canvas,
    /// It makes or changes a picture.
    Picture,
    Colours,
    Mask,
    /// It makes the pictures of a game.
    Sprite,
    /// It stands for a file.
    Export,
    /// It tells something and changes nothing.
    Check,
    /// It counts or decides.
    Logic,
}

impl NodeUse {
    pub const fn colour(self) -> Color32 {
        match self {
            NodeUse::Canvas => GROUP_8,
            NodeUse::Picture => GROUP_5,
            NodeUse::Mask => GROUP_6,
            NodeUse::Sprite => GROUP_7,
            NodeUse::Export => GROUP_4,
            NodeUse::Colours => GROUP_3,
            NodeUse::Check => TEXT_MUTED,
            NodeUse::Logic => GROUP_1,
        }
    }
}
