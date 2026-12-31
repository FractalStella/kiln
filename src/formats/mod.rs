pub mod brushes;
pub mod csv;
pub mod dialogue;
pub mod export;
pub mod glb;
pub mod godot_props;
pub mod import;
pub mod md;
pub mod mesh;
pub mod pdf;
pub mod psd;
pub mod rigasset;

/// File types by kind, for modules to say what they open (`suite::Module::opens`).
/// Pictures are `crate::imgfmt::EXTS`.
pub const AUDIO: &[&str] = &["wav", "mp3", "ogg", "flac", "m4a"];
pub const VIDEO: &[&str] = &["mp4", "mov", "mkv", "webm", "avi"];
pub const TEXT: &[&str] = &["md", "markdown", "txt"];
/// Meshes that can carry a skeleton.
pub const MESHES: &[&str] = &["glb", "gltf", "fbx", "vrm", "obj"];
/// Other mesh and scene formats (Model only).
pub const MORE_MESHES: &[&str] = &["stl", "ply", "dae", "usd", "usda", "usdc", "usdz", "abc"];
pub const LAYERED: &[&str] = &["psd", "psb", "clip"];
