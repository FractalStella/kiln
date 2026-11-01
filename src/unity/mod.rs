//! Which game engine exports target, and the Unity side of them: a `.glb` read by glTFast, plus a `<name>.kiln.json` that the Kiln editor scripts
//! (`pkg/`, installed in `Assets/Kiln`) turn into prefabs, materials and animations. The JSON keeps the importing inside Unity's own API, so nothing depends on Unity's asset file formats.
pub mod shader;
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::atomic::{AtomicU8, Ordering}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Godot, Unity(Pipeline) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pipeline { Urp, Builtin }
impl Pipeline {
    pub fn label(self) -> &'static str { match self { Pipeline::Urp => "URP", Pipeline::Builtin => "Built-in" } }
    pub fn key(self) -> &'static str { match self { Pipeline::Urp => "urp", Pipeline::Builtin => "builtin" } }
}
pub const ENGINES: [(u8, &str); 3] = [(0, "Godot"), (1, "Unity (URP)"), (2, "Unity (Built-in)")];
static ENGINE: AtomicU8 = AtomicU8::new(0);
pub fn set_engine(code: u8) { ENGINE.store(code.min(2), Ordering::Relaxed); }
pub fn engine() -> Engine { match ENGINE.load(Ordering::Relaxed) { 1 => Engine::Unity(Pipeline::Urp), 2 => Engine::Unity(Pipeline::Builtin), _ => Engine::Godot } }
pub fn pipeline() -> Option<Pipeline> { match engine() { Engine::Unity(p) => Some(p), Engine::Godot => None } }
pub fn is_unity() -> bool { pipeline().is_some() }
/// "Godot" or "Unity", for button labels.
pub fn name() -> &'static str { if is_unity() { "Unity" } else { "Godot" } }

/// The Kiln package: (path inside the Kiln folder, text).
pub const PACKAGE: &[(&str, &str)] = &[
    ("Editor/KilnBuilder.cs", include_str!("pkg/KilnBuilder.cs")),
    ("Runtime/KilnClipSounds.cs", include_str!("pkg/KilnClipSounds.cs")), ("Runtime/KilnEnvironment.cs", include_str!("pkg/KilnEnvironment.cs")), ("Runtime/KilnFogVolume.cs", include_str!("pkg/KilnFogVolume.cs")), ("Runtime/KilnScreenFx.cs", include_str!("pkg/KilnScreenFx.cs")),
    ("Runtime/KilnDialogue.cs", include_str!("pkg/KilnDialogue.cs")), ("Runtime/KilnDialogueBox.cs", include_str!("pkg/KilnDialogueBox.cs")),
    ("Shaders/KilnSky.shader", include_str!("pkg/KilnSky.shader")), ("Shaders/KilnFogVolume.shader", include_str!("pkg/KilnFogVolume.shader")),
];
/// The folder above `dir` that is a Unity project.
pub fn project_root(dir: &Path) -> Option<PathBuf> { dir.ancestors().find(|a| a.join("Assets").is_dir() && a.join("ProjectSettings").is_dir()).map(Path::to_path_buf) }
/// The package files with a path relative to the Unity project root (for zips and "pick the project" exports).
pub fn package_files(prefix: &str) -> Vec<(String, Vec<u8>)> { PACKAGE.iter().map(|(p, s)| (format!("{prefix}{p}"), s.as_bytes().to_vec())).collect() }
/// Put the Kiln scripts in the project, or next to the export when `dir` is not inside one. Returns a note for the user in that second case.
pub fn install_package(dir: &Path) -> std::io::Result<Option<String>> {
    let (kiln, note) = match project_root(dir) {
        Some(r) => { let note = (!dir.starts_with(r.join("Assets"))).then(|| "Export into the project's Assets folder so Unity imports it".to_string()); (r.join("Assets/Kiln"), note) }
        None => (dir.join("Kiln"), Some("Not inside a Unity project: copy this folder into Assets".to_string())),
    };
    for (p, s) in PACKAGE { let f = kiln.join(p); if let Some(d) = f.parent() { std::fs::create_dir_all(d)?; } if std::fs::read(&f).map_or(true, |o| o != s.as_bytes()) { std::fs::write(f, s)?; } }
    Ok(note)
}
/// Write an export plus the package. Returns the message to show.
pub fn write_export(dir: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<String> {
    for (n, b) in files { let p = dir.join(n); if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } std::fs::write(p, b)?; }
    let note = install_package(dir)?; Ok(match note { Some(n) => format!("Wrote {} files to {}. {n}", files.len(), dir.display()), None => format!("Wrote {} files to {}", files.len(), dir.display()) })
}
/// glTF is right handed and glTFast mirrors X to bring it into Unity's left handed space. Position and rotation of things Kiln places itself must do the same.
pub fn to_unity_pos(p: glam::Vec3) -> [f32; 3] { [-p.x, p.y, p.z] }
pub fn to_unity_rot(q: glam::Quat) -> [f32; 4] { [q.x, -q.y, -q.z, q.w] }
pub fn clip_events(table: Option<&Value>, clips: &[(String, bool)]) -> Value {
    json!(clips.iter().map(|(n, looping)| json!({"name": n, "loop": looping, "events": table.and_then(|t| t["clips"].get(n).or_else(|| t["clips"].get(format!("{n}-loop")))).cloned().unwrap_or(json!([]))})).collect::<Vec<_>>())
}
